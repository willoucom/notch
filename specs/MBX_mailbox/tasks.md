# MBX — Mailbox display: tasks

- [x] T1 — `src/components/mailbox.rs`: `Labels`, `Mail`, `Problem`, `Click` and `Mailbox`, moved from `src/components/outlook365/mod.rs` with its unit tests (`count_text`, `received_text`, `detect`); `CARD_HEIGHT` moves with it. (AC1 to AC11)
- [x] T2 — `Outlook365` holds a `Mailbox` with its labels and delegates drawing and input to it; it turns the `Message` values of `inbox.rs` into `Mail`; `Outlook365` maps its worker problems and opens links with `microsoft365::open_link`; `simulation.rs` takes `CARD_HEIGHT` from `mailbox`. (AC5, AC15)
- [x] T3 — `Component::on_peek_end`, called by `Components::end_peek` on every component; `Mailbox` drops its notice and card; unit tests: after the end of a notification, the peeking body height is 0; two mailboxes with the same messages have the same indicator width and body height. (AC12, AC13, AC14)
- [x] T4 — `specs/OTK_outlook365/design.md`: "New message detection" and "Drawing" point to spec MBX and `mailbox.rs`, with the reason. (AC15)
- [x] T5 — Verification: `cargo clippy --all-targets -- -D warnings`, `cargo test`; AC1 to AC14 checked with the simulated mailboxes of spec SKL (`--simulate-mail`, no account available): AC5 through the console only, AC9 through a unit test only; AC15 checked on the "Sign in to see your mail" state of Outlook 365 against a build of `main`; `scripts/measure.ps1 -IdleSeconds 120` with Outlook 365 enabled. (AC1 to AC15)

## Verification results

2026-12-05, `cargo clippy --all-targets -- -D warnings` (debug and release): no finding; `cargo test`: 15 passed.

2026-12-05, debug build with the simulated mailboxes of spec SKL (`--simulate-mail`, SKL T27), screenshots of the top of the primary monitor; no Microsoft 365 account is available on the test computer:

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
| AC9 | — | Unit test `no_notification_when_turned_off`: the list updates, no peek | Unit test only |
| AC10 | 5 | B's icon dimmed without counter; "Sign in to see Simulated B"; a click reaches the sign-in (console) | OK |
| AC11 | 4 | B keeps `99+` and its list | OK |
| AC12 | 1 | Both counters on the right; both lists with the same rows; unit test `mailboxes_share_one_layout` | OK; the second counter touches the clock (issue #27) |
| AC13 | 3 | Only A's new message; B's card from step 2 not shown again | OK |
| AC14 | 2 | A's and B's cards together, A first | OK |

2026-12-05, AC15: debug builds of `main` and of this branch, Outlook 365 enabled without an account: both show the dimmed envelope, and "Sign in to see your mail" when expanded; screenshots identical to the eye. Partial: no message list without an account.

2026-12-05, release build, `scripts/measure.ps1 -IdleSeconds 120`, Outlook 365 enabled (no account: sign-in needed state):

| Measure | Value | Budget | Result |
| --- | --- | --- | --- |
| CPU at rest (120 s, periodic check) | 0.03 % | < 0.1 % | OK |
| Private memory at rest | 7.02 MB | < 10 MB | OK |
| Private working set at rest | 4.98 MB | < 8 MB | OK |
| CPU expanding and collapsing every 700 ms (median of 0, 0, 0.31) | 0 % | < 2 % | OK |
