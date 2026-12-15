# KBN — Kanban board: design

## Decisions

- **D1 — The GitLab tab's drawing becomes the board**. `app/src/components/gitlab/board.rs` already lays out and draws lanes, columns, project headers, rows, "N more", the Copy button and the error rows. Its generic part moves to `app/src/components/kanban_board.rs` as is, with its sizes, formats and tones, so that the GitLab tab looks the same (spec AC11). What is GitLab's own (lane titles, column names, empty text, `!iid`, second line, error texts, Copy text) stays in `app/src/components/gitlab/board.rs`, which builds the board's input from the placed merge requests.
- **D2 — The component gives plain data, the board owns grouping and the cap**. The input is owned strings, built at each draw and at each `tab_size`, as the GitLab component builds its `View` today. The component gives each column's items already in its order within a project (spec "What a component gives"); the board sorts them by project with a stable sort (project name case-insensitive, then project path, then account), which keeps the component's order within each project, then groups them and applies the cap. This is today's `columns::show` of GitLab, split in two: its order within a project stays in `gitlab/columns.rs`, its grouping and cap move to the board.
- **D3 — A click returns what to do, the component does it**. `Board::click` returns `Click::Open(address)`, `Click::Copy(text)` or `Click::Error(account)`, the account of the row in error; the component finds that account's row in its current errors, none when they changed since the draw. The board opens nothing and touches neither the clipboard nor a timer: opening a link, copying and the "Copied" timer stay in the component (GLB design "Component"), which tells the board which item shows "Copied" by its copy text. The board keeps no component state, so it can be dropped when the tab closes, as today.
- **D4 — Width from the widest lane**. The board is as wide as its widest lane: `n × 300 + (n − 1) × 12 + 2 × 20` DIP for `n` columns, 964 DIP for GitLab's three, as today; on a narrower monitor the columns shrink (spec AC6). Lanes with fewer columns keep the 300 DIP width.
- **D5 — The look is checked by comparing pixels**. For spec AC11, the same GitLab board (every column, several accounts, errors, Copy, "Copied", draft, reviewers, 13 items in a column) is rendered off-screen with `Renderer::pixels` before and after the change, and the bytes are compared.

## Modules

Every file named here is changed by the pull request (spec REL, "Spec conformance").

| File | Role |
| --- | --- |
| `app/src/components/kanban_board.rs` | The board: input types (`Content`, `Lane`, `Column`, `Item`, `Part`, `ErrorRow`), `size`, `Board::new`, `draw`, `click`, `hover`; grouping by project, cap of 10 rows or less to fit the height, "N more"; sizes, text formats and tones moved from `gitlab/board.rs`; `ago` and `seconds`, moved from `gitlab/board.rs` so that the issues display (spec ISS) uses them too. |
| `app/src/components/mod.rs` | `pub mod kanban_board;`. |
| `app/src/components/gitlab/board.rs` | GitLab's input for the board: lane titles, column names, "No merge request", `!iid`, the second line (draft, feedback, reviewers, author, ages), the Copy text, the error rows' texts; `initials`, `reviewers` stay here. |
| `app/src/components/gitlab/columns.rs` | `show`, `Group`, `Shown` and `MAX_ROWS` go to the board; the order within a project of spec GLB "GitLab tab" (oldest first, most recent feedback first in "Feedback to address") stays, as `ordered(board, column)`. |
| `app/src/components/gitlab/mod.rs` | `tab_size`, `draw_tab`, `on_tab_click` use `kanban_board`; `Click::Error(account)` is mapped to that account's sign-in or token prompt. |
| `specs/GLB_gitlab/design.md` | "Modules" and "GitLab tab" refer to KBN (spec GLB "Impact on existing specs" of KBN). |

### Input

- `Lane { title, columns: Vec<Column> }`; `Column { name, empty, items: Vec<Item> }`, items in the component's order within a project.
- `Item { project_path, project_name, account, reference, title, second: Vec<Part>, open, copy: Option<String> }`; `Part { text, strong }`: a part of the second line, dimmed unless `strong` (semibold), as today's `Tone`.
- `ErrorRow { text, account: Option<String> }`.
- `Content { lanes, errors, several, copied: Option<String> }`, what `Board::draw` and `size` take: `several` puts the account in the project headers (spec AC3); `copied` is the copy text whose button shows "Copied".

### Layout

Today's, unchanged (GLB design "GitLab tab"): error row 32 DIP, lane title 24, column header 40, project header 22, row 40 on two lines of 18, "N more" 22, empty text 40, lanes 12 apart, Copy button 56 × 22, 8 DIP from the text. The cap is the most rows per column, from 10 down to 1, for which the content fits the height given (spec AC5).

## System APIs

Direct2D and DirectWrite, as today's GitLab tab. No new `windows` feature.

## Texts

- `"<count> more"`
- "Copy"
- "Copied"

## Budget impact

- At rest: nothing new. The board is created when the tab is drawn and dropped when it closes, as the GitLab board today (spec "Cost").
- Tab shown: the same layouts as today; the input is rebuilt from the component's data at each draw, as the GitLab `View` is today, and freed after the draw.
- GLB's memory share is unchanged (spec AC12).
- No new crate, no new `windows` feature.
