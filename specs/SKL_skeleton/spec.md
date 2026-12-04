# SKL — Island skeleton

Status: **delivered** (written after the fact from the initial code)

## Goal

A black island stuck to the top edge of the primary monitor, which expands on hover and collapses when the mouse leaves. It is the base on which the next modules (media, notifications, indicators) will display their content.

## Expected behavior

- On launch, a black shape appears at the top of the primary monitor, horizontally centered, stuck to the top edge. Only its bottom corners are rounded.
- Collapsed shape: 200 × 32 DIP, radius 14 DIP.
- Expanded shape: 420 DIP wide, radius 28 DIP; 110 DIP high at least, higher when a component shows content below the clock (spec OTK).
- The island switches from one shape to the other at once, with no animation: no intermediate shape is drawn.
- Components may show indicators on the left and on the right of the collapsed island, around the clock (specs OTK, OTC).
- Right-clicking the island opens the Settings / Quit menu (spec CMP).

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

## Changes

- 2026-12-04: the spring animation is removed. Each frame costs 1.5 to 2.5 ms of CPU whatever its content, and an animation draws about 15 of them: 3 to 5 % of one core while expanding and collapsing, over the P2 budget (measurements in `specs/OTC_outlook365_calendar/tasks.md`).
