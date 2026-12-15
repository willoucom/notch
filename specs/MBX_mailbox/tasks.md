# MBX — Mailbox display: tasks

- [x] T1 — `app/src/components/mailbox.rs`: `Labels`, `Mail`, `Problem`, `Click` and `Mailbox`, moved from `app/src/components/outlook365/mod.rs` with its unit tests (`count_text`, `received_text`, `detect`); `CARD_HEIGHT` moves with it. (AC1 to AC11)
- [x] T2 — `Outlook365` holds a `Mailbox` with its labels and delegates drawing and input to it; it turns the `Message` values of `inbox.rs` into `Mail`; `Outlook365` maps its worker problems and opens links with `microsoft365::open_link`; `simulation.rs` takes `CARD_HEIGHT` from `mailbox`. (AC5, AC15)
- [x] T3 — `Component::on_peek_end`, called by `Components::end_peek` on every component; `Mailbox` drops its notice and card; unit tests: after the end of a notification, the peeking body height is 0; two mailboxes with the same messages have the same indicator width and body height. (AC12, AC13, AC14)
- [x] T4 — `specs/OTK_outlook365/design.md`: "New message detection" and "Drawing" point to spec MBX and `mailbox.rs`, with the reason. (AC15)
- [x] T5 — Verification: `cargo clippy --all-targets -- -D warnings`, `cargo test`; AC1 to AC14 checked with the simulated mailboxes of spec SKL (`--simulate-mail`, no account available): AC5 through the console only, AC9 through a unit test only; AC15 checked on the "Sign in to see your mail" state of Outlook 365 against a build of `main`; `scripts/measure.ps1 -IdleSeconds 120` with Outlook 365 enabled. (AC1 to AC15)
- [x] T6 — `app/src/components/mailbox.rs`: state per account, `update_all`, merged counter and list, one sign-in or approval row per account in error, `Click::SignIn(address)`; `update` and `problem` on one account with an empty address; `list::Text::lines` with the optional account; unit tests: sum of the counters, merge of the lists, notification across accounts with its address, no address with one account, error row of one account. (AC16 to AC21)
- [x] T7 — `Outlook365` and the simulated mailboxes of spec SKL follow the change of `Click::SignIn`; nothing else changes for them. (AC15, AC18)
- [x] T8 — Verification: `cargo clippy --all-targets -- -D warnings`, `cargo test`; AC16 to AC21 with the two Gmail accounts of GML T6; AC15 and AC18 with Outlook 365. Record the results below.

## Verification results

`cargo clippy --all-targets -- -D warnings` (debug and release): no finding; `cargo test`: 15 passed.

Debug build with the simulated mailboxes of spec SKL (`--simulate-mail`, SKL T27), screenshots of the top of the primary monitor; no Microsoft 365 account is available on the test computer:

| Criterion | Step | Observed | Result |
| --- | --- | --- | --- |
| AC1 | 1 | A's icon and `3` on the right, clock centered | OK |
| AC2 | 1 | B shows `99+` for 120 unread messages | OK |
| AC3 | 4 | Nothing for A in the collapsed island; "No unread mail (Simulated A)" in the expanded island | OK |
| AC4 | 1 | B lists its 5 most recent of 120, newest first, with sender, subject and time, below the clock | OK |
| AC5 | 1 | Click on A's first row: the console shows `simulated:A/3`; no browser opened, as SKL AC32 requires | Partial: routing only |
| AC6 | 2 | Island expanded with the new messages, then collapsed 5 seconds later; focus not observed on the screenshots, the window keeps `WS_EX_NOACTIVATE` (SKL AC5) | OK |
| AC7 | 2 | B's card: "Sender 122", "and 1 more" | OK |
| AC8 | 1 | No notification for the messages already there | OK |
| AC9 | — | Unit test `no_notification_when_turned_off`: the list updates, no peek; the option surviving a restart: `settings::store::tests::states_survive_a_restart` | Unit test only |
| AC10 | 5 | B's icon dimmed without counter; "Sign in to see Simulated B"; a click reaches the sign-in (console) | OK |
| AC11 | 4 | B keeps `99+` and its list | OK |
| AC12 | 1 | Both counters on the right; both lists with the same rows; unit test `mailboxes_share_one_layout` | OK; the second counter touches the clock (issue #27) |
| AC13 | 3 | Only A's new message; B's card from step 2 not shown again | OK |
| AC14 | 2 | A's and B's cards together, A first | OK |

AC15: debug builds of `main` and of this branch, Outlook 365 enabled without an account: both show the dimmed envelope, and "Sign in to see your mail" when expanded; screenshots identical to the eye. Partial: no message list without an account.

Release build, `scripts/measure.ps1 -IdleSeconds 120`, Outlook 365 enabled (no account: sign-in needed state):

| Measure | Value | Budget | Result |
| --- | --- | --- | --- |
| CPU at rest (120 s, periodic check) | 0.03 % | < 0.1 % | OK |
| Private memory at rest | 7.02 MB | < 10 MB | OK |
| Private working set at rest | 4.98 MB | < 8 MB | OK |
| CPU expanding and collapsing every 700 ms (median of 0, 0, 0.31) | 0 % | < 2 % | OK |

Several accounts (T8): `cargo clippy --all-targets -- -D warnings`: no finding; `cargo test`: 33 passed, among them `accounts_add_up`, `one_account_shows_no_address`, `notification_across_accounts`, `account_signed_in_does_not_notify`, `one_account_needs_sign_in`, `removed_account_leaves`. Checked by hand by the author with the Gmail component (spec GML) and two Google accounts:

| Criterion | Result |
| --- | --- |
| AC16, AC17 | OK: counters added up; the latest messages of both accounts, each row with its account's address dimmed after the sender |
| AC18 | OK with Gmail signed in to one account; unit test `one_account_shows_no_address` |
| AC19 | OK: the notification ends with the account's address |
| AC20 | OK: a row opens its message in its own account |
| AC21 | OK: access withdrawn in one account; its sign-in row with its address, the other account's mail kept |
| AC15 | Not checked by hand: no Microsoft 365 account on the test computer; Outlook 365 only follows the change of `Click::SignIn` |

`components::mailbox::tests::account_signed_in_does_not_notify` now signs in again an account already listed, so that it fails without the reset of what that account has seen (MBX AC8). `one_account_needs_sign_in` checks the rows of AC21; the dimmed icon and the click that signs in that account only are read in the code.
