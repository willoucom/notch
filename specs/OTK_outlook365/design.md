# OTK — Outlook 365 component: design

## Decisions

D1, D2 and D3 were approved on 2026-12-04 (D2 revised the same day: zero user setup); spec OTK and `specs/principles.md` have been updated accordingly.

- **D1 — Request shape (spec OTK, "Impact on principles")**: the spec says each check asks only for what changed. Graph's delta query on a folder starts by enumerating the whole Inbox (thousands of messages for a work mailbox) on every launch, since nothing is stored on disk. Each check is instead **one `$batch` HTTP request** carrying the unread counter and the 5 latest unread messages with only the displayed fields: a few KB per check.
- **D2 — Application identity**: Notch is registered once by its author, in the author's personal Microsoft Entra directory, as an application usable by any organization ("multitenant"). Its Application (client) ID is a constant in `auth.rs`: an application identifier is not a secret for a desktop application, which has none and shows it in every sign-in page. No directory (tenant) ID is stored anywhere: sign-in goes through the generic `organizations` endpoint and Microsoft resolves the user's own directory from the account. The user configures nothing.
- **D3 — At-rest CPU budget for a periodic component (P2)**: a check costs CPU (TLS, JSON), a few milliseconds per minute. The P2 measurement (0.0 % over 10 s) fails whenever a check falls inside the window. P2 now measures such a component over 120 s at rest with a budget of < 0.1 % of one core (`measure.ps1 -IdleSeconds 120`).

## Modules

| File | Role |
| --- | --- |
| `src/components/outlook365/mod.rs` | `Outlook365` component: state, layout, drawing, clicks, notifications. |
| `src/components/outlook365/worker.rs` | Worker thread: token, HTTP, JSON, network events; posts results to the UI thread. |
| `src/components/outlook365/auth.rs` | WAM token acquisition (silent and interactive). |
| `src/components/outlook365/graph.rs` | Graph `$batch` request (WinHTTP) and response parsing (`Windows.Data.Json`). |
| `src/components/mod.rs` | Layout regions, options, clicks, hover, component messages, notifications. |
| `src/island.rs` | Variable expanded height, notification "peek", click and hover routing. |
| `src/settings/store.rs`, `src/settings/window.rs` | Component options (`outlook365.notify`). |

## Component framework changes (CMP)

- **Layout regions**: `Frame` replaces `pill` with `row` (the top strip of the shape, `COLLAPSED.height` high; in the collapsed island it is the whole shape), `slot` (the component's indicator area in the row), `body` (the component's slice below the row, laid out for the fully expanded shape and clipped by the island while it grows), `progress` (0 collapsed → 1 expanded), `peeking` and `scale`. The clock draws centered in `row`: with no body content this is the whole shape, as in CLK; with a mail list, the clock stays on top (spec OTK).
- **Expanded height**: `fn body_height(&self, peeking: bool) -> f32` (DIP, default 0; while peeking, only a component with a notification has a body). The expanded shape height = row + sum of body heights + padding, with a minimum of 110 DIP (SKL). The island recomputes its surface size when a body height changes.
- **Collapsed slots**: `fn row_width(&self) -> f32` for right-aligned indicators; the island lays them out from the right edge of the row.
- **Input**: `fn on_click(&mut self, point) -> Response` and `fn on_hover(&mut self, point: Option<Point>) -> Response`, in physical pixels, routed by the island from `WM_LBUTTONUP` / `WM_MOUSEMOVE` / `WM_MOUSELEAVE`.
- **Component messages**: `Host::poster` (`Poster`, window handle and slot as integers, so it can be sent to another thread) posts `WM_COMPONENT` (`WM_APP + 2`) with the slot index, a creation generation and the boxed payload to the island window; the island hands it to the slot's `on_message`, or drops it when the slot is empty or holds a later instance (component disabled meanwhile).
- **Response**: handlers (including `on_timer` and `on_event`) return `Response { redraw, relayout, peek: Option<Duration> }`. `peek` asks the island to expand for that duration ("peek" state, island timer id 2), then collapse unless the mouse is over it. While peeking, `Frame::peeking` is true so the component draws its notification instead of its list.
- **Default state**: `Descriptor::enabled_by_default` (clock: true; Outlook 365: false, it signs in). `Host::by_user` tells a component enabled from the settings panel from one restored at launch (only the former opens the sign-in dialog by itself).
- **Options**: `Descriptor::options: &'static [OptionDescriptor { id, name, default }]`. The store keeps `<component>.<option>=0|1` keys; option states are a few booleans held by the manager whether the component is enabled or not. `create` receives them in `Host::options`; changes reach the component through `on_option(id, value)`.
- **Settings panel**: one indented checkbox per option under its component, disabled while the component is unchecked.

## Authentication (`auth.rs`)

