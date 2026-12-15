# GHI — GitHub issues component: design

## Decisions

- **D1 — The GitHub accounts are one shared object, owned by the `github` module**. GitHub rotates its tokens: a refresh returns a new refresh token and refuses the old one at once (GHB design D2). Two workers refreshing the same kept sign-in on their own would refuse each other's tokens. `app/src/github/accounts.rs` holds, once per process, every account's kept sign-in (`store::Kept`), access token and expiry, behind a `Mutex`, loaded from the kept sign-ins at first use. `token(client, login)` gives a valid access token, refreshing it under the lock and saving the new refresh token before the lock is released, so that one refresh runs at a time. GitHub's worker (spec GHB) adds, removes and forgets accounts through it, and asks it for its tokens; GitHub issues' worker only lists the accounts and asks for their tokens; like GitHub's, after an HTTP 401 it expires the access token, then refuses the account until a new sign-in, through the same `with_token`. The sign-in itself (device flow, `auth.rs`) stays GitHub's. Rejected: GitHub issues sending its queries through GitHub's worker, which ties the two components' threads, their rounds and their measurement together.
- **D2 — Account changes reach GitHub issues' worker directly**. `accounts::watch(watcher)` registers the worker's channel; an account added, removed or forgotten sends it a message, and the worker reads the new list: a removed account's issues leave at once (spec AC3), an added one is read in an immediate round; a round's result for an account removed meanwhile is dropped. The worker removes its watcher when it stops (`accounts::unwatch`). No change in `Components`: the components stay unaware of each other.
- **D3 — Signing in from the "GitHub issues" tab**. A click on a "Sign in to see your issues" row returns `Response::sign_in = Some("github")`. The island opens the settings panel and, while "GitHub" is disabled, enables it as its checkbox does, which starts its "Add account" when no account is signed in (spec GHB); otherwise it calls GitHub's `add_account` (spec AC4, ISS AC21). `Response` gains this field; no component calls another.
- **D4 — Own worker, own searches**. `app/src/github_issues/worker.rs`, same structure as GitHub's: started with the component, stopped when it is dropped, `recv_timeout(60 s)` between rounds; `CheckNow` on creation, on `SystemEvent::Resumed`, when an account is added (D2) and when the internet connection comes back. Per account and per round, the searches of the checked sets only, every page: `is:issue is:open author:<login>` and `is:issue is:open assignee:<login>` ("My issues"), `is:issue is:open commenter:<login>`, `is:issue is:open mentions:<login>`. Only `Issue` nodes are kept (ISS AC7). An issue is read again only when its `updatedAt` changed since it was last read (GHB design D3): its `body`, its comments with their `body`, and its assignees. The texts are read in the answer and dropped once the mentions are found (ISS design D2).
- **D5 — Mentions read in the texts**: a mention is `@login` in the issue's body (by its author, at its opening) or in a comment (by the comment's author, at the comment's time), the login preceded by neither a letter, a digit, `-` nor `/`, and followed by neither a letter, a digit nor `-`. GitHub's `MentionedEvent` is not used: its `actor` is the mentioned user, not the one who mentioned (T1). `mentions:` does not find a mention in the body of an issue opened by a bot (T1): such an issue only shows through another set.
- **D6 — Queries of GitHub's `graphql.rs`, with their issue variants**. GitHub issues reuses `search`, `timelines` and their parsing. The light fields of an issue gain `assignees(first: 10) { nodes { login } }` and its timeline gains `body` and each comment's `body` only in GitHub issues' queries: GitHub's own queries are unchanged.
- **D7 — `--measure-tabs` visits every tab in turn** (spec SKL design). Each "tab" step of a cycle shows the component tab after the last one shown, in header order, instead of always the first one: with 6 cycles of 2 tab steps, every tab of up to 12 is shown, so that the memory measured after the tab switches includes the "GitHub issues" tab (AC6). With a single component tab, the steps are as today. This changes the `--measure-tabs` cycle for every component.
- **D8 — Order and icon**: GitHub issues comes just after GitHub in `REGISTRY`, so its counter and tab follow GitHub's. Its icon is GitHub's glyph with the issue mark of ISS design D3.

## Risks checked first (task T1)

Checked with `app/examples/github_probe.rs` on github.com with the author's account and a test repository, before any other task. If one fails, implementation stops and the design comes back for a decision.

- `commenter:<login>` and `mentions:<login>` in a GraphQL `search(type: ISSUE)`: what each finds (an issue commented on only in a closed thread, a mention in the body, in a comment, of a team the user is in), and how long after the comment or the mention.
- `assignees` on `Issue`, and `body` on `Issue` and `IssueComment` in `nodes(ids:)`: their names and their cost in rate limit points for a round.
- Whether a comment or a mention changes the issue's `updatedAt`, so that the timeline is read again (GHB design D3).
- `MentionedEvent`: which login its `actor` gives, recorded for information (D5).

