# CLK — Clock component

Depends on: CMP (components and settings panel)

## Goal

Show the current time in the island, as the first component.

## Expected behavior

- Component name in the settings panel: "Clock".
- Shows the system local time as hours and minutes in 24-hour format, `HH:MM` with leading zeros (e.g. `09:05`, `23:41`).
- White text, centered in the island's top row: the whole collapsed island, and the row at the top of the expanded island, above the component lists and the tab headers (spec SKL, "Tabs"). The text stays sharp at every display scale.
- The displayed minute changes at the same moment as the Windows taskbar clock.
- The time is correct right after a manual time change, a time zone change, a daylight saving time switch and a resume from sleep or hibernation.
- While enabled, the clock wakes the application at most once per minute, plus once per system time event listed above.

## Acceptance criteria

- **AC1** — Given the clock is enabled, then the island shows the current local time as `HH:MM` in 24-hour format, with leading zeros.
- **AC2** — Given the clock is enabled, when the system minute changes, then the displayed time changes within one second of the taskbar clock.
- **AC3** — Given the clock is enabled, when the system time or time zone is changed manually, then the displayed time is updated within one second.
- **AC4** — Given the clock is enabled, when the computer resumes from sleep, then the displayed time is correct within one second of resuming.
- **AC5** — Given the clock is enabled, when the island expands or collapses, then the time stays centered in the island's top row and readable in both shapes.
- **AC6** — Given a display at 100 %, 150 % then 200 % scale, then the text is sharp and keeps the same size in DIPs.
- **AC7** — Given the clock is enabled and the island at rest, then `scripts/measure.ps1` meets every P2 budget.
- **AC8** — Given the clock is disabled through the settings panel, then nothing is displayed in the island and CMP AC10 holds.
