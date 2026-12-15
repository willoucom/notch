# ISS — Issues display: design

## Decisions

- **D1 — One shared module, plain data from the source**, as the mailbox display (spec MBX) and the kanban board (spec KBN). `app/src/components/issues.rs` holds what spec ISS says once for every source: the service-neutral `Issue`, the rules of "Columns", the order within a project, the counter, the notification diff, the board's content, the indicator and the three set options. A source builds `Issue` values from its own answers and calls these functions; the display keeps no state of its own. The rules are pure functions, with the unit tests of the spec's criteria that need no window or network.
- **D2 — The source finds the comments and mentions**. Per issue, the source gives its comments (author, time) and its mentions of the account's user (who, when), however its service writes them; the rules of spec "Columns" are computed from these facts only, so that no text is kept.
- **D3 — The indicator is the source's**. A source has one slot in the row (`row_width`, `draw`), as any component; it draws its icon, a ring of 4 DIP across at the glyph's bottom right (the issue mark), then the counter, with `draw_indicator`. The ring is drawn with `DrawEllipse` on the glyph's brush; no new font glyph. Dimmed when an account has a problem or stale data (spec "Errors").
- **D4 — The three sets are options of the source's descriptor** (spec "Settings"). ISS defines their `OptionDescriptor`s, ids `issues_mine`, `issues_commented`, `issues_mentioned`, all checked by default; the source lists them after its own "Notify". They are kept as `<component id>.<id>` like any option (spec CMP), so they persist while the source is disabled. Unchecking a set filters the issues already known at once (spec AC18); the source reads only the checked sets.

## Modules

| File | Role |
| --- | --- |
| `app/src/components/issues.rs` | The display (D1): `Issue`, `Sets`, `Source`, `last_action`, `reply`, `place`, `ordered`, `count`, `counter`, `entered`, the notice, the board's `Content` for KBN, `draw_indicator` (D3), the three set options (D4), the texts. |
| `app/src/components/mod.rs` | `pub mod issues;`. |
| `app/src/components/list.rs` | `GLYPH_WIDTH` public, for the issue mark's place (D3). |
| `app/src/components/kanban_board.rs` | `ago` and `seconds`, moved from `gitlab/board.rs`, unchanged. |
| `app/src/components/gitlab/board.rs` | Uses `kanban_board::ago`. |

## Display (`components/issues.rs`)

- `Issue { id, project_path, project_name, reference, title, url, author, created_at, updated_at, assigned: bool, sets: Sets, comments: Vec<(author, at)>, mentions: Vec<(by, at)> }`, times ISO 8601 UTC; `Sets { mine, commented, mentioned }`, the sets the source found it in. `Source { account, me, issues }`: the issues of one account.
- `last_action(issue, me)`: the latest comment of `me`, else `created_at` when `me` opened it, else none.
- `reply(issue, me) -> Option<Reply>`: the comments of someone else after the last action, or the mentions of someone else after the latest comment of `me` (none: any mention), with their authors and the latest time (spec "Columns").
- `place(sources, checked) -> Vec<Placed>`: the issues of every account in at least one checked set, each once, each in its column: `ReplyExpected` when `reply` gives one, else `Assigned` when `assigned`, else `Waiting` (AC3 to AC6, AC18).
- `ordered(placed, column)`: oldest `created_at` first; in "Reply expected", the latest reply or mention first (AC9). The board groups by project (KBN D2).
- `count`: the issues in the action columns; `counter`: its text, none at 0, `99+` above 99 (AC12, AC13).
- `entered(previous, placed, quiet)`: the issues in an action column where they were not at the previous round, the most recently updated first; none for the accounts whose first round has just ended (AC14 to AC16), nor for any account at the round after a set is checked again (AC23). The previous round is kept as `(account, id) → column`.
- `content(view)`: one lane "Issues" of three columns, "No issue" when empty; per issue its reference, title, `<author> · <age>` and, in "Reply expected", `<n> new comment(s) from <names>` or `mentioned by <name>` before them, followed by the separator `·` (AC10, AC11); no Copy (`copy: None`); the error rows "Sign in to see your issues" with their account (AC21). The age is written by `ago`, which moves from `gitlab/board.rs` to `kanban_board.rs`, unchanged, so that both boards use it.

## System APIs

Direct2D `DrawEllipse` for the issue mark (D3); otherwise those of KBN. No new `windows` feature.

## Texts

- "Issues"
- "Reply expected"
- "Assigned to you"
- "Waiting"
- "No issue"
- "Sign in to see your issues"
- "My issues"
- "Issues I commented on"
- "Issues I am mentioned in"
- `"<n> new comment from <names> · "`
- `"<n> new comments from <names> · "`
- `"mentioned by <name> · "`

## Budget impact

- The display keeps nothing: the facts of the issues are the source's, counted in its share (spec "Impact on principles").
- Tab shown: a KBN board of one lane of three columns, released when the tab closes (KBN "Cost").
- No new crate, no new `windows` feature, no new build tool.
