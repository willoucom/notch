# OTK — Outlook 365 component

Depends on: CMP (components and settings panel), CLK (clock), MBX (mailbox display)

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
- A check or a sign-in that fails is also written to the log, with its cause (spec LOG); what the component shows is unchanged.

### Display

The counter, the list, the new mail notification, the "Notify on new mail" option and the error states are the mailbox display of spec MBX, with:

- icon: an envelope (Windows "Mail" glyph);
- empty list: "No unread mail";
- sign-in needed or refused: "Sign in to see your mail";
- administrator approval required by the user's organization: "Your organization requires an administrator to approve Notch";
- a message opens in Outlook on the web, which marks it as read when it opens.

### Disabled

- A disabled Outlook 365 component makes no network request, holds no token and no message data, and runs no timer (CMP AC10).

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
- **AC8** — Given notifications are on, when a new message arrives, then within 60 seconds the island shows a notification (NTF AC1) with its sender and subject; when it is clicked, then that message opens in Outlook on the web.
- **AC9** — Given 2 new messages arrive between two checks, then the notification shows the most recent one and "and 1 more".
- **AC10** — Given unread messages exist when the application starts, then no notification is shown for them.
- **AC11** — Given "Notify on new mail" is unchecked, when a new message arrives, then the counter and list update but the island does not expand; the option state survives a restart.
- **AC12** — Given the network is cut, then the last counter and list stay shown with a dimmed icon; when the network comes back, then they are up to date within 60 seconds, without waiting for the next periodic check.
- **AC13** — Given the computer resumes from sleep, then the counter is up to date within 10 seconds of the network being available.
- **AC14** — Given the component is enabled and the island at rest, then `scripts/measure.ps1` meets every P2 budget.
- **AC15** — Given the component is disabled, then no network connection is opened by Notch and CMP AC10 holds.

## Impact on principles

- **P2 exception (approved)**: "React to system events rather than polling". Microsoft Graph can only push change notifications to a public HTTPS endpoint, which a desktop application does not have, so the mailbox is checked every 60 seconds. Each check is a single small request: the unread counter and the 5 latest unread messages.
- At-rest CPU is measured as P2 defines it for a component with an approved periodic check.
- Memory share (P2): private memory < 4 MB, private working set < 3 MB.

## Impact on existing specs

- **SKL**: the expanded island no longer has a fixed 420 × 110 DIP size; its height follows its content (here, the mail list).
- **MBX**: the display of the unread mail, first described here, is shared with the other mail components; its behavior is unchanged.
- **CMP**: the settings panel shows options under a component ("Notify on new mail" under Outlook 365), enabled only when the component is enabled; option states persist like component states.

## Changes

- The new mail notification is an island notification (spec NTF, issue #28): AC8 refers to NTF for its display and says that clicking it opens the message.
