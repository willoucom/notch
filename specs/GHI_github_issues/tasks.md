# GHI — GitHub issues component: tasks

- [x] T1 — `app/examples/github_probe.rs`: the checks of design "Risks checked first" on github.com, with the author's account and a test repository; record the results below. Implementation stops here if one fails. (D4, D5)
- [x] T2 — `app/src/github/accounts.rs`: the shared accounts, `token` refreshing under the lock and saving the new refresh token first, the watchers; GitHub's worker uses it for its accounts and tokens, with no other change; unit tests of the list and the watchers. (D1, D2; GHB AC30)
- [x] T3 — `app/src/github/graphql.rs`: the issue variants of the light fields and timelines, GitHub's own queries unchanged; `app/src/github_issues/issues.rs`: the mentions, GitHub's `Issue` for the display; unit tests on recorded answers, citing AC5 and ISS AC7. (D5, D6)
- [x] T4 — `app/src/github_issues/worker.rs`: the searches of the checked sets only, the rounds, the issues read again only when changed, the watcher of D2, kept issues after a failed round; the read-only test of GitHub extended to it. (D4; AC3, AC8, ISS AC8, ISS AC19, ISS AC22)
- [x] T5 — `app/src/components/github_issues/mod.rs` and its `REGISTRY` entry: the options, the counter and indicator, the "GitHub issues" tab, its notifications, the clicks, the error rows, the row with no account; `Response::sign_in` and its handling in `app/src/island.rs`. (D3, D8; AC1, AC2, AC4, AC7, ISS AC1, ISS AC12, ISS AC14, ISS AC17, ISS AC21)
- [x] T6 — `switch_tab` visits the component tabs in turn; a test of the turn. (D7)
- [x] T7 — Measurement: the GitHub issues of the fixed data set (design "Measurement"); GitHub's test of its 7 new items still holds; a test that the counter shows `99+` and every column of the "GitHub issues" tab ends with "N more"; `github_issues` in `scripts/measure.ps1`. Measure the memory share and write it in the spec with the user's approval. (AC6, SKL fixed data set)
- [x] T8 — Specs: `specs/SKL_skeleton/design.md` (`--measure-tabs`), `specs/GHB_github/design.md` (the shared accounts). (D1, D2, D7)
- [x] T9 — Verification: `cargo clippy --all-targets -- -D warnings`, `cargo test`; `scripts/scenario.ps1` (spec SKL AC67, AC68) for AC5 and the ISS AC it covers; by hand on a debug build with the author's account, what the scenario cannot show: the panel and the tab (AC1, AC2), the accounts (AC3, AC4, GHB AC30); `scripts/measure.ps1 -Components clock,github,github_issues -IdleSeconds 120` (AC6). Record the results below. (AC1 to AC8, GHB AC30)

## Verification results

### T1 — Risks checked first

`app/examples/github_probe.rs` (modes `issues` and `issue`) on github.com with the author's account, in a private test repository. "Someone else" is the repository's automation bot, driven by a `workflow_dispatch` workflow of that repository that opens, comments and assigns issues. Four issues: (a) opened by the bot, mentioning the author in its body; (b) opened by the bot, which then mentions the author in a comment; (c) opened and commented by the author, then commented by the bot; (d) opened by the bot and assigned to the author, with no comment.

- `commenter:<login>`: finds (c) at the first search, about two minutes after the author's comment.
- `mentions:<login>`: finds (b), the mention in a comment, at the first search, about two minutes after it. It does not find (a), the mention in the body of an issue the bot opened, two searches and several minutes later; (a) has no `MentionedEvent` either. Whether a person's mention in a body is found was not checked: the author has no second account. A team mention was not checked: no team.
- `assignees(first: 10) { nodes { login } }` on `Issue`: (d) gives the author. `body` on `Issue` and `IssueComment` in the query: found, and the mention of the author is read in (a)'s body and (b)'s comment.
- Cost: the issue query with its assignees, bodies and 50 timeline events is 1 point; each issue search is 1 point.
- `updatedAt`: changes with a comment ((c): from the author's comment to the bot's) and with an assignment ((d): the assignment's time).
- `MentionedEvent` on (b): its `actor` is the mentioned user (the author), not the one who mentioned; its time is 2 seconds after the comment. D5 holds: mentions are read in the texts.

### T7 — Memory share

`scripts/measure.ps1 -Components clock,github -IdleSeconds 120 -NoToggle`, then the same with `clock,github,github_issues`, 3 runs each, alternated; at rest after the tab switches:

| Measure | clock, github | clock, github, github_issues | Difference of the medians |
| --- | --- | --- | --- |
| Private memory | 12.72 / 12.74 / 13.29 MB, median 12.74 MB | 15.81 / 16.55 / 15.79 MB, median 15.81 MB | 3.07 MB |
| Private working set | 8.97 / 8.99 / 9.47 MB, median 8.99 MB | 10.70 / 10.69 / 11.01 MB, median 10.70 MB | 1.71 MB |

The share is the difference plus 1 MB, rounded up to the MB, as for GitHub: private memory < 5 MB, private working set < 3 MB (spec, "Impact on principles").

### T9 — Verification

`cargo clippy --all-targets -- -D warnings`, with and without `--features fixed-data`: no finding. `cargo test`: 287 passed; with `--features fixed-data`: 285 passed. `scripts/scenario.ps1`: every expected line OK, exit code 0 (spec SKL, tasks T62 to T64).

By hand on a debug build with the author's account, in a private test repository where a bot opens, comments and mentions.

| AC | How it was checked | Result |
| --- | --- | --- |
| AC1 | Unit test `settings::store::tests::first_launch_defaults` (CMP AC9); by hand: the settings panel | "GitHub issues" listed just after "GitHub", unchecked |
| AC2 | By hand: "GitHub issues" checked with an account signed in under GitHub | No sign-in asked; the tab shows the account's issues, the repository as project, the number as `#5` |
| AC3 | Unit test `github::accounts::tests::watchers_hear_every_change_until_gone` (design D2); by hand: the account removed, then added again, under GitHub | Its issues leave the tab and the counter at once; they come back after the sign-in |
| AC4 | Unit test `components::github_issues::tests::sign_in_rows`; by hand: "GitHub" disabled, then the row clicked | "Sign in to see your issues" shown; the click opens the panel with "GitHub" checked and its "Add account" started |
| AC5 | Unit tests `github_issues::issues::tests::a_mention_is_the_login_alone`, `mentioned_in_a_comment_expects_a_reply`, `github::graphql::tests::parses_an_issue_with_its_assignees_and_texts`; `scripts/scenario.ps1`, round 3; by hand: the bot mentions the author in a comment of an issue it opened | In "Reply expected" at the next round |
| AC6 | `scripts/measure.ps1 -Components clock,github,github_issues -IdleSeconds 120` | CPU at rest after the tab switches 0.01 % (< 0.1 %); private memory 14.55 MB (< 20 MB); private working set 9.57 MB (< 15 MB): OK |
| AC7 | The check build with the fixed data set and its local server, 90 s at rest, once with `--fixed-data=clock,github`, once with `--fixed-data=clock,github,github_issues`; the server's report | `POST /graphql`: 7 without GitHub issues, 22 with it; the accounts stay listed under GitHub (AC4, by hand) |
| AC8 | Unit test `github::worker::tests::read_only_requests` | GitHub issues' code sends only GraphQL queries, to the allowed endpoints; no mutation |
| GHB AC30 | By hand: "GitHub issues" unchecked, then checked again | Its issues come back with no new sign-in |
