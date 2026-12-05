# SKL — Island skeleton

Status: **delivered** (revised 2026-12-05: minimize to a line)

## Goal

A black island stuck to the top edge of the primary monitor, which expands on hover and collapses when the mouse leaves. It is the base on which the next modules (media, notifications, indicators) will display their content.

The island often covers other applications: the user can minimize it to a thin line at the very top of the screen, and it minimizes by itself while an application is full screen on its monitor.

## Expected behavior

- On launch, a black shape appears at the top of the primary monitor, horizontally centered, stuck to the top edge. Only its bottom corners are rounded.
- Collapsed shape: 200 × 32 DIP, radius 14 DIP.
- Expanded shape: 420 DIP wide, radius 28 DIP; 110 DIP high at least, higher when a component shows content below the clock (spec OTK).
- The island switches from one shape to the other at once, with no animation: no intermediate shape is drawn.
- Components may show indicators on the left and on the right of the collapsed island, around the clock (specs OTK, OTC).
- Right-clicking the island opens the Settings / Quit menu (spec CMP).

### Minimizing to a line

- Double-clicking the island minimizes it: only a thin black line remains, stuck to the top edge of the screen, horizontally centered where the island was.
- Line: 200 × 4 DIP, the width of the collapsed island.
- While minimized, hovering the line shows the island as when it is not minimized: the mouse is over it, so it expands. When the mouse leaves the island, it goes back to the line.
- Double-clicking the island shown this way restores its normal state: it no longer goes back to the line when the mouse leaves. This holds over a full-screen application too: the island then stays in its normal state until an application goes full screen again.
- The minimized state is not kept: Notch always starts with the island in its normal state.
- The line, like the island, never takes focus; outside the line, clicks go through to the windows below.

### Notifications while minimized

- A notification (new mail, spec OTK) still shows while the island is minimized: the island appears for the notification, then goes back to the line.
- This holds over a full-screen application too.

### Full-screen applications

- When an application goes full screen, borderless or exclusive, on the island's monitor, the island minimizes as if double-clicked.
- It comes back when that application leaves the foreground (e.g. Alt+Tab) or closes.
- An island the user minimized by double-click before stays minimized when the full-screen application leaves.
- Full-screen detection reacts to system events; it adds no periodic check (P2).

### Simulated notifications (debug builds)

The island notification (OTK, "New mail notification") can only be seen with a Microsoft 365 work account and a mail arriving. Debug builds can simulate it, so that the scenarios that depend on it can be tested on any computer.

- In a debug build, the Settings / Quit menu (tray icon or island) has one more entry: **Simulate new mail**. Release builds do not have it.
- Choosing it shows, 10 seconds later, a new mail notification with a sample sender and subject (`Notch (simulated)`, `Simulated new mail`). The delay leaves time to move the mouse away from the island, minimize it or bring a full-screen application to the front.
- The simulated notification behaves like a real one (OTK AC8): the island expands for 5 seconds, stays expanded while the mouse is over it, then collapses; it never takes focus. When the mouse is over the island at that moment, it is not shown, as for a real one.
- It works without any Microsoft 365 account and whether the Outlook 365 component is enabled or not. It makes no network request, and changes neither the unread counter nor the mail list. Clicking it does nothing.
- It ignores the "Notify on new mail" option: it is an explicit request.
- Choosing the entry again before the notification shows restarts the 10-second delay; only one notification shows.

## Acceptance criteria

- **AC1** — Given the application is running, when nothing happens, then the collapsed island is visible at the top center of the primary monitor.
- **AC2** — Given the collapsed island, when the mouse enters the shape, then it expands at once.
- **AC3** — Given the expanded island, when the mouse leaves the shape, then it collapses at once.
- **AC4** — Given a quick enter then leave, then the island ends collapsed, with no intermediate shape drawn.
- **AC5** — Given an active window (e.g. an editor), when the island is clicked, then the active window keeps the focus.
- **AC6** — Given a transparent area of the island surface, when it is clicked, then the click reaches the window below.
- **AC7** — Given the application is running, then it appears neither in the taskbar nor in Alt+Tab.
- **AC8** — Given a display at 100 %, 150 % then 200 % scale, then the island is sharp and keeps its DIP dimensions; a scale change at runtime repositions it.
- **AC9** — Given the island has been at rest for 10 s, then `scripts/measure.ps1` measures 0.0 % CPU and the P2 memory budgets are met.
- **AC10** — Given the island expands and collapses every 700 ms (`notch.exe --measure-toggle`, used by `scripts/measure.ps1`), then the average CPU stays under 2 % of one core.
- **AC11** — Replaced by CMP AC2 (right click opens the menu) and CMP AC3 (Quit exits).
- **AC12** — Given the island in its normal state, when it is double-clicked, then only a 200 × 4 DIP line remains at the top center of the screen.
- **AC13** — Given the minimized island, when the mouse enters the line, then the island shows as in its normal state; when the mouse leaves the island, then it goes back to the line.
- **AC14** — Given the island shown by hovering the line, when it is double-clicked, then it is back in its normal state and no longer goes back to the line when the mouse leaves.
- **AC15** — Given the island was minimized, when Notch restarts, then the island is in its normal state.
- **AC16** — Given the minimized island and notifications on, when a new mail arrives (OTK AC8), then the island shows the notification, then goes back to the line.
- **AC17** — Given an application full screen on the island's monitor, when a notification arrives, then it shows over that application, then the island goes back to the line.
- **AC18** — Given the island in its normal state, when an application goes full screen (borderless or exclusive) on the island's monitor, then the island minimizes.
- **AC19** — Given the island minimized by a full-screen application, when that application leaves the foreground or closes, then the island is back in its normal state.
- **AC20** — Given the island minimized by double-click, when an application goes full screen then leaves the foreground, then the island stays minimized.
- **AC21** — Given an application full screen on another monitor than the island's, then the island stays in its normal state.
- **AC22** — Given the island minimized, by double-click or by a full-screen application, at rest for 10 s, then `scripts/measure.ps1` meets every P2 budget.
- **AC23** — Given a debug build, when the menu opens, then it shows "Simulate new mail"; given a release build, then it shows only "Settings…" and "Quit".
- **AC24** — Given a debug build, no Microsoft 365 account and the Outlook 365 component disabled, when "Simulate new mail" is chosen and the mouse leaves the island, then 10 seconds later the island expands with "Notch (simulated)" and "Simulated new mail" for 5 seconds, without taking focus, then collapses; no network request is made.
- **AC25** — Given a debug build and a simulated notification is shown, when the mouse stays over the island, then it stays expanded; when the mouse leaves, then it collapses.

## Impact on existing specs

- **CMP**: in debug builds only, the menu has a third entry, "Simulate new mail" (CMP AC2 holds for release builds).
- **OTK**: unchanged. The simulated notification uses the same island notification as OTK AC8, without its mail check.

## Changes

- 2026-12-05: minimizing to a line, by double-click or when an application goes full screen (AC12 to AC22, issue #16).
- 2026-12-05: simulated notifications in debug builds (AC23 to AC25), to test the notification scenarios without a Microsoft 365 account (issue #19).
- 2026-12-04: the spring animation is removed. Each frame costs 1.5 to 2.5 ms of CPU whatever its content, and an animation draws about 15 of them: 3 to 5 % of one core while expanding and collapsing, over the P2 budget (measurements in `specs/OTC_outlook365_calendar/tasks.md`).
