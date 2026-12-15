# GCL — Google Calendar component: tasks

- [x] T1 — `app/src/google`: `Service`; `auth::sign_in` takes it (scopes, page texts, address); `Tokens` keeps the `id_token` and `id_token_email` decodes its `email` claim; `gmail_address` for Gmail; `store` takes the credential prefix; `Host::Calendar`; the worker takes its period from the `Service`; Gmail and `app/examples/gmail_probe.rs` use their `Service`, with no behavior change; unit test of `id_token_email`. (GML AC1 to AC21 unchanged)
- [x] T2 — `app/examples/google_calendar_probe.rs`: sign-in with the scopes of D1, address from the ID token, `events.list` on `primary`, host and path of `htmlLink`, format of `start.dateTime` with `timeZone=UTC`, opening an event in its own account for a personal and a Workspace account (`google::event_link`); `docs/maintainer/gmail-registration.md`: the Google Calendar API and the scopes of D1. Run by the author with the test accounts; the results go into the design's "Risks checked first". (AC1, AC3, AC9)
- [x] T3 — `app/src/components/google_calendar/events.rs`: the request, the parsing of RFC 3339 times into UTC ticks, the filter of D4, the first 10 kept, the event link; unit tests: all-day, cancelled, declined, working location, out of office and focus time left out, times with `Z` and with an offset. (AC7, AC19)
- [x] T4 — `app/src/components/google_calendar/mod.rs`: `GoogleCalendar` with its `Calendar`, labels, worker, accounts for the settings panel, `on_disable`; `REGISTRY` entry after `outlook365_calendar`, and in the CMP AC9 unit test `first_launch_defaults`; `google::open_link` accepts the event links of T2; the `#[expect(dead_code)]` of `calendar::Click::SignIn` removed. (AC1, AC2, AC5, AC6, AC8 to AC16, AC18)
- [x] T5 — Verification: `cargo clippy --all-targets -- -D warnings`, `cargo test`; every AC by hand with the author's test accounts, a personal and a Workspace one; `scripts/measure.ps1 -IdleSeconds 120` with Google Calendar enabled, then with Gmail and Google Calendar both enabled (D3). Record the results below. (AC1 to AC19)

## Verification results

`cargo clippy --all-targets -- -D warnings`: no finding; `cargo test`: 77 passed.

By hand, debug build, with the author's personal Google account and Google Workspace account:

| AC | Check |
| --- | --- |
| AC1, AC2 | First enabling: Google's page opens once, the events appear after accepting; no page at restart |
| AC3 | Both accounts work |
| AC4 | Not checkable by hand: no organization that blocks Notch available |
| AC4 (no account signed in only) | The spec was aligned with the design, which shows the approval text only with no account; read in the code (`google/worker.rs`, `SignedIn(Err)`) |
| AC5 | Google Calendar alone, then Gmail alone |
| AC6 | An account removed from Google Calendar, then Google Calendar disabled: Gmail keeps that account, no new sign-in; and the reverse |
| AC7 | The 3 next events of both accounts; also `filters_events`, CAL `lists_three_next_events` |
| AC8 | Icon and `10 min` on the left of the collapsed island; also CAL `indicator_rules` |
| AC9 | A row opens the event in its own account, for each account; `event_link_in_its_own_account` |
| AC10 | An event added on the web appears within 5 minutes |
| AC11 | Access withdrawn: the sign-in row, then the events come back after signing in again |
| AC12 | Network cut: the list stays, no indicator; back within 60 seconds; also CAL `network_cut_keeps_the_list_and_hides_the_indicator` |
| AC13 | No Outlook 365 account available: `most_urgent_indicator` (CAL AC11) only; the settings panel order is `REGISTRY`'s, read in the code (no test) |
| AC14 | Second account added with "Add account": both listed, events merged; also CAL `accounts_merge_by_start` |
| AC15 | An account removed, then added again: only the other one's events, still signed out after a restart |
| AC16 | Disabled then enabled: Google's page opens again, no account listed; the kept sign-ins are now deleted by `on_disable` itself, also when enabled again during a round of checks (read in the code) |
| AC17 | Measured below |
| AC18 | Disabled: no connection for Google Calendar |
| AC19 | `filters_events` |

Release build, `scripts/measure.ps1 -IdleSeconds 120`, clock enabled, Outlook 365, Outlook 365 calendar and update checks disabled, from a settings file of their own (`APPDATA` pointed to a folder of its own), both accounts signed in (AC17):

| Measure | Google Calendar | Gmail and Google Calendar | Budget | Result |
| --- | --- | --- | --- | --- |
| CPU at rest (120 s, periodic check) | 0 % | 0 % | < 0.1 % | OK |
| Private memory at rest | 7.24 MB | 8.33 MB | < 10 MB | OK |
| Private working set at rest | 5.26 MB | 6.2 MB | < 8 MB | OK |
| CPU expanding and collapsing (median of 3 runs of 10 s) | 0.16 % (0.31 / 0.16 / 0) | 0 % (0 / 0 / 0) | < 2 % | OK |
