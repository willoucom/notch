# CAL — Calendar display: design

## Modules

| File | Role |
| --- | --- |
| `app/src/components/calendar.rs` | New. `Calendar`: the display state of one calendar component, its indicator, its list, its clicks and its one-shot timer (OTC D3). Moved out of `app/src/components/outlook365_calendar/mod.rs`, with its unit tests. |
| `app/src/components/outlook365_calendar/mod.rs` | `Outlook365Calendar` keeps its worker and its calendar request; it hands updates to its `Calendar` and delegates drawing, input and the timer to it. |
| `app/src/components/outlook365_calendar/events.rs` | Unchanged: `app/examples/outlook365_probe.rs` compiles it on its own, so it cannot import `calendar`. `Outlook365Calendar` turns its `Event` values into `calendar::Event`. |
| `app/src/components/mod.rs` | `Component::urgency()`; `Components::draw` shows only the most urgent left indicator (AC11). |

## `Calendar` (`calendar.rs`)

What a calendar component gives it:

- `Labels { glyph: u16, sign_in: &'static str, admin_approval: &'static str }`: its icon (a "Segoe Fluent Icons" glyph) and its texts (spec "What each calendar component provides"). The empty-list text, "No upcoming events", is the same for every component. Outlook 365 calendar: U+E787, "Sign in to see your calendar", "Your organization requires an administrator to approve Notch".
- `Event { subject, location, start, end, link }`: one event, already filtered by the component (all-day, cancelled, declined left out, spec "Which events"); `start` and `end` in UTC `FILETIME` ticks.
- `Problem { NeedsSignIn, AdminApproval, Unavailable }`: its own enum, so that `calendar.rs` depends on no service and not on `mailbox.rs`. `Outlook365Calendar` maps `microsoft365::worker::Problem` to it.
- At creation: the island window and the component's timer id (`Host::timer_id`), for the one-shot timer; `Calendar` kills it in `Drop`.

What it does, unchanged from the current Outlook 365 calendar code:

- `update(events)` and `problem(Problem) -> Response`: status, stale data, indicator, listed events.
- `refresh() -> Response`, called by the component's `on_timer` and on `Resumed`: recomputes what the clock changes and arms the timer for the next change (`next_change`).
- `draw`, `row_width`, `body_height`, `on_hover`, `on_event(TimeChanged | ScaleChanged)`.
- `on_click(point) -> Click { Open(String), SignIn(String), None }`: the calendar does not open links itself; each component opens them with its own link check (`microsoft365::open_link` for Outlook 365 calendar).
- Times: the current time from `GetSystemTimeAsFileTime`; ticks converted to local time with `FileTimeToSystemTime` and `SystemTimeToTzSpecificLocalTime`, called directly, so that `calendar.rs` does not import `microsoft365::time`.
- Network unavailable: the last list stays, the indicator is hidden (AC10), as `stale` does today.

## Several accounts (AC14 to AC18)

Written now for the next calendar component that signs in to several accounts (Google Calendar, issue #9). Outlook 365 calendar has a single account.

- `Calendar` holds `accounts: Vec<Account>`, `Account { address, status, stale, events }`: today's state of the component, for one account.
- `update_all(round: Vec<(String, std::result::Result<Vec<Event>, Problem>)>) -> Response`: one round of a component's checks, every account at once, in the component's order. Accounts missing from the round are dropped (removed in the settings panel). `Unavailable` keeps the account's last events and marks it stale.
- `update(events)` and `problem(problem)` call `update_all` with one account whose address is empty. Outlook 365 calendar uses only these.
- Computed when an update arrives and when the timer fires, not per frame:
  - list: the events of every `Ready` account merged by start time (stable sort: at the same start, account order, then the calendar's order), ended events left out, the first 3 kept. An event present in two accounts is two events (spec "Several accounts").
  - one sign-in or approval row per account in error, above the events (in addition to them, not instead of one); its text followed by `· <address>`. With a single account (empty address), the row is today's centered message.
  - indicator: computed from the events of the `Ready` accounts that are not stale (AC10, AC16). Timer: the next change of the listed events and of the indicator.
- Row with an account (more than one account): the second line is `<location> · <address>`, or `<address>` alone without a location, drawn with the `secondary` brush like the location today, and cut with an ellipsis as one text. `list::Text::lines` is unchanged.
- Each event keeps the address of its account. The link is built by the component and already names the account: a click opens the event in its own account (AC17) with `Click::Open`.
- `Click::SignIn(address)`: the address of the account to sign in again, empty for a single account.

## Most urgent indicator (AC11)

- `Component::urgency() -> Option<Urgency>`, `None` by default. `Calendar::urgency()` returns its indicator: `Urgency::Soon(start)` (UTC ticks of the event about to start) or `Urgency::Now`.
- `Urgency` is ordered: `Soon` before `Now`, then the earlier `start` first. Comparing start instants rather than minutes left needs no shared "now".
- `components::most_urgent(urgencies: impl Iterator<Item = Option<Urgency>>) -> Option<usize>`: the index of the smallest one, the first one at equal urgency (`REGISTRY` order, which is the settings panel order).
- `Components::draw` calls it over the components in their order, without collecting them. A component with an urgency that is not the most urgent one gets a zero-width slot and takes no row space; `Calendar::draw` draws its indicator only in a non-empty slot.
- With one calendar component, `most_urgent` picks it whenever it has an indicator: nothing changes (AC13).

## System APIs

- `GetSystemTimeAsFileTime` and `FileTimeToSystemTime` (already used by `microsoft365::time`), `SystemTimeToTzSpecificLocalTime` (already used by `mailbox.rs`).
- `microsoft365::time::local` is removed: `calendar.rs` was its last user in Notch. `app/examples/outlook365_probe.rs` prints event starts in UTC instead.
- No other API added.

## Budget impact

- Same objects as today, moved from `Outlook365Calendar` to `Calendar`: no CPU or memory change at rest.
- `most_urgent` runs once per island frame over the enabled components: no allocation, no timer.
- Several accounts: the events of each account are kept (10 at most per account, `events::KEPT` for Outlook 365 calendar) to merge them; the text layouts stay those of the 3 rows shown, plus one per account in error.
- No new dependency, no new `windows` feature.