## Modules

| File | Role |
| --- | --- |
| `app/src/github/accounts.rs` | The shared accounts and their tokens (D1), the watchers of D2. |
| `app/src/github/worker.rs` | Its accounts and tokens through `accounts` (D1); no other change. |
| `app/src/github/graphql.rs` | The issue variants of the light fields and timelines (D6). |
| `app/src/github/mod.rs` | `pub mod accounts;`. |
| `app/src/github_issues/mod.rs` | `pub mod issues; pub mod worker;`. |
| `app/src/github_issues/issues.rs` | GitHub's `Issue` for the display: the mentions found in the texts (D5), the sets of each issue, the reference `#123`, the project from `owner/name`. |
| `app/src/github_issues/worker.rs` | `github_issues` worker thread: the searches and rounds of D4. |
| `app/src/components/github_issues/mod.rs` | `GithubIssues` component: options, counter and indicator, the "GitHub issues" tab, notifications, clicks (D3). |
| `app/src/components/mod.rs` | `REGISTRY` entry after GitHub (D8); `Response::sign_in` (D3); `switch_tab` visits the tabs in turn (D7). |
| `app/src/components/github/mod.rs` | `GLYPH` public, GitHub issues' icon (D8). |
| `app/src/island.rs` | Handles `Response::sign_in` (D3). |
| `app/src/settings/store.rs` | Its test of CMP AC9 lists GitHub issues among the components disabled on first launch. |
| `app/src/main.rs` | `mod github_issues;`. |
| `app/src/fixed_data/answers.rs` | The GitHub issues of the fixed data set (see "Measurement"). |
| `scripts/measure.ps1` | `github_issues` among the components with a periodic check (120 s at rest). |
| `app/examples/github_probe.rs` | T1 checks. |
| `specs/SKL_skeleton/design.md` | The `--measure-tabs` cycle (D7). |
| `specs/GHB_github/design.md` | The shared accounts (D1, D2). |

## Component (`components/github_issues`)

- Descriptor: id `github_issues`, name "GitHub issues", disabled by default, options `notify` ("Notify", default on), then ISS's three sets (ISS design D4), no accounts of its own (`accounts: false`).
- Collapsed: its indicator (ISS design D3), dimmed when an account has a problem or stale data. With none of the three sets checked, no indicator, no tab, and the worker runs no search (ISS AC19).
- Tab: `tab_title()` "GitHub issues", followed by the counter when it is not 0; `tab_size(max)` the board's size bounded by `max`; `draw_tab` the board of ISS's `content`; `on_tab_closed()` releases the board's text layouts.
- Click on an issue → GitHub's `open_link` with its `url`; on a sign-in row → `Response::sign_in` (D3).
- With no account under GitHub, the board holds one error row "Sign in to see your issues" with no account (spec "Accounts").
- Each round: the issues of every account, their previous columns compared by ISS's `entered`; a notification with the column's name as title, the repository's name as note, `#123 title` (and "and N more") as text, sent only when "Notify" is checked (ISS AC14, AC17). A failed round keeps the last issues (ISS AC22).
- `on_disable`: nothing to delete: the accounts stay GitHub's (spec AC7).

## Settings

- `github_issues=0|1`, `github_issues.notify`, `github_issues.issues_mine`, `github_issues.issues_commented`, `github_issues.issues_mentioned` (`0|1`, default 1). Disabled on first launch (CMP AC9).

## Measurement

The fixed data set (GHB design "Measurement") gets issues for its account `someone`, answered only to the issue searches of D4 (`is:issue is:open` without `repo:`), so that GitHub's own answers and its 7 new items are unchanged: 110 in "Reply expected" (one in two through `mentions:someone`, with a mention in the body; the others through `commenter:someone`), 12 in "Assigned to you" (`assignee:someone`, no comment) and 12 in "Waiting" (`commenter:someone`, the user's comment last), over several repositories, with titles longer than their row. Without `-Components`, `scripts/measure.ps1` measures every component of `REGISTRY`, GitHub issues included. The memory share is measured during the implementation, as the difference between `-Components clock,github,github_issues` and `-Components clock,github`, and written in the spec with the user's approval.

## System APIs

Those of GHB and ISS. No new `windows` feature.

## Texts

- "GitHub issues"
- "Notify"

## Budget impact

- At rest, enabled with the three sets checked: one sleeping thread, per account the facts of its issues (about 300 bytes each plus their comments' authors and times, no text kept), the counter's text layout, no timer. The accounts and their tokens are GitHub's, held once (D1).
- Per round (every 60 s): per account, up to four searches and the timelines of the changed issues, with their texts, read and dropped in the round. Each search and each timeline query costs 1 rate limit point (T1).
- "GitHub issues" tab shown: a KBN board of one lane of three columns, released when the tab closes (KBN "Cost").
- Disabled: nothing (CMP AC10).
- No new crate, no new `windows` feature, no new build tool.
