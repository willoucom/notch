# ISS — Issues display: tasks

- [x] T1 — `ago` and `seconds` move from `gitlab/board.rs` to `kanban_board.rs`, unchanged; their test moves with them. (design "Display")
- [x] T2 — `app/src/components/issues.rs`: `Issue`, `last_action`, `reply`, `place`, `ordered`, `count`, `counter`, `entered`, the notice, the board's `content`, `draw_indicator` and its ring, the three set options; unit tests citing AC2 to AC6, AC9 to AC13, AC15, AC16, AC18 to AC21. (D1 to D4)
- [x] T3 — Verification: `cargo clippy --all-targets -- -D warnings`, `cargo test`; the changes over time (AC3 to AC8, AC14 to AC16) by `scripts/scenario.ps1` (spec SKL AC67, AC68), the others by their unit tests and by hand through GitHub issues, its first source (spec GHI, task T9). Record the results below. (AC1 to AC23)

## Verification results

### T3 — Verification

`cargo clippy --all-targets -- -D warnings`, with and without `--features fixed-data`: no finding. `cargo test`: 287 passed; with `--features fixed-data`: 285 passed. `scripts/scenario.ps1`: every expected line OK, exit code 0 (spec SKL, tasks T62 to T64). By hand: through GitHub issues on a debug build, with the author's account and a private test repository where a bot opens, comments and mentions (spec GHI, task T9).

| AC | How it was checked | Result |
| --- | --- | --- |
| AC1 | By hand: the source enabled, then disabled | Its tab header shown, then not shown |
| AC2 | Unit test `components::issues::tests::one_lane_of_three_columns`; by hand: the tab clicked | The lane "Issues", its three columns with their counts, issues grouped by project |
| AC3 | Unit test `components::issues::tests::a_comment_on_my_issue_expects_a_reply_until_i_comment`; `scripts/scenario.ps1`, rounds 2 and 4; by hand: the bot comments on an issue of the author, then the author comments | In "Reply expected", then back in "Waiting" |
| AC4 | Unit tests `components::issues::tests::a_mention_expects_a_reply_until_i_comment`, `github_issues::issues::tests::mentioned_in_a_comment_expects_a_reply`; `scripts/scenario.ps1`, round 3 | In "Reply expected" |
| AC5 | Unit tests `components::issues::tests::assigned_or_waiting`, `github_issues::issues::tests::assigned_by_its_assignees`; by hand: an issue opened by the author | In "Waiting" |
| AC6 | Unit tests `components::issues::tests::an_issue_in_several_sets_is_shown_once`, `github_issues::worker::tests::found_twice_kept_once_with_both_sets`; by hand: an issue opened and commented on by the author | Shown and counted once |
| AC7 | Unit test `github_issues::worker::tests::only_issues_are_kept`; `scripts/scenario.ps1`: no line names its pull request | Not in the tab |
| AC8 | Unit test `github_issues::worker::tests::read_again_only_when_changed_and_gone_when_closed`; `scripts/scenario.ps1`, round 5 | Leaves the tab and the counter |
| AC9 | Unit test `components::issues::tests::order_within_a_project`; by hand | The most recent reply first in "Reply expected", the oldest first in "Waiting" |
| AC10 | Unit test `components::issues::tests::second_line_and_address`; by hand: an issue clicked | Author, age, new comments and their writers; the issue opens in the browser |
| AC11 | Unit test `components::issues::tests::one_lane_of_three_columns` | "No issue" in an empty column |
| AC12 | Unit tests `components::issues::tests::counter_of_the_action_columns`, `components::github_issues::tests::issues_of_the_checked_sets_counted`; by hand | The icon, the issue mark and the count in the collapsed island and the tab header; nothing with no issue in an action column |
| AC13 | Unit tests `components::issues::tests::counter_of_the_action_columns`, `github_issues::worker::tests::fixed_data_fills_every_column` | `99+` |
| AC14 | Unit test `components::issues::tests::notification_of_issues_entering_an_action_column`; `scripts/scenario.ps1`, round 2; by hand: the notification clicked | The column, the project, the reference and title; the click opens the issue |
| AC15 | Unit test `components::issues::tests::notification_of_issues_entering_an_action_column`; `scripts/scenario.ps1`, round 3 | The most recent and "and 1 more" |
| AC16 | Unit test `components::issues::tests::notification_of_issues_entering_an_action_column`; `scripts/scenario.ps1`, round 1; by hand: Notch started | No notification |
| AC17 | Unit tests `components::issues::tests::notification_of_issues_entering_an_action_column`, `settings::store::tests::states_survive_a_restart` (CMP AC8) | No notification with "Notify" unchecked; the option kept |
| AC18 | Unit tests `components::issues::tests::unchecked_sets_leave_at_once`, `settings::store::tests::states_survive_a_restart` (CMP AC8) | The issue only commented on leaves, the one opened and commented on stays; the choice kept |
| AC19 | Unit tests `components::issues::tests::unchecked_sets_leave_at_once`, `components::github_issues::tests::issues_of_the_checked_sets_counted`, `github_issues::worker::tests::searches_of_the_checked_sets_only` | No counter, no tab header, no search |
| AC20 | Not checked by hand: the author has a single GitHub account. Unit tests `components::issues::tests::two_accounts_and_their_errors`, `components::github_issues::tests::issues_of_the_checked_sets_counted`, `components::kanban_board::tests::several_accounts_end_the_project_headers` | Both accounts' issues, the project headers ending with their account, counted together |
| AC21 | Not checked by hand: the author has a single GitHub account. Unit tests `components::issues::tests::two_accounts_and_their_errors`, `components::github_issues::tests::sign_in_rows`, `network_loss_keeps_the_last_issues_dimmed` | The row of the account, the icon dimmed, the other account counted |
| AC22 | Not checked by hand: the network was not cut. Unit test `components::github_issues::tests::network_loss_keeps_the_last_issues_dimmed` | The last issues kept, the icon dimmed |
| AC23 | Unit test `github_issues::worker::tests::a_set_checked_again_quiets_the_next_round` | Only a set checked again quiets the next round, run with it: every account is then quiet, no notification for the issues coming back |
