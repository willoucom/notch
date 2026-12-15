# KBN — Kanban board: tasks

- [x] T1 — `app/src/components/kanban_board.rs`: input types, `size`, `Board` (`draw`, `click`, `hover`), grouping by project, cap and "N more", error rows, Copy and "Copied"; unit tests citing AC1 to AC10. (D1 to D4; AC1 to AC10)
- [x] T2 — `app/src/components/gitlab`: `board.rs` builds the board's input, `columns::ordered` replaces `show`, `mod.rs` uses `kanban_board` and maps `Click::Error` to the account's sign-in or token prompt; GLB tests kept, the test of GLB AC15 on the board. (GLB AC14 to AC18, AC25, AC32, AC35)
- [x] T3 — Verification: `cargo clippy --all-targets -- -D warnings`, `cargo test`; the GitLab tab's pixels compared before and after (D5); `scripts/measure.ps1 -Components clock,gitlab -IdleSeconds 120`. Record the results below. (AC11, AC12)

## Verification results

`cargo clippy --all-targets -- -D warnings`: no warning. Unit tests (`cargo test`):

| Criterion | Test |
| --- | --- |
| AC1 | `components::kanban_board::tests::lanes_and_columns_in_the_components_order` |
| AC2 | `components::kanban_board::tests::grouped_by_project_in_alphabetical_order` |
| AC3 | `components::kanban_board::tests::several_accounts_end_the_project_headers` |
| AC4 | `components::kanban_board::tests::column_shows_ten_then_more` |
| AC5 | `components::kanban_board::tests::rows_shrink_to_fit_a_short_monitor` |
| AC6 | `components::kanban_board::tests::never_wider_than_the_monitor` |
| AC7 | `components::kanban_board::tests::empty_column_shows_the_components_text` |
| AC8 | `components::kanban_board::tests::an_item_shows_two_lines_and_opens` |
| AC9 | `components::kanban_board::tests::copy_button_only_with_a_copy_text` |
| AC10 | `components::kanban_board::tests::error_rows_above_the_lanes` |

GLB criteria of the GitLab tab, on the board's input: GLB AC14 `components::gitlab::board::tests::two_lanes_of_three_columns`, GLB AC16 `components::gitlab::board::tests::a_merge_request_opens_on_gitlab`, GLB AC17 `components::gitlab::board::tests::copy_follows_the_review_command`, GLB AC25, AC32 and AC35 `components::gitlab::board::tests::error_rows_name_the_account`, `components::gitlab::tests::error_rows_and_indicator`; the order within a project `components::gitlab::columns::tests::order_within_a_project`.

AC11: a GitLab board with both lanes, every column, two accounts, two error rows, a review command, one "Copied" button, a draft, reviewers and approvers, and 13 merge requests to review in two projects was rendered off-screen at 100 % with `Renderer::pixels`, 964 DIP wide and 1400 and 600 DIP high (all rows, then fewer rows per column), on the base commit and on this branch: the bytes are identical at both heights.

`scripts/measure.ps1 -Components clock,gitlab -IdleSeconds 120`, measurement build with the fixed data set; the memory budget is the base of P2 plus the share of GitLab declared in spec GLB, unchanged:

| Measure | Value | Budget | Result |
| --- | --- | --- | --- |
| CPU at rest (120 s, periodic check), after the tab switches | 0.03 % | < 0.1 % | OK (AC12) |
| CPU expanding and collapsing (median) | 0.16 % | < 2 % | OK (AC12) |
| Private memory at rest, after the tab switches | 15.64 MB | < 21 MB | OK (AC12) |
| Private working set at rest, after the tab switches | 11.16 MB | < 18 MB | OK (AC12) |
