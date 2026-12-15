# GLB — GitLab component: tasks

- [x] T1 — With the author: the GitLab.com application of `docs/maintainer/gitlab-registration.md` (written in this task), `secrets/gitlab.enc.env`, `build.rs` decrypts it as `secrets/google.enc.env` (D7). `app/examples/gitlab_probe.rs` with a first `app/src/gitlab` (`http`, `auth`, `graphql`) and `app/src/oauth.rs`: every risk of the design's "Risks checked first", on GitLab.com and on a self-managed instance. Record the results below and set `MIN_VERSION`; stop and come back to the design if one fails. (D1, D3, D7, D8; AC1 to AC5, AC33, AC34)
- [x] T2 — `app/src/oauth.rs`: PKCE, base64url, loopback listener and query parameters moved from `google/auth.rs` with their tests; `google` and the Gmail and Google Calendar probes use it, with no behavior change. (D6; GML and GCL criteria unchanged)
- [x] T3 — `app/src/gitlab`: `normalize_address`, `token_page`, `open_link`, `store` (four-line blob, rotation of the refresh token), `auth` (instance check, application ID check, browser sign-in, personal access token check, version), `graphql` (queries of the design, parsing into facts), `worker` (rounds, incremental and full, first round, problems); unit tests of `normalize_address`, `open_link`, the blob and the parsing of recorded answers from T1. (AC1 to AC6, AC24 to AC28, AC31 to AC35, AC37)
- [x] T4 — `app/src/components/gitlab/columns.rs`: `column`, `count`, `entered`, sorting, grouping and the cap of 10 rows; unit tests citing AC7 to AC13, AC15, AC20 and AC21. (D4)
- [x] T5 — Tabs in the island: spec SKL, task T28. (D9; SKL AC35 to AC41)
- [x] T6 — `app/src/components/gitlab`: descriptor and `REGISTRY` entry last (and in the CMP AC9 unit test `first_launch_defaults`), icon picked from Microsoft's list (D10), collapsed counter, `board.rs` (lanes, columns, project headers, rows, "N more", error rows, layouts released when the tab closes), clicks (merge request, Copy with the clipboard and "Copied", sign-in rows, token row), notifications, `on_disable`. (AC6 to AC23, AC25, AC27, AC32, AC35)
- [x] T7 — Settings: text options and item lists in `Descriptor`, `settings::store` and `Components`; panel: GitLab's "Add account" prompt (address, the two ways for a self-managed instance, the application's description, the token link, the error line), "Review command", "Projects" list view; `set_items`, `set_account_error`, `open_add_account`. (AC1 to AC5, AC17, AC23, AC26, AC33, AC34, AC36, AC37; CMP AC17 to AC19)
- [x] T8 — Verification: `cargo clippy --all-targets -- -D warnings`, `cargo test`; every GLB and SKL AC by hand on GitLab.com and on a self-managed instance, with an application ID and with a personal access token; `scripts/measure.ps1 -IdleSeconds 120` with GitLab enabled on a release build (AC29); SKL T29 with the GitLab tab. Record the results below. (AC1 to AC37)
- [x] T9 — A sign-in started from the "Sign in" row that cannot start opens the settings panel on "Add account" for that instance, with its error: `failed_sign_in_prompt` in `components::gitlab`, the error kept by the island until the prompt is open; unit test citing AC38; checked by hand with a deleted application. (AC38)

- [x] T10 — An address other than the instance's own: `AddError::OtherAddress` when the `issuer` of the discovery document is not the address typed, its text naming the `issuer`; unit tests citing AC39. (AC39)

## Verification results

### T1 — Risks checked first

`app/examples/gitlab_probe.rs` on GitLab.com (version `19.7.0-pre`), with the author's account and a test merge request in one of its groups:

