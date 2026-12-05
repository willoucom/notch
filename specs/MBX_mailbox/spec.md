# MBX — Mailbox display

Depends on: CMP (components and settings panel), CLK (clock), NTF (notifications)

## Goal

Every mail component (Outlook 365, spec OTK; Gmail, spec GML) shows its mailbox in the island the same way: an unread counter in the collapsed island, the latest unread messages in the expanded island, and an island notification when a new message arrives. The user reads every mailbox alike, whatever its service.

## Expected behavior

### What each mail component provides

- Its icon, which tells its service apart from the others at a glance.
- Its texts: the empty list, sign-in needed, administrator approval required.
- Where a message opens: the service's web mail, in the default browser.
- How often and when its mailbox is checked, and how the user signs in: these stay in the component's own spec.

Everything else below is the same for every mail component.

### Collapsed island

- The component's icon followed by the number of unread messages in the Inbox, on the right of the collapsed island; the clock stays centered.
- More than 99 unread messages show as `99+`.
- No unread message: nothing is shown for the component.
- Several mail components with unread messages: their counters are all on the right, in the settings panel order.

### Expanded island

- The list of the **5 most recent unread messages** of the Inbox, newest first. Each row shows the sender name, the subject on one line (cut with an ellipsis when too long) and the received time (`HH:MM` today, `dd/MM` before).
- The clock stays visible above the list.
- The expanded island grows in height to fit the list.
- Several components showing a list (mail or calendar): the lists follow the settings panel order.
- Clicking a row opens that message in the service's web mail in the default browser. The click does not mark it as read by itself.
- No unread message: the list shows the component's empty-list text.

### New mail notification

- When a check finds an unread message that was not there at the previous check, the component sends an island notification (spec NTF): the sender as title, the subject as text.
- Several new messages at once in one mailbox: the most recent one is shown, followed by "and N more".
- The first check after launch, after enabling the component or after a sign-in does not notify: messages already there are not new.
- A notification shows only the mail that is new at that moment: a mailbox whose notification has already ended does not show it again when another mailbox notifies.
- New mail in several mailboxes at the same time: one notification per mailbox, shown one after the other (spec NTF), in order of arrival.
- Clicking a notification opens its message, as a row of the list does.
- A "Notify on new mail" option, under each mail component in the settings panel, turns its notifications on or off; on by default; its state persists across restarts.

### Errors

- Sign-in needed or refused: the icon is shown dimmed without a counter; the expanded island shows the component's sign-in text, and clicking it starts the sign-in again.
- Administrator approval required: the icon is shown dimmed without a counter; the expanded island shows the component's approval text, and clicking it starts the sign-in again.
- Network unavailable or service error: the last known counter and list stay shown, the icon dimmed; normal display resumes at the next successful check.

### Several accounts

A mail component may be signed in to several accounts of its service (spec GML). Its mailbox is then all of them together; with one account, nothing below applies and the display is the one above.

- The counter is the sum of the unread messages of the Inbox of every account.
- The list holds the 5 most recent unread messages of all the accounts together, newest first. Each row also shows the address of its account, dimmed, on the sender's line, cut with an ellipsis when too long.
- The new mail notification ends its text with the address of the account of the message shown, after the subject. The component's accounts count as one mailbox: several new messages at once show the most recent one, followed by "and N more".
- A message opens in the service's web mail in its own account.
- An account that needs a sign-in or an administrator approval: the icon is dimmed; the counter sums the other accounts; at the top of the list, one row per such account shows the component's sign-in or approval text, followed by the account's address. Clicking it starts the sign-in again for that account. The other accounts are not affected.

## Acceptance criteria

- **AC1** — Given a mail component with 3 unread messages, then the collapsed island shows its icon and `3` on the right, and the clock stays centered.
- **AC2** — Given 120 unread messages, then the counter shows `99+`.
- **AC3** — Given no unread message, then nothing is shown for the component in the collapsed island and the expanded island shows its empty-list text.
- **AC4** — Given 7 unread messages, when the island expands, then it shows the 5 most recent, newest first, with sender, subject on one line and received time, below the clock.
- **AC5** — Given the expanded list, when a row is clicked, then that message opens in the service's web mail in the default browser.
- **AC6** — Given notifications are on, when a new message arrives, then at the next check the island shows a notification (NTF AC1) with its sender and subject.
- **AC7** — Given 2 new messages arrive in one mailbox between two checks, then the notification shows the most recent one and "and 1 more".
- **AC8** — Given unread messages exist when the application starts, then no notification is shown for them.
- **AC9** — Given "Notify on new mail" is unchecked under a component, when a new message arrives in its mailbox, then its counter and list update but the island does not expand; the option state survives a restart.
- **AC10** — Given sign-in is needed, then the icon is dimmed without a counter and the expanded island shows the component's sign-in text; when it is clicked, then the sign-in starts again.
- **AC11** — Given the network is cut, then the last counter and list stay shown with a dimmed icon.
- **AC12** — Given two mail components with unread messages, then both counters are on the right in the settings panel order, and both lists are in the expanded island in the same order, with the same layout; only the icons and the texts differ.
- **AC13** — Given a notification of one mailbox has ended, when another mailbox gets a new message, then the island shows only the new message.
- **AC14** — Replaced by NTF AC5: the notifications of two mailboxes that get a new message between the same two checks show one after the other, in order of arrival.
- **AC15** — Given Outlook 365 alone is enabled, then it looks and behaves exactly as before this spec (OTK AC2 to AC12 hold).
- **AC16** — Given a mail component signed in to two accounts with 2 and 3 unread messages, then the collapsed island shows its icon and `5`.
- **AC17** — Given two accounts with 7 unread messages together, when the island expands, then it shows the 5 most recent of both, newest first, each row with its account's address dimmed on the sender's line.
- **AC18** — Given a mail component signed in to one account, then no row and no notification shows an account address (AC1 to AC15 hold).
- **AC19** — Given two accounts and notifications on, when a new message arrives in one of them, then the notification shows its sender, its subject and the address of its account.
- **AC20** — Given two accounts, when a row is clicked, then its message opens in the service's web mail in its own account.
- **AC21** — Given two accounts, one of which needs a sign-in and the other has 3 unread messages, then the icon is dimmed with `3`, and the expanded island shows at the top the component's sign-in text followed by the first account's address, then the 3 messages; when that row is clicked, then the sign-in starts again for that account only.

## Impact on existing specs

- **OTK**: its "Collapsed island", "Expanded island", "New mail notification" and "Errors" sections become this display, with the envelope icon and its own texts ("No unread mail", "Sign in to see your mail", "Your organization requires an administrator to approve Notch"). No behavior changes for the user; OTK's criteria stay as they are.
- **OTC**: none. Its list keeps its own rows; it follows the settings panel order with the mail lists, as OTC AC13 already says.
- **SKL**: none. The simulated notification (SKL AC15 to AC18) keeps looking like a mail notification.
- **NTF**: the new mail notification is an NTF notification: NTF shows it (AC6), and shows the notifications of several mailboxes one after the other (AC14).

## Changes

- New mail notifications are shown by spec NTF (issue #28): AC6 refers to NTF AC1, and AC14 is replaced by NTF AC5.
- A mail component may be signed in to several accounts (spec GML, issue #8): section "Several accounts", AC16 to AC21. Outlook 365 signs in to one account: nothing changes for it.
