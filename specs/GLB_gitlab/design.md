# GLB — GitLab component: design

## Decisions

- **D1 — GraphQL API, `read_api` scope, on every instance**. Merge requests are read through GitLab's GraphQL API (`POST <base>/api/graphql`, <https://docs.gitlab.com/api/graphql/>), which gives the reviewers, the approvers, the approval state, the discussions and their resolution as fields, and lets one light query per group tell what changed (D3). `read_api` grants "read access to the API" (<https://docs.gitlab.com/security/tokens/access_token_scopes/>); Notch changes nothing on GitLab.
- **D2 — Three ways in, one access token**. Every request carries `Authorization: Bearer <token>`:
  - GitLab.com: authorization code flow with PKCE, with the application registered by the author (non-confidential, no secret: <https://docs.gitlab.com/api/oauth2/>, "Authorization code with PKCE");
  - self-managed, application ID: the same flow, with the application created by the instance's administrator;
  - self-managed, personal access token: the token pasted by the user, used as is; no refresh.
- **D3 — Incremental checks**. Every round lists every open merge request of the account's groups with its light fields (D5 without the notes, plus the change signals `updatedAt`, `diffHeadSha`, `userNotesCount`, `resolvableDiscussionsCount`, `resolvedDiscussionsCount`). Its last 100 notes are read only for a merge request that is new or whose change signals differ from the previous round; a merge request no longer listed was merged or closed and leaves the board. `updatedAt` alone is not enough: on GitLab.com, a commit push did not always change it, and an approval or a thread resolution never did (T1); the approval state and the reviewers come with the light fields. Changed in T1: the first design asked only for the merge requests updated since the previous round (`updatedAfter`) and read everything again every 30 minutes.
- **D12 — Too old an instance is told by GitLab's own answer**. The GraphQL reference gives no "Introduced in" version for any field Notch uses (T1): no oldest version can be computed from it. When GitLab refuses Notch's query because a field does not exist, the instance is too old (spec AC4); the message names `MIN_VERSION`, the oldest GitLab version on which Notch was checked (19.7 on GitLab.com in T1; lowered when an older self-managed instance is checked and works). An older instance that has every field is not refused.
- **D4 — The board's rules are pure functions** of the merge request facts (D5) and the account's username: `columns.rs`, without window, network or measurement, with the unit tests of spec AC7 to AC13, AC20 and AC21; the test of AC15 is the kanban board's since spec KBN.
- **D5 — Facts kept per merge request**: id, project path and name, iid, title, web URL, author (username, name), created and updated times, draft, approved, approvers, reviewers; from its last 100 notes: the user's last comment, the last commit push (system note "added N commit"), the user's last action (the later of the two), the feedback since that action (count, authors, latest time). On a merge request with more than 100 notes, older ones are not seen. The notes themselves are not kept.
- **D6 — Own module `gitlab`**, self-contained like `google` (no `crate::` import besides the shared `oauth`, `credentials` and `storage`). `app/examples/gitlab_probe.rs` includes its HTTP client (`src/gitlab/http.rs`) with those shared modules, and makes its own requests for the checks of T1. Its HTTP client is its own: hosts are any instance's. The loopback sign-in, PKCE and base64url helpers of `google/auth.rs` move to `app/src/oauth.rs`, shared by both modules, with their tests; Gmail and Google Calendar behave as before.
- **D7 — GitLab.com application ID, encrypted with SOPS** as Google's (GML design D6): `secrets/gitlab.enc.env` holds `NOTCH_GITLAB_CLIENT_ID`, decrypted by `build.rs` into `cargo:rustc-env` and read with `option_env!`; without it, the build warns and only the GitLab.com sign-in fails. Continuous integration decrypts it with the same `SOPS_AGE_KEY` (spec "Impact on existing specs", REL).
- **D8 — Fixed redirect port**: `http://127.0.0.1:7180/callback`, the redirect URI of the GitLab.com application and the one the panel shows for an administrator's application. GitLab compares redirect URIs exactly, and its own CLI registers a fixed port too (<https://docs.gitlab.com/cli/authentication/>: `http://localhost:7171/auth/redirect`). If T1 shows that GitLab accepts any loopback port, the port is chosen by Windows instead, as for Google, and the panel shows the URI without port. A port already in use: the panel says so.
- **D9 — Tabs in the island** (SKL "Tabs"): the island owns the tab state (shown tab, reset to Home at every collapse) and draws the header row; a component with a tab gives its title, its size and draws its content. The surface grows to the tab's size only while the tab is shown and goes back to its normal size when the island collapses (P2).
- **D10 — Icon**: the "Code" glyph `U+E943` of Segoe Fluent Icons, also in Segoe MDL2 Assets, the fallback of `components/list.rs`; no GitLab logo, which is GitLab's trademark. Microsoft's list (<https://learn.microsoft.com/en-us/windows/apps/design/style/segoe-fluent-icons-font>) has no branch, merge or pull request glyph (T6).
- **D11 — Order**: GitLab comes last in `REGISTRY`, after Google Calendar.

## Risks checked first (task T1)

Not settled by any official source; checked with `app/examples/gitlab_probe.rs` on GitLab.com and on a self-managed instance, before any other task. If one fails, implementation stops and the design comes back for a decision.

- **GraphQL fields**: the exact names and shapes of the fields of "Queries", and the oldest GitLab version that has them all, from their "Introduced in" notes in the GraphQL reference (<https://docs.gitlab.com/api/graphql/reference/>). The reference has none for them: D12.
- **Groups**: what `currentUser.groups` returns (subgroups included or not, every membership level), and whether `Group.mergeRequests(includeSubgroups: true)` makes the queries of subgroups redundant (then only the top-most groups are queried).
- **Query cost**: the complexity of a page of merge requests with 100 notes each, read with `queryComplexity { score limit }`; it sets the page size of the first round.
- **`updatedAt`**: whether a comment, a commit push, an approval, a review request and a thread resolution each change it (D3).
- **Loopback redirect**: whether GitLab accepts a port other than the registered one (D8). No Windows Defender Firewall prompt may appear (P6).
- **Unknown application ID**: GitLab shows an invalid client on its own page, without coming back to Notch. Before opening the browser, Notch sends the token endpoint a code exchange with the application ID and a dummy code: `invalid_client` means the ID is unknown (spec AC3), `invalid_grant` that it exists. The probe checks both answers.
- **Personal access token**: what `GET <base>/api/v4/personal_access_tokens/self` returns for a token with and without `read_api` (scopes, expiry), and the token page URL with its name and scope filled in (`/-/user_settings/personal_access_tokens?name=Notch&scopes=read_api`).
- **Refresh token rotation**: whether a refresh returns a new refresh token (then saved at once, see "Kept sign-ins").

## Modules

| File | Role |
| --- | --- |
| `app/src/oauth.rs` | Moved from `google/auth.rs`: PKCE verifier and challenge (`BCryptGenRandom`, `BCryptHash`), base64url, the loopback listener that receives the code and answers the "you can close this page" page, query parameters. Self-contained; included by `google`, `gitlab` and their probes. |
| `app/src/credentials.rs` | Moved from `google/store.rs`: kept sign-ins encrypted with `CryptProtectData` in the Credential Manager (`CredWriteW` / `CredEnumerateW` / `CredDeleteW`), under a prefix given by the caller. Shared by `google` and `gitlab`. |
| `app/src/google/auth.rs`, `app/src/google/store.rs` | Use `oauth` and `credentials`; no behavior change. |
| `app/src/gitlab/mod.rs` | `MIN_VERSION`, `REDIRECT_URI`, `CLIENT_ID` (`option_env!`); `normalize_address`; `token_page(base)`; `open_link`: opens an `https://` link only when its host is the host of a signed-in account. |
| `app/src/http.rs` | WinHTTP client for any `https://` host, one connection per host; `get`, `post_json`, `post_form`. First `src/gitlab/http.rs`, shared with GitHub since spec GHB (design D6). |
| `app/src/gitlab/auth.rs` | Instance checks, application ID check, browser sign-in, code exchange, token refresh, personal access token check. |
| `app/src/gitlab/store.rs` | Kept sign-ins, one per account, through `credentials`: the four-line blob (way, base, application ID, secret). |
| `app/src/gitlab/graphql.rs` | The queries, their variables, the parsing of their answers. |
| `app/src/gitlab/facts.rs` | The facts of D5 drawn from a merge request's notes: last comment and last action of the user, last push, the others' comments; the feedback rule. |
| `app/src/gitlab/worker.rs` | `gitlab` worker thread: every account's tokens and rounds. |
| `app/src/components/gitlab/mod.rs` | `Gitlab` component: counter, tab, notifications, accounts, options. |
| `app/src/components/gitlab/columns.rs` | The rules of spec "Columns", the counter, the notification diff (D4), the order within a project. |
| `app/src/components/gitlab/board.rs` | GitLab's input for the kanban board (spec KBN): lane titles, column names, empty text, merge request rows, Copy text, error rows. Since spec KBN, the layout and drawing are the board's. |
| `app/src/components/mod.rs` | `REGISTRY` entry (D11); the tab methods of `Component`; text and list options of `Descriptor` (see "Settings"). |
| `app/src/island.rs` | Tab state, header row, surface size per tab (D9, SKL design "Tabs"). |
| `app/src/settings/panel.rs` | "Add account" prompt of GitLab, its error line, text option, project list (in `src/settings/window.rs` until issue #44). |
| `app/src/settings/store.rs` | Text values (`gitlab.review_command`, `gitlab.ignored`). |
| `app/src/main.rs` | `mod credentials; mod gitlab; mod oauth;`. |
| `app/build.rs` | Also decrypts `secrets/gitlab.enc.env` (D7). |
| `secrets/gitlab.enc.env` | `NOTCH_GITLAB_CLIENT_ID`, encrypted (D7). |
| `app/examples/gitlab_probe.rs` | T1 checks. |
| `app/examples/gmail_probe.rs`, `app/examples/google_calendar_probe.rs` | Also include `app/src/oauth.rs`. |
| `docs/maintainer/gitlab-registration.md` | Registration of the GitLab.com application, done once by the author. |

## Adding an account (`auth.rs`)

"Add account" passes what the user entered to the worker, which starts a short-lived sign-in thread with its own `http::Client`, as Gmail's (GML design "Sign-in"); the worker alone writes the kept sign-ins.

1. `normalize_address`: trims, adds `https://` when no scheme is given, refuses any other scheme, drops a trailing `/`; a path is kept, for an instance under a sub-path. Unit tests.
2. `GET <base>/.well-known/openid-configuration` (GitLab is an OpenID Connect provider: <https://docs.gitlab.com/integration/openid_connect_provider/>). No answer, an HTTP error, a body without `authorization_endpoint` and `token_endpoint`, or endpoints that are not `https://` links of the instance's `issuer`, its own address (same host and port, under its path: the sign-in page is opened in the default browser) → `NotGitLab` (spec AC5). An `issuer` other than `base` → `OtherAddress(issuer)` (spec AC39): GitLab names its endpoints after its own address, so an account kept under another address could neither sign in nor open its merge requests' links.
3. By way:
   - **Browser sign-in** (GitLab.com, or an application ID): the application ID check of T1 → `UnknownApplication` (spec AC3); the listener on port 7180 (D8) → `PortInUse`; the authorization URL opens in the default browser (`response_type=code`, the application ID, `REDIRECT_URI`, `scope=read_api`, PKCE `S256`, a random `state`); the listener accepts one request whose `state` matches, answers the page saying the user can close it, gives up after 5 minutes; `error=access_denied` → nothing changes; the code is exchanged at `token_endpoint`, without secret.
   - **Personal access token**: `GET <base>/api/v4/personal_access_tokens/self`; HTTP 401, or `read_api` (or `api`) missing from `scopes` → `BadToken` (spec AC34).
4. GraphQL `{ currentUser { username } }`, then the light query of one group page (see "Queries") with `first: 1`. A GraphQL error naming a field that does not exist → `TooOld` (spec AC4, D12). The account is `username@host`, `host` being the address without its scheme (path kept).
5. The worker saves the kept sign-in and lists the account; the same `username@host` overwrites its credential (spec AC26).

The failures go back to the component, which shows their text on the prompt's error line: "No GitLab instance answers at this address", "This GitLab instance's address is `<issuer>`: use it instead", "This GitLab instance does not know this application ID", "This token is not valid or lacks the read_api scope", "This GitLab instance is too old for Notch: GitLab <MIN_VERSION> or later is needed", "Another application uses port 7180: close it, then try again", "Notch was not allowed on GitLab's page", "No answer from the browser: try again", "Something went wrong: try again".

## Kept sign-ins (`store.rs`)

- One generic credential per account: target `Notch/GitLab/<username>@<host>` (`NotchDev/GitLab/…` in a debug build, SKL "Debug builds kept apart"), `CRED_TYPE_GENERIC`, `CRED_PERSIST_LOCAL_MACHINE`; blob: the `CryptProtectData` output of four lines: the way (`oauth` or `token`), the base address, the application ID (empty for a token), the refresh token or the personal access token (GML design D2 for the reasons). The panel never reads the token back (spec AC37).
- A refresh that returns a new refresh token rewrites the credential before the access token is used.
- `load_all` (`CredEnumerateW` on `Notch/GitLab/*`, sorted), `delete` ("Remove"), `delete_all` (component disabled, spec "Disabled"), as Gmail.

## Worker thread (`worker.rs`)

- Same structure as `google::worker`: started with the component, stopped when it is dropped, `recv_timeout(60 s)` between rounds; `CheckNow` on creation, on `SystemEvent::Resumed`, when an account is added and when the internet connection comes back (`NetworkInformation::NetworkStatusChanged`).
- Per account: what its credential holds, the access token and its expiry, the username, its groups, the facts and change signals of every open merge request, and whether its first round is over.
- Commands: `CheckNow`, `AddAccount(entry)`, `SignIn(account)`, `Remove(account)`, `Forget`, `SignedIn(result)`, `Ignored(Vec<path>)`.
- A round posts `Round { accounts: Vec<(account, Result<Vec<Facts>, Problem>)>, first: Vec<account> }`, where `first` names the accounts whose first round has just ended (no notification for them, spec AC21). `Problem`: `NeedsSignIn` (refresh refused, HTTP 401 after a refresh), `TokenExpired` (HTTP 401 with a personal access token), `Unavailable` (network, 429, 5xx, a GraphQL error).
- `Accounts(Vec<account>)` is posted at start and at every change of the list, as Gmail.
- When the worker stops (`Forget`, or the component dropped) while a browser sign-in waits on port 7180, it sets the sign-in's cancel flag and connects to the port (`oauth::wake`): the listener ends at once and frees the port, so that enabling the component again can sign in.

## Queries (`graphql.rs`)

Field names checked on GitLab.com in T1.

1. Groups, at the first round and every 10 rounds: `currentUser { username groups(first: 100, after: $after) { nodes { fullPath parent { fullPath } } pageInfo { hasNextPage endCursor } } }`, every page; it lists subgroups too (T1). Only the groups whose parent is not in the list are queried: `includeSubgroups: true` returns the merge requests of their subgroups (T1).
2. Light query, per group, every round: `group(fullPath: $path) { mergeRequests(state: opened, includeSubgroups: true, first: 100, after: $after) { nodes { …Light } pageInfo { hasNextPage endCursor } } }`, every page.
3. `…Light`: `id iid title webUrl draft createdAt updatedAt diffHeadSha userNotesCount resolvableDiscussionsCount resolvedDiscussionsCount approved author { username name } project { fullPath name } approvedBy { nodes { username name } } reviewers { nodes { username name } }`.
4. Notes, for the new and changed merge requests (D3), several per query with aliases: `m0: project(fullPath: $p0) { mergeRequest(iid: $i0) { notes(last: 100) { nodes { system body createdAt author { username name } discussion { id resolvable resolved } } } } } m1: …`, 10 per query. The maximum complexity, and the way it is counted, vary from one instance to another: 20 merge requests with their notes cost 70 of 250 on GitLab.com (T1), but 390 of 300 on a self-managed instance, which refused the query and so failed every round. When GitLab answers that a notes query "exceeds max complexity", the batch is split in two halves and each is queried again, down to one merge request; one merge request still refused fails the round.
5. Merge requests of ignored projects are dropped after the light query, so that their notes are never read; merged and closed ones leave the board.
6. A notes query may answer in part (GraphQL `errors` beside `data`): the merge requests whose notes came back are kept. One whose notes are missing keeps its previous summary and the signals it was read at, so that its notes are read again at the next round; a new one without notes waits for the next round. The other queries fail the round on any error, so that no merge request leaves the board and comes back as new.

HTTP 401 with an OAuth token → one refresh, then `NeedsSignIn`; with a personal access token → `TokenExpired`. JSON read with `Windows.Data.Json`, as the other components.

## Board rules (`columns.rs`, D4)

- `column(facts, me) -> Option<Column>`, in this order: someone else's draft, or one the user approves (`approvedBy` holds the user) → none (spec AC11); the user's own: feedback since the user's last action, in an unresolved thread, a plain comment (not in a resolvable discussion) of a current approver left out → `Feedback`, else not draft and approved → `Ready`, else `Waiting`; someone else's: no comment of the user → `ToReview`, a push after the user's last comment → `Updated`, else `WaitingForAuthor`.
- `count(board)`: the merge requests in `Feedback`, `Updated` and `ToReview`; `99+` above 99 (spec AC12, AC13).
- `actions(board)` keeps, after each round, the (account, id, column) of every merge request in an action column; `entered(previous, board, first)`: the merge requests in an action column where they were not at the previous round (spec "Notifications", AC19), most recent first, none for the accounts in `first` (spec AC21). One notification per round for the whole component: the first of them, with "and N more" (spec AC20). The most recent is the one whose latest feedback ("Feedback to address"), latest push ("Updated since your feedback") or `updatedAt` ("To review") is the latest.
- `ordered(board, column)`: the merge requests of a column in the order of spec "GitLab tab" within a project (oldest first, the most recent feedback first in "Feedback to address"). Grouping by project and the cap of 10 rows (spec AC15) are the kanban board's since spec KBN (KBN design D2).

## Component (`components/gitlab`)

- Descriptor: id `gitlab`, name "GitLab", disabled by default, option `notify` (checkbox, default on), text option `review_command`, project list, `accounts: true`.
- Collapsed: icon and counter on the right, laid out as the mail counters (spec MBX); dimmed when an account has a problem.
- Notification: title the column's name, note the project's name, text `!iid title` (and "and N more"); click → `gitlab::open_link(url)`. Not sent when `notify` is off.
- Click on a merge request → `open_link`; on Copy → clipboard (`OpenClipboard` with the island's window as owner, `EmptyClipboard`, `SetClipboardData(CF_UNICODETEXT)` with a `GlobalAlloc` block, `CloseClipboard`), the button shows "Copied" for 1.5 s with the component's timer, killed when it fires and when the component is dropped (CMP AC10); on a "Sign in" row → `Command::SignIn(account)`, or "Add account" with no account; on a "token has expired" row → opens the settings panel on GitLab's "Add account" prompt, filled with the account's address and "Personal access token" chosen.
- Options: `on_option` for `notify`; the review command and the ignored projects are read when the component is created and when they change; unchecking a project drops its merge requests at once (spec AC23) and tells the worker (`Ignored`), checking it again asks the worker for a full round.
- `on_disable`: deletes every kept sign-in at once, then `Command::Forget` (as Gmail, spec GML design "Kept sign-ins"), so that enabling GitLab again during a round finds none (spec AC31).
- A removed account's merge requests leave the board as soon as the worker lists the accounts again (CMP AC19).

## Tabs (`island.rs`, `components/mod.rs`, D9)

Specified for the island in `specs/SKL_skeleton/design.md`, section "Tabs". For GitLab:

- `tab_title()`: "GitLab", followed by the counter when it is not 0.
- `tab_size(max)`: the board's size (see "GitLab tab"), bounded by `max`, the monitor's work area less 16 DIP on each side (SKL AC41).
- `on_tab_closed()`: releases the board's text layouts.

## GitLab tab (`board.rs`)

Drawn by the kanban board (KBN design), since spec KBN; its sizes and layout moved there unchanged.

- Input: the two lanes of `Column::MINE` and `Column::OTHERS`, each column's merge requests in `columns::ordered` order; the sign-in and token rows of spec "Errors", one per account in error, as the board's error rows.
- Text layouts are created when the tab is shown and released by `on_tab_closed`: at rest, the component keeps only the facts and the counter's layout.

## Settings

- `gitlab=0|1`, `gitlab.notify=0|1` (default 1), `gitlab.review_command=<text>` (default empty), `gitlab.ignored=<path>,<path>` (default empty; GitLab project paths hold no comma). Disabled on first launch (CMP AC9).
- `Descriptor` gets `extras: Extras`: `texts: &'static [TextDescriptor]` (key, label) and `items: Option<&'static str>` (the label of a list of items with a checkbox each: GitLab's "Projects"). The panel is 300 DIP wide instead of 280, for the prompt's controls. `settings::store` reads and writes text values as the raw string after `=`; `Components` keeps them like the option states, including while the component is disabled.
- GitLab's "Add account" prompt, in the panel in place of the button:
  - an edit control filled with `https://gitlab.com` and a "Next" button (the panel's default button while the prompt is shown);
  - for `https://gitlab.com`, "Next" starts the browser sign-in;
  - for another address, two radio buttons, "Application ID" and "Personal access token". "Application ID" shows a read-only multi-line text: "Ask your GitLab administrator to create an application: name Notch, redirect URI `http://127.0.0.1:7180/callback`, Confidential unchecked, scope read_api", then an edit control and a "Sign in" button (spec AC36). "Personal access token" shows a "Create a token" link button (opens `token_page(base)`), "Paste a token with the read_api scope:", a password edit control (`ES_PASSWORD`) and an "Add" button;
  - a line below shows "Continue in your browser" or "Checking the token…" while the worker works, then the failure text, in the panel's text color; a success hides the prompt and lists the account (CMP AC18). Enter runs the shown step's button.
- "Review command": a label and an edit control; the value is saved when the control loses the focus or the panel closes (`EN_KILLFOCUS`).
- "Projects": a list view with checkboxes (`LVS_EX_CHECKBOXES`), 8 rows high, sorted by path; a change of a checkbox (`LVN_ITEMCHANGED`) ignores or shows the project at once.
- Since issue #44, the panel is drawn in the island (spec CMP, design "Settings in the island"): its edit controls are drawn text fields, its list view a list of checkbox rows, its buttons and radio buttons drawn too; what they do is unchanged.
- The panel's "Add account" button asks the component, which answers with the prompt to open (`Component::take_prompt`), as do checking "GitLab" with no kept account and the tab's sign-in and "token has expired" rows.
- Until issue #44, the window received the component's projects and the result of a prompt as it received the accounts (`set_accounts`): `set_items`, `set_add_result`; the island opened the prompt with `open_add_account(index, address, token)` from a message posted to itself, once its state was no longer borrowed.
- Since issue #44, the panel reads the projects and the results at each layout and lists every project, with no 8-row limit; the island opens the prompt at once with `Panel::open_prompt(index, address, token)`, without a posted message (spec CMP, design "Settings in the island", D3 and "Messages").

## System APIs

- WinHTTP, `Windows.Data.Json`, `NetworkInformation`, Credential Manager and DPAPI, `BCryptGenRandom`, `BCryptHash`, `ShellExecuteW`, as Gmail.
- Clipboard: `OpenClipboard`, `EmptyClipboard`, `SetClipboardData`, `CloseClipboard`, `GlobalAlloc`, `GlobalLock`, `GlobalUnlock`: new `windows` features `Win32_System_DataExchange`, `Win32_System_Memory`; `CF_UNICODETEXT` (13) is defined in the component rather than adding `Win32_System_Ole` for one constant.
- List view (`WC_LISTVIEW`, `LVM_SETEXTENDEDLISTVIEWSTYLE`, `LVN_ITEMCHANGED`) and radio buttons: `Win32_UI_Controls`, already a feature. No `InitCommonControlsEx`: the manifest's Common Controls 6 dependency (spec CMP) registers the list view class.

## Registration (`docs/maintainer/gitlab-registration.md`)

Done once by the author on GitLab.com (<https://docs.gitlab.com/integration/oauth_provider/>): in the user settings, Applications, add "Notch" with the redirect URI `http://127.0.0.1:7180/callback`, **Confidential** unchecked, scope `read_api`; encrypt its application ID into `secrets/gitlab.enc.env` (D7).

## Budget impact

- At rest, enabled: one sleeping thread, one WinHTTP session, per account an access token and the facts of its open merge requests (about 1 KB each: 100 merge requests, about 100 KB), the counter's text layout, no timer.
- Per round (every 60 s): per account, one light GraphQL request per group page (about 1 KB per merge request), plus one notes request per 10 changed merge requests, more when the instance finds a batch too complex (some tens of KB). Measured in the verification of spec AC29.
- GitLab tab shown: a larger bitmap (964 × up to about 900 DIP: 3.5 MB at 100 %, 7.8 MB at 150 %) and its text layouts, released when the island collapses. AC29 measures at rest; the expanding and collapsing budget (`--measure-toggle`) is measured on the main tab, as before.
- Disabled: nothing (spec AC30).
- No new crate. New `windows` features: `Win32_System_DataExchange`, `Win32_System_Memory`. No new build tool: SOPS is already used (GML design D6).
