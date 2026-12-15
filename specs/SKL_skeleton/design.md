# SKL — Skeleton: design

## Modules

| File | Role |
| --- | --- |
| `app/src/main.rs` | Entry point; `windows` subsystem in release (no console). |
| `app/build.rs` + `app/app.manifest` | Per-Monitor V2 DPI awareness through the embedded manifest (spec CMP). |
| `app/src/island.rs` | Win32 class and window, message loop, hover, shape switch, DPI placement. |
| `app/src/render.rs` | Direct2D rendering into a DIB, presented with `UpdateLayeredWindow`. |
| `app/src/autostart.rs` | Start at sign-in: the only place that knows how it is stored (AC12 to AC14). |
| `app/src/components/pin.rs` | The pin of the expanded island: drawing, click target (AC45 to AC51); also the gear of the settings panel (spec CMP, design "Settings in the island", D10). |
| `app/src/components/simulated_mailbox.rs` | Debug builds only: the two simulated mailboxes and their scenario (AC30 to AC34). |
| `app/src/fixed_data/` | Measurement builds only: the `--fixed-data` mode and the fixed data set (AC52 to AC60). |
| `app/examples/fixed_data/` | The local HTTPS server that `scripts/measure.ps1` starts for the measurement, with the fixed data set (AC57). |
| `app/examples/d2d_text_memory.rs` | Test bench, without a window: the private memory that software Direct2D keeps after drawing text (section "Text rendering memory"). |

## Window

- Styles: `WS_POPUP` + `WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE` (AC5, AC7).
- `WM_MOUSEACTIVATE` returns `MA_NOACTIVATE` (AC5, then AC66). The only activations are explicit: a click on a text field of the settings panel, and "Settings…" (spec CMP, design "Settings in the island", D5 and D7).
- The window has the size of the largest shape it can show at the moment: the expanded "Home" shape, or the tab or notification shown (see "Tabs", "Surface"). A plain switch between collapsed and expanded "Home" only redraws the content; the window is resized only when a tab or a notification opens or ends.
- Per-pixel alpha layered window: Windows ignores zero-alpha pixels when hit-testing, which gives click-through outside the shape with no code (AC6).
- `WM_MOUSELEAVE` comes from the `Win32_UI_Controls` feature. Without the import, the name would be a catch-all binding in the `match` and swallow every following message.

## Rendering

- `ID2D1DCRenderTarget` in **software** mode, bound to a top-down 32-bit premultiplied-alpha DIB. For a surface of about 500 × 150 px, CPU rendering costs less than waking the GPU and reading its memory back (P2).
- The shape is a rounded rectangle whose top extends `radius` above the surface: only the bottom corners stay visible.
- Presentation: `UpdateLayeredWindow` with `ULW_ALPHA`, which also sets the position.

### Text rendering memory (issue #46)

Found while measuring the memory after the tab switches (AC57, T46): with the GitLab tab shown once, about 14 MB more stay at rest than after expanding on "Home" only (26 MB against 12.7 MB, the clock and GitLab, fixed data set).

- **Cause**: software Direct2D keeps private memory for the text drawn in one frame, about 65 KB per `DrawTextLayout`, and gives it back only when its factory (`ID2D1Factory`) is released. While the factory lives, releasing the render target, the text layouts, the DirectWrite factory, `Flush` between draws, the heap's free memory (`HeapSetInformation` with `HeapOptimizeResources`) or the segment heap gives nothing back. Once the factory is released, `HeapOptimizeResources` does give back what the heap kept (D15, issue #64). The amount follows the number of texts of the largest frame, not the surface size or the text, and does not grow from frame to frame: the GitLab board, about 150 texts in one frame, leaves about 10 MB. `app/examples/d2d_text_memory.rs` shows it without a window.
- **Decision D10 — A new Direct2D factory once a tab or a notification is gone**: when the island collapses and a component tab or a notification has just ended (the collapse that already shrinks the surface, section "Tabs"), `Renderer::reset` creates a new factory and DC render target, then replaces the previous ones, which are released, and binds the new target to the current DIB: if the creation fails, the previous ones are kept. The DIB and its DC are kept.
- **Brushes**: every brush is bound to the factory that made it, and holds it. Before the reset, the island releases its pill brush and asks every holder to release its own: `Components::release_device_resources` calls `Component::release_device_resources` (new method, empty by default) on every enabled component, and releases those of the tab headers, the pin and the notification card. Each holder already makes its brushes at its first frame when it has none (`brush: Option<…>`, `brushes: Option<…>`): it makes them again at the next one. The island's pill brush becomes an `Option` made the same way.
- **Not on a plain switch between collapsed and "Home"**: that switch keeps today's single frame (AC10). "Home" draws a few dozen texts at most, which keep under 2 MB.
- **Given back to Windows**: the memory the factory frees goes back to the process heap, not to Windows; D15 gives it back.
- **Test bench**: `app/examples/d2d_text_memory.rs [texts] [width] [height] [frames] [same] [flush]` builds a software DC render target and its DIB as `Renderer` does, draws the given number of text layouts on a surface of the given size, binds it back to a small surface, then releases the target, the Direct2D factory and the DirectWrite factory, printing the private memory and the working set after each step (`K32GetProcessMemoryInfo`). It uses only `windows` features already enabled.

### Heap memory given back (issue #64)

Found while setting the memory shares (T50): with the clock and GitLab, the private memory at rest after the tab switches differed by 3.7 MB from one run to the next, against 0.7 MB at most for the other components, so that GitLab's share had to cover its worst run.

- **Cause**: measured with a probe that walked every heap of the measurement build (`HeapWalk`, `VirtualQuery`), never committed. At rest after the tab switches, the blocks in use in the process heap are the same in every run (3.9 to 4.15 MB, about 19,400 blocks), as is the private memory outside the heaps (1.4 to 1.9 MB). What differs is the free memory the process heap keeps committed: 5 to 9 MB. The memory software Direct2D frees with its factory (D10) goes back to the heap, which gives a page back to Windows only when it is wholly free; blocks still in use, allocated meanwhile by the island and by the workers, are spread through that memory and hold different pages from one run to the next, as the threads' allocations interleave differently. Each later round of a worker frees its own buffers the same way: about 1 MB moves at each round.
- **Decision D15 — The process heap gives back its free memory after a reset and after every round**: `memory::give_back()` (new module `app/src/memory.rs`) calls `HeapSetInformation(GetProcessHeap(), HeapOptimizeResources, …)` with a `HEAP_OPTIMIZE_RESOURCES_INFORMATION` of version 1, declared in the module as the `windows` crate does not have it. Windows then decommits the heap's free pages it can (<https://learn.microsoft.com/en-us/windows/win32/api/heapapi/nf-heapapi-heapsetinformation>). It is called:
  - by the island in `reset_renderer`, after `Renderer::reset`, once the previous factory is released;
  - by each worker after a round of checks, before it sleeps: GitLab (`gitlab::worker`), Gmail and Google Calendar (`google::worker`), Outlook 365 and Outlook 365 calendar (`microsoft365::worker`), GitHub (`github::worker`), and the update checks (`github_updates`).