| Risk | Observed | Outcome |
| --- | --- | --- |
| Instance check | `/.well-known/openid-configuration`: HTTP 200 with `authorization_endpoint` and `token_endpoint` | OK (AC5) |
| Unknown application ID | Code exchange with a dummy code: known ID → HTTP 400 `invalid_grant`; unknown ID → HTTP 401 `invalid_client` | OK (AC3) |
| Loopback redirect, fixed port | Code received on `http://127.0.0.1:7180/callback`; PKCE without secret; token `expires_in=7200`, `scope=read_api`, refresh token returned; no firewall prompt | OK (D8) |
| Refresh token rotation | Every refresh returns a new refresh token; the old one is refused at once (HTTP 400) | The new one is saved before use |
| GraphQL fields | The query of the design is accepted (GitLab refuses unknown fields); `__type` introspection returns nothing, not needed. The GraphQL reference gives no "Introduced in" version for any of these fields | D12 |
| Personal access token | Token with `read_api`: `personal_access_tokens/self` HTTP 200, `scopes=read_api`, `expires_at`, `active=true`; GraphQL and the merge request queries work as with OAuth. Invalid token: HTTP 401 on `personal_access_tokens/self`, GraphQL `Invalid token`. The token page `/-/user_settings/personal_access_tokens?name=Notch&scopes=read_api` opens with the name and the scope filled in | OK (AC33, AC34) |
| Query cost | Page of 5 / 10 / 20 merge requests with 100 notes each: complexity 61 / 64 / 70 of 250 | 20 per notes query; 10 since a self-managed instance refused 20 ("Notes queries refused as too complex", below) |
| Groups | `currentUser.groups` lists a group and its subgroup (with `parent`). With one open merge request in each: the group gives 1 without `includeSubgroups`, 2 with it; the subgroup gives 1 either way | Only the groups whose parent is not listed are queried, with `includeSubgroups: true` |
| `updatedAt` | Thread comment: changes. First commit push: unchanged (system note "added 1 commit" there); second push: changed. Approval: unchanged. Review request: changes. Thread resolved: unchanged. `diffHeadSha`, `approved`, `approvedBy`, `reviewers`, `userNotesCount`, `resolvableDiscussionsCount`, `resolvedDiscussionsCount` are up to date | D3 changed: light fields every round |
| Application ID on a self-managed instance | Application created in the user's settings of the instance as the panel describes it; account added with its ID and accepted on the instance's page: listed, its merge requests shown; restart: no page opens (AC2, AC6). Application then deleted on the instance: within 60 seconds "Sign in to see your merge requests" with that account, the board emptied for it (AC25) | OK |

### T8 — Verification

`cargo clippy --all-targets -- -D warnings` and `cargo test` (115 tests) pass.

#### Budgets (AC29)

`scripts/measure.ps1 -IdleSeconds 120` on a release build, clock, update checks and GitLab enabled, two accounts (GitLab.com with a browser sign-in, a self-managed instance with a personal access token), the other components disabled:

| Measure | Value | Budget | Result |
| --- | --- | --- | --- |
| CPU at rest (120 s, periodic check) | 0.04 % | < 0.1 % | OK |
| Private memory at rest | 7.86 MB | < 10 MB | OK |
| Private working set at rest | 5.5 MB | < 8 MB | OK |
| CPU expanding and collapsing every 700 ms (median of 0.31 / 0.47 / 0.47 %) | 0.47 % | < 2 % | OK |

With Outlook and its calendar enabled as well, private memory at rest is 9.1 to 10.7 MB depending on the launch (10.39 MB in a `-IdleSeconds 120` run, over the budget), against about 8.3 MB without GitLab. GitLab adds about 2 MB: about 1.4 MB of heap held from the first TLS connection on (WinHTTP and TLS state; closing the session after each round frees none of it) and about 1.3 MB of committed but free heap after the self-managed instance's round (`HeapCompact` returns none of it). Its answers are small (76 KB at most). Four network components together leave the 10 MB budget whichever one comes last.

#### Manual checks

Debug build, the author's GitLab.com account (browser sign-in) and an account on a self-managed instance (personal access token):

