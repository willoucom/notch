# NTF — Notifications

Depends on: SKL (island skeleton), CMP (components and settings panel)

## Goal

One notification for the whole island: every component that has something to notify shows it the same way, with the same card and the same behavior. Each component's spec decides whether it sends notifications, when, and with what content; this spec defines how they show.

## Expected behavior

### Sending

- A component sends a notification only when its own spec says so (e.g. new mail, spec OTK). This spec adds no notification to any component.
- Notch itself sends a notification outside any component only when a spec says so (e.g. a new version is available, spec UPD); it shows like a component's notification.
- A notification has a title, an optional short note, a line of text and, optionally, what a click on it does; the component's spec defines them.
- Notifications have no setting of their own in the settings panel: turning a component's notifications on or off is an option of that component, when its spec provides one (e.g. "Notify on new mail", spec OTK).

### Showing

- When a notification arrives, the island expands at once and shows the clock and the notification card, and no component list, for 5 seconds; then it collapses.
- The island shows no tab header and no pin while a notification is shown (spec SKL, AC39, AC51).
- The card shows the title on its first line, the note on the right of the title, and the text on the second line; a title or a text too long for the card is cut with an ellipsis.
- The card looks the same whatever the component that sent it.
- While the mouse is over the island, the notification stays shown. When the mouse leaves, the island collapses; when it leaves before the notification's 5 seconds are up, the notification stays shown until they are, so that it can still be read.
- The notification never takes focus.
- Clicking the card does what the component's spec defines; when it defines nothing, the click does nothing.

### Several notifications

- A notification that arrives while another one is shown, or while the mouse is over the island, waits. It shows once the shown notification has ended and the mouse has left the island, for its own 5 seconds. Waiting notifications show one after the other, in order of arrival.
- The notifications of a component that is disabled are dropped, whether shown or waiting. The same holds for update notifications when "Check for updates" is unchecked (spec UPD).

### Minimized island and full-screen applications

- A notification shows while the island is minimized to a line (spec SKL): the island appears for it, then goes back to the line.
- This holds over a full-screen application too.

### At rest

- Once the last notification has ended, nothing is left running for notifications: no timer, no card kept in memory.

## Acceptance criteria

- **AC1** — Given the island collapsed and the mouse away from it, when a component sends a notification, then the island expands at once with the clock and the card (title, note on the right of the title, text below) and no component list, for 5 seconds, then collapses, without taking focus.
- **AC2** — Given a notification whose title and text are longer than the card, then both are cut with an ellipsis on one line each.
- **AC3** — Given a notification is shown, when the mouse enters the island and stays, then it stays expanded; when the mouse leaves after the notification's 5 seconds, then it collapses at once; when it leaves before, then the island stays expanded until the 5 seconds are up, then collapses.
- **AC4** — Given the mouse is over the island, when a notification arrives, then it is not shown while the mouse stays; when the mouse leaves, then the island stays expanded and shows it for 5 seconds.
- **AC5** — Given a notification is shown, when two more arrive, then each one shows after the previous one, in order of arrival, for 5 seconds each.
- **AC6** — Given a notification that defines a click, when its card is clicked, then that action happens; given a notification that defines none, when its card is clicked, then nothing happens.
- **AC7** — Given notifications of a component are shown or waiting, when that component is disabled in the settings panel, then none of them shows any more.
- **AC8** — Given the island minimized to a line, when a notification arrives, then the island shows it, then goes back to the line.
- **AC9** — Given an application full screen on the island's monitor, when a notification arrives, then it shows over that application, then the island goes back to the line.
- **AC10** — Given a simulated notification (debug build, SKL AC16) and a new mail notification (OTK AC8), then both cards have the same position, size and text styles.
- **AC11** — Given the last notification has ended, when the island has been at rest for 10 s, then no notification timer is left and `scripts/measure.ps1` meets every P2 budget.
- **AC12** — Given update notifications (spec UPD) are shown or waiting, when "Check for updates" is unchecked in the settings panel, then none of them shows any more.

## Impact on existing specs

- Amended by **UPD**: Notch itself sends update notifications, outside any component (AC12).
- **MBX**: the new mail notification is an NTF notification. MBX keeps what is its own: when a mailbox notifies (AC8, AC13), its content (sender as title, "and N more" as note, subject as text, AC7), its click and the "Notify on new mail" option (AC9). The 5-second display of MBX AC6 is now NTF AC1. MBX AC14 (the notifications of two mailboxes shown together) is replaced by NTF AC5: they show one after the other, in order of arrival.
- **OTK**: AC8 refers to NTF AC1 for the display, and says that clicking the notification opens the message, as MBX does.
- **SKL**: "Notifications while minimized" (AC23, AC24) now holds for every notification (NTF AC8, AC9). The simulated notification (AC15 to AC18) is an NTF notification: when the mouse is over the island at that moment, it now waits until the mouse leaves (NTF AC4) instead of not showing; the rest of its behavior is unchanged. In the simulated mail scenario (AC30, AC31), the notifications of the two simulated mailboxes show one after the other.
- **CMP**: unchanged; no new component or option in the settings panel.