- **The process heap only**: the free memory that differs from run to run is in it; the other heaps of the process hold less than 1.5 MB together. Called on every heap, `HeapOptimizeResources` gave back no more.
- **Not `HeapCompact`**: measured alone on the process heap, it gives nothing back; with `HeapOptimizeResources`, nothing more than `HeapOptimizeResources` alone.
- **Not the segment heap**: it would change every allocation of the process through the manifest, and D10 found that it does not give back Direct2D's text memory either.
- **Not on a plain switch between collapsed and "Home"**: as D10, so that the path of AC10 is unchanged.
- **Not on a timer**: P2 allows no timer at rest; the reset and the rounds are the moments that free memory.

Measured with the probe, the clock and GitLab, 3 runs, 30 s after launch: `HeapOptimizeResources` on the process heap takes the private memory from 15.27 to 15.99 MB down to 11.45 to 11.82 MB, and the private working set from 11.46 to 11.88 MB down to 9.64 to 9.99 MB, in 0.3 to 0.8 ms. `HeapCompact` alone left the three runs at 13.77 to 17.91 MB.

#### Files changed for the heap memory given back

| File | Change |
| --- | --- |
| `app/src/memory.rs` | New: `give_back`. |
| `app/src/main.rs` | `mod memory`. |
| `app/src/island.rs` | `reset_renderer` calls `memory::give_back` after `Renderer::reset`. |
| `app/src/gitlab/worker.rs`, `app/src/google/worker.rs`, `app/src/microsoft365/worker.rs`, `app/src/github/worker.rs`, `app/src/github_updates/mod.rs` | `memory::give_back` after a round, before the worker sleeps. |
| `app/examples/gmail_probe.rs`, `app/examples/google_calendar_probe.rs`, `app/examples/outlook365_probe.rs` | Include `app/src/memory.rs`, as they include the workers. |

#### Budget impact of the heap memory given back

- Memory: at rest after the tab switches, about 4 MB less private memory and 2 MB less private working set with the clock and GitLab, and runs within 0.4 MB of each other instead of 3.7 MB. Measured again with `scripts/measure.ps1` in the verification; the shares of P2 are revised from those figures in issue #65, not here.
- CPU: under 1 ms once per tab or notification closed, and once per round of a worker (every 60 s at most); nothing at rest otherwise. The path of AC10 is unchanged.
- No new crate and no new `windows` feature: `HeapSetInformation` and `GetProcessHeap` are in `Win32_System_Memory`, already enabled.

## Hover

