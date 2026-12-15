# CAL — Calendar display: tasks

- [x] T1 — `app/src/components/calendar.rs`: `Labels`, `Event`, `Problem`, `Click` and `Calendar` (indicator, list, rows, clicks, one-shot timer killed in `Drop`), moved from `app/src/components/outlook365_calendar/mod.rs` with its unit tests (`indicator_rules`, `lists_three_next_events`, `no_upcoming_events`, `next_change_instants`, `row_times`); local times through `GetSystemTimeAsFileTime`, `FileTimeToSystemTime` and `SystemTimeToTzSpecificLocalTime`; network unavailable hides the indicator and keeps the list. (AC1 to AC10)
- [x] T2 — `Outlook365Calendar` holds a `Calendar` with its labels and delegates drawing, input and the timer to it; it turns the `Event` values of `events.rs` into `calendar::Event`, maps its worker problems and opens links with `microsoft365::open_link`; `microsoft365::time::local` is removed and `app/examples/outlook365_probe.rs` prints event starts in UTC. (AC7, AC13)
- [x] T3 — `app/src/components/calendar.rs`: state per account, `update_all`, merged list, events of stale accounts left out of the indicator, one sign-in or approval row per account in error above the 3 events, `<location> · <address>` on the second line with several accounts, `Click::SignIn(address)`; `update` and `problem` on one account with an empty address; unit tests: merge of two accounts, no address with one account, indicator across accounts, stale account left out of the indicator, error row of one account. (AC14 to AC18)
- [x] T4 — `Component::urgency()`, `Urgency`, `components::most_urgent`; `Components::draw` gives a zero-width slot to a component that is not the most urgent; `Calendar::draw` draws its indicator only in a non-empty slot; unit test of `most_urgent`: `Soon` before `Now`, earlier start first, first in order at equal urgency. (AC11, AC13)
- [x] T5 — Verification: `cargo clippy --all-targets -- -D warnings`, `cargo test`; AC13 against a build of `main` with Outlook 365 calendar; AC11, AC14 to AC18 through their unit tests (no second calendar component yet); AC12 by hand with Outlook 365 calendar and a mail component; `scripts/measure.ps1 -IdleSeconds 120` with Outlook 365 calendar enabled. Record the results below. (AC1 to AC18)

## Verification results

`cargo clippy --all-targets -- -D warnings` (debug and release): no finding; `cargo test`: 71 passed. No Microsoft 365 account is available on the test computer.

| Criterion | Covered by | Result |
| --- | --- | --- |
| AC1, AC2 | Unit tests `lists_three_next_events` (order, event in progress first) and `row_times` (`now–HH:MM`) | Unit test only |
| AC3 | Unit test `filters_and_sorts_events` (`outlook365_calendar/events.rs`): the component filters before handing the events over | Unit test only |
| AC4, AC5, AC6 | Unit tests `indicator_rules`, `next_change_instants` | Unit test only |
| AC7 | — | Not checked by hand: no Microsoft 365 account |
| AC8 | Unit test `no_upcoming_events` | Unit test only |
| AC9 | Unit test `sign_in_needed` (row, no indicator); the click that signs in again is read in the code (`Calendar::on_click`) | Unit test only |
| AC10 | Unit test `network_cut_keeps_the_list_and_hides_the_indicator` | Unit test only |
| AC11 | Unit test `most_urgent_indicator` (`components/mod.rs`) | Unit test only: no second calendar component yet |
| AC12 | — | Not checked by hand: no Microsoft 365 account |
| AC13 | Debug builds of `main` and of this branch, Outlook 365 calendar enabled, Windows sign-in dialog cancelled: "Sign in to see your calendar" in the expanded island and nothing for the calendar in the collapsed island, identical to the eye (checked by the author) | Partial: sign-in needed state only |
| AC14 | Unit test `accounts_merge_by_start` | Unit test only: no calendar component with several accounts yet |
| AC15 | Unit test `one_account_shows_no_address` (second line without an address); that one account gives no address is read in the code (`several` in `listed`) | Unit test only |
| AC16 | Unit test `indicator_across_accounts` | Unit test only |
| AC17 | — | Not checkable: no calendar component with several accounts yet; the link is the component's |
| AC18 | Unit test `one_account_needs_sign_in` (rows and their text); that the click signs in that account only is read in the code (`Click::SignIn(address)`) | Unit test only |

Release build, `scripts/measure.ps1 -IdleSeconds 120`, Outlook 365 calendar and the clock enabled, from a settings file of their own (`APPDATA` pointed to an empty folder); no account: sign-in needed state:

| Measure | Value | Budget | Result |
| --- | --- | --- | --- |
| CPU at rest (120 s, periodic check) | 0.01 % | < 0.1 % | OK |
| Private memory at rest | 6.78 MB | < 10 MB | OK |
| Private working set at rest | 4.81 MB | < 8 MB | OK |
| CPU expanding and collapsing every 700 ms (median of 0, 0, 0) | 0 % | < 2 % | OK |
