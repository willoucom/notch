# Project principles

Permanent rules. Every spec, every design and every code change complies with them. A design that has to break one says so explicitly and waits for a decision before any implementation.

## P1 — Native, no web

- Rust, Win32 / WinRT APIs through the `windows` crate.
- No web engine, no WebView, no UI framework.
- Every new dependency is justified in the `design.md` that introduces it (what it brings, cost in size and RAM).

## P2 — Measured frugality

Budgets checked by `scripts/measure.ps1` on a release build:

| Measure | Budget |
|---|---|
| CPU at rest (average over 10 s) | 0.0 % |
| CPU during an animation (average) | < 2 % of one core |
| Private memory at rest | < 10 MB |
| Private working set at rest | < 8 MB |

- The private working set counts only the memory that belongs to Notch. The full working set is not budgeted: it includes system DLL and font pages shared with other processes.
- At rest, the UI thread sleeps in `GetMessageW`: no timer, no polling, no rendering.
- A timer or a render only exists during a transient state (animation) and stops by itself.
- React to system events rather than polling for them.

## P3 — Unobtrusiveness

- The island never takes focus and does not appear in the taskbar or in Alt+Tab.
- Outside the visible shape, clicks go through to the windows below.

## P4 — Displays

- Per-monitor DPI (Per-Monitor V2): the shape is sharp and correctly sized at any scale.
- A change of resolution, scale or display layout repositions the island without a restart.

## P5 — English repository

- Everything in the repository is written in English: code, comments, specs, docs, scripts, commit messages.
- Only translation files contain other languages.
