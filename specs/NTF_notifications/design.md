# NTF — Notifications: design

## Modules

| File | Change |
| --- | --- |
| `app/src/components/notifications.rs` | New. `Notification`, the waiting line and the card shown; draws the card, handles its click and hover. |
| `app/src/components/mod.rs` | `Response` carries notifications instead of `peek`; `Components` owns the notifications, tags each one with its sender and draws the card instead of the bodies while one is shown. |
| `app/src/island.rs` | The single "peek" becomes a sequence: shows the next waiting notification when the island is free (AC1, AC3 to AC5, AC8, AC9). |
| `app/src/components/mailbox.rs` | Builds a `Notification` instead of drawing its own card (spec MBX). |
| `app/src/components/outlook365/mod.rs`, `app/src/components/simulated_mailbox.rs` | Give their mailbox how to open a link (`Labels::open`); `on_peek_end` removed. |
| `app/src/components/outlook365_calendar/mod.rs` | `body_height` loses its `peeking` parameter. |
| `src/components/simulation.rs` | Removed: the simulated notification is an ordinary `Notification`. |

## Notification

```rust
pub struct Notification {
    pub title: String,
    /// Shown on the right of the title; empty for none.
    pub note: String,
    pub text: String,
    /// What a click on the card does; `None`: nothing (AC6).
    pub click: Option<Box<dyn Fn()>>,
}
```

- The card is laid out by `list::Text::lines(title, note, text, width)`, the layout of the former mailbox card and of the list rows: title and note on the first line, text on the second, each cut with an ellipsis (AC2). `CARD_HEIGHT` (44 DIP) moves from `mailbox` to `notifications`.
- One code path draws every card, whatever its sender: same position, size and text styles (AC10).
- A card with a click is a `list::Targets` target, so it gets the same hover highlight as the former mailbox card; a card without a click has no target (AC6).
- The UI thread builds and consumes notifications: the closure needs no `Send`.

## Sending

- A component returns its notifications in the `Response` of the handler that found them: `Response::notifications: Vec<Notification>` replaces `Response::peek`. `Response` loses `Copy` (it holds a `Vec`); `merge` concatenates the vectors. Its constants spell out every field: a constant cannot drop the rest of another one (`..Self::NONE`).
- `Components` is the only caller of the components' handlers. Each route (`each`, `on_timer`, `on_message`, `set_option`) knows the slot index; it moves the notifications out of the component's `Response` into the waiting line, tagged with that index. The `Response` returned to the island never holds notifications.
- `Components::simulate()` (debug builds) pushes `Notification { title: "Notch (simulated)", note: "", text: "Simulated new mail", click: None }` with `Sender::Simulation` (spec SKL, AC16).
- The simulated mailboxes of spec SKL (debug builds, `extra`) are not in a slot: `each` and `simulate_mail_step` tag their notifications with `Sender::Simulation`. They are never disabled, so nothing drops them.

## Waiting line and card

`Notifications`, owned by `Components`:

- `waiting: VecDeque<(Sender, Notification)>`: order of arrival (AC5). `enum Sender { Component(usize), Simulation, Updates }` (spec UPD, design D4): the slot of the sending component, the simulations of debug builds, or the update check.
- `shown: Option<Shown>`: the notification on screen, its sender, its text formats, brushes and laid-out card.
- `show_next() -> bool`: moves the first waiting notification into `shown`; false when none waits.
- `end() -> bool`: drops `shown` with its text formats and brushes (AC11); true when one was shown.
- `drop_sender(sender)`: removes that sender's waiting notifications, and `shown` when it came from that sender (AC7, AC12).
- The text formats and brushes of the card are created at its first draw: the waiting line itself needs no DirectWrite, so its unit tests run without rendering.

`Components` while a notification is shown:

- `body_height()` is the card height only: the component bodies are not counted, so the island has the height of the card (AC1).
- `draw` draws the components' row indicators as usual, gives them an empty body, and draws the card in the body area (AC1).
- `on_click` and `on_hover` go to the card; the components' bodies have no targets since they are not drawn.
- `set_enabled(index, false)` calls `drop_sender(Sender::Component(index))` (AC7).
- `on_event(ScaleChanged)` rescales the card's text formats.

