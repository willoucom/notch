# MBX — Mailbox display: design

## Modules

| File | Role |
| --- | --- |
| `app/src/components/mailbox.rs` | New. `Mailbox`: the display state of one mail component, its drawing, its clicks, new message detection and its notification (spec NTF). Moved out of `app/src/components/outlook365/mod.rs`, with its unit tests. |
| `app/src/components/outlook365/mod.rs` | `Outlook365` keeps its worker and its `Inbox` request; it hands updates to its `Mailbox` and delegates drawing and input to it. |
| `app/src/components/outlook365/inbox.rs` | Unchanged: `app/examples/outlook365_probe.rs` compiles it on its own, so it cannot import `mailbox`. `Outlook365` turns its `Message` values into `mailbox::Mail`. |

## `Mailbox` (`mailbox.rs`)

What a mail component gives it:

- `Labels { glyph: u16, empty: &'static str, sign_in: &'static str, admin_approval: &'static str, open: fn(&str) }`: its icon (a "Segoe Fluent Icons" glyph), its texts (spec "What each mail component provides") and how it opens a message link, called by a click on a notification. Outlook 365: U+E715, "No unread mail", "Sign in to see your mail", "Your organization requires an administrator to approve Notch", `microsoft365::open_link`.
- `Mail { id, sender, subject, received, link }`: one unread message; `received` in UTC.
- `Problem { NeedsSignIn, AdminApproval, Unavailable }`: its own enum, so that `mailbox.rs` depends on no service. `Outlook365` maps `microsoft365::worker::Problem` to it.

What it does, unchanged from the current Outlook 365 code:

- `update(unread, latest, signed_in) -> Response` and `problem(Problem) -> Response`: status, dimmed icon, counter, rows, new message detection (`Seen`, `detect`), "and N more", the first check that does not notify.
- `draw`, `row_width`, `body_height()`, `on_hover`, `rescale(scale)`, `set_notify(bool)`.
- `on_click(point) -> Click { Open(String), SignIn, None }`: the mailbox does not open links itself; each component opens them with its own link check (`microsoft365::open_link` for Outlook 365: Outlook on the web hosts only).
- `received` is converted to local time with `SystemTimeToTzSpecificLocalTime`, called directly, so that `mailbox.rs` does not import `microsoft365::time`. Ordering and detection keep using UTC.

## Several accounts (AC16 to AC21)

Added for spec GML, whose component signs in to several accounts. The state that was one per mailbox becomes one per account; Outlook 365 has a single account and keeps its calls.

- `Mailbox` holds `accounts: Vec<Account>`, `Account { address, status, stale, unread, messages, seen }`: what was the mailbox's own state (status, last known data, `Seen`) for one account.
- `update_all(accounts: Vec<(String, std::result::Result<(u32, Vec<Mail>), Problem>)>, signed_in: Option<&str>) -> Response`: one round of a component's checks, every account at once, in the component's order. Accounts missing from the round are dropped (removed in the settings panel). `Unavailable` keeps the account's last data, dimmed, as before.
- `update(unread, latest, signed_in)` and `problem(problem)` stay, for a component with one account: they call `update_all` with one account whose address is empty. Outlook 365 does not change.
- Display, computed when an update arrives, not per frame:
  - counter: the sum of the unread counts of the accounts in the `Ready` status;
  - list: the messages of every `Ready` account merged by received time, newest first, the first 5 kept;
  - one sign-in or approval row per account in error, above the messages, its text followed by the address; with a single account (empty address), the row is the one of today;
  - icon dimmed when an account is in error or stale; no indicator while every account is `Waiting`.
- Row with an account (more than one account): `list::Text::lines` gets an optional `account` text, drawn with the `secondary` brush after the sender on the first line, and cut first with an ellipsis: the sender's layout takes its natural width up to half of the line, the account the rest (AC17).
- Notification: detection runs per account (`detect` on each account's `Seen`); the most recent new message of all accounts is shown, "and N more" counts the new messages of every account (spec "count as one mailbox"). Its text is `"<subject> · <address>"` with more than one account (AC19).
- Each merged row keeps the address of its account, shown on the row. The link is built by the component and already names the account (GML: `authuser=<address>`): a click opens the message in its own account (AC20) with no change to `Click::Open`.
- `Click::SignIn` becomes `Click::SignIn(String)`: the address of the account to sign in again, empty for a single account or for a component with no account.

## Drawing

Moved unchanged from `specs/OTK_outlook365/design.md`:

- Collapsed indicator: the component's glyph from "Segoe Fluent Icons" (Windows 11; "Segoe MDL2 Assets" when missing, checked with `FindFamilyName`), then the count. Dimmed (50 % opacity) in error states and when the last check failed. Hidden when the count is 0.
- Expanded list: one row per message (`list::ROW_HEIGHT`): sender (semibold) and time on the first line, subject on the second, `DWRITE_TRIMMING` with an ellipsis sign. Text layouts (`IDWriteTextLayout`) are built when data or scale change, not per frame.
- Hovered row: subtle highlight. The list is drawn only in the expanded shape.
- New messages: unread messages received no earlier than the newest seen (the same second counts, since Graph and Gmail times have no finer common unit) and not displayed before; their count is `max(new in the list, unread count increase)` for "and N more". The first update after creation or after a sign-in only records the state.

## Notification (AC6, AC7, AC13; spec NTF)

Changed by spec NTF: the mailbox no longer draws a notification card.

- When `update` detects new mail, it returns one `Notification` in its `Response`: the sender as title, "and N more" as note, the subject as text, and a click that calls `Labels::open` with the message's link. NTF shows it, then releases it.
- The mailbox keeps nothing of a notification once sent: a notification that has ended cannot show again with another mailbox's (AC13).
- Notifications of two mailboxes between the same two checks: two `Notification` values, shown one after the other in order of arrival (NTF AC5, replaces AC14).

## System APIs

- `SystemTimeToTzSpecificLocalTime` (already used by `microsoft365::time`).
- No other API added.

## Budget impact

- Same objects as today, moved from `Outlook365` to `Mailbox`: no CPU or memory change at rest.
- Several accounts: the messages of each account are kept (5 at most per account) to merge them at the next round; the text layouts stay those of the 5 rows shown; the rows of accounts in error, like the empty-list text, keep no layout and are drawn with `DrawText` when the island is expanded.
- The notification card belongs to spec NTF, which releases it when the notification ends.
- No new dependency, no new `windows` feature.
