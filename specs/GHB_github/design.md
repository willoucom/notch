# GHB — GitHub component: design

## Decisions

- **D1 — OAuth App with the `repo` scope, not a GitHub App**. GitHub offers two kinds of application that can sign in a user from a desktop:
  - an **OAuth App** works on every repository the user can read, including the private repositories of their organizations, as soon as the user accepts; an organization that restricts OAuth Apps asks its owner to approve Notch once, as a Microsoft 365 organization may (spec OTK). But reading private repositories needs the `repo` scope, which also allows writing: GitHub has no read-only scope for them (<https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/scopes-for-oauth-apps>);
  - a **GitHub App** can be limited to reading (Issues, Pull requests, Metadata), but its user token only reaches the repositories where the app is installed: the user, or every organization's owner, has to install it on GitHub first (<https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/authenticating-with-a-github-app-on-behalf-of-a-user>). That is a step outside the settings panel, which P6 forbids.

  Notch uses an OAuth App with the scopes `repo` and `read:org` (`read:org`: the user's teams, for the review requests made to a team, D5). Spec AC28 is held by the code: the only requests Notch sends are the GraphQL queries of "Queries", the device flow of "Adding an account" and `GET /repos/{owner}/{name}`; a unit test lists the request kinds of `github::http` and fails on any other method or path. The consent page GitHub shows names what the scopes allow; the registration (`docs/maintainer/github-registration.md`) explains why.
- **D2 — Device flow, expiring tokens** (<https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/authorizing-oauth-apps#device-flow>): no redirect, so no loopback port and no firewall prompt; no secret, the client ID alone. Notch's OAuth App issues expiring tokens, the only kind GitHub allows for apps registered from January 2027: an access token valid 8 hours and a refresh token valid 6 months without use (T1). The refresh needs no client secret for a token of the device flow, and returns a new refresh token while the old one and the old access token are refused at once (T1): the new refresh token is saved before the access token is used, as GitLab's (GLB design "Kept sign-ins"). A refused refresh is `NeedsSignIn`. Changed in T1: the first design expected tokens that never expire.
- **D3 — GraphQL API v4, search per role, timelines only for what changed**. Every round, per account, the search queries of "Queries" list the open items of each role with their light fields and `updatedAt`. The timeline of an item (its comments, reviews, commits, review requests and assignments) is read only when the item is new to the worker or its `updatedAt` changed since the previous round; an item no longer listed was closed or merged and leaves the list. Search answers are indexed by GitHub a few seconds after a change: the 60-second round absorbs it (checked in T1).
- **D4 — "New" is computed, not stored** (spec "New items"). For each item: `trigger` = the latest of the events of someone other than the user that make it new (spec), `action` = the latest action of the user (comment, review, commit pushed, and the creation of an item the user opened), `baseline` = when the account was added (kept with its sign-in, D7). An item of "Mine" or "Review requested" is new when `trigger > max(action, baseline)`. An issue only in watched repositories is new when it was created after `max(baseline, the time the repository was added)`, not by the user, the user has not acted on it and it was not opened from Notch. Pure functions of the facts (D5), in `news.rs`, with the unit tests of spec AC5 to AC12 and AC29.
- **D5 — Facts kept per item**: node id, kind (issue or pull request), repository `owner/name`, number, title, URL, author, created and updated times, roles (author, assignee, review requested, watched repository); from its last 50 timeline events: `trigger` and its kind ("opened", "N comments", "review requested", "reviewed"), the URL of its latest new comment, `action`. Events whose actor is the user (a self-assignment, a review the user requested from themselves) are actions, not triggers. A commit is the user's when its `author.user` or `committer.user` is the user. A review request made to a team counts for the user when the item is in the `review-requested:` search, whatever the team (T1 checks that this search includes team requests). On an item with more than 50 events since the user's last action, the oldest are not seen. The timeline itself is not kept.
- **D6 — Shared HTTP client**: `src/gitlab/http.rs` already talks to any `https://` host with one WinHTTP session and one connection per host. It moves to `app/src/http.rs`, used by `gitlab` and `github`, with no change for GitLab; its fixed-data hooks stay (SKL design D6). The session's user agent `Notch/0.1` meets GitHub's required `User-Agent` header. Same structure as `gitlab` otherwise: own module `github`, self-contained apart from the shared `http`, `credentials` and `storage`.
- **D7 — Kept sign-ins**: one generic credential per account through `credentials.rs`, target `Notch/GitHub/<login>` (`NotchDev/GitHub/…` in a debug build); blob: the `CryptProtectData` output of two lines: the refresh token and the baseline (Unix seconds, D4). The access token and its expiry are kept in memory only. Adding the same login again overwrites it and keeps no older baseline: the new sign-in starts afresh (spec AC3, AC12).
- **D8 — Client ID encrypted with SOPS** as the other services' (GLB design D7): `secrets/github.enc.env` holds `NOTCH_GITHUB_CLIENT_ID`, decrypted by `build.rs`, read with `option_env!`; without it, the build warns and only the GitHub sign-in fails, or fails when `NOTCH_REQUIRE_SIGN_INS` is `true` (spec REL).
- **D9 — A tab of its own, as GitLab's** (spec "GitHub tab"; SKL "Tabs", GLB design D9): the island owns the tab state and the header row; the component gives its title, its size and draws its content. The columns' rules are pure functions of the facts (`columns.rs`, D4). The surface grows to the tab's size only while the tab is shown. At most 3 columns of 10 rows of 3 texts, plus headers: about 100 texts in one frame, fewer than GitLab's board; the private memory software Direct2D keeps for them is given back when the tab is gone (SKL design, "Memory after the tab switches").
- **D10 — Icon**: a glyph of Segoe Fluent Icons also in Segoe MDL2 Assets, picked in T6 from Microsoft's list, other than GitLab's `U+E943`; no GitHub logo, which is GitHub's trademark.
- **D11 — Order**: GitHub comes last in `REGISTRY`, after GitLab.

## Risks checked first (task T1)

Not settled by any official source; checked with `app/examples/github_probe.rs` on github.com with the author's account and a test repository, before any other task. If one fails, implementation stops and the design comes back for a decision.

- **Device flow**: the device code request, the verification page, the `authorization_pending` and `slow_down` answers while polling, `access_denied`, `expired_token`; the scopes of the token returned (its `scope` field); its expiry and refresh (D2).
- **Searches**: `is:open author:<login>`, `assignee:<login>`, `review-requested:<login>` (includes the requests made to a team of the user?), and `is:issue is:open repo:a/b repo:c/d created:>=<time>`: how many `repo:` qualifiers one query accepts (GitHub caps a search at 256 characters and a few operators), which sets the batch size.
- **Search delay**: how long a new issue, a new comment and a review request take to show in the searches.
- **`updatedAt`**: whether a comment, a review, a commit push, a review request and an assignment each change it (D3). If one does not, the timeline is read again for every item at every round, and the cost is measured.
- **Commit pushed**: the time of the user's last push on a pull request: `PullRequestCommit.commit.pushedDate` was removed by GitHub; the candidates are `committedDate` (older than the push after a rebase) and the `HeadRefForcePushedEvent` events. The probe records what each gives after a push and after a force push.
- **Rate limit**: the points used by one round (`rateLimit { cost remaining }`), against the 5,000 points per hour of a user token.

## Modules

| File | Role |
| --- | --- |
| `app/src/http.rs` | Moved from `src/gitlab/http.rs` (D6), unchanged. |
| `app/src/gitlab/mod.rs`, `app/src/gitlab/auth.rs`, `app/src/gitlab/graphql.rs`, `app/src/gitlab/worker.rs`, `app/examples/gitlab_probe.rs` | Use `crate::http`; no behavior change. |
| `app/src/github/mod.rs` | `CLIENT_ID` (`option_env!`), `parse_repository` (`owner/name` or its github.com address), `open_link`: opens an `https://github.com/` link only. |
| `app/src/github/auth.rs` | Device flow: device code, opening the verification page, polling, `viewer { login }`; token refresh (D2). |
| `app/src/github/store.rs` | Kept sign-ins: the two-line blob of D7, rewritten at every refresh. |
| `app/src/github/accounts.rs` | The accounts and their tokens, once per process, shared with GitHub issues (spec GHI, design D1, D2). |
| `app/src/github/graphql.rs` | The queries of "Queries", their variables, the parsing of their answers into facts. |
| `app/src/github/news.rs` | The rules of D4: trigger, action, new or not, counter, the notification diff. |
| `app/src/github/worker.rs` | `github` worker thread: every account's rounds, the watched repositories, the opened issues. |
| `app/src/components/github/mod.rs` | `Github` component: counter, tab, notifications, accounts, options. |
| `app/src/components/github/columns.rs` | The rules of spec "GitHub tab": the column of each item, the order, the cap of 10 rows (D9). |
| `app/src/components/github/board.rs` | Tab layout and drawing; click targets (items, sign-in rows). |
| `app/src/components/mod.rs` | `REGISTRY` entry (D11); an editable list option in `Extras` (see "Settings"). |
| `app/src/settings/panel.rs` | GitHub's "Add account" prompt (code and Copy), the watched repositories field and list (in `src/settings/window.rs` until issue #44). |
| `app/src/settings/store.rs` | `github.repos`, `github.opened`. |
| `app/src/main.rs` | `mod github; mod http;`. |
| `app/build.rs` | Also decrypts `secrets/github.enc.env` (D8). |
| `secrets/github.enc.env` | `NOTCH_GITHUB_CLIENT_ID`, encrypted (D8). |
| `app/src/fixed_data/answers.rs` | GitHub's answers in the measurement's fixed data set (see "Measurement"). |
| `scripts/measure.ps1` | Enables GitHub with the other components measured. |
| `app/examples/github_probe.rs` | T1 checks. |
| `docs/maintainer/github-registration.md` | Registration of the OAuth App, done once by the author. |

## Adding an account (`auth.rs`)

"Add account" asks the worker, which starts a short-lived sign-in thread with its own `http::Client`, as GitLab's; the worker alone writes the kept sign-ins.

1. `POST https://github.com/login/device/code` with the client ID and `scope=repo read:org`: `device_code`, `user_code`, `verification_uri`, `expires_in`, `interval`.
2. The user code goes to the settings panel, which shows it with a **Copy** button; `verification_uri` opens in the default browser.
3. `POST https://github.com/login/oauth/access_token` every `interval` seconds (more after `slow_down`) until a token, `access_denied` (nothing changes), `expired_token` or the worker stops. The polling only lasts while the sign-in waits: no timer at rest (P2).
4. GraphQL `viewer { login }`; the account is the login. The worker saves the kept sign-in with the current time as baseline and lists the account.

Failures go to the prompt's error line: "Notch was not allowed on GitHub's page", "The code has expired: try again", "Something went wrong: try again".

## Worker thread (`worker.rs`)

- Same structure as `gitlab::worker`: started with the component, stopped when it is dropped, `recv_timeout(60 s)` between rounds; `CheckNow` on creation, on `SystemEvent::Resumed`, when an account is added and when the internet connection comes back.
- Per account: login, baseline, the facts and `updatedAt` of every tracked item, whether its first round is over. Its refresh token, access token and expiry (refreshed 5 minutes before it ends, or after an HTTP 401) are in `app/src/github/accounts.rs`, shared with GitHub issues (spec GHI, design D1): the worker adds, removes and forgets the accounts there, which tells GitHub issues' worker of each change (spec GHI, design D2).
- The watched repositories (`owner/name` and the time each was added) and the opened issues (D4) come from the component; each repository is queried with the first account, in the list order, that could read it at the last check.
- Commands: `CheckNow`, `AddAccount`, `Remove(login)`, `Forget`, `SignedIn(result)`, `Repositories(Vec<(repo, added)>)`, `AddRepository(text)`, `Opened(account, node id)`.
- `AddRepository`: `parse_repository`, then `GET https://api.github.com/repos/{owner}/{name}` with each account's token until one answers 200; none → refused (spec AC21).
- A round posts `Round { accounts: Vec<(login, Result<Vec<Facts>, Problem>)>, first: Vec<login>, unreadable: Vec<repo> }`; `first` names the accounts whose first round has just ended (no notification, spec AC19). `Problem`: `NeedsSignIn` (refresh refused, or HTTP 401 after a refresh), `Unavailable` (network, 5xx, 403 or 429 of the rate limit, a GraphQL error).

## Queries (`graphql.rs`)

Field names checked on github.com in T1.

1. Per account, three searches, every page: `search(type: ISSUE, query: "is:open author:<login>" | "is:open assignee:<login>" | "is:open is:pr review-requested:<login>", first: 100, after: $after) { nodes { …Light } pageInfo { hasNextPage endCursor } }`.
2. Watched repositories, per batch of 20 repositories read by the same account (20 `repo:` qualifiers, 370 characters, are accepted: T1): `"is:issue is:open repo:a/b repo:c/d"`, at most 100 issues per batch, the most recently updated (`sort:updated-desc`); the column shows 10 of them. An issue created before its repository's added time is shown but never new (D4).
3. `…Light`: `… on Issue { id number title url createdAt updatedAt author { login } repository { nameWithOwner } } … on PullRequest { (the same) }`.
4. Timelines, for the new and changed items, 20 per query with `nodes(ids: [...])`: on a pull request `timelineItems(last: 50, itemTypes: [ISSUE_COMMENT, PULL_REQUEST_REVIEW, PULL_REQUEST_COMMIT, HEAD_REF_FORCE_PUSHED_EVENT, REVIEW_REQUESTED_EVENT, ASSIGNED_EVENT])`, on an issue `[ISSUE_COMMENT, ASSIGNED_EVENT]` only (GitHub refuses the others on an issue: T1), with, per event, its time, its actor or author login and, for comments and reviews, its URL. A commit push is dated by the later of the commit's `committedDate` and the next `HeadRefForcePushedEvent` (T1).
5. Items found by several queries are merged into one, with every role (spec AC10).

JSON read with `Windows.Data.Json`, as the other components.

## Component (`components/github`)

- Descriptor: id `github`, name "GitHub", disabled by default, option `notify` (checkbox, default on), `accounts: true`, editable list "Watched repositories".
- Collapsed: icon and counter on the right, as the mail counters (spec MBX); dimmed when an account has a problem.
- Tab (D9): `tab_title()` "GitHub", followed by the counter when it is not 0; `tab_size(max)` the board's size bounded by `max`; `on_tab_closed()` releases the board's text layouts.
- `columns.rs`: `column(facts) -> Column` (`ReviewRequested` when the item has the review-requested role, else `Mine` for author or assignee, else `Watched`); `show(items, column)`: new items first by `trigger` descending, then the others by `updatedAt` descending, at most 10 with the number left out. Unit tests citing spec AC10 and AC15.
- Click on a row → `open_link` (the latest new comment's URL, else the item's) and, for an issue only in watched repositories, `Opened(account, id)`: the issue stops being new at once and `github.opened` is saved. Other items stay new (spec "New items").
- Notification: title the trigger's kind, note `owner/name`, text `#123 title` (and "and N more"); click as a row. Not sent when `notify` is off.
- `on_disable`: deletes every kept sign-in and `github.opened` at once, then `Command::Forget`, as GitLab; `github.repos` stays (spec AC27).

## Settings

- `github=0|1`, `github.notify=0|1` (default 1), `github.repos=<owner/name>@<added>,…` (GitHub names hold no `,` nor `@`), `github.opened=<login>:<node id>,…`, cut at every round to the issues still tracked. Disabled on first launch (CMP AC9).
- `Extras` gets `entries: Option<&'static str>`: the label of an editable list (a single-line edit control, an "Add" button, then one row per entry with a "Remove" button), for GitHub's "Watched repositories". The result of an addition comes back as the result of "Add account" does (`set_add_result`), its error on the line below the field: "No signed-in account can read this repository", "Type a repository as owner/name"; an unreadable repository is shown with "(unreadable)" after it.
- Since issue #44, the panel is drawn in the island (spec CMP, design "Settings in the island"): its edit control is a drawn text field and the results are read from the component at each layout, without `set_add_result`; what they do is unchanged.
- GitHub's "Add account" opens no prompt: below the button, while the sign-in waits, a line `"Code: <code>"` ("Asking GitHub for a code…" until GitHub gives it) with a "Copy" button (clipboard, as GLB), then the line "Type the code on GitHub's page in your browser, then accept"; they go when the account is listed (CMP AC18), and a failure text takes the last line's place.

## Measurement

The fixed data set (SKL design D6) gets one GitHub account, `octo`, whose token leads to the local server: `POST /graphql` answered by query kind (search per role, watched repositories, timelines) with items in the three columns, one of them over 10 rows, and 7 new items, so that the counter shows `7`. `scripts/measure.ps1` enables GitHub with the components already measured; spec AC25 is checked with `-IdleSeconds 120`.

## System APIs

- WinHTTP, `Windows.Data.Json`, `NetworkInformation`, Credential Manager and DPAPI, `ShellExecuteW`, clipboard: all already used (GML, GLB). No new `windows` feature.

## Texts

- "GitHub"
- "Notify"
- "Watched repositories"
- "Add"
- "Remove"
- `"Code: <code>"`
- "Asking GitHub for a code…"
- "Type the code on GitHub's page in your browser, then accept"
- "Copy"
- "Notch was not allowed on GitHub's page"
- "The code has expired: try again"
- "Something went wrong: try again"
- "No signed-in account can read this repository"
- "Type a repository as owner/name"
- "(unreadable)"
- "Sign in to see your GitHub activity"
- "opened"
- "1 comment"
- `"<n> comments"`
- "assigned"
- "review requested"
- "reviewed"
- `"and <n> more"`
- "Review requested"
- "Mine"
- "Nothing open"
- `"<n> more"`

## Budget impact

- At rest, enabled: one sleeping thread, the shared WinHTTP session, per account its token and the facts of its tracked items (about 300 bytes each: 200 items, about 60 KB), the counter's text layout, no timer.
- Per round (every 60 s): per account, three searches and one per batch of watched repositories (about 300 bytes per item), plus one timeline query per 20 changed items. Rate limit: a few points per round, about 300 per hour of the 5,000 a user token has (measured in T1).
- Signing in: one short-lived thread polling every 5 seconds, until the sign-in ends.
- GitHub tab shown: a larger bitmap (3 columns of 300 DIP: 964 DIP wide, up to about 600 DIP high) and about 100 text layouts, released when the island collapses (D9), as GitLab's tab.
- Disabled: nothing (spec AC26).
- No new crate, no new `windows` feature, no new build tool.
