# NTF — Notifications: tasks

- [x] T1 — `app/src/components/notifications.rs`: `Notification`, waiting line, card shown with its text formats, brushes, click target and hover; `CARD_HEIGHT` moved from `mailbox`; unit tests of the waiting line: order of arrival, `drop_sender` on waiting and shown notifications (AC2, AC5, AC6, AC7, AC10, AC11)
- [x] T2 — `app/src/components/mod.rs`: `Response::notifications` replaces `peek`; routes tag each notification with its sender; card instead of the bodies while shown; click, hover and rescale to the card; `drop_sender` on disable; `Frame::peeking` and the `peeking` parameter of `body_height` removed (AC1, AC6, AC7)
- [x] T3 — `app/src/island.rs`: `App::next()` called after `apply`, `App::end_notification()` at the end of the notification timer and after a disable; `peeking` removed (AC1, AC3, AC4, AC5, AC7, AC8, AC9)
- [x] T4 — Mailbox: builds a `Notification` whose click opens the message through `Labels::open`; its own card code removed; Outlook 365 and the simulated mailboxes give `open`; Outlook 365 calendar: `body_height` without `peeking`; unit test of the notification sent on new mail (AC1, AC6, AC10)
- [x] T5 — Simulation: `Components::simulate` pushes a `Notification`; `simulation.rs` removed; the simulation delay no longer checks the mouse; the simulated mailboxes' notifications go to the waiting line (AC4, AC5, AC10)
- [x] T6 — Update specs MBX, OTK and SKL (`spec.md` and `design.md`) as listed in `design.md`, "Specs updated with the code"
- [x] T7 — Check AC1 to AC6 and AC8 to AC10 by hand on a debug build, with the simulated notification and the simulated mail scenario (`--simulate-mail`); AC7 through the T1 unit tests
- [x] T8 — Measure AC11 (`scripts/measure.ps1`, release build), record the results below
- [x] T9 — `app/src/components/notifications.rs`: `Sender` becomes `enum Sender { Component(usize), Simulation, Updates }` (spec UPD, design D4); `drop_sender` takes a `Sender`; unit test of update notifications dropped, waiting and shown (AC12)
- [x] T10 — Check AC12, record the result below

## Verification results

### Unit tests (T1, T4)

`cargo test`: the waiting line tests pass (`shows_in_order_of_arrival`, `drop_sender_removes_waiting_ones`, `drop_sender_removes_the_shown_one`, `take_empties_the_response`), and the mailbox test `new_mail_sends_one_notification`, with every other test of the project.

### Manual checks (T7)

Debug build started with `--simulate-mail`, checked by hand on Windows by the user, with "Simulate new mail" and the simulated mail scenario:

| AC | Check | Result |
| --- | --- | --- |
| AC1, AC2, AC10 | Notification with the mouse away: the island expands for 5 s with the clock and the card, then collapses, without taking focus. | OK |
| AC3 | Mouse over the card: the island stays expanded, then collapses when the mouse leaves; left before the 5 s are up, it collapses when they are. | OK |
| AC4 | Mouse kept over the island when the notification arrives: nothing shows; when the mouse leaves, the island stays expanded and shows the card for 5 s. | OK |
| AC5 | Simulated mailboxes A and B get new mail at the same step: A's card shows for 5 s, then B's for 5 s, in order of arrival. | OK |
| AC6 | Click on a simulated mailbox card: the console prints `Simulated click: …`; click on the "Simulate new mail" card, which defines no click: nothing happens. | OK |
| AC8 | Island minimized to a line: it appears for the card, then goes back to the line. | OK |
| AC9 | Full-screen application: the card shows over it, then the island goes back to the line. | OK |

AC7: the unit tests `drop_sender_removes_waiting_ones` and `drop_sender_removes_the_shown_one` cover the waiting line; that disabling a component calls `drop_sender` (`Components::set_enabled`) and that the island then ends the card shown (`App::set_enabled`) is read in the code, not tested.

### Budgets (T8)

Release build, clock enabled, Outlook 365 and Outlook 365 calendar disabled, `scripts/measure.ps1 -IdleSeconds 120`:

| Measure | Value | Budget | Result |
| --- | --- | --- | --- |
| CPU at rest (120 s) | 0 % | < 0.1 % | OK |
| Private memory at rest | 5.62 MB | < 10 MB | OK |
| Private working set at rest | 3.74 MB | < 8 MB | OK |
| CPU expanding and collapsing (median of 3 runs of 10 s: 0.16, 0, 0) | 0 % | < 2 % | OK |

The release build has no simulated notification: the measurement is taken at rest without a notification shown before it. That nothing is left once the last notification has ended (AC11) follows from the code: the display timer is killed when it fires, and the card with its text formats and brushes is released when the notification ends.

### Update notifications (T10)

AC12 cannot be checked by hand: reaching the "Check for updates" box takes the mouse away from the island, which ends the notification shown. It is covered by the unit test `update_notifications_are_dropped_waiting_and_shown`, and `island::set_check_updates` drops the update notifications and ends the one shown, read in the code.
