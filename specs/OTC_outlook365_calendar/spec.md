# OTC — Outlook 365 calendar component

Depends on: CMP (components and settings panel), OTK (Outlook 365 sign-in), CAL (calendar display)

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
- A check or a sign-in that fails is also written to the log, with its cause (spec LOG); what the component shows is unchanged.

### Display

The events shown, the collapsed indicator, the list and the error states are the calendar display of spec CAL, with:

- icon: a calendar icon;
- sign-in needed or refused: "Sign in to see your calendar";
- administrator approval required by the user's organization: "Your organization requires an administrator to approve Notch";
- an event opens in Outlook on the web.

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

- **P2 exception (approved)**: as for OTK, Microsoft Graph cannot push changes to a desktop application, so the calendar is checked every 5 minutes, one small request per check. Between checks, the collapsed indicator follows the clock with a one-shot timer that only fires when the indicator changes (an event entering the 15-minute window, each minute before its start, a start, an end).
- Memory share (P2): private memory < 3 MB, private working set < 3 MB.

## Impact on existing specs

- **SKL**: the collapsed island shows indicators on its left as well as on its right.
- **CMP**: AC9 also lists Outlook 365 calendar among the components disabled on first launch.
- **OTK**: none for the user. Notch's registration with Microsoft gains the read-only calendar permission (`docs/maintainer/outlook365-registration.md`).
- **CAL**: the display of the events, first described here, is shared with the other calendar components; its behavior is unchanged.

## Changes

- The display of the events is spec CAL (issue #9): the "Which events", "Collapsed island", "Expanded island" and "Errors" sections become its "Display" section. No behavior changes.
