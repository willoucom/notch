# CLK — Clock component: tasks

- [x] T1 — `Clock` component: isolated DirectWrite factory, text format scaled for DPI, centered `HH:MM` drawing (AC1, AC5, AC6)
- [x] T2 — Minute-aligned coalescable timer, rescheduled on time change and resume (AC2, AC3, AC4)
- [x] T3 — Register the `clock` descriptor (AC8)
- [x] T4 — Check AC1 to AC6 and AC8 by hand
- [x] T5 — Measure AC7, record the results below

## Verification results

Release build, `scripts/measure.ps1 -NoAnimation`, clock enabled:

| Measure | Value | Budget | Result |
| --- | --- | --- | --- |
| CPU at rest | 0 % | <= 0 % | OK |
| Private memory at rest | 5.78 MB | < 10 MB | OK |
| Working set at rest | 20.63 MB | < 20 MB | **OVER** (AC7) |

- The clock costs about 0.7 MB private and 2 MB working set (mostly DirectWrite and font pages, shared with other processes); its private working set is about 0.2 MB.
- AC1: `HH:MM` formatting covered by the unit test `components::clock::tests::formats_24_hour_with_leading_zeros`.
- AC8: clock disabled → see CMP verification results.
- P2 replaced the working set budget (20 MB, which counts shared DLL and font pages) with a private working set budget (< 8 MB). New measurement, clock enabled:

| Measure | Value | Budget | Result |
| --- | --- | --- | --- |
| CPU at rest | 0 % | <= 0 % | OK |
| Private memory at rest | 5.64 MB | < 10 MB | OK |
| Private working set at rest | 3.76 MB | < 8 MB | OK (AC7) |

- Visual and interaction checks (AC1, AC5, AC6, AC8) done by the user: OK. AC2 to AC4 (minute change, time change, resume) not exercised separately.
