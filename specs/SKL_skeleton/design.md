# SKL — Skeleton: design

## Modules

| File | Role |
| --- | --- |
| `src/main.rs` | Entry point; `windows` subsystem in release (no console). |
| `build.rs` + `app.manifest` | Per-Monitor V2 DPI awareness through the embedded manifest (spec CMP). |
| `src/island.rs` | Win32 class and window, message loop, hover, shape switch, DPI placement. |
| `src/render.rs` | Direct2D rendering into a DIB, presented with `UpdateLayeredWindow`. |
| `src/autostart.rs` | Start at sign-in: the only place that knows how it is stored (AC12 to AC14). |
| `src/components/pin.rs` | The pin of the expanded island: drawing, click target (AC45 to AC51). |
| `src/components/simulated_mailbox.rs` | Debug builds only: the two simulated mailboxes and their scenario (AC30 to AC34). |

## Window

- Styles: `WS_POPUP` + `WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE` (AC5, AC7).
- `WM_MOUSEACTIVATE` returns `MA_NOACTIVATE` (AC5).
- The window has the size of the largest shape it can show at the moment: the expanded "Home" shape, or the tab or notification shown (see "Tabs", "Surface"). A plain switch between collapsed and expanded "Home" only redraws the content; the window is resized only when a tab or a notification opens or ends.
- Per-pixel alpha layered window: Windows ignores zero-alpha pixels when hit-testing, which gives click-through outside the shape with no code (AC6).
- `WM_MOUSELEAVE` comes from the `Win32_UI_Controls` feature. Without the import, the name would be a catch-all binding in the `match` and swallow every following message.

## Rendering

- `ID2D1DCRenderTarget` in **software** mode, bound to a top-down 32-bit premultiplied-alpha DIB. For a surface of about 500 × 150 px, CPU rendering costs less than waking the GPU and reading its memory back (P2).
- The shape is a rounded rectangle whose top extends `radius` above the surface: only the bottom corners stay visible.
- Presentation: `UpdateLayeredWindow` with `ULW_ALPHA`, which also sets the position.

## Hover

- Right click: opens the access menu (spec CMP).
- Hover: `WM_MOUSEMOVE` arms `TrackMouseEvent(TME_LEAVE)` and expands; `WM_MOUSELEAVE` collapses. Each switch draws a single frame: no animation, no frame timer (AC2, AC3, AC4).
- The spring animation was removed: a software Direct2D frame costs 1.5 to 2.5 ms of CPU whatever its size and content (mostly `EndDraw`), so its 15 frames per transition went over the P2 budget (`specs/OTC_outlook365_calendar/tasks.md`).
- `notch.exe --measure-toggle` switches the shape every 700 ms by itself, for `scripts/measure.ps1` (AC10), which therefore never moves the mouse.
- `notch.exe --measure-tabs` plays 6 cycles of expand, first component tab, "Home", tab, collapse, 700 ms apart (about 21 s), then rests; `scripts/measure.ps1` measures it at rest after the cycles (AC42; `-NoTabs` skips it). With no component tab, the cycles only expand and collapse.

## Start at sign-in (AC12 to AC14)

Together with the settings panel checkbox (spec CMP) and the installer task (spec INS).

- `src/autostart.rs`:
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
- `src/components/simulated_mailbox.rs`: `SimulatedMailbox`, a `Component` holding a `Mailbox` (spec MBX) with the labels of "Simulated A" or "Simulated B" and notifications on. A click prints the clicked message's link (`simulated:A/2`) or `sign in` to the console and opens nothing (AC32).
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

- **One name for what Notch keeps**: `src/storage.rs` holds `ROOT`, `"Notch"` in release builds and `"NotchDev"` in debug builds (`cfg!(debug_assertions)`, the same switch as the simulations above). Everything Notch keeps on the computer is named after it, so that a debug build and a release build never share anything:
  - the settings file: `%APPDATA%\<ROOT>\settings.ini` (`settings/store.rs`);
  - the log: `%APPDATA%\<ROOT>\notch.log` and `notch.old.log` (`log.rs`, spec LOG);
  - the kept sign-ins: the generic credential `<ROOT>/<service>/<address>` of the Credential Manager (`credentials.rs`, shared by the Google components and GitLab since spec GLB). `Service::prefix` loses its leading `Notch/` (`Gmail/`, `GoogleCalendar/`), as GitLab's prefix (`GitLab/`); the store puts `ROOT` before it. In a release build the names stay `Notch/Gmail/<address>`, `Notch/GoogleCalendar/<address>` and `Notch/GitLab/<account>`: an installed Notch keeps its accounts after the update.
- A kept sign-in added later by another service goes through the same store, so it follows `ROOT` too.
- Microsoft 365 accounts are Windows accounts, chosen through Web Account Manager: Notch keeps nothing of them, so there is nothing to keep apart.
- The probes (`examples/gmail_probe.rs`, `examples/google_calendar_probe.rs`) include `src/storage.rs` with the store; built in debug, they use the debug build's kept sign-ins.
- Unit tests (run in debug): the settings path ends with `NotchDev\settings.ini` and a kept sign-in's target name starts with `NotchDev/Gmail/`.

### Files changed for debug builds kept apart

| File | Change |
| --- | --- |
| `src/storage.rs` | New: `ROOT`. |
| `src/main.rs` | `mod storage;`. |
| `src/settings/store.rs` | Settings folder named `ROOT`. |
| `src/credentials.rs` (was `src/google/store.rs`, spec GLB) | Target names `<ROOT>/<prefix><address>`. |
| `src/google/mod.rs` | `prefix` without `Notch/`. |
| `src/log.rs` (spec LOG) | Log folder named `ROOT`. |
| `examples/gmail_probe.rs`, `examples/google_calendar_probe.rs` | Include `src/storage.rs`. |

### Budget impact of debug builds kept apart

None: a constant chosen at compile time.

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

- `src/components/pin.rs`: `Pin`, built like the tab headers (`tabs.rs`): a text format in the icon font at 14 DIP, one white brush, and the click target of the last frame. `draw(target, row, pushed, scale)`, `hit(point) -> bool`, `hide()`.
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
| `src/island.rs` | `LINE` geometry, minimized state and `toggle`, pin click, `Frame::pin`, `WM_APPBAR` handling; no more double click nor held click. |
| `src/fullscreen.rs` | Appbar registration (`ABM_NEW`, `ABM_REMOVE`) and decoding of `ABN_FULLSCREENAPP`. |
| `src/components/pin.rs` | New: the pin. |
| `src/components/mod.rs` | `Frame::pin`, `Components::pin` with the headers' life, `pin_hit`. |
| `src/components/list.rs` | `icon_family` shared with the pin. |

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
- **Surface**: `layout` sizes the canvas for the shown tab: on Home, today's size plus the header row; on a component tab, its `tab_size`, bounded by the monitor's work area less 16 DIP on each side (AC41), centered at the top. On collapse, `on_tab_closed` is called and the canvas goes back to the Home size: the larger bitmap is freed (AC42).

### Files changed for tabs

| File | Change |
| --- | --- |
| `src/island.rs` | Header row height in the layout, canvas size per tab, back to Home on collapse and when a notification shows. |
| `src/components/mod.rs` | Tab methods of `Component`; `Frame::headers` and `Frame::tab`; `Components::tab`, `tab_size`, `close_tab`; header clicks; on a component tab, clicks and hover go to it alone and the bodies are not drawn. |
| `src/components/tabs.rs` | The header row: order of the tabs, drawing, click targets. |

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