- Provider: `WebAuthenticationCoreManager::FindAccountProviderWithAuthorityAsync("https://login.microsoft.com", "organizations")`.
- Request: `WebTokenRequest` with `CLIENT_ID` (constant) and scope `https://graph.microsoft.com/Mail.Read`; authority `https://login.microsoftonline.com/organizations`.
- Silent first: `GetTokenSilentlyAsync`. On `UserInteractionRequired`: interactive through `IWebAuthenticationCoreManagerInterop::RequestTokenForWindowAsync(island hwnd, request)` — automatically on the first attempt after the component is enabled (spec AC1), then only on a click on "Sign in to see your mail".
- The token stays in worker memory until it expires; WAM keeps the account and refresh state. Nothing is written to disk by Notch.
- Application registration (done once by the author, `docs/maintainer/outlook365-registration.md`): accounts in any organizational directory, public client, delegated `Mail.Read`, redirect URI `ms-appx-web://microsoft.aad.brokerplugin/{client id}`.
- Administrator approval required: WAM returns a provider error whose message carries `AADSTS65001` or `AADSTS90094`; it maps to the `AdminApprovalRequired` state (spec "Errors"). A click on the message runs the interactive sign-in again.
- **Risk checked first (task T1)**: WAM through the interop from an unpackaged Win32 process, with a work account signed in to Windows. If it fails, implementation stops and the design comes back for a decision.

## Worker thread (`worker.rs`)

- Started when the component is created, stopped when it is dropped: one thread, initialized with `RoInitialize(RO_INIT_MULTITHREADED)`.
- Loop: `receiver.recv_timeout(60 s)` → check. A command (`CheckNow`, `SignIn`, `Stop`) or the timeout triggers a check; the thread sleeps in between (no CPU).
- `CheckNow` comes from: creation, `SystemEvent::Resumed`, and `NetworkInformation::NetworkStatusChanged` when the internet connection level becomes available (handler registered by the worker, unregistered on stop).
- Each check: token (silent) → `$batch` → parse → `Host::post(Outlook365Update)`. Errors are posted as states (`NeedsSignIn`, `AdminApprovalRequired`, `Offline`, `ServiceError`).
- Stop: dropping the component drops the sender; the worker ends after the request in progress (WinHTTP timeouts 15 s), releasing the token, the HTTP session and the network handler. The UI thread never waits for it.

## Graph request (`graph.rs`)

- WinHTTP session (`WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY`, system proxy), kept for the worker's lifetime so the TLS connection is reused between checks.
- `POST https://graph.microsoft.com/v1.0/$batch` with two requests:
  - `GET /me/mailFolders/inbox?$select=unreadItemCount`
  - `GET /me/mailFolders/inbox/messages?$filter=receivedDateTime ge 1900-01-01T00:00:00Z and isRead eq false&$orderby=receivedDateTime desc&$top=5&$select=id,subject,from,receivedDateTime,webLink` (Graph requires the `$orderby` property to appear first in `$filter`)
- Parsing with `Windows.Data.Json` (`JsonObject::Parse`): no JSON crate.
- `receivedDateTime` (UTC) → local with `SystemTimeToTzSpecificLocalTime`; displayed `HH:MM` when today, `dd/MM` otherwise.
- HTTP 401 → token dropped, one silent retry, then `NeedsSignIn`. 429 / 5xx → `ServiceError`, `Retry-After` honored for the next check.

## New message detection

- The component keeps the newest `receivedDateTime` seen and the ids of the displayed messages.
- New messages = unread messages received after the newest seen; their count is `max(new in the list, unread count increase)` for "and N more".
- The first successful update after creation or after a sign-in only records the state (spec AC10).
- Notification on → `Response { peek: Some(5 s) }`.

## Drawing

- Collapsed indicator: envelope glyph U+E715 from "Segoe Fluent Icons" (Windows 11; "Segoe MDL2 Assets" when missing, checked with `FindFamilyName`), then the count. Dimmed (50 % opacity) in error states. Hidden when the count is 0.
- Expanded list: 5 rows of 40 DIP: sender (semibold) and time on the first line, subject on the second, `DWRITE_TRIMMING` with an ellipsis sign. Text layouts (`IDWriteTextLayout`) are built when data or scale change, not per frame.
- Hovered row: subtle highlight. The list is drawn only in the expanded shape.
- Notification card while peeking: sender, subject and "and N more".
- Click on a row: `ShellExecuteW("open", webLink)` on a short-lived thread (it dispatches window messages while it runs, which would reach the island in the middle of the click), after checking that the link is `https://` on an `outlook.office.com` / `outlook.office365.com` host.
- Its own isolated DirectWrite factory, as the clock.

## Settings

- `outlook365=0|1` (component) and `outlook365.notify=0|1` (option, default 1), both written by the settings panel. No other key.

## Budget impact

- At rest: one sleeping worker thread (stack reserved, a few KB committed), the WinHTTP session, five text layouts. Expected below 2 MB of private working set.
- Per check: one HTTPS request of a few KB, a few milliseconds of CPU (D3).
- Disabled: no thread, no session, no token, no network handler (spec AC15).
- No new code dependency. `windows-future` and `windows-numerics` are declared explicitly in `Cargo.toml`: they are already compiled as dependencies of `windows` (same versions), which does not re-export `IAsyncOperation` (needed by the WAM interop call) nor `Vector2` (origin of `DrawTextLayout`). Extra `windows` features: `Win32_Networking_WinHttp`, `Win32_System_WinRT`, `Win32_System_Time`, `Data_Json`, `Foundation_Collections`, `Networking_Connectivity`, `Security_Authentication_Web_Core`, `Security_Credentials`.