`Frame::peeking`, the `peeking` parameter of `Component::body_height`, `Component::on_peek_end` and `Components::end_peek` go away: a component no longer draws or keeps anything for a notification.

## Island

`App::peeking` goes away: whether a notification is on screen is asked to `Components::notification_shown`, so the island keeps no copy of that state. `peek_timer` and `PEEK_TIMER_ID` stay.

- `App::show_next()`: asks `Components::show_next`; when one is shown, `SetTimer(PEEK_TIMER_ID, 5 000 ms)`, expand (no change when already expanded), relayout.
- `App::next()`: when the mouse is not over the island and no notification timer runs, calls `show_next`. Called after every `App::apply`, so a notification that just arrived shows at once when the island is free (AC1) and waits otherwise (AC4, AC5). On `WM_MOUSELEAVE`, this `apply` shows a waiting notification without a collapse; otherwise the island collapses, unless the display time of the notification shown still runs: then `end_notification` collapses it when the time is up (AC3, AC4).
- `App::end_notification()`: kills the timer; with the mouse over, the current notification stays (AC3); otherwise the next one replaces it without a collapse, or the island collapses (AC1, AC5). Called when `PEEK_TIMER_ID` fires, and after a component is disabled whose notification was shown (AC7).
- The collapse (`App::set_expanded(false)`) calls `Components::end_notification`, as it called `end_peek` before, and kills `PEEK_TIMER_ID`, so any collapse ends the notification shown and its display time (SKL AC20).
- Minimized island and full-screen application: unchanged. The expanded shape is drawn whatever the minimized state, and the collapse goes back to the line (AC8, AC9; SKL D2 and the full-screen probe, T18).
- The simulation delay (`SIMULATE_TIMER_ID`) no longer checks the mouse: the simulated notification goes into the waiting line like any other (spec SKL changes accordingly). The former rule, a notification arriving under the mouse never shown (MBX AC13 in the code), gives way to NTF AC4.

## Mailbox (spec MBX)

- `Mailbox::update` builds `Notification { title: sender, note: "and N more" or empty, text: subject, click }` and returns it in its `Response`. When to notify does not change (MBX AC6 to AC9, AC13).
- `click` calls `Labels::open(&link)`, a new `fn(&str)` field of `Labels`: the mailbox still opens no link itself, each component gives its own link check (`microsoft365::open_link` for Outlook 365; printing the link for the simulated mailboxes, SKL AC32).
- Removed: `Notice`, the card, `Target::Notice`, `PEEK`, `CARD_HEIGHT`, `end_peek` and the `peeking` branches.

## Specs updated with the code

- **MBX** `spec.md`: "New mail notification" refers to NTF; AC6 refers to NTF AC1; AC14 is replaced by NTF AC5. `design.md`: "Notification end" becomes "Notification"; `Labels::open`.
- **OTK** `spec.md`: AC8 refers to NTF AC1 and says that clicking the notification opens the message. `design.md`: the `Response::peek` and card parts refer to NTF.
- **SKL** `spec.md`: the simulated notification waits while the mouse is over the island instead of not showing; "Notifications while minimized" refers to NTF. `design.md`: "Simulated notifications" describes the `Notification` pushed by `Components::simulate`; `simulation.rs` leaves the module table; the simulated mailboxes' notifications go to the waiting line.

## System APIs

No new API: `SetTimer` / `KillTimer` on the island window, as today's peek.

## Budget impact

- At rest: nothing. The waiting line is empty and `shown` is `None` once the last notification has ended; `PEEK_TIMER_ID` only runs while a notification is shown, then stops by itself (AC11, P2).
- While notifications show: one render per change (show, next, collapse), one 5-second timer, one set of text formats for the card, created when it shows and released when it ends. The same as the former mailbox card.
- The release binary loses the mailbox card code and gains the waiting line; `scripts/measure.ps1` checks the budgets at rest (AC11).
- No new dependency.
