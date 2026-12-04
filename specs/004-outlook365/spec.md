# 004 — Outlook 365 component

Status: **delivered** (revised 2026-12-04: zero user setup)

Depends on: 002 (components and settings panel), 003 (clock)

## Goal

Show the unread mail of the user's Microsoft 365 work mailbox in the island: an unread counter in the collapsed island, the latest unread messages in the expanded island with a direct link to each one in Outlook on the web, and an island notification when a new message arrives.

## Expected behavior

### Account and access

- The mailbox is the one of a Microsoft 365 work account known to Windows. When Windows knows several work accounts, the user picks one in the Windows dialog.
- Access is read-only on the user's own mailbox.
- **The user configures nothing**: no step in Microsoft Entra, no file to edit, no key to copy. Checking "Outlook 365" in the settings panel is enough.
- The first time the component is enabled, Windows shows its own sign-in / consent dialog once ("Notch wants to read your mail"). Afterwards, access is silent, including after a restart.
- Notch is registered with Microsoft once by its author, in the author's own directory, as an application usable by any organization. Its application identifier is part of Notch; no identifier of the user's directory, nor of the author's, is stored in Notch.
- The user's organization decides whether its users may accept alone. When its policy requires an administrator's approval, the Windows dialog says so; once an administrator has approved Notch for the organization, the user's sign-in works.
- Notch stores no password and no token on disk; the Windows account broker keeps them. Message data (sender, subject, time, link) is kept in memory only, for the displayed messages.

### Checking the mailbox

- While the component is enabled, the Inbox is checked **every 60 seconds**.
- An immediate check also happens when the component is enabled, when the computer resumes from sleep and when the network comes back.
- Changes made elsewhere (message read in Outlook, deleted, moved) appear at the next check.

### Collapsed island

- An envelope icon (Windows "Mail" glyph) followed by the number of unread messages in the Inbox, on the right of the collapsed island; the clock stays centered.
- More than 99 unread messages show as `99+`.
- No unread message: nothing is shown for the Outlook 365 component.

### Expanded island

- The list of the **5 most recent unread messages** of the Inbox, newest first. Each row shows the sender name, the subject on one line (cut with an ellipsis when too long) and the received time (`HH:MM` today, `dd/MM` before).
- The clock stays visible above the list.
- The expanded island grows in height to fit the list.
- Clicking a row opens that message in Outlook on the web in the default browser. The click does not mark it as read by itself; Outlook does when it opens.
- No unread message: the list shows "No unread mail".

### New mail notification

- When a check finds an unread message that was not there at the previous check, the island expands for 5 seconds and shows its sender and subject, then collapses (it stays expanded while the mouse is over it).
- Several new messages at once: the most recent one is shown, followed by "and N more".
- The first check after launch, after enabling the component or after a sign-in does not notify: messages already there are not new.
- The notification never takes focus.
- A "Notify on new mail" option, under the Outlook 365 component in the settings panel, turns notifications on or off; on by default; its state persists across restarts.

### Errors

- Sign-in needed or refused: the icon is shown dimmed without a counter; the expanded island shows "Sign in to see your mail", and clicking it starts the sign-in again.
- Administrator approval required by the user's organization: the icon is shown dimmed without a counter; the expanded island shows "Your organization requires an administrator to approve Notch", and clicking it starts the sign-in again.
- Network unavailable or service error: the last known counter and list stay shown, the icon dimmed; normal display resumes at the next successful check.

### Disabled

- A disabled Outlook 365 component makes no network request, holds no token and no message data, and runs no timer (002 AC10).

## Acceptance criteria

- **AC1** — Given the component is enabled for the first time, then Windows shows a sign-in / consent dialog once; given it was accepted, when the application restarts, then no dialog is shown.
- **AC1b** — Given a computer where Notch has never run, when the user checks "Outlook 365" and accepts the Windows dialog, then the unread counter appears, with no other step (no Entra action, no file edited).
- **AC1c** — Given an organization that requires administrator approval, when the user signs in, then the expanded island shows the approval message; given an administrator approved Notch, when the user clicks it, then the counter appears.
- **AC2** — Given 3 unread messages in the Inbox, then the collapsed island shows the envelope icon and `3` on the right, and the clock stays centered.
- **AC3** — Given 120 unread messages, then the counter shows `99+`.
- **AC4** — Given no unread message, then nothing is shown for mail in the collapsed island and the expanded island shows "No unread mail".
- **AC5** — Given 7 unread messages, when the island expands, then it shows the 5 most recent, newest first, with sender, subject on one line and received time, below the clock.
- **AC6** — Given the expanded list, when a row is clicked, then that message opens in Outlook on the web in the default browser.
- **AC7** — Given a message is read in Outlook on the web, then the counter and the list reflect it within 60 seconds.
- **AC8** — Given notifications are on, when a new message arrives, then within 60 seconds the island expands for 5 seconds with its sender and subject, then collapses, without taking focus.
- **AC9** — Given 2 new messages arrive between two checks, then the notification shows the most recent one and "and 1 more".
- **AC10** — Given unread messages exist when the application starts, then no notification is shown for them.
- **AC11** — Given "Notify on new mail" is unchecked, when a new message arrives, then the counter and list update but the island does not expand; the option state survives a restart.
- **AC12** — Given the network is cut, then the last counter and list stay shown with a dimmed icon; when the network comes back, then they are up to date within 60 seconds, without waiting for the next periodic check.
- **AC13** — Given the computer resumes from sleep, then the counter is up to date within 10 seconds of the network being available.
- **AC14** — Given the component is enabled and the island at rest, then `scripts/measure.ps1` meets every P2 budget.
- **AC15** — Given the component is disabled, then no network connection is opened by Notch and 002 AC10 holds.

## Impact on principles

- **P2 exception (approved 2026-12-04)**: "React to system events rather than polling". Microsoft Graph can only push change notifications to a public HTTPS endpoint, which a desktop application does not have, so the mailbox is checked every 60 seconds. Each check is a single small request: the unread counter and the 5 latest unread messages.
- At-rest CPU is measured as P2 defines it for a component with an approved periodic check.

## Impact on existing specs

- **001**: the expanded island no longer has a fixed 420 × 110 DIP size; its height follows its content (here, the mail list).
- **002**: the settings panel shows options under a component ("Notify on new mail" under Outlook 365), enabled only when the component is enabled; option states persist like component states.