- Right click: opens the access menu (spec CMP).
- Hover: `WM_MOUSEMOVE` arms `TrackMouseEvent(TME_LEAVE)` and expands; `WM_MOUSELEAVE` collapses. Each switch draws a single frame: no animation, no frame timer (AC2, AC3, AC4).
- Exceptions to the collapse (issue #44): while a text field of the settings panel is typed in, and after "Settings…" until the mouse has entered and left the island, `WM_MOUSELEAVE` leaves it expanded (spec CMP, design "Settings in the island", D6).
- The spring animation was removed: a software Direct2D frame costs 1.5 to 2.5 ms of CPU whatever its size and content (mostly `EndDraw`), so its 15 frames per transition went over the P2 budget (`specs/OTC_outlook365_calendar/tasks.md`).
- `notch.exe --measure-toggle` switches the shape every 700 ms by itself, for `scripts/measure.ps1` (AC10), which therefore never moves the mouse.
- `notch.exe --measure-tabs` plays 6 cycles of expand, component tab, "Home", component tab, settings panel opened then closed with the gear (spec CMP AC34, added by issue #44), collapse, 700 ms apart (about 29 s), then rests; each tab step shows the component tab after the last one shown, in header order, so that every tab is shown in turn (spec GHI, design D7); the panel opens and closes even with no component tab; `scripts/measure.ps1` measures it at rest after the cycles (AC42; `-NoTabs` skips it). With no component tab, the cycles expand, open and close the panel, and collapse.

## Start at sign-in (AC12 to AC14)

Together with the settings panel checkbox (spec CMP) and the installer task (spec INS).

- `app/src/autostart.rs`:
  - `is_enabled() -> bool`: true when the `Run` value exists and Windows does not mark it as disabled (see below).
  - `set_enabled(bool) -> windows::core::Result<()>`: writes or deletes the values.
  - `VALUE_NAME = "Notch"`, shared with the installer script (spec INS), which writes the same value; `NotchDev` in a debug build, like `storage::ROOT`, so that a debug build leaves the installed Notch's value alone (spec "Debug builds kept apart").
- The state is not stored in `settings.ini`: Windows' own registry values are the only source of truth, so the panel, the installer and Windows Settings can never disagree.
- `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run`, value `Notch` (`REG_SZ`): the quoted full path of the running executable, from `GetModuleFileNameW(None)`. Windows starts every program listed there at the user's sign-in. Per-user key: no elevation (CMP AC16).
- `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run`, value `Notch` (`REG_BINARY`): written by Windows Settings > Apps > Startup and Task Manager when the user turns a startup app off or on. An odd first byte (`03`, `07`) means disabled, an even one (`02`, `06`) means enabled; an absent value means enabled.
  - `is_enabled`: `Run\Notch` exists and (`StartupApproved\Run\Notch` is absent or its first byte is even) (CMP AC15).
  - `set_enabled(true)`: writes `Run\Notch` with the current path and deletes `StartupApproved\Run\Notch`, so a previous "off" from Windows Settings does not silently override the box (AC12).
  - `set_enabled(false)`: deletes both values (AC13).
- `RegGetValueW`, `RegSetKeyValueW`, `RegDeleteKeyValueW`: one call each, no key handle kept open. New `windows` crate feature: `Win32_System_Registry` (no new crate).
- Turning the option on rewrites the path with the running executable: if a build launched by hand turns it on, that build starts at sign-in (spec: "the copy of Notch that turned the option on").
- Budget: nothing at rest. No registry watch, no timer: the state is read only when the panel opens (AC14). Binary size: the three registry functions only.

## Simulated notifications (debug builds)

So that the notification scenarios can be tested without a Microsoft 365 account (issue #19).

- Everything below is behind `#[cfg(debug_assertions)]`: the release binary contains none of it, neither the menu entry nor the code (AC15).
- Menu: `tray::show_menu` appends a last entry, after "Quit": **Simulate new mail** (command 3), mapped to `MenuCommand::SimulateMail`.
- Delay: choosing it calls `SetTimer(SIMULATE_TIMER_ID, 10 000 ms)` on the island window. `SetTimer` with the same id replaces the running timer, so choosing again restarts the delay and only one notification follows. `SIMULATE_TIMER_ID` is 4, below the component timer ids (100 and up).
- When the timer fires, it is killed at once (one shot). `Components::simulate()` puts a `Notification` (spec NTF) in the waiting line: title `Notch (simulated)`, text `Simulated new mail`, no note, no click, and no sending component. The island then shows it exactly like an OTK notification: the same waiting line, display time, hover rule and collapse, `WS_EX_NOACTIVATE` window (AC16, AC17).
- It is not a registered component: it has no settings entry, no option and no worker. It does not read the "Notify on new mail" option, does not touch the Outlook 365 component and makes no request (AC16).
- End: the card is released when the notification ends, as any NTF notification (AC18).

## Simulated mailboxes (debug builds, AC30 to AC34)

So that the mailbox display (spec MBX) can be checked without an account and without anyone at the keyboard.

- Everything below is behind `#[cfg(debug_assertions)]`, except reading the argument: `main.rs` passes `--simulate-mail` to `island::run`, and release builds ignore it (AC33).
- `app/src/components/simulated_mailbox.rs`: `SimulatedMailbox`, a `Component` holding a `Mailbox` (spec MBX) with the labels of "Simulated A" or "Simulated B" and notifications on. A click prints the clicked message's link (`simulated:A/2`) or `sign in` to the console and opens nothing (AC32).
- Not registered: `Components` gets `extra: Vec<SimulatedMailbox>`, filled with the two simulated mailboxes at launch with `--simulate-mail`. `draw`, `body_height`, `each` (events, clicks, hover) go through the registered components then `extra`, so the simulated indicators and lists come after the real ones. The settings store only knows `REGISTRY`: nothing is saved (AC34).
- Scenario: `SetTimer(SIMULATE_MAIL_TIMER_ID = 6, 10 000 ms)` on the island window, below the component timer ids (100 and up). Each tick plays the next step on the two mailboxes through `Mailbox::update` and `Mailbox::problem`, prints `Simulation step N: …`, and returns their merged `Response` to `App::apply`, as a component update would; their notifications go to the waiting line with no sending component (spec NTF). A click on a notification prints its link, as a click on a row does. The timer is killed after step 5 (AC31).
- Messages: fixed senders and subjects; received time: the UTC time of the step, so that a new message is newer than the ones already seen.

| Step | Simulated A | Simulated B |
| --- | --- | --- |
| 1 | 3 unread | 120 unread, 5 listed |
| 2 | 1 new (4 unread) | 2 new (122 unread) |
| 3 | 1 new (5 unread) | unchanged |
| 4 | no unread | `Problem::Unavailable` |
| 5 | unchanged | `Problem::NeedsSignIn` |

## Debug builds kept apart (AC43, AC44)

- **One name for what Notch keeps**: `app/src/storage.rs` holds `ROOT`, `"Notch"` in release builds and `"NotchDev"` in debug builds (`cfg!(debug_assertions)`, the same switch as the simulations above). Everything Notch keeps on the computer is named after it, so that a debug build and a release build never share anything:
  - the settings file: `%APPDATA%\<ROOT>\settings.ini` (`settings/store.rs`);
  - the log: `%APPDATA%\<ROOT>\notch.log` and `notch.old.log` (`log.rs`, spec LOG);
  - the kept sign-ins: the generic credential `<ROOT>/<service>/<address>` of the Credential Manager (`credentials.rs`, shared by the Google components and GitLab since spec GLB). `Service::prefix` loses its leading `Notch/` (`Gmail/`, `GoogleCalendar/`), as GitLab's prefix (`GitLab/`); the store puts `ROOT` before it. In a release build the names stay `Notch/Gmail/<address>`, `Notch/GoogleCalendar/<address>` and `Notch/GitLab/<account>`: an installed Notch keeps its accounts after the update.
- A kept sign-in added later by another service goes through the same store, so it follows `ROOT` too.
- Microsoft 365 accounts are Windows accounts, chosen through Web Account Manager: Notch keeps nothing of them, so there is nothing to keep apart.
- The probes (`app/examples/gmail_probe.rs`, `app/examples/google_calendar_probe.rs`) include `app/src/storage.rs` with the store; built in debug, they use the debug build's kept sign-ins.
- Unit tests (run in debug): the settings path ends with `NotchDev\settings.ini` and a kept sign-in's target name starts with `NotchDev/Gmail/`.

### Files changed for debug builds kept apart

| File | Change |
| --- | --- |
| `app/src/storage.rs` | New: `ROOT`. |
| `app/src/main.rs` | `mod storage;`. |
| `app/src/settings/store.rs` | Settings folder named `ROOT`. |
| `app/src/credentials.rs` (was `app/src/google/store.rs`, spec GLB) | Target names `<ROOT>/<prefix><address>`. |
| `app/src/google/mod.rs` | `prefix` without `Notch/`. |
| `app/src/log.rs` (spec LOG) | Log folder named `ROOT`. |
| `app/examples/gmail_probe.rs`, `app/examples/google_calendar_probe.rs` | Include `app/src/storage.rs`. |

### Budget impact of debug builds kept apart

None: a constant chosen at compile time.

## Measurement with a fixed data set (AC52 to AC60)

The memory at rest depended on the user's mail, events and merge requests, and was measured on an island never expanded (issue #46). The measurement build feeds the components a fixed data set through their real network path, so that everything but the sign-in is measured.

### Decisions for the fixed data set

- **D4 — A cargo feature, not a runtime switch of the delivered build**: everything that serves the fixed data set is behind `#[cfg(feature = "fixed-data")]`. The delivered build (`cargo build --release`) contains none of it and ignores `--fixed-data` (AC59). The measurement build is `cargo build --release --features fixed-data --target-dir target/measure`, run in `app/`: its own target folder, so that it never replaces the delivered `app/target/release/notch.exe`.
- **D5 — A local server rather than data injected in the components**: the components send their usual requests, over WinHTTP and TLS, to a server on `127.0.0.1`. The WinHTTP sessions and connections, the TLS contexts, the response buffers, the JSON parsing and the workers are the delivered code, measured as they run with an account. The only difference in the measurement build is where requests go and where tokens come from (D7).
- **D6 — The server in Rust, TLS through Schannel**: the project stays in one language. No crate can be a TLS server without a new dependency (P1), and the HTTP Server API (`http.sys`) needs an administrator to bind a certificate to a port. The server is the example `app/examples/fixed_data/`: HTTP over `std::net::TcpListener`, TLS through Schannel, the TLS of Windows, with the SSPI functions of the `windows` crate (`AcquireCredentialsHandleW`, `AcceptSecurityContext`, `DecryptMessage`, `EncryptMessage`). An example is not part of `notch.exe`: the delivered build is unchanged. It needs the `windows` feature `Win32_Security_Authentication_Identity`; `notch.exe` links none of its functions.
- **D7 — Tokens**: Microsoft 365 tokens come from Web Account Manager, which no local server can stand in for: in fixed-data mode the Microsoft 365 worker uses the token `fixed-data` without calling WAM. Google and GitLab keep their own flows: the Google refresh token is exchanged for an access token by a `POST /token` that the local server answers, and the GitLab accounts use personal access tokens. WAM is the only part left out; `-Live` measures it (AC58).
- **D8 — Certificate**: the server makes a self-signed certificate for `127.0.0.1` at each start (`CertCreateSelfSignCertificate`), never added to a certificate store. Schannel uses the private key from the system's security process, so it cannot be a key held in memory: it is a CNG key named `NotchFixedData-<server PID>` (`NCryptCreatePersistedKey`), deleted (`NCryptDeleteKey`) when the server stops, and replaced at start when a run of the same PID left it (`NCRYPT_OVERWRITE_KEY_FLAG`). The PID in the name keeps two measurements at the same time from replacing each other's key; when the server has to be killed, `scripts/measure.ps1` deletes its key (D14). In fixed-data mode only, each request sets `WINHTTP_OPTION_SECURITY_FLAGS` to accept the certificate (`SECURITY_FLAG_IGNORE_UNKNOWN_CA`, `SECURITY_FLAG_IGNORE_CERT_CN_INVALID`, `SECURITY_FLAG_IGNORE_CERT_DATE_INVALID`). Requests only go to `127.0.0.1` in that mode (see "Requests"), and the delivered build has no such code (D4).
- **D9 — The data set is written by Rust, in one file**: `app/src/fixed_data/answers.rs` builds every answer (JSON bodies, the update redirect) from a launch time. It uses nothing else of the crate, so that it is used both by the unit tests, which run the components' real parsers on it (AC52, AC53), and by the server, which includes it (`#[path]`) and serves its answers.

### Mode

- `app/src/fixed_data/mod.rs`: `struct FixedData { components: Vec<&'static str>, port: u16 }`, the enabled component ids in `REGISTRY` order, kept in a `OnceLock` by `main.rs` (`init`) from the arguments `--fixed-data[=id,id…]` and `--fixed-data-port=N`. `fixed_data::active() -> Option<&FixedData>`.
- Argument parsing (`parse(args, known) -> Result<Option<FixedData>, String>`) is a pure function, unit-tested (AC54): no list means every component; the clock is always added; an unknown id is an error and `notch.exe` exits with code 2.
- The module is always compiled, as the probes of `app/examples/` include the network clients that call its hooks; `MODE` and `init` exist with the feature only, the parsing and `answers` with the feature or in tests. Without the feature, `active()` is a constant `None`: the plain `cargo test` of the CI checks the parsing and the data set, and only the measurement build links the mode into `notch.exe`.
- `storage::ROOT` is `"NotchMeasure"` in the measurement build: its settings, log and kept sign-ins are apart from the delivered build's and from a debug build's (AC56). Its start-at-sign-in value (`autostart::VALUE_NAME`, in the `Run` and `StartupApproved` keys) is `NotchMeasure` too, as a debug build's is `NotchDev`: its settings panel never turns the installed Notch's on or off.
- Settings: in fixed-data mode, `settings::store::load` builds the settings from the mode instead of reading the file: the listed components enabled, in `REGISTRY` order, the others disabled, options at their default, GitLab's review command set to `/review` so that the Copy buttons show. Nothing is read from or written to the delivered build's settings.

### Requests

Each of the four WinHTTP clients goes through one function at `WinHttpConnect` and one at `WinHttpOpenRequest`, in `app/src/fixed_data/mod.rs`:

- `connect_target(host, port) -> (host, port)`: in fixed-data mode, **every** host becomes `127.0.0.1` and the mode's port, so that no request can leave the computer (AC52); otherwise unchanged.
- `accept_local_certificate(request)`: in fixed-data mode, sets the security flags of D8; otherwise nothing.
- In builds without the feature, both are `#[inline(always)]` no-ops: the delivered code is unchanged.

| Client | File | What the server answers |
| --- | --- | --- |
| Microsoft Graph | `app/src/microsoft365/graph.rs` | `POST /v1.0/$batch` (unread count and 5 messages), `GET /v1.0/me/calendarView` |
| Google | `app/src/google/http.rs` | `POST /token`, `GET /gmail/v1/users/me/labels/INBOX`, `/messages`, `/messages/{id}`, `GET /calendar/v3/calendars/primary/events` |
| GitLab | `app/src/http.rs` | `POST /api/graphql`, told apart by the query: `currentUser`, `groups`, `group(fullPath …) { mergeRequests`, notes |
| GitHub | `app/src/github_updates/http.rs` | `GET /willoucom/notch/releases/latest`: a redirect to the tag of the running version |

- Two GitLab accounts on two hosts (`gitlab-a.example.test`, `gitlab-b.example.test`): both lead to the server, which tells them apart by their token.
- Accounts: in fixed-data mode, `google::store::load_all` returns one Google account per Google service (`someone@example.test` and a refresh token) and `gitlab::store::load_all` the two GitLab accounts; nothing is read from or written to the Credential Manager.
- Updates: in fixed-data mode, `github_updates::is_installed` is true, so that the check runs (UPD AC7); the answer names the running version: no newer release, no notification.
- Without the server, the connection is refused: each component shows what it shows when the network is cut (AC60).

### Data set

`app/src/fixed_data/answers.rs`: `DataSet::new(launch, version)`, the launch in seconds since 1970, `.scaled(n)` for `--scale=N`, and `DataSet::answer(method, path, body, token) -> Option<Answer>`, `Answer { status, headers, body }`; `None` when the data set has no answer. Every time is relative to `launch` (received times, event times, merge request ages, comment times), so that two launches on different days show the same rows (AC53). Names are generic: example people, `example.test` addresses, projects `group-a/app`…

- Mail: `unreadItemCount` / `messagesUnread` 120; 5 messages, senders of 40 characters, subjects of 120.
- Calendars: one event started 30 minutes before launch, then 20 events over 7 days, titles of 100 characters, locations of 60.
- GitLab: per account, 3 groups with a subgroup each, 6 projects; per lane and column at least 12 merge requests, 120 in the action columns in total; titles of 120 characters, 3 reviewers, 2 approvers, notes so that "Feedback to address" counts new comments.
- The unit tests (cited with `SKL AC52`, `SKL AC53`) run the components' parsers and the board's columns (`gitlab::facts`) on these answers: counts, 5 listed messages, event in progress first, every column over 10.

### Server

- `app/examples/fixed_data/main.rs`: makes the data set from its start time and the package version, the one of `notch.exe` built from the same package, listens on `127.0.0.1` on a free port and prints it on its first line of output. One thread accepts; each connection runs on its own thread, keep-alive, as WinHTTP reuses its connections. A request is matched to an answer by method, path and, for GraphQL, the query's first field and the token; anything else gets 404 and is counted as `NO ANSWER` in the report printed at the stop, so that a missing answer shows in the measurement.
- `app/examples/fixed_data/tls.rs`: the certificate and its key (D8), the Schannel handshake, then decrypting requests and encrypting answers, record by record.
- `--scale=N`: N times the merge requests of each GitLab column. The GitLab component keeps every open merge request of the account's groups, not only the 10 a column shows: measuring at several scales gives what one kept merge request costs.
- Stop: when its standard input closes, the server prints the requests it answered and the ones it could not, deletes its key and exits.
- The data set is made once at start and every answer is built from it: every check gets the same bytes (AC55).

### `scripts/measure.ps1`

- Default: builds the measurement build (D4) and the server (`cargo build --release --example fixed_data`), starts the server and reads its port, then runs the three phases as today with `--fixed-data --fixed-data-port=N`: at rest never expanded, `--measure-toggle`, `--measure-tabs` then at rest. Closes the server's standard input in `finally`, then shows the requests it could not answer.
- `-Components clock,gitlab`: passed as `--fixed-data=clock,gitlab`.
- `-Scale N`: passed to the server as `--scale=N`.
- `-MemoryOnly`: the memory only, in about a minute: never expanded after 30 s at rest, then 10 s at rest after the tab switches; no CPU measurement and no `--measure-toggle`. It serves to compare memory across configurations and scales (cost of one kept merge request); the CPU, which needs 120 s at rest with a periodic check, is measured by a full run.
- Memory: checked against the budgets of the enabled components (D11) on the measurement after the tab switches; the never-expanded measurement is shown with `info` as its result (AC57), except with `-NoTabs`, where it is the one checked (D12). CPU at rest is checked in both, as before.
- At rest: 120 s when a component with a periodic check is enabled (Outlook 365, Gmail, the calendars, GitLab), 10 s otherwise; `-IdleSeconds` still overrides it.
- `-Live`: the delivered `app/target/release/notch.exe` with the user's settings and accounts, no server, the same phases; every result is `info` and the exit code is 0 (AC58).
- The mouse is never moved: the island is driven by `--measure-toggle` and `--measure-tabs`, as today. It runs on a desktop of its own (`CreateDesktopW`, then `CreateProcessW` with that desktop in `STARTUPINFO`), never switched to: nothing shows on the user's screen while it expands and switches tabs.

### Files changed for the fixed data set

| File | Change |
| --- | --- |
| `app/Cargo.toml` | Feature `fixed-data`; `windows` feature `Win32_Security_Authentication_Identity`. |
| `app/src/main.rs` | `mod fixed_data`; reads `--fixed-data` and `--fixed-data-port`. |
| `app/src/fixed_data/mod.rs` | New: the mode, `connect_target`, `accept_local_certificate`, the accounts. |
| `app/src/fixed_data/answers.rs` | New: the data set. |
| `app/examples/fixed_data/main.rs`, `app/examples/fixed_data/tls.rs` | New: the local server. |
| `app/src/storage.rs` | `ROOT` is `NotchMeasure` in the measurement build. |
| `app/src/autostart.rs` | The start-at-sign-in value is `NotchMeasure` in the measurement build (AC56). |
| `specs/principles.md` | P2: the budgets are checked on the measurement build, after the tab switches. |
| `app/src/settings/store.rs` | Settings from the mode. |
| `app/src/google/store.rs`, `app/src/gitlab/store.rs` | Accounts from the mode. |
| `app/src/credentials.rs` | Tests of the debug build's own names left out of the measurement build. |
| `app/src/microsoft365/worker.rs` | Fixed token, no WAM, in fixed-data mode. |
| `app/src/http.rs` | `connect_target`, `accept_local_certificate`, as in `app/src/microsoft365/graph.rs`, `app/src/google/http.rs` and `app/src/github_updates/http.rs`. |
| `app/src/github_updates/mod.rs` | `is_installed` in fixed-data mode. |
| `scripts/measure.ps1` | Measurement build, server, `-Components`, `-Live`, memory checked after the tab switches, `-MemoryOnly`, the island on a desktop of its own. |
| `app/src/render.rs` | `Renderer::reset` (D10). |
| `app/src/island.rs` | The pill brush as an `Option`; on the collapse that ends a tab or a notification, brushes released then `Renderer::reset` (D10). |
| `app/src/components/mod.rs` | `Component::release_device_resources`; `Components::release_device_resources`, which also releases those of the headers, the pin and the notification card (D10). |
| `app/src/components/clock.rs`, `app/src/components/pin.rs`, `app/src/components/tabs.rs`, `app/src/components/notifications.rs`, `app/src/components/mailbox.rs`, `app/src/components/calendar.rs`, `app/src/components/gitlab/mod.rs` | Their brushes released on request (D10); GitLab releases its board too, made again with its layouts. |
| `app/src/components/outlook365/mod.rs`, `app/src/components/gmail/mod.rs`, `app/src/components/outlook365_calendar/mod.rs`, `app/src/components/google_calendar/mod.rs`, `app/src/components/simulated_mailbox.rs` | `release_device_resources` passed on to their mailbox or calendar (D10). |
| `app/examples/d2d_text_memory.rs` | New: the test bench of text rendering memory. |
| `AGENTS.md` | The measurement command. |

### Budget impact of the fixed data set

- Delivered build: none. The feature is off; the two request hooks are empty inline functions.
- Measurement build: the mode's few bytes, one `WinHttpSetOption` per request, and no WAM. It measures the delivered code otherwise; WAM's cost is seen with `-Live` only.
- No new crate. One more `windows` feature, used by the server only: `notch.exe` links nothing more.
- D10: about 10 MB of private memory given back at rest after the GitLab tab, less after "Home" with a notification. Each collapse that ends a tab or a notification creates a Direct2D factory, a render target and the brushes again at the next frame, once per tab or notification closed; a plain switch between collapsed and "Home" never does, so the CPU of AC10 is unchanged.

## Scenario with the fixed data set (AC67 to AC69)

The issues display's changes over time were checked by hand, on github.com, with the author's screen and account. The scenario plays them on the local server and checks them from the log.

### Decisions for the scenario

- **D16 — The server holds the scenario**: the island runs as in any fixed-data run; only the server, started with `--scenario`, answers GitHub issues' searches and timelines with the scenario. The island needs no new argument, and `scripts/measure.ps1` starts the server without it (AC69).
- **D17 — Rounds counted by the server**: a round of GitHub issues starts with its search `is:issue is:open author:`. The server counts these searches, and the scenario's state is the count, up to the last round. A change shows in the `updatedAt` of its issue at that round, so that the worker reads its timeline again (spec GHI design D4).
- **D18 — The check build**: `cargo build --features fixed-data --target-dir target/check`, run in `app/`, a debug build with the fixed data set. Its own target folder keeps it from replacing `app/target/debug/notch.exe`. Its settings, sign-ins and log are under `NotchMeasure`, as the measurement build's (`storage::ROOT`); as a debug build, it writes the lines of LOG D8.

### Scenario

`app/src/fixed_data/answers.rs`: `DataSet::scenario(self)` turns the scenario on; `DataSet` then counts the rounds (`AtomicUsize`, as `answer` takes `&self`). In `acme/app`, with times relative to the launch:

| Issue | Round 1 | Round 2 | Round 3 | Round 4 | Round 5 |
| --- | --- | --- | --- | --- | --- |
| #1, mine | no comment | someone else comments | | I comment | |
| #2, someone else's | not found | | someone else mentions me in a comment | | |
| #3, mine | no comment | | someone else comments | | closed: not found |
| #4, my pull request | found by `author:` | | | | |

GitHub issues' searches then find the scenario only, not the 7 items of GitHub nor `GITHUB_ISSUES`; GitHub's own searches are answered as without the scenario. The pull request is returned by the server although the search asks `is:issue`, so that GitHub issues' own filter is what keeps it out (ISS AC7). At round 3, #2's mention is later than #3's comment: #2 is the notification's issue, with "and 1 more".

### `scripts/scenario.ps1`

- Builds the check build (D18) and the server (`cargo build --release --example fixed_data`), starts the server with `--scenario`, then the check build with `--fixed-data=clock,github,github_issues --fixed-data-port=N` on a desktop of its own, as `scripts/measure.ps1` does, with the code both share in `scripts/local-server.ps1`.
- Reads the lines `NotchMeasure\notch.log` gains after its start, until the line of round 5 or 6 minutes. Then stops the island and the server.
- Shows each expected line of AC67 with OK, MISSING, or OUT OF ORDER when it comes before a line of an earlier round. It fails when a line is not OK, when a line names `#4`, when a notification is logged before round 2, or when the server could not answer a request, which it then shows.

### Files changed for the scenario

| File | Change |
| --- | --- |
| `app/src/fixed_data/answers.rs` | `DataSet::scenario`, the round count, the scenario's issues and timelines. |
| `app/src/github_issues/worker.rs` | A unit test that plays the scenario's rounds through the worker's searches, the issues display and the lines of LOG D8. |
| `app/examples/fixed_data/main.rs` | `--scenario`. |
| `scripts/scenario.ps1` | New. |
| `scripts/local-server.ps1` | New, from `scripts/measure.ps1`: `HiddenDesktop`, `FixedDataKey`, `Stop-Notch`, `Invoke-Cargo`, `Start-Server`, which now takes the server's arguments, and `Stop-Server`. |
| `scripts/measure.ps1` | Includes `scripts/local-server.ps1`. |

### Budget impact of the scenario

None: the delivered build is unchanged, and the measurement build's server runs without `--scenario`.

## Memory budget per component (AC61 to AC65)

One memory budget for the whole island gave each new component the margin the previous ones had left (issue #46). P2 now sets a base, and each component spec declares the share its component adds. The changes below are in `scripts/` and in the local server only: `notch.exe` is unchanged.

### Decisions for the memory budget per component

- **D11 — The budgets are read from the specs, not copied into the script**: a value copied into `scripts/measure.ps1` would drift from the spec that declares it. The script reads the base from the "Memory base" table of P2 (`specs/principles.md`) and each share from the spec of its component, `specs/*_<id>/spec.md` (the folder carries the component's id, `AGENTS.md`). A component spec declares its share on one line of its "Impact on principles", next to its other P2 points: `- Memory share (P2): private memory < N MB, private working set < N MB.` The budget is the base plus the shares of the enabled components (P2: the shares add up). An enabled component other than the clock with no folder, or with a folder and no share line, stops the script before any measurement and names it (AC64); with every component (no `-Components`), every component of the list of components with a periodic check needs its share.
- **D12 — `-NoTabs` checks the never-expanded memory**: without the tab switches there is no other memory measurement, and a run that checked no memory budget must not pass (AC63). The never-expanded figures are then checked against the same budgets as the ones after the tab switches; otherwise they stay `info` (AC57).
- **D13 — The island's exit is caught at start and before each measurement**: `HiddenDesktop.Start` returns the `Process` of the island, got by `Process.GetProcessById` while the handle of `CreateProcessW` is still open, so that an island that quit at once can still be read, with its exit code. When `GetProcessById` no longer finds an island that already quit, the exit code is read from that handle (`GetExitCodeProcess`) and the start fails with it. Before each measurement, the script checks `HasExited`; when the island quit, it stops with `notch.exe quit with exit code N` and fails (AC65). An unknown id in `-Components` is caught before, by D11.
- **D14 — The key of a killed server is deleted by the script**: the server deletes its key itself when it stops (D8). When it does not stop within 10 s and the script kills it, the script deletes the key `NotchFixedData-<server PID>` from the user's key store (`NCryptOpenStorageProvider`, `NCryptOpenKey`, `NCryptDeleteKey`, through `Add-Type`, as for the hidden desktop), so that nothing is left on the computer.

### Budgets

- `scripts/budgets.ps1`, dot-sourced by `scripts/measure.ps1`: `Get-MemoryBudget -Root <repository> -Components <ids>` returns `@{ PrivateMB; PrivateWorkingSetMB }`, the base plus the shares; it throws naming the component whose share is missing (D11). It reads files only, so that it is tested with Pester on sample specs (`scripts/budgets.Tests.ps1`, AC61, AC62, AC64).
- `-Live`: the user's components are not known to the script; every result is `info` (AC58) and the budget shown is the base.

### Files changed for the memory budget per component

| File | Change |
| --- | --- |
| `specs/principles.md` | P2: the "Memory base" table and the rules of the shares. |
| `specs/OTK_outlook365/spec.md`, `specs/GML_gmail/spec.md`, `specs/OTC_outlook365_calendar/spec.md`, `specs/GCL_google_calendar/spec.md`, `specs/GLB_gitlab/spec.md` | The "Memory share (P2)" line. |
| `scripts/budgets.ps1`, `scripts/budgets.Tests.ps1` | New: the budget of the enabled components and its tests. |
| `scripts/measure.ps1` | Budgets from `budgets.ps1`; `-NoTabs` checks the never-expanded memory; the island's exit caught; the key of a killed server deleted. |
| `app/examples/fixed_data/tls.rs` | The key named with the server's PID. |

### Budget impact of the memory budget per component

- `notch.exe`: none. Only the measurement script, its tests and the local server change.

## DPI and displays

- Per-Monitor V2 DPI awareness, declared in `app.manifest` (spec CMP).
- Scale = `GetDpiForWindow / 96`; placement on the primary monitor's `rcMonitor`.
- `WM_DPICHANGED` and `WM_DISPLAYCHANGE` rerun placement and rendering (AC8).

## State

- A single `App` in a `thread_local` `RefCell`, borrowed with `try_borrow_mut`: a message received during a borrow is ignored instead of panicking.

## Minimizing to a line (AC19 to AC29, AC45 to AC51)

The island often covers other applications (issue #16). Since issue #45, it is minimized and restored with a pin instead of a double-click.

### Decisions

- **D1 — Single click and double click**: replaced by D3. It held every single click back for `GetDoubleClickTime()` (timer `CLICK_TIMER_ID`), so that the first click of a double click did not open a row's link. Without the double-click, clicks reach the components at once: `CS_DBLCLKS`, `WM_LBUTTONDBLCLK`, `CLICK_TIMER_ID`, the held click and the skipped button release are removed.
- **D3 — The pin**: a glyph of the icon font the lists already use (`list.rs`, `icon_family`: "Segoe Fluent Icons", else "Segoe MDL2 Assets"), so that no new drawing code or resource file is needed. Pushed in: **PinnedFill** (U+E842), a filled pin; released: **Pin** (U+E718), an outlined pin. Filled against outlined tells the two states apart in both fonts: in Segoe Fluent Icons, Pin and Pinned (U+E840) are the same outlined drawing (found in T36).
- **D2 — Full-screen detection**: the island registers as an application desktop toolbar (`SHAppBarMessage(ABM_NEW)`) without reserving any screen space (no `ABM_SETPOS`), only to receive `ABN_FULLSCREENAPP`, which the shell sends when a full-screen application opens or closes. No hook, no timer: nothing runs between two notifications (P2).

### Risk checked first (task T18)

The behavior of `ABN_FULLSCREENAPP` is checked on a prototype before the rest is built:

- sent for a borderless and for an exclusive full-screen application;
- sent with `FALSE` when that application leaves the foreground (Alt+Tab), not only when it closes;
- on two monitors, whether it says which monitor is concerned.

The island is a topmost window drawn by the desktop compositor: over an exclusive full-screen application, which bypasses the compositor, a notification may not be visible (AC24). If T18 shows a failure, implementation stops and the design comes back for a decision. Results: `tasks.md`, "Full-screen probe (T18)".

### Minimized state

- `minimized_by_user: bool`: set by a click on the pushed-in pin; cleared by a click on the released pin.
- `minimized_by_fullscreen: bool`: set by `ABN_FULLSCREENAPP(TRUE)` when the foreground window (`GetForegroundWindow`) is on the island's monitor (`MonitorFromWindow` compared to the primary monitor, AC28); cleared by `ABN_FULLSCREENAPP(FALSE)` and by a click on the released pin (spec: it stays in its normal state until an application goes full screen again, AC48).
- The switch on a pin click is a pure function of the two flags, `toggle(user, fullscreen) -> (user, fullscreen)`, so that AC46 to AC49 have a unit test.
- The island is minimized when either flag is set. Neither is saved: Notch starts in its normal state (AC22).

### Shape

- A third geometry, `LINE`: 200 × 4 DIP, radius 0, drawn with the same pill brush. The collapsed shape is `LINE` instead of `COLLAPSED` while minimized; the expanded shape is unchanged.
- Components are not drawn in the line.
- The surface keeps its size: only its content changes, as for the other shapes. Zero-alpha pixels outside the line let clicks through (AC6 holds for the line).
- Hover and notifications need no new code: hovering the line expands the island (`WM_MOUSEMOVE`), leaving it collapses it to the line (`WM_MOUSELEAVE`), and a notification collapses it to the line at its end (AC20, AC23).
- After a click on the pin, the island only redraws, with the other glyph: it stays expanded while the mouse is over it, and `WM_MOUSELEAVE` collapses it to the line or to the collapsed shape as for any hover out (AC46, AC47). No notification is shown at that moment: a notification shows no pin (AC51).

### Pin

- `app/src/components/pin.rs`: `Pin`, built like the tab headers (`tabs.rs`): a text format in the icon font at 14 DIP, one white brush, and the click target of the last frame. `draw(target, row, pushed, scale)`, `hit(point) -> bool`, `hide()`.
- Owned by `Components` next to `headers`, with the same life: created at the first frame that shows it, hidden when it is not drawn, released in `close_tab` when no component is enabled, so that no DirectWrite factory is left (CMP AC10).
- `Frame::pin: Option<bool>`: `Some(pushed)` when the headers are shown (`shows_headers`: expanded, no notification), so the pin shows on every tab and never on a notification (AC45, AC51); `pushed` is `!App::minimized()`.
- Place: a 24 × 24 DIP target in the top row, its left edge 28 DIP right of the island's center, the glyph centered in it. The clock is centered in that row (spec CLK) and the pin does not depend on its text: with the clock disabled the pin stays at the same place. The right indicators cannot reach it: they fit beside the clock in the collapsed island (at most 88 DIP from the center), and in the expanded one they start 190 DIP from the center and go left by the same width, so they stop at least 122 DIP from the center; the target ends at 52.
- Clicks: `WM_LBUTTONUP` asks `Components::pin_hit(point)` first. On the pin, `App::toggle_minimized` switches the flags with `toggle` and redraws; elsewhere the click goes to `Components::on_click` at once, as before D1.

### Messages

| Message | Handling |
| --- | --- |
| `WM_LBUTTONUP` | On the pin, switches the minimized state (D3); elsewhere, hands the click to the components. |
| `WM_APPBAR` (`WM_APP + 3`), `ABN_FULLSCREENAPP` | Sets or clears `minimized_by_fullscreen`, redraws. |
| `TaskbarCreated` | Registers the appbar again, as the tray icon (Explorer restart). |
| `WM_DESTROY` | `ABM_REMOVE`. |

### Files changed for minimizing

| File | Change |
| --- | --- |
| `app/src/island.rs` | `LINE` geometry, minimized state and `toggle`, pin click, `Frame::pin`, `WM_APPBAR` handling; no more double click nor held click. |
| `app/src/fullscreen.rs` | Appbar registration (`ABM_NEW`, `ABM_REMOVE`) and decoding of `ABN_FULLSCREENAPP`. |
| `app/src/components/pin.rs` | New: the pin. |
| `app/src/components/mod.rs` | `Frame::pin`, `Components::pin` with the headers' life, `pin_hit`. |
| `app/src/components/list.rs` | `icon_family` shared with the pin. |

### Budget impact of minimizing

- At rest: unchanged. The appbar registration costs no CPU; `ABN_FULLSCREENAPP` arrives only when a full-screen application opens or closes.
- The pin: one text format and one brush while the headers' resources exist, released with them; one render per click on it. `CLICK_TIMER_ID` is gone: a click no longer starts a timer.
- The line is one render per switch, as the other shapes.
- No new dependency: `SHAppBarMessage` is in the already enabled `Win32_UI_Shell` feature.

## Tabs (AC35 to AC42)

Added for the GitLab board (spec GLB, issue #42): a component can show content that does not fit below the clock. The details shared with the GitLab tab are in `specs/GLB_gitlab/design.md`, sections "Tabs" and "GitLab tab".

- **State**: `Components::tab` (`None`: Home, otherwise the component's `REGISTRY` index), kept with the components because they own the clicks and the disabling; set back to Home when the island collapses, when a notification shows and when the component of the shown tab is disabled (AC38 to AC40). Not saved: every expansion starts on Home.
- **Component side**: new `Component` methods with empty defaults, `tab_title`, `tab_size`, `draw_tab`, `on_tab_click`, `on_tab_closed`. The tabs are the enabled components whose `tab_title` is `Some`, in `REGISTRY` order.
- **Header row**: 28 DIP high, below the clock's row, the headers centered: the island being centered too, a header stays at the same place on screen on every tab, so the mouse stays over the header just clicked when the island shrinks (found in T29). It is always drawn on the expanded island except while a notification is shown (AC35, AC39). The shown header in white on a dark grey pill, the others in grey; its resources (`components/tabs.rs`: text format, layouts of the titles, brushes) are made at the first expanded frame, rebuilt on a scale change or when a title changes, and released when no component is enabled, so that no DirectWrite factory is left (CMP AC10). With no component body, the clock now sits in the top row instead of being vertically centered in the 110 DIP shape: the header row is below it.
- **Clicks**: a click on a header changes `tab` and relayouts at once, in a single frame (AC37). On a component tab, clicks below the header row go to `on_tab_click` of that component only.
- **Settings panel** (issue #44, spec CMP, design "Settings in the island"): shown in the place of a tab, sized the same way (its width is the expanded island's, its height its rows' up to the work area); while it is shown, no header is highlighted and `Components` neither draws the bodies nor routes clicks to the components. Unlike a tab, it stays open across a collapse until the gear or a header closes it.
- **Surface**: `layout` sizes the canvas for the shown tab: on Home, today's size plus the header row; on a component tab, its `tab_size`, bounded by the monitor's work area less 16 DIP on each side (AC41), centered at the top. On collapse, `on_tab_closed` is called and the canvas goes back to the Home size: the larger bitmap is freed (AC42).

### Files changed for tabs

| File | Change |
| --- | --- |
| `app/src/island.rs` | Header row height in the layout, canvas size per tab, back to Home on collapse and when a notification shows. |
| `app/src/components/mod.rs` | Tab methods of `Component`; `Frame::headers` and `Frame::tab`; `Components::tab`, `tab_size`, `close_tab`; header clicks; on a component tab, clicks and hover go to it alone and the bodies are not drawn. |
| `app/src/components/tabs.rs` | The header row: order of the tabs, drawing, click targets. |

### Budget impact of tabs

- At rest: unchanged; the tab state is one integer, the header layouts a few short strings.
- Expanding and collapsing (AC10): one more row of text per frame on Home; measured again with `--measure-toggle`.
- A component tab: its own bitmap size and layouts while shown only (spec GLB, "Budget impact").
- No new dependency.

## Budget impact

- At rest: no timer, no rendering, thread blocked in `GetMessageW`.
- Shape switch: one software render per hover in or out; one per tab switch (section "Tabs").
- Single dependency: `windows` (only the enabled features are linked). Spec OTK later declared `windows-future` and `windows-numerics`, already compiled as dependencies of `windows`; the tab headers use `windows-numerics` too.
- Simulated notifications: nothing in release builds. In debug builds, one timer only during the 10-second delay, then the notification's own display timer (spec NTF); the card is released when the notification ends, so nothing is left at rest (AC18). The P2 budgets are measured on the release build as usual (`specs/principles.md`). No new dependency.
- Simulated mailboxes: nothing in release builds. In debug builds without `--simulate-mail`, an empty `extra` list. With it, two mailboxes and a 10-second timer that stops after the last step.
