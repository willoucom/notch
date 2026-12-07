# CAL — Calendar display

Depends on: CMP (components and settings panel), CLK (clock)

## Goal

Every calendar component (Outlook 365 calendar, spec OTC; and the next ones, such as Google Calendar) shows its next events in the island the same way: the next event in the collapsed island when it is about to start or in progress, and the next events in the expanded island. The user reads every calendar alike, whatever its service.

## Expected behavior

### What each calendar component provides

- Its icon, which tells its service apart from the others at a glance.
- Its texts: sign-in needed, administrator approval required.
- Where an event opens: the service's web calendar, in the default browser.
- How often and when its calendar is checked, and how the user signs in: these stay in the component's own spec.

Everything else below is the same for every calendar component.

### Which events

- Events of the next 7 days, including events in progress.
- Excluded: all-day events, cancelled events and events the user declined. Tentative events are included.
- Sorted by start time; events starting at the same time keep the calendar's order.
- "Starts in" and "in progress" states follow the clock between two checks: they do not wait for a check.

### Collapsed island

- When an event starts within 15 minutes: the component's icon followed by the time left, `10 min` (rounded up to the minute; `1 min` in the last minute), on the **left** of the collapsed island; the clock stays centered and the mail counters stay on the right.
- Otherwise, when an event is in progress: the component's icon followed by `now`, until the event ends.
- An event about to start takes precedence over one in progress.
- Otherwise: nothing is shown for the component.
- Several calendar components with something to show: only the most urgent indicator is shown, by the same rule (the event starting soonest, then one in progress); at the same urgency, the settings panel order applies.

### Expanded island

- The **3 next events** (in progress first), below the clock.
- Several components showing a list (calendar or mail): the lists follow the settings panel order.
- Each row shows the event title (cut with an ellipsis when too long), its time and, on a second line, its location when it has one.
- Time: `HH:MM–HH:MM` today, `dd/MM HH:MM` another day; an event in progress shows `now–HH:MM`.
- Clicking a row opens that event in the service's web calendar in the default browser.
- No event in the next 7 days: the list shows "No upcoming events".

### Errors

- Sign-in needed or refused: the expanded island shows the component's sign-in text, and clicking it starts the sign-in again.
- Administrator approval required: the expanded island shows the component's approval text, and clicking it starts the sign-in again.
- Network unavailable or service error: the last known list stays shown; normal display resumes at the next successful check.
- In every error state above, network unavailable included, nothing is shown for the component in the collapsed island.

### Several accounts

A calendar component may be signed in to several accounts of its service. Its calendar is then all of them together; with one account, nothing below applies and the display is the one above.

- The list holds the 3 next events of all the accounts together, sorted by start time. Each row also shows the address of its account, dimmed, on its second line, after the location when there is one, cut with an ellipsis when too long.
- An event present in the calendars of several accounts (e.g. an invitation received on two addresses) is listed once per account.
- The collapsed indicator follows the events of all the accounts together, except those of an account whose last check failed.
- An event opens in the service's web calendar in its own account.
- An account that needs a sign-in or an administrator approval: at the top of the list, one row per such account shows the component's sign-in or approval text, followed by the account's address; the 3 events of the other accounts follow. Clicking it starts the sign-in again for that account. The other accounts are not affected.

## Acceptance criteria

- **AC1** — Given a calendar component with 5 events in the next 7 days, when the island expands, then it shows the 3 next ones below the clock, sorted by start time, with title, time and location.
- **AC2** — Given an event in progress and a later one, when the island expands, then the event in progress comes first with `now–HH:MM`.
- **AC3** — Given an all-day event, a cancelled event and a declined event, then none of them is listed.
- **AC4** — Given an event starts in 10 minutes, then the collapsed island shows the component's icon and `10 min` on the left; one minute later it shows `9 min`, without waiting for a check.
- **AC5** — Given an event in progress and none starting within 15 minutes, then the collapsed island shows the component's icon and `now` until the event ends.
- **AC6** — Given no event starts within 15 minutes and none is in progress, then nothing is shown for the component in the collapsed island.
- **AC7** — Given the expanded list, when a row is clicked, then that event opens in the service's web calendar in the default browser.
- **AC8** — Given no event in the next 7 days, then the expanded island shows "No upcoming events".
- **AC9** — Given sign-in is needed, then nothing is shown for the component in the collapsed island and the expanded island shows the component's sign-in text; when it is clicked, then the sign-in starts again.
- **AC10** — Given the network is cut, then the last list stays shown and nothing is shown for the component in the collapsed island.
- **AC11** — Given two calendar components, one with an event in progress and the other with an event starting in 10 minutes, then the collapsed island shows only the second one's icon and `10 min` on the left.
- **AC12** — Given a calendar component and a mail component both enabled, then the expanded island shows both lists below the clock, in the settings panel order.
- **AC13** — Given Outlook 365 calendar alone is enabled, then it looks and behaves exactly as before this spec (OTC AC3 to AC13 hold).
- **AC14** — Given a calendar component signed in to two accounts with 2 events each in the next 7 days, when the island expands, then it shows the 3 next events of both, sorted by start time, each row with its account's address dimmed on its second line.
- **AC15** — Given a calendar component signed in to one account, then no row shows an account address (AC1 to AC13 hold).
- **AC16** — Given two accounts, one with an event starting in 10 minutes, then the collapsed island shows the component's icon and `10 min`, whichever account it belongs to.
- **AC17** — Given two accounts, when a row is clicked, then its event opens in the service's web calendar in its own account.
- **AC18** — Given two accounts, one of which needs a sign-in and the other has events, then the expanded island shows at the top the component's sign-in text followed by the first account's address, then the other account's events; when that row is clicked, then the sign-in starts again for that account only.

## Impact on existing specs

- **OTC**: its "Which events", "Collapsed island", "Expanded island" and "Errors" sections become this display, with the calendar icon and its own texts ("Sign in to see your calendar", "Your organization requires an administrator to approve Notch"), opening events in Outlook on the web. No behavior changes for the user; OTC's criteria stay as they are.
- **MBX**: none. Its lists follow the settings panel order with the calendar lists, as MBX already says.
- **SKL**: none. The collapsed island already shows indicators on its left (spec OTC).
- **CMP**: none; no new component or option in the settings panel.
