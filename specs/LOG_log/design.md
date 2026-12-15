# LOG — Log: design

## Decisions

### D1 — One module, two calls

`app/src/log.rs` holds the whole log. The other modules only call:

- `log::event(text)`: one line, written at once. Used for the start, the quit, a sign-in that fails, an update check or install that fails, and an unexpected stop.
- `log::check(source, account, result)`: the result of one check of one account, `Ok(())` or `Err(cause)`. The repetition rules of spec "What is logged" apply here (D3).

`source` is the name the user sees in the settings panel: "Outlook 365", "Outlook 365 calendar", "Gmail", "Google Calendar", "GitLab". `account` is the account's address. For Outlook 365 and its calendar, it is empty: the account is the work account Windows gives, one per component, and it is not known before a first token, so a failure before it and the success after it would not be the same account. `cause` is a short text built by the module that failed (D5).

### D2 — The file

- Path: `%APPDATA%\<storage::ROOT>\notch.log`, next to `settings.ini` (spec SKL, "Debug builds kept apart": `Notch` or `NotchDev`). The previous log is `notch.old.log` in the same folder.
- Each line is written by opening the file in append mode, writing the line, then closing the file. No handle is kept between two lines, and nothing is buffered.
- Before writing, if the file's size plus the line would exceed 1 MiB (1,048,576 bytes), `notch.log` is renamed to `notch.old.log`, replacing it (`std::fs::rename`), and the line starts a new `notch.log` (AC11).
- Format: `YYYY-MM-DD HH:MM:SS <text>`, UTF-8, `\r\n` at the end of each line so that Notepad shows one line per event. The local time comes from `GetLocalTime`.
- The folder is created if it is missing. A line that cannot be written (folder that cannot be created, disk full) is dropped without any error. Logging never changes what Notch does.
- A debug build also prints each line with `eprintln!` (AC12).
- Writing is serialized by a `Mutex`, because the workers of the components log from their own threads.

### D3 — Failures repeated in a loop

`log.rs` keeps, behind the same `Mutex`, a map with one entry per (source, account) whose check is failing. An entry holds the cause, the time the failure started, the number of failures and the time of its last line. The map only holds the failures in progress. It is empty when everything works, and an entry is removed as soon as its check succeeds. `log::forget` removes, without writing a line, the entry of an account that is removed, or every entry of a component that is disabled, so that none is left behind.

`log::check(source, account, result)`:

| State | Result | Line written | Entry |
| --- | --- | --- | --- |
| no entry | `Ok` | none (AC13) | none |
| no entry | `Err(cause)` | the failure in full | created, count 1 |
| same cause | `Err(cause)` | if at least one hour has passed since the entry's last line: "still failing", with the count and the start time (AC5) | count + 1 |
| other cause | `Err(cause)` | the new failure in full (AC16) | replaced, count 1 |
| any entry | `Ok` | "works again", with the count and the start time | removed |

There is no timer: the hourly line is written by the check that fails one hour or more after the previous line (P2). Its count includes that check. At one check per minute, the reminders come at the 61st and 121st failures.

The rules run in a function that takes the time as a parameter, so that the unit tests can play 150 minutes of failures without waiting.

### D4 — Unexpected stop

`main` sets `std::panic::set_hook` before anything else. The hook writes `Notch stopped unexpectedly: <reason>`, where the reason is the panic message and its `file:line`, then calls the default hook, which still prints to the console in debug builds. Release builds use `panic = "abort"`, and the hook runs before the abort, so the line is written whichever thread panicked (AC9).

### D5 — Causes

A cause is built only from the following, never from a request, a URL, a header or a response body taken as a whole (AC10):

- the HTTP status: `HTTP <status>`; a throttled Graph request is `HTTP 429 (throttled)`, without its delay, so that throttling that goes on keeps the same cause (D3);
- the error message the service puts in its JSON error answer:
  - Microsoft Graph: `error.code` and `error.message`;
  - Google: `error.status` and `error.message`, or `error` and `error_description` on the token endpoint;
  - GitLab: the `message` of each GraphQL `errors` entry, or `error` and `error_description` on the token endpoint;
