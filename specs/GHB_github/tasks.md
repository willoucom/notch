# GHB — GitHub component: tasks

- [x] T1 — With the author: the OAuth App of `docs/maintainer/github-registration.md` (written in this task), `secrets/github.enc.env`, `build.rs` decrypts it as the other services' (D8). `app/src/http.rs` moved from `src/gitlab/http.rs`, GitLab and its probe unchanged otherwise (D6). `app/examples/github_probe.rs`, self-contained: every risk of the design's "Risks checked first", on github.com. Record the results below; stop and come back to the design if one fails. (D1, D2, D3, D5, D6, D8; AC1, AC5 to AC8)
- [x] T2 — `app/src/github`: `parse_repository`, `open_link`, `store` (two-line blob), `auth` (device flow), `graphql` (queries of the design, parsing into facts), `worker` (rounds, timelines of changed items, watched repositories, first round, problems, `AddRepository`); unit tests of `parse_repository`, `open_link`, the blob, the parsing of recorded answers from T1, and the list of request kinds (D1). (AC1 to AC4, AC11, AC21 to AC24, AC26 to AC28)
- [x] T3 — `app/src/github/news.rs`: trigger, action, new or not, merge of roles, counter, notification diff; unit tests citing AC5 to AC12, AC14, AC18, AC19 and AC29. (D4, D5)
- [x] T4 — `app/src/components/github`: descriptor and `REGISTRY` entry last (and in the CMP AC9 unit test `first_launch_defaults`), icon picked from Microsoft's list (D10), collapsed counter, `columns.rs` (column, order, cap of 10 rows) with unit tests citing AC10 and AC15, `board.rs` (three columns, headers, rows, "N more", "Nothing open", sign-in rows, layouts released when the tab closes), clicks (latest new comment, `Opened`), notifications, `on_disable`. (AC4, AC9, AC10, AC13 to AC20, AC22, AC23, AC27, AC29)
- [x] T5 — Settings: `entries` in `Extras`, `github.repos` and `github.opened` in `settings::store`; panel: GitHub's "Add account" prompt (code, Copy, waiting line, error line), "Watched repositories" field, Add, list with Remove, "(unreadable)". (AC1, AC3, AC21, AC27; CMP AC17 to AC19)
- [x] T6 — Measurement: GitHub's answers in the fixed data set, one account, 7 new items; `scripts/measure.ps1` enables GitHub. (AC25)
- [x] T7 — Verification: `cargo clippy --all-targets -- -D warnings`, `cargo test`; every GHB AC by hand on github.com with two accounts; `scripts/measure.ps1 -IdleSeconds 120` (AC25). Record the results below. (AC1 to AC29)

## Verification results

### T1 — Risks checked first

`app/examples/github_probe.rs` on github.com with the author's account (`willoucom`). "Someone else" is `github-actions[bot]`, driven by a `workflow_dispatch` workflow of the throwaway private repository `willoucom/notch-probe`: it opens issues and pull requests, comments, assigns, requests a review, reviews and pushes commits.

