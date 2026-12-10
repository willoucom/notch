# Project principles

Permanent rules. Every spec, every design and every code change complies with them. A design that has to break one says so explicitly and waits for a decision before any implementation.

## P1 — Native, no web

- Rust, Win32 / WinRT APIs through the `windows` crate.
- No web engine, no WebView, no UI framework.
- Every new dependency is justified in the `design.md` that introduces it (what it brings, cost in size and RAM).

## P2 — Measured frugality

Budgets checked by `scripts/measure.ps1` on the measurement build with the fixed data set, after the tab switches (spec SKL, AC57, AC61):

| Measure | Budget |
| --- | --- |
| CPU at rest (average over 10 s) | 0.0 % |
| CPU while expanding and collapsing every 700 ms (average) | < 2 % of one core |
| Private memory at rest | < base + shares of the enabled components |
| Private working set at rest | < base + shares of the enabled components |

| Memory base: the island, the clock and the update checks | Private memory | Private working set |
| --- | --- | --- |
| Base | < 11 MB | < 8 MB |

- Every component other than the clock declares its memory share in the "Impact on principles" section of its spec: the private memory and private working set it adds to the base, measured with the fixed data set after the tab switches. The share is approved with the spec; a component that needs more changes its spec first.
- The shares add up: with several components enabled, the budget is the base plus each one's share.
- The private working set counts only the memory that belongs to Notch. The full working set is not budgeted: it includes system DLL and font pages shared with other processes.
- At rest, the UI thread sleeps in `GetMessageW`: no timer, no polling, no rendering.
- A timer or a render only exists during a transient state and stops by itself.
- No animation: a change of shape or content is drawn in a single frame.
- React to system events rather than polling for them. A periodic check is an exception approved in the spec that needs it.
- A component with an approved periodic check is measured at rest over 120 s (`scripts/measure.ps1 -IdleSeconds 120`); its at-rest CPU budget is < 0.1 % of one core.

## P3 — Unobtrusiveness

- The island never takes focus and does not appear in the taskbar or in Alt+Tab.
- Outside the visible shape, clicks go through to the windows below.

## P4 — Displays

- Per-monitor DPI (Per-Monitor V2): the shape is sharp and correctly sized at any scale.
- A change of resolution, scale or display layout repositions the island without a restart.

## P5 — English repository

- Everything in the repository is written in English: code, comments, specs, docs, scripts, commit messages.
- Only translation files contain other languages.

## P6 — Zero user setup

- The user configures nothing outside the settings panel: no step in an online admin portal (e.g. Microsoft Entra), no file to edit, no key or identifier to copy.
- A component that needs an online service relies on a registration made once by the author of Notch (`docs/maintainer/`). The service's own sign-in or consent dialog is the only extra step a user may see.
