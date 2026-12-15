# OTC — Outlook 365 calendar component: design

## Decisions

D1 to D4 were approved; the spec's "Impact on principles" was updated for D3.

- **D1 — Shared Microsoft 365 access** (worker and session part superseded by D6): the WAM sign-in, the WinHTTP client and the worker thread of OTK move to a shared module, `app/src/microsoft365/`, used by both Outlook 365 components. Each enabled component still has **its own** worker, token and HTTP session, so that each is created and dropped on its own (CMP: a disabled component costs nothing). Only code is shared.
- **D2 — One token per component**: each component asks WAM for its own scope (`Mail.Read` or `Calendars.Read`). WAM keeps the account; the calendar's first request is not covered by the mail consent, so Windows shows its consent dialog once (spec AC1), then silent requests work for both.
- **D3 — Collapsed indicator timer**: a one-shot timer armed for the next instant when the indicator changes (an event entering the 15-minute window, each minute change of `N min`, a start, an end). Between two such instants the thread sleeps; an event 2 hours away costs one timer that fires once.
- **D4 — Memory risk**: OTK measured 8.16 MB of private memory with the mail component (budget < 10 MB). Most of its 2.5 MB comes from loading WinRT, WAM and WinHTTP once per process; a second component adds a thread, a session and a DirectWrite factory, expected below 1 MB. If AC14 fails, the fallback is one worker shared by both components, which comes back for a decision.

## Lightening (decided after T8)

T8 met the budgets with little margin (9.55 MB of private memory for < 10 MB, 1.91 % of CPU during animations for < 2 %). Measured 8 s after launch: the clock alone costs 0.9 MB, almost all of it its isolated DirectWrite factory; the calendar adds 1.8 MB to the mail component with no new module and 2 more threads (its own DirectWrite factory, worker thread, WinHTTP session and WAM objects).

- **D5 — One DirectWrite factory**: the enabled components share one isolated DirectWrite factory, created with the first component that draws text and released with the last one (`components::fonts::factory()`, reference-counted). Every component disabled: no factory, CMP AC10 holds.
- **D6 — One Microsoft 365 worker**: both Outlook 365 components share one worker thread, one WinHTTP session and one network handler (`microsoft365::worker`, reference-counted on the UI thread). Each component keeps its own scope, token, period, sign-in and updates, registered as a job of the shared worker. The worker starts with the first Outlook 365 component and stops with the last one. The Windows sign-in dialog blocks until the user closes it: it opens on a short-lived thread of its own, which ends when the dialog closes, so that the other component's checks go on meanwhile; the checks of the job signing in wait for the dialog.
- **D7 — Lighter fade-in**: the bodies are drawn only in the second half of the expansion (opacity 0 at 50 % of the spring, 1 at 100 %), so fewer frames lay out text during an animation. *Superseded*: the animation is removed (SKL), the bodies are drawn only in the expanded shape.

## Modules

| File | Role |
| --- | --- |
| `app/src/microsoft365/mod.rs` | Shared Microsoft 365 access (D1); checked `open_link`. Self-contained (no `crate::components` import) so that the probe compiles it. |
| `app/src/microsoft365/time.rs` | UTC `FILETIME` ticks, ISO 8601 dates for Graph. The local time conversion moved to spec CAL (`calendar.rs`). |
| `app/src/microsoft365/auth.rs` | Moved from `outlook365/auth.rs`; `Auth::new(scope)`. |
| `app/src/microsoft365/graph.rs` | WinHTTP client moved from `outlook365/graph.rs`: `Client::get(path, token)`, `Client::post(path, token, body)`, `GraphError`, JSON helpers, `parse_utc`. |
| `app/src/microsoft365/worker.rs` | Moved from `outlook365/worker.rs`, generic: `Worker::start(post, owner, sign_in, Job { scope, period, fetch })`, where `fetch: fn(&Client, &str) -> Result<T, GraphError>` and `post` hands each `Update<T>` (`Data { data, signed_in }` or `Problem`) to the component's `Poster`. |
| `app/src/components/outlook365/inbox.rs` | Mail `$batch` request and parsing (rest of the former `graph.rs`). |
| `app/src/components/outlook365/mod.rs` | Uses the shared worker; no behavior change. |
| `app/src/components/outlook365_calendar/mod.rs` | `Outlook365Calendar` component: worker job, labels; the display is spec CAL (`app/src/components/calendar.rs`). |
| `app/src/components/outlook365_calendar/events.rs` | Calendar request and parsing, event filtering. |
| `app/src/components/mod.rs` | Indicators on the left of the row; spacing between bodies. |
| `app/src/components/list.rs` | Drawing shared by both list components, moved from `outlook365/mod.rs`: text formats, brushes, two-line rows, indicator, hover highlight. |
| `app/examples/outlook365_probe.rs` | Also checks the calendar request. |