- a Windows error: the `HRESULT` and its message, e.g. a WinHTTP name-resolution or timeout error;
- a WAM status (Outlook 365): the `WebTokenRequestStatus` and the provider's error code and message.

These messages describe the request, never the user's data. A GraphQL error that names a field or a project path is kept, because it is what tells why the request failed. The OAuth authorization code, the tokens and the client secret never get into a cause: they only travel in request bodies and headers, which are never logged.

To carry the cause up to `log::check`, the error types that dropped it now keep it:

- `gitlab::graphql::GqlError::Unavailable(String)`, and `gitlab::auth::RefreshError::Unavailable(String)`;
- `google::worker::FetchError::Unavailable(String)`; `google::auth::AuthError` already carries it;
- `microsoft365::worker::Failure::Problem` gains the cause; `GraphError` and `TokenError` already implement `Display`;
- `github_updates`: `latest()` and `install()` return `Result<_, String>` instead of `Option` and `bool`.

### D6 — Where each event is logged

| Event | Where |
| --- | --- |
| Start: `Notch <version> started` | `island::run`, before the window is created |
| Quit: "Notch quit" | `island::run`, after the message loop, and on `WM_ENDSESSION` when Windows ends the session; written once (`log::quit`) |
| Check of an account | `microsoft365::worker::check`, `google::worker::check_all`, `gitlab::worker`, after each account's round: `log::check` |
| Kept sign-in refused | Same calls: the cause says that the service refused it (HTTP 401, `invalid_grant`, WAM `UserInteractionRequired`) (AC6) |
| Sign-in that fails | `google::worker::start_sign_in`, `gitlab::worker::start_adding` ("Add account", the instance's address as the account), and the result of the Windows sign-in dialog in `microsoft365::worker::run`: `log::event`. A sign-in the user cancels is not a failure and is not logged. |
| No network | The check fails with the WinHTTP error (AC7) |
| Update check or install that fails | `github_updates::serve`: `log::event` (AC8) |
| Unexpected stop | Panic hook (D4) |

The version is `env!("CARGO_PKG_VERSION")`, which the release run sets from the tag (spec REL).

### D7 — "Open log"

- `tray::show_menu` appends "Open log" between "Settings…" and "Quit" (`MenuCommand::OpenLog`). In debug builds, "Simulate new mail" stays last.
- `island` handles it with `log::open()`. That function writes nothing: the file already exists, since the start line created it. It calls `ShellExecuteW` with the `open` verb on `notch.log`, which opens it in the editor Windows associates with `.log` files. If Windows reports no association (`SE_ERR_NOASSOC`), it opens `notepad.exe` with the path.
- No component, shape or text of the island changes (AC15).

### D8 — Debug build only: the issues display

Added for the scenario of spec SKL (spec AC17, AC18), so that the issues display's changes over time are checked from the log.

- `log::debug(text)`: `log::event(text)` when `cfg!(debug_assertions)`, nothing otherwise. The release build compiles the call to nothing (AC18).
- `components::issues::changes(source, previous, placed) -> (Vec<String>, Seen)`: a pure function. `Seen` maps each `(account, issue id)` of the tab to its column and its `project reference` (`acme/app #5`). It returns one line per issue that enters the tab, moves to another column or leaves the tab, then the new `Seen`. It is unit-tested.
- `components::issues::notice_line(source, entered)`: the line of a notification: its column, project and reference, and "and N more". It is built from what `notice` uses, without the title (AC10).
- The `github_issues` component keeps `seen` and, after each round, logs `changes` and the notification line through `log::debug`. Neither runs in the release build: `seen` stays empty there.

## Modules

| File | Role |
| --- | --- |
| `app/src/log.rs` | New: `event`, `check`, `open`, the file and its rotation (D2), the repeated failures (D3), unit tests |
| `app/src/main.rs` | `mod log`, panic hook (D4) |
| `app/src/island.rs` | Start and quit lines, `WM_ENDSESSION`, `MenuCommand::OpenLog` (D6, D7) |
| `app/src/tray.rs` | "Open log" menu entry (D7) |
| `app/src/microsoft365/worker.rs`, `app/src/microsoft365/graph.rs` | Cause carried up and logged; Graph error message read from the answer (D5, D6) |
| `app/src/components/outlook365/inbox.rs` | Graph error message of a failed part of the batch request (D5) |
| `app/src/components/outlook365/mod.rs`, `app/src/components/outlook365_calendar/mod.rs` | The component's name in the log (D1) |
| `app/src/google/worker.rs`, `app/src/google/http.rs` | Cause carried up and logged; Google error message read from the answer (D5, D6) |
| `app/src/components/gmail/inbox.rs`, `app/src/components/google_calendar/events.rs` | Cause of a failed request (D5) |
| `app/src/gitlab/graphql.rs`, `app/src/gitlab/auth.rs`, `app/src/gitlab/worker.rs` | Cause carried up and logged, failed "Add account" logged (D5, D6) |
| `app/src/github_updates/mod.rs`, `app/src/github_updates/install.rs`, `app/src/github_updates/http.rs` | Failed update check or install logged, with the HTTP status (D5, D6) |
| `app/examples/gmail_probe.rs`, `app/examples/google_calendar_probe.rs`, `app/examples/outlook365_probe.rs` | Include `app/src/log.rs`, which the modules they borrow now call |
| `specs/OTK_outlook365/spec.md`, `specs/OTC_outlook365_calendar/spec.md`, `specs/GML_gmail/spec.md`, `specs/GCL_google_calendar/spec.md`, `specs/GLB_gitlab/spec.md`, `specs/UPD_github_updates/spec.md` | A failure is also written to the log |
| `specs/CMP_components-settings/spec.md` | Access menu with "Open log" (CMP AC2) |
| `specs/SKL_skeleton/spec.md` | Debug build menu, log kept apart |
| `app/src/log.rs` | `debug` (D8) |
| `app/src/components/issues.rs` | `changes`, `Seen`, `notice_line`, unit tests (D8) |
| `app/src/components/github_issues/mod.rs` | `seen`, the debug lines after each round (D8) |

## System APIs

- `GetLocalTime` (`Win32_System_SystemInformation`, already enabled): time of each line.
- `ShellExecuteW` (`Win32_UI_Shell`, already enabled): opens the log.
- `AppendMenuW` (`Win32_UI_WindowsAndMessaging`, already enabled): the menu entry.
- `WM_ENDSESSION`: the quit line when Windows ends the session.
- `std::fs::OpenOptions` (append), `std::fs::rename`, `std::panic::set_hook`, `std::sync::Mutex`: no Win32 API needed.

No new `windows` feature and no new dependency.

## Texts

- "Open log"
- `"Notch <version> started"`
- "Notch quit"
- `"<source>, <account>: <cause>"`
- `"<source>, <account>: still failing (<count> times since <time>): <cause>"`
- `"<source>, <account>: works again after <count> failures since <time>"`
- `"<source>, <account>: sign-in failed: <cause>"`
- `"Update check failed: <cause>"`
- `"Update to <version> could not be installed: <cause>"`
- `"Notch stopped unexpectedly: <reason>"`

Debug build only (D8):

- `"<source>, <account>: <project> <reference> enters <column>"`
- `"<source>, <account>: <project> <reference> moves from <column> to <column>"`
- `"<source>, <account>: <project> <reference> leaves the tab"`
- `"<source>, <account>: notification <column>, <project> <reference>"`, then `", and <N> more"` when there are more

When the account is not known yet (Outlook 365 before a first token), the prefix `<source>, <account>:` becomes `<source>:`.

## Budget impact

- At rest: nothing. No thread, timer or handle is added. The map of D3 is empty when every check succeeds, and holds a few dozen bytes per failing account otherwise. Every check that succeeds only takes the mutex and looks up the map.
- On an event: one file open, one write of about 100 to 300 bytes, one close. That is less than a millisecond, and at most one line per failing account per hour while a failure lasts.
- Disk: at most 2 MiB (D2).
- Binary: a few KB.
- Checked by `scripts/measure.ps1 -IdleSeconds 120` on a release build (AC14).
- D8: none in the release build, where the lines are never built and `seen` stays empty.
