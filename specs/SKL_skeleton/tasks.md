# SKL — Skeleton: tasks

- [x] T1 — Cargo project, optimized release profile (P2)
- [x] T2 — Damped spring `Spring` (AC2, AC3, AC4); removed on 2026-12-04, see the spec's Changes
- [x] T3 — Software Direct2D rendering into a DIB + `UpdateLayeredWindow` (AC1, AC6)
- [x] T4 — Topmost non-activating layered window, DPI placement (AC1, AC5, AC7, AC8)
- [x] T5 — Hover, single-frame shape switch, right click to quit (AC2, AC3, AC9, AC10, AC11)
- [x] T6 — Build in debug and release, fix errors
- [x] T7 — Check AC1 to AC8 and AC11 by hand
- [x] T8 — Check AC9 and AC10 with `scripts/measure.ps1`, record the results below

## Revision 2026-12-05: minimize to a line

- [x] T9 — `src/fullscreen.rs` and `examples/fullscreen_probe.rs`; check with the probe that `ABN_FULLSCREENAPP` comes for borderless and exclusive full screen, on Alt+Tab, and on which monitor; check a topmost window over exclusive full screen (design risk; AC17 to AC21)
- [x] T10 — `LINE` shape, minimized state, double click and held single click (AC12 to AC15)
- [x] T11 — Full-screen minimizing in the island from `src/fullscreen.rs` (AC16 to AC21)
- [x] T12 — Build in debug and release, `cargo clippy`, fix findings
- [x] T13 — Check AC12 to AC21 by hand
- [x] T14 — Check AC22 with `scripts/measure.ps1`, record the results below

## Revision 2026-12-05: simulated notifications in debug builds

- [x] T15 — "Simulate new mail" menu entry and `MenuCommand::SimulateMail`, debug builds only (AC23)
- [x] T16 — `src/components/simulation.rs`: the simulated card; `Components::simulate` and `Components::end_peek` (AC24)
- [x] T17 — Island: 10-second one-shot timer, peek unless the mouse is over the island, `end_peek` on collapse (AC24, AC25)
- [x] T18 — Build in debug and release, `cargo clippy`, fix findings
- [x] T19 — Check AC23 to AC25 by hand on Windows, record the results below

## Verification results

2026-12-04, release build (127 KB), `scripts/measure.ps1 -NoAnimation`:

| Measure | Value | Budget | Result |
| --- | --- | --- | --- |
| CPU at rest | 0 % | <= 0 % | OK (AC9) |
| Private memory at rest | 3.85 MB | < 10 MB | OK (AC9) |
| Working set at rest | 15.87 MB | < 20 MB | OK (AC9) |

2026-12-04, release build, `scripts/measure.ps1` (cursor moved in and out of the island every 700 ms for 10 s):

| Measure | Value | Budget | Result |
| --- | --- | --- | --- |
| CPU at rest | 0 % | <= 0 % | OK (AC9) |
| Private memory at rest | 3.91 MB | < 10 MB | OK (AC9) |
| Working set at rest | 15.17 MB | < 20 MB | OK (AC9) |
| CPU during animations | 0.59 % | < 2 % | OK (AC10) |

2026-12-05, checked by hand on Windows by the user:

| Criterion | Result |
| --- | --- |
| AC1 to AC8 | OK |
| AC11 | Covered by CMP AC2 and CMP AC3 (spec CMP delivered on 2026-12-04) |

2026-12-05, revision "simulated notifications", debug build of commit 0c90fc0 checked by hand on Windows by the user (T19):

| Criterion | Result |
| --- | --- |
| AC23 | OK |
| AC24 | OK |
| AC25 | OK |

### Full-screen probe (T9)

2026-12-05, `cargo run --example fullscreen_probe`, two monitors:

| Case | `ABN_FULLSCREENAPP` received | Topmost probe window |
| --- | --- | --- |
| Borderless full-screen window opened on the primary monitor, then closed | `TRUE` (foreground: that window, primary monitor), then `FALSE` | Visible over it |
| Alt+Tab away from that window, then back | `FALSE`, then `TRUE` | — |
| Borderless full-screen window on the secondary monitor, opened then closed | None | — |
| Game in exclusive full screen (by the user): start, Alt+Tab away and back, quit | `TRUE`, `FALSE`, `TRUE` at start; `FALSE` then `TRUE` on Alt+Tab; `FALSE` on quit | Visible over it |

### Manual checks (T13)

2026-12-05, release build, scripted borderless full-screen window, screenshots of the top of the primary monitor:

| Criterion | Step | Island |
| --- | --- | --- |
| AC15 | Notch started | Collapsed, normal state |
| AC18 | Full-screen window in the foreground on the primary monitor | Line |
| AC19 | Alt+Tab away | Collapsed, normal state |
| AC18 | Alt+Tab back to the full-screen window | Line |
| AC19 | Full-screen window closed | Collapsed, normal state |
| AC21 | Full-screen window in the foreground on the secondary monitor | Collapsed, normal state |

2026-12-05, release build, checked by hand on Windows by the user:

| Criterion | Result |
| --- | --- |
| AC12 to AC14 | OK |
| AC20 | OK |

2026-12-05, debug build, notification simulated with "Simulate new mail" (AC23 to AC25), checked by hand on Windows by the user:

| Criterion | Result |
| --- | --- |
| AC16 | OK |
| AC17 | OK, over a game in exclusive full screen |

### Budgets (T14)

2026-12-05, release build, `scripts/measure.ps1 -NoToggle`, island minimized by a scripted borderless full-screen window opened during the settle delay (line checked on a screenshot during the measurement):

| Measure | Value | Budget | Result |
| --- | --- | --- | --- |
| CPU at rest | 0 % | <= 0 % | OK (AC22) |
| Private memory at rest | 5.8 MB | < 10 MB | OK (AC22) |
| Private working set at rest | 3.91 MB | < 8 MB | OK (AC22) |