`parse_utc` ended up in `app/src/microsoft365/time.rs`, with the other time helpers, rather than in `graph.rs`.

## Component framework changes

- **Left indicators**: `Component::row_side() -> Side` (`Right` by default). The manager lays out `Left` slots from the left edge of the row, with the same padding and gap as the right ones. The collapsed row (200 DIP) leaves about 70 DIP on each side of the clock: the calendar indicator (icon and `10 min`) needs about 60.
- **Spacing between bodies**: 8 DIP between two non-empty bodies, so that the mail list and the event list read as two groups.

## Calendar request (`events.rs`)

- `GET /v1.0/me/calendarView?startDateTime={now}&endDateTime={now + 7 days}&$orderby=start/dateTime&$top=50&$select=subject,start,end,location,isAllDay,isCancelled,responseStatus,webLink`, times in UTC (`Prefer: outlook.timezone="UTC"`).
- Filtered after parsing: `isAllDay`, `isCancelled` and `responseStatus.response == "declined"` are dropped. The first 10 remaining events are kept (3 displayed; the others serve the indicator when several events overlap).
- Event: `subject`, `location.displayName`, `start` and `end` (UTC, as `FILETIME` ticks for arithmetic), `webLink`.
- 50 events cover a busy week; events beyond them (`@odata.nextLink`) are ignored.

## Component (`outlook365_calendar`)

- Descriptor: id `outlook365_calendar`, name "Outlook 365 calendar", disabled by default, no option.
- Worker job: scope `https://graph.microsoft.com/Calendars.Read`, period 5 minutes, `CheckNow` on creation, resume and network return (as OTK).
- Display: a `calendar::Calendar` (spec CAL, `specs/CAL_calendar/design.md`), which holds the state computed from the current time, the indicator, the rows, the text layouts and the timer (D3). The component turns each `events::Event` into a `calendar::Event` and maps the worker's problems.
- Calendar glyph U+E787 from the same icon font as the mail glyph.
- A click on a row opens `webLink` through the same checked `open_link` (`https://` on `outlook.office.com` / `outlook.office365.com`), moved to `app/src/microsoft365/mod.rs`.
- Timer (D3): component timer id, `SetCoalescableTimer` with a 1-second tolerance, re-armed after each fire, each update and each resume; killed on drop. Owned by `Calendar` since spec CAL.

## Settings

- `outlook365_calendar=0|1`. No other key.

## Maintainer documentation

- `docs/maintainer/outlook365-registration.md`: the registration also has the delegated `Calendars.Read` permission (already added by the author).

## Budget impact

- At rest, enabled: one sleeping worker thread, one WinHTTP session, a few text layouts, one one-shot timer (D3). Expected below 1 MB of private memory on top of the mail component (D4).
- Per check (every 5 minutes): one HTTPS request of a few KB, a few milliseconds of CPU.
- Disabled: no thread, no session, no token, no network handler, no timer (spec AC15).
- No new dependency. No new `windows` feature.
