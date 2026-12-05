# SKL — Skeleton: tasks

- [x] T1 — Cargo project, optimized release profile (P2)
- [x] T2 — Damped spring `Spring` (AC2, AC3, AC4); removed on 2026-12-04, see the spec's Changes
- [x] T3 — Software Direct2D rendering into a DIB + `UpdateLayeredWindow` (AC1, AC6)
- [x] T4 — Topmost non-activating layered window, DPI placement (AC1, AC5, AC7, AC8)
- [x] T5 — Hover, single-frame shape switch, right click to quit (AC2, AC3, AC9, AC10, AC11)
- [x] T6 — Build in debug and release, fix errors
- [x] T7 — Check AC1 to AC8 and AC11 by hand
- [x] T8 — Check AC9 and AC10 with `scripts/measure.ps1`, record the results below

## Revision 2026-12-05: simulated notifications in debug builds

T9 to T14 are reserved for minimizing to a line (issue #16), written on another branch.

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
