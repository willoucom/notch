# MBX — Mailbox display: design

## Modules

| File | Role |
| --- | --- |
| `src/components/mailbox.rs` | New. `Mailbox`: the display state of one mail component, its drawing, its clicks, new message detection and the notification card. Moved out of `src/components/outlook365/mod.rs`, with its unit tests. |
| `src/components/outlook365/mod.rs` | `Outlook365` keeps its worker and its `Inbox` request; it hands updates to its `Mailbox` and delegates drawing and input to it. |
| `src/components/outlook365/inbox.rs` | Unchanged: `examples/outlook365_probe.rs` compiles it on its own, so it cannot import `mailbox`. `Outlook365` turns its `Message` values into `mailbox::Mail`. |
| `src/components/mod.rs` | `Component::on_peek_end`; `Components::end_peek` calls it on every component. |
| `src/components/simulation.rs` | Takes `CARD_HEIGHT` from `mailbox` instead of `outlook365`. |

## `Mailbox` (`mailbox.rs`)

What a mail component gives it:

- `Labels { glyph: u16, empty: &'static str, sign_in: &'static str, admin_approval: &'static str }`: its icon (a "Segoe Fluent Icons" glyph) and its texts (spec "What each mail component provides"). Outlook 365: U+E715, "No unread mail", "Sign in to see your mail", "Your organization requires an administrator to approve Notch".
- `Mail { id, sender, subject, received, link }`: one unread message; `received` in UTC.
- `Problem { NeedsSignIn, AdminApproval, Unavailable }`: its own enum, so that `mailbox.rs` depends on no service. `Outlook365` maps `microsoft365::worker::Problem` to it.

What it does, unchanged from the current Outlook 365 code:

- `update(unread, latest, signed_in) -> Response` and `problem(Problem) -> Response`: status, dimmed icon, counter, rows, new message detection (`Seen`, `detect`), "and N more", the first check that does not notify.
- `draw`, `row_width`, `body_height(peeking)`, `on_hover`, `rescale(scale)`, `set_notify(bool)`.
- `on_click(point) -> Click { Open(String), SignIn, None }`: the mailbox does not open links itself; each component opens them with its own link check (`microsoft365::open_link` for Outlook 365: Outlook on the web hosts only).
- `received` is converted to local time with `SystemTimeToTzSpecificLocalTime`, called directly, so that `mailbox.rs` does not import `microsoft365::time`. Ordering and detection keep using UTC.
- `CARD_HEIGHT` moves here; the simulated card (spec SKL) uses it.

## Drawing

Moved unchanged from `specs/OTK_outlook365/design.md`:

- Collapsed indicator: the component's glyph from "Segoe Fluent Icons" (Windows 11; "Segoe MDL2 Assets" when missing, checked with `FindFamilyName`), then the count. Dimmed (50 % opacity) in error states and when the last check failed. Hidden when the count is 0.
- Expanded list: one row per message (`list::ROW_HEIGHT`): sender (semibold) and time on the first line, subject on the second, `DWRITE_TRIMMING` with an ellipsis sign. Text layouts (`IDWriteTextLayout`) are built when data or scale change, not per frame.
- Hovered row: subtle highlight. The list is drawn only in the expanded shape.
- Notification card while peeking: sender, subject and "and N more".
- New messages: unread messages received after the newest seen and not displayed before; their count is `max(new in the list, unread count increase)` for "and N more". The first update after creation or after a sign-in only records the state.

## Notification end (AC13, AC14)

- Today the notification card of Outlook 365 stays in memory after the island collapses: only the simulated card is released (`Components::end_peek`). With two mail components, a later notification of one would show the old card of the other again.
- New `Component::on_peek_end(&mut self) -> Response`, default `Response::NONE`. `Components::end_peek` calls it on every component and returns true when one of them asks for a relayout. `Mailbox::end_peek` drops its notice and card: its peeking body height becomes 0.
- Notifications of two mailboxes between the same two checks: each component returns `peek: Some(5 s)` and keeps its notice until the peek ends; `Components::body_height(true)` already stacks every non-empty body in settings panel order (AC14). A second notification during a peek restarts the 5 seconds, as today.

## System APIs

- `SystemTimeToTzSpecificLocalTime` (already used by `microsoft365::time`).
- No other API added.

## Budget impact

- Same objects as today, moved from `Outlook365` to `Mailbox`: no CPU or memory change at rest.
- The notification card is now released when the island collapses, instead of staying until the next notification.
- No new dependency, no new `windows` feature.
