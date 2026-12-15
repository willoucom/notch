# LOG — Log: tasks

- [x] T1 — `app/src/log.rs`: `event`, the file path under `storage::ROOT`, line format with `GetLocalTime`, append and close per line, rotation at 1 MiB to `notch.old.log`, `eprintln!` in debug builds, the `Mutex`; unit tests on a temporary folder citing AC3, AC11 and AC12. (D2; AC3, AC11, AC12)
- [x] T2 — `log::check` and the map of failures in progress, the rules taking the time as a parameter; unit tests playing 150 minutes of failures, a change of cause and a recovery, citing AC5, AC13 and AC16. (D3; AC5, AC13, AC16)
- [x] T3 — `main.rs`: `mod log`, panic hook; `island.rs`: start and quit lines, `WM_ENDSESSION`; unit test of the panic line's text citing AC9. (D4, D6; AC3, AC9)
- [x] T4 — `tray.rs` and `island.rs`: "Open log" between "Settings…" and "Quit", `log::open` with `ShellExecuteW` and the Notepad fallback; specs CMP (AC2) and SKL updated for the menu and the log kept apart. (D7; AC1, AC2, AC15)
- [x] T5 — GitLab: `GqlError::Unavailable(String)`, `RefreshError::Unavailable(String)`, causes from the HTTP status and the GraphQL `errors` messages, `log::check` after each account's round, failed "Add account" logged; unit tests of the causes citing AC4, AC6 and AC10. (D5, D6; AC4, AC6, AC7, AC10)
- [x] T6 — Google: `FetchError::Unavailable(String)`, causes from the error answers of the API and the token endpoint, `log::check` in `check_all`, failed sign-in logged; unit tests of the causes citing AC6 and AC10. (D5, D6; AC6, AC7, AC10)
- [x] T7 — Microsoft 365: cause in `Failure::Problem`, Graph error message, WAM status, the account's user name, `log::check` after each check, failed sign-in dialog logged; unit tests of the causes citing AC6 and AC10. (D1, D5, D6; AC6, AC7, AC10)
- [x] T8 — Updates: `latest()` and `install()` return their cause, `log::event` on failure; unit test citing AC8. (D5, D6; AC8)
- [x] T9 — Verification: `cargo clippy --all-targets -- -D warnings`, `cargo test`; by hand on a debug build: the menu, opening the log, a GitLab failure, no network, a refused sign-in, the debug and release logs kept apart; `scripts/measure.ps1 -IdleSeconds 120` on a release build (AC14). Record the results below. (AC1 to AC16)
- [x] T10 — `log::debug`; `issues::changes`, `Seen`, `issues::notice_line`, unit tests citing AC17 and AC10; the `github_issues` component logs them after each round. (D8; AC17, AC18)
- [x] T11 — Verification: `cargo clippy --all-targets -- -D warnings`, `cargo test`; `scripts/scenario.ps1` (spec SKL AC67) for AC17; the release log of `scripts/measure.ps1 -Components clock,github,github_issues` holds no debug line (AC18). Record the results below. (AC17, AC18)

## Verification results

`cargo clippy --all-targets -- -D warnings`: no finding; `cargo test`: 173 passed.

| AC | Covered by |
| --- | --- |
| AC1 | Checked by hand, debug build: right-click on the island and on the tray icon, "Settings…", "Open log", "Quit", "Simulate new mail" in that order |
| AC2 | Checked by hand, debug build: "Open log" opens the log in the default editor, its last line `Notch 0.1.0 started` |
| AC3 | `log::tests::lines_are_appended_in_order`; checked by hand, debug build: `2026-12-09 10:54:31 Notch 0.1.0 started` then `2026-12-09 10:55:44 Notch quit` after "Quit" |
| AC4 | `gitlab::graphql::tests::causes_name_what_gitlab_said` |
| AC5 | `log::tests::failure_in_a_loop_is_logged_every_hour`, `accounts_fail_apart`, `removed_accounts_leave_no_failure` |
| AC6 | `gitlab::graphql::tests::causes_name_what_gitlab_said`, `gitlab::auth::tests::token_answers`, `google::worker::tests::refused_sign_in_tells_why`, `microsoft365::graph::tests::cause_names_what_graph_said` |
| AC7 | `gitlab::graphql::tests::no_network_is_the_cause`; not cut by hand (the author's network stays up) |
| AC8 | `github_updates::tests::failed_check_and_install_are_logged` |
| AC9 | `log::tests::panic_reason_names_the_place` |
| AC10 | `google::http::tests::cause_names_what_google_said`, `microsoft365::graph::tests::cause_names_what_graph_said`, `gitlab::auth::tests::token_causes_keep_no_request` |
| AC11 | `log::tests::log_turns_over_at_one_megabyte` |
| AC12 | `log::tests::debug_log_is_kept_apart`; checked by hand: the debug build's lines are in `NotchDev\notch.log` only |
| AC13 | `log::tests::checks_that_succeed_log_nothing`; the release log of the measurements below holds only start lines |
| AC14 | Measured below, next to `main` |
| AC15 | Checked by hand, debug build: nothing about the log in the island |
| AC16 | `log::tests::another_cause_is_logged_in_full` |

### Budgets (AC14)

`scripts/measure.ps1 -IdleSeconds 120` on release builds of `main` and of this branch, one run each, with the author's settings: clock, Outlook 365, Outlook 365 calendar, GitLab and update checks enabled.

| Measure | `main` | This branch | Budget |
| --- | --- | --- | --- |
| CPU at rest (120 s, periodic check) | 0.05 % | 0.1 % | < 0.1 % |
| Private memory at rest | 10.23 MB | 10.25 MB | < 10 MB |
| Private working set at rest | 7.18 MB | 7.39 MB | < 8 MB |
| CPU expanding and collapsing (median) | 0.31 % | 0.47 % | < 2 % |
| CPU at rest after tab switches | 0.05 % | 0.17 % | < 0.1 % |
| Private memory at rest after tab switches | 13.61 MB | 15.41 MB | < 10 MB |
| Private working set at rest after tab switches | 8.64 MB | 10.57 MB | < 8 MB |

With these four network components, `main` is already over the memory budgets (issue #46). At rest, the log only looks up the failures in progress after each successful check; no failure line was written during the runs. The differences between the two builds were not measured again: the budgets are reviewed in issue #46.

### Review of the spec against the code

The conformance review found, and this branch fixed: Outlook 365 failures keyed by an account not known before a first token (no "works again" line), now logged without an account (design D1); failures of a removed account or a disabled component left behind, now forgotten (`log::forget`, design D3); a GitLab sign-in cancelled because Notch stopped logged as a failure; the delay in the Graph 429 cause, which made every throttled check a new cause; "Notch quit" possibly written twice. Design D2 and D6 now say what the code does.

### Debug build only (T10, T11)

`cargo clippy --all-targets -- -D warnings` with and without `--features fixed-data`: no finding; `cargo test`: 286 passed.

| AC | Covered by |
| --- | --- |
| AC17 | `components::issues::tests::changes_are_one_line_each`, `components::issues::tests::notification_of_issues_entering_an_action_column`, `github_issues::worker::tests::the_scenario_round_by_round`; `scripts/scenario.ps1` (spec SKL AC67): `GitHub issues, someone: acme/app #1 moves from Waiting to Reply expected` and `GitHub issues, someone: notification Reply expected, acme/app #1`, in the log and the console, without the title |
| AC18 | `scripts/measure.ps1 -Components clock,github,github_issues -IdleSeconds 120` on the measurement build, a release build: the log gained only its three start lines |
