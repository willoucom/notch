# OTC — Outlook 365 calendar component

Status: **delivered**

Depends on: CMP (components and settings panel), OTK (Outlook 365 sign-in)

## Goal

Show the next events of the user's Microsoft 365 work calendar in the island: the 3 next events in the expanded island, each opening in Outlook on the web, and the next event in the collapsed island when it is about to start or in progress.

## Expected behavior

### Component

- "Outlook 365 calendar" is a component of its own in the settings panel, independent of the Outlook 365 (mail) component: either can be enabled without the other.
- Disabled on first launch, like Outlook 365: enabling it signs in (CMP AC9).

### Account and access

- The calendar is the default calendar of the Microsoft 365 work account known to Windows, the same account as the Outlook 365 component.
- Access is read-only on the user's own calendar.
- **The user configures nothing**: checking "Outlook 365 calendar" in the settings panel is enough.
- The first time the component is enabled, Windows shows its sign-in / consent dialog once, asking to read the calendar. Afterwards, access is silent, including after a restart.
- The organization's approval policy, the absence of any stored token or password, and in-memory-only event data are as in OTK.

### Checking the calendar

- While the component is enabled, the calendar is checked **every 5 minutes**.
- An immediate check also happens when the component is enabled, when the computer resumes from sleep and when the network comes back.
- Events added, moved or cancelled elsewhere appear at the next check.
- "Starts in" and "in progress" states follow the clock between two checks: they do not wait for a check.

### Which events

- Events of the next 7 days, including events in progress.
- Excluded: all-day events, cancelled events and events the user declined. Tentative events are included.
- Sorted by start time; events starting at the same time keep the calendar's order.

### Collapsed island

- When an event starts within 15 minutes: a calendar icon followed by the time left, `10 min` (rounded up to the minute; `1 min` in the last minute), on the **left** of the collapsed island; the clock stays centered and the mail counter stays on the right.
- Otherwise, when an event is in progress: the calendar icon followed by `now`, until the event ends.
- An event about to start takes precedence over one in progress.
- Otherwise: nothing is shown for the calendar.

### Expanded island

- The **3 next events** (in progress first), below the clock, in the same list area as the mail; when both components are enabled, the order of the settings panel applies.
- Each row shows the event title (cut with an ellipsis when too long), its time and, on a second line, its location when it has one.
- Time: `HH:MM–HH:MM` today, `dd/MM HH:MM` another day; an event in progress shows `now–HH:MM`.
- Clicking a row opens that event in Outlook on the web in the default browser.
- No event in the next 7 days: the list shows "No upcoming events".

### Errors

- As in OTK: "Sign in to see your calendar" when sign-in is needed or refused, the administrator approval message when the organization requires it (a click starts the sign-in again), and the last known list when the network or the service is unavailable.
- In error states, nothing is shown for the calendar in the collapsed island.

### Disabled

- A disabled Outlook 365 calendar component makes no network request, holds no token and no event data, and runs no timer (CMP AC10).

## Acceptance criteria

- **AC1** — Given the component is enabled for the first time, then Windows shows a sign-in / consent dialog once; given it was accepted, when the application restarts, then no dialog is shown.
- **AC2** — Given only "Outlook 365 calendar" is enabled, then the calendar works without the mail component, and the reverse holds.
- **AC3** — Given 5 events in the next 7 days, when the island expands, then it shows the 3 next ones, sorted by start time, with title, time and location.
- **AC4** — Given an event in progress and a later one, when the island expands, then the event in progress comes first with `now–HH:MM`.
- **AC5** — Given an all-day event, a cancelled event and a declined event, then none of them is listed.
- **AC6** — Given an event starts in 10 minutes, then the collapsed island shows the calendar icon and `10 min` on the left; one minute later it shows `9 min`, without waiting for a check.
- **AC7** — Given an event in progress and none starting within 15 minutes, then the collapsed island shows the calendar icon and `now` until the event ends.
- **AC8** — Given no event starts within 15 minutes and none is in progress, then nothing is shown for the calendar in the collapsed island.
- **AC9** — Given the expanded list, when a row is clicked, then that event opens in Outlook on the web in the default browser.
- **AC10** — Given an event is added in Outlook on the web, then it appears within 5 minutes.
- **AC11** — Given no event in the next 7 days, then the expanded island shows "No upcoming events".
- **AC12** — Given the network is cut, then the last list stays shown; when the network comes back, then it is up to date within 60 seconds, without waiting for the next periodic check.
- **AC13** — Given the mail and calendar components are both enabled, then the expanded island shows both lists below the clock, in the settings panel order.
- **AC14** — Given the component is enabled and the island at rest, then `scripts/measure.ps1 -IdleSeconds 120` meets every P2 budget, with both Outlook 365 components enabled.
- **AC15** — Given the component is disabled, then no network connection is opened for the calendar and CMP AC10 holds.

## Impact on principles

- **P2 exception (approved 2026-12-04)**: as for OTK, Microsoft Graph cannot push changes to a desktop application, so the calendar is checked every 5 minutes, one small request per check. Between checks, the collapsed indicator follows the clock with a one-shot timer that only fires when the indicator changes (an event entering the 15-minute window, each minute before its start, a start, an end).

## Impact on existing specs

- **SKL**: the collapsed island shows indicators on its left as well as on its right.
- **CMP**: AC9 also lists Outlook 365 calendar among the components disabled on first launch.
- **OTK**: none for the user. Notch's registration with Microsoft gains the read-only calendar permission (`docs/maintainer/outlook365-registration.md`).