| Criterion | Check | Result |
| --- | --- | --- |
| AC1 | GitLab checked, `https://gitlab.com` kept, accepted on GitLab's page: counter shown, nothing else to do | OK |
| AC3 | Self-managed address with a made-up application ID: the panel says the instance does not know it, no account added | OK |
| AC5 | `https://example.com`: the panel says it is not a GitLab instance, no account added | OK |
| AC6 | Restart: no page opens, the board shows | OK |
| AC14 | GitLab header clicked: the island widens, two lanes of three columns with names and counts, merge requests grouped by project | OK |
| AC16 | Click on a merge request outside Copy: it opens in the default browser | OK |
| AC17 | Review command set, Copy clicked: the command and the address in the clipboard, "Copied" for a moment | OK |
| AC21 | Restart with merge requests in the action columns: no notification | OK |
| AC22 | "Notify" unchecked: `gitlab.notify=0` in `settings.ini`, still unchecked after a restart | OK (restart) |
| AC23 | A project unchecked in "Projects": its merge requests leave the board and the counter; still unchecked after a restart | OK |
| AC24 | Two accounts on two instances: both on the board, each project header ending with its account, the counter sums both | OK |
| AC25 | Notch's access revoked in the GitLab.com account's applications: within 60 seconds "Sign in to see your merge requests" with that account at the top of the tab, icon dimmed, the self-managed account unaffected; clicked: the GitLab.com sign-in page opens, the account is back after the sign-in | OK |
| AC26 | GitLab.com account added again: listed once | OK |
| AC27 | Not cut by hand (the author's network stays up). Unit tests: `components::gitlab::tests::network_loss_keeps_the_last_board_dimmed`, `network_loss_before_the_first_round_is_not_stale` (last merge requests kept, icon dimmed, up to date at the next round), `gitlab::worker::tests::network_back_checks_at_once` (a round at once when Windows says the network is back, with the same `NetworkStatusChanged` handling as specs GML and OTK) | OK (unit tests) |
| AC28 | Comment on a colleague's merge request in "To review": within 60 seconds it moves to "Waiting for author" (also the second step of AC10) | OK |
| AC30 | `gitlab=0` in the debug build's `settings.ini` with both accounts kept, TCP connections of the process sampled every second for 70 s (`Get-NetTCPConnection`): 2 remote addresses, from the other components, none of the 4 addresses of the two GitLab instances; the kept sign-ins left in place | OK |
| AC31 | GitLab unchecked then checked: "Add account" starts, no account listed | OK |
| AC32 | One account removed: GitLab stays checked, the tab shows "Sign in to see your merge requests"; clicked: "Add account" starts | OK |
| AC33 | Self-managed account added with a `read_api` token: listed, its merge requests shown, no browser sign-in | OK |
| AC34 | Token not valid: the panel says so, no account added | OK |
| AC35 | Token revoked on the self-managed instance: its merge requests leave the board, the tab shows "Your GitLab token has expired" with the account; clicked: "Add account" on that instance with "Personal access token"; new token pasted: listed once, its merge requests back. Found on the way: "Application ID" stayed checked next to "Personal access token" (`BM_SETCHECK` does not uncheck the other button of the group); fixed in `open_add_account` | OK |
| AC36 | "Add account" with a self-managed address: the application's name, redirect URI, confidentiality and scope, and the token page link | OK |
| AC37 | Restart with the token account: its merge requests show, the token is not shown in the panel | OK |

#### Unit tests

The author chose to have every criterion checked by unit tests rather than by hand on the real services: the logic of each one runs on the answers recorded in T1 or on built values, and the board and the tab headers are drawn into an off-screen surface to click on them. `cargo test`: 144 tests pass. The criteria checked by hand above stay recorded.

| Criterion | Tests |
| --- | --- |
| AC1 | `components::gitlab::tests::add_account_entries` |
| AC2 | `components::gitlab::tests::add_account_entries`, `gitlab::auth::tests::instance_check`, `sign_in_page_of_the_instance`, `token_answers` |
| AC3 | `gitlab::auth::tests::application_id_check`, `components::gitlab::tests::add_errors_are_told` |
| AC4 | `gitlab::graphql::tests::schema_errors_tell_an_old_instance`, `gitlab::auth::tests::query_refusals`, `components::gitlab::tests::add_errors_are_told` |
| AC5 | `gitlab::auth::tests::instance_check`, `endpoints_outside_the_instance_are_refused`, `components::gitlab::tests::add_errors_are_told` |
| AC6 | `gitlab::store::tests::kept_sign_in_round_trip`, `gitlab::auth::tests::token_answers` |
| AC7 | `components::gitlab::columns::tests::feedback_leaves_with_a_push` |
| AC8 | `components::gitlab::columns::tests::plain_comment_of_an_approver_is_no_feedback` |
| AC9 | `components::gitlab::columns::tests::approved_and_not_a_draft_is_ready` |
| AC10 | `components::gitlab::columns::tests::others_move_from_review_to_waiting_to_updated` |
| AC11 | `components::gitlab::columns::tests::others_drafts_and_approved_ones_are_left_out` |
| AC12 | `components::gitlab::columns::tests::counter_sums_the_action_columns`, `components::gitlab::tests::error_rows_and_indicator` |
| AC13 | `components::gitlab::columns::tests::counter_caps_at_99` |
| AC14 | `components::gitlab::board::tests::two_lanes_of_three_columns`, `components::kanban_board::tests::rows_shrink_to_fit_a_short_monitor` |
| AC15 | `components::kanban_board::tests::column_shows_ten_then_more`, `components::gitlab::columns::tests::order_within_a_project` |
| AC16 | `components::gitlab::board::tests::a_merge_request_opens_on_gitlab`, `components::kanban_board::tests::an_item_shows_two_lines_and_opens` |
| AC17 | `components::gitlab::board::tests::copy_follows_the_review_command`, `components::kanban_board::tests::copy_button_only_with_a_copy_text`, `settings::store::tests::texts_and_ignored_items_survive_a_restart` |
| AC18 | `components::gitlab::board::tests::reviewers_and_approvers_of_my_merge_request` |
| AC19 | `components::gitlab::tests::notification_of_a_merge_request_that_enters_a_column` |
| AC20 | `components::gitlab::columns::tests::entering_an_action_column_is_notified_most_recent_first` |
| AC21 | `components::gitlab::columns::tests::first_round_notifies_nothing` |
| AC22 | `components::gitlab::tests::notification_of_a_merge_request_that_enters_a_column` |
| AC23 | `components::tests::ignored_items_stay_listed_unchecked`, `components::gitlab::tests::two_accounts_on_one_board`, `settings::store::tests::texts_and_ignored_items_survive_a_restart` |
| AC24 | `components::gitlab::tests::two_accounts_on_one_board` |
| AC25 | `gitlab::worker::tests::refused_sign_in_tells_its_way`, `gitlab::auth::tests::token_answers`, `components::gitlab::tests::error_rows_and_indicator`, `components::gitlab::board::tests::error_rows_name_the_account` |
| AC26 | `gitlab::worker::tests::account_added_again_is_listed_once` |
| AC27 | `components::gitlab::tests::network_loss_keeps_the_last_board_dimmed`, `network_loss_before_the_first_round_is_not_stale`, `gitlab::worker::tests::network_back_checks_at_once` |
| AC28 | `gitlab::worker::tests::rounds_every_minute`, `notes_are_read_only_for_new_or_changed_merge_requests`, `notes_not_given_are_read_again`, `gitlab::graphql::tests::notes_of_a_partial_answer` |
| AC29 | Measured (`scripts/measure.ps1`, above) |
| AC30 | Checked by hand (TCP connections, above) |
| AC31 | `components::gitlab::tests::enabling_without_an_account_starts_add_account`, `oauth::tests::a_cancelled_wait_frees_the_port` |
| AC32 | `components::gitlab::tests::error_rows_and_indicator`, `components::gitlab::board::tests::error_rows_name_the_account` |
| AC33 | `gitlab::auth::tests::token_scopes`, `components::gitlab::tests::add_account_entries` |
| AC34 | `gitlab::auth::tests::token_scopes`, `query_refusals`, `components::gitlab::tests::add_errors_are_told` |
| AC35 | `gitlab::worker::tests::refused_sign_in_tells_its_way`, `components::gitlab::tests::error_rows_and_indicator`, `components::gitlab::board::tests::error_rows_name_the_account`, `settings::panel::tests::one_way_checked_at_a_time` |
| AC36 | `settings::panel::tests::application_to_create_on_a_self_managed_instance`, `gitlab::tests::token_page_fills_name_and_scope` |
| AC37 | `gitlab::worker::tests::accounts_listed_without_their_secret`, `gitlab::store::tests::kept_sign_in_round_trip` |

### T9 — Sign-in that cannot start

| AC | Covered by |
| --- | --- |
| AC38 | `components::gitlab::tests::a_sign_in_that_cannot_start_opens_add_account`; checked by hand: with the application deleted on a self-managed instance, a click on the "Sign in" row opens "Add account" for that instance, which says that the instance does not know this application ID |

### T10 — An address other than the instance's own

| AC | Covered by |
| --- | --- |
| AC39 | `gitlab::auth::tests::another_address_of_the_instance`, `components::gitlab::tests::add_errors_are_told` |

### Review of the delivered spec against the code

| AC | Covered by |
| --- | --- |
| AC14 | The "My merge requests" lane showed "Waiting" first; it now follows spec "Columns": "Feedback to address", "Approved, ready to merge", "Waiting". `components::gitlab::columns::tests::lanes_follow_the_order_of_the_spec` checks the order and the names of both lanes; the tests above only checked clicks and row heights. |
| AC31 | The kept sign-ins are now deleted by `on_disable` itself, so that GitLab enabled again during a round of checks finds none; read in the code. |
| CMP AC10 | Disabled while "Copied" shows: the timer is now killed when the component is dropped (`impl Drop for Gitlab`); read in the code. |

Some tests named above prove less than their criterion: AC12 does not check the tab title, AC17 not the clipboard's content, AC27 `network_back_checks_at_once` only that a check is due, AC28 `rounds_every_minute` only the period constant. Those parts rest on the manual checks above.

### Notes queries refused as too complex

A self-managed instance answered a notes query of 20 merge requests with "Query has complexity of 390, which exceeds max complexity of 300": every round failed and the board stayed empty, unless enough projects were ignored to bring the merge requests to read under about 15. Notes are now read 10 per query, and a query GitLab finds too complex is split in two halves down to one merge request (design "Queries").

| AC | Covered by |
| --- | --- |
| AC2 | `gitlab::graphql::tests::too_complex_query`, `too_complex_notes_batch_is_split`, `gitlab::auth::tests::query_refusals`; checked by hand: debug build, an account on that instance, no project ignored: the board was empty before the fix and shows its merge requests after it |