| Risk | Observed | Outcome |
| --- | --- | --- |
| Device flow | Device code HTTP 200, `interval=5`, `expires_in=899`; `authorization_pending` while the user types the code, then the token after 5 to 8 polls; `scope=read:org,repo`; no firewall prompt, no secret | OK (AC1) |
| Token expiry | The OAuth App gives expiring tokens: `expires_in=28800` (8 hours), a refresh token, `refresh_token_expires_in=15724800` (6 months) | Design D2 and D7 changed, approved |
| Refresh | `grant_type=refresh_token` without client secret: HTTP 200, a new refresh token; the old refresh token is then refused (`incorrect_client_credentials`) and the old access token too (HTTP 401) | The new refresh token is saved before use (D2) |
| Searches | `author:`, `assignee:`, `review-requested:`, `repo:` searches accepted, cost 1 point each of 5,000 per hour; 20 `repo:` qualifiers (370 characters) accepted in one search | Batches of 20 repositories |
| Search delay | A new issue, a new pull request, an assignment and a review request show in their search within 6 seconds | Within a 60-second round (D3) |
| `updatedAt` | Changed by a comment of someone else, a comment of the user, an assignment, a review request, a review and a commit push, each within the same minute | Timelines read only for changed items (D3) |
| Timelines | Issue timelines refuse the pull request event types (`argumentLiteralsIncompatible`): one list per kind. Events carry their author or actor: `IssueComment.author`, `PullRequestReview.author`, `AssignedEvent.actor`, `ReviewRequestedEvent.actor` and `requestedReviewer`, `PullRequestCommit.commit.author.user` and `committer.user` | Design "Queries" item 4 |
| Commit pushed | `PullRequestCommit.commit.committedDate`, and `HeadRefForcePushedEvent.createdAt` after a force push (seen on `willoucom/notch` #63) | A push is dated by the later of the two (D5) |
| Team review requests | Not checked: the author has no organization with a team. GitHub's search documentation: `review-requested:` matches the requests made to the user or to one of their teams, `user-review-requested:` the direct ones only | Covered by the unit tests of `news.rs`; checked by hand when an organization is available |

### T7 — Memory share (P2)

Protocol of SKL T50 and T51, on the measurement build: `scripts/measure.ps1 -NoToggle`, 3 full runs per configuration, 120 s at rest with GitHub, 10 s for the clock alone. Memory in MB after the tab switches, private memory / private working set.

| Configuration | Run 1 | Run 2 | Run 3 | Median |
| --- | --- | --- | --- | --- |
| The clock and GitHub | 12.87 / 9.21 | 12.08 / 9.69 | 12.72 / 9.35 | 12.72 / 9.35 |
| The clock alone | 9.55 / 6.24 | 10.11 / 6.62 | 9.89 / 6.49 | 9.89 / 6.49 |

Share: median minus the clock alone's, plus 1 MB, rounded up to a whole MB: 2.83 + 1 → < 4 MB of private memory, 2.86 + 1 → < 4 MB of private working set. The highest run, 12.87 / 9.69, is under the budget of 15 / 12 MB. CPU at rest after the tab switches: 0.03 %, 0 %, 0.04 % over 120 s.

Every component (`scripts/measure.ps1 -NoBuild`): budget 38 / 34 MB, the base plus the six shares; after the tab switches 21.45 / 17.61 MB, OK; CPU at rest 0.04 % never expanded and 0.03 % after the tab switches over 120 s; CPU expanding and collapsing 0.16 % (median). AC25 holds.

### T7 — By hand on github.com

Debug build, the author's account `willoucom`, the test repository `willoucom/notch-probe`; "someone else" is `github-actions[bot]` through its `act` workflow.

| AC | How it was checked | Result |
| --- | --- | --- |
| AC1 | "GitHub" checked: GitHub's device page opens, the panel shows the code and Copy; code pasted and accepted | `willoucom` listed, nothing else to do |
| AC12 | After the sign-in, the items already open (#1 assigned, #3 review requested) | Shown, not new, no counter |
| AC13, AC15 | The bot comments on #1 (assigned) and opens #4 with a review request to the user | Counter 2; tab "GitHub 2"; #4 in "Review requested", #1 in "Mine", each with its mark |
| AC17, AC18 | Same round | One notification, the most recent and "and 1 more" |
| AC16 | Click on #1 in the tab | The browser opens on the bot's comment |
| AC9 | The user comments on #1 and reviews #4 | Neither is new any more, no counter |
| AC21 | `pas-un-repo`, `willoucom/nexistepas`, `https://github.com/willoucom/notch-probe` | The two messages of the spec; the third listed as `willoucom/notch-probe` and kept in `github.repos` |
| AC5, AC29 | The bot opens #5 in the watched repository; click on #5 | New in "Watched repositories" with a notification; no longer new after the click, kept in `github.opened` |
| AC2, AC19 | Notch quit and started again | Still signed in, no notification at the first round, #5 still not new |
| AC20 | "Notify" unchecked, the bot comments on #1 | Counter 1, mark on #1, no notification |
| AC27 | "GitHub" unchecked then checked | The device sign-in starts again, no account listed, the watched repository still listed; signed in again |
| AC22, AC23 | Not checked by hand: the author has a single GitHub account | Covered by the unit tests of `components::github` |
| AC24 | Not checked by hand (network cut) | Covered by `network_loss_keeps_the_last_items_dimmed` |
