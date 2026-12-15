# OTC — Outlook 365 calendar component: tasks

- [x] T1 — Shared `app/src/microsoft365/` (auth with a scope, Graph client, time helpers, generic worker, `open_link`); Outlook 365 mail moved onto it, `list.rs` shared drawing; no mail behavior change (OTK AC2–AC12, OTC AC2)
- [x] T2 — Calendar request and parsing with filtering (`events.rs`), checked with `app/examples/outlook365_probe.rs` on the author's machine (AC1, AC3, AC5)
- [x] T3 — Framework: left indicators, spacing between bodies (AC6, AC13)
- [x] T4 — `Outlook365Calendar` component: state from the clock, list, indicator, one-shot timer, link opening (AC3, AC4, AC6–AC9, AC11)
- [x] T5 — Error states and network return (AC12)
- [x] T6 — Update specs SKL and CMP, maintainer registration doc (`Calendars.Read`)
- [x] T7 — Check AC1 to AC13 by hand
- [x] T8 — Measure AC14 (`measure.ps1 -IdleSeconds 120`, both Outlook 365 components enabled) and AC15, record the results below

## Verification results

### Probe (T2)

`app/examples/outlook365_probe.rs`, same work account as OTK:

| Step | Result |
| --- | --- |
| Mail: silent sign-in (shared code, `Mail.Read`) | OK, no dialog |
| Mail: Graph `$batch` | OK, counter and messages parsed |
| Calendar: silent sign-in (`Calendars.Read`), first run | sign-in required → Windows consent dialog |
| Calendar: interactive consent, then silent again | OK |
| Calendar: `calendarView` over 7 days | OK, 4 events kept after filtering, times converted to local, links on `outlook.office365.com` |

### Manual checks (T7)

Release build, by the author: enabling from the settings panel, event list below the mail list, row opening in Outlook on the web, `N min` then `now` indicator on the left of the collapsed island, filtering of all-day, cancelled and declined events work as specified.

Per criterion (the display moved to spec CAL afterwards, with its unit tests):

| AC | Covered by |
| --- | --- |
| AC1 | Probe (T2): consent dialog once, then silent; manual check (T7) |
| AC2 | Manual check of the shared worker (below, "Lightening") |
| AC3, AC4 | Manual check (T7); unit tests `components::calendar::tests::lists_three_next_events` and `row_times` |
| AC5 | Manual check (T7); unit test `components::outlook365_calendar::events::tests::filters_and_sorts_events` |
| AC6, AC7 | Manual check (T7); unit test `components::calendar::tests::indicator_rules` |
| AC8 | Unit test `components::calendar::tests::indicator_rules` (no event, no indicator) |
| AC9 | Manual check (T7); `microsoft365::tests::only_outlook_web_links_open` |
| AC10 | Read in the code: the job's period is 5 minutes (`outlook365_calendar/mod.rs`) |
| AC11 | Unit test `components::calendar::tests::no_upcoming_events` |
| AC12 | Unit test `components::calendar::tests::network_cut_keeps_the_list_and_hides_the_indicator`; the check when the network comes back is read in the code (`microsoft365/worker.rs`) |
| AC13 | Manual check (T7): event list below the mail list |
| AC14, AC15 | Measured below |

### Budgets (T8)

Release build, clock, Outlook 365 and Outlook 365 calendar enabled, `scripts/measure.ps1 -IdleSeconds 120`:

| Measure | Value | Budget | Result |
| --- | --- | --- | --- |
| CPU at rest (120 s, periodic checks) | 0.03 % | < 0.1 % | OK |
| Private memory at rest | 9.55 MB | < 10 MB | OK |
| Private working set at rest | 7.11 MB | < 8 MB | OK |
| CPU during animations | 1.91 % | < 2 % | OK |

AC15, 8 s after launch:

| Settings | TCP connections | Private memory | Threads |
| --- | --- | --- | --- |
| Mail and calendar | 4 | 9.90 MB | 15 |
| Mail only | 2 | 8.32 MB | 13 |
| Calendar only | 2 | 8.29 MB | 13 |
| Every component disabled | 0 | 4.88 MB | 8 |

The calendar adds about 1.6 MB of private memory on top of the mail component, more than the 1 MB expected in D4: the budgets hold, with little margin left. Every component disabled: 4.88 MB, against 4.89 MB for the build without components (CMP AC10 holds).

### Lightening (D5, D6, D7)

Release build, private memory 10 s after launch:

| Settings | Before | After D5 + D6 | Threads after | TCP connections after |
| --- | --- | --- | --- | --- |
| Mail only | 7.84 MB | 7.86 MB | 13 | 2 |
| Mail and calendar | 9.38 MB | 8.45 MB | 13 | 2 |
| Clock, mail and calendar | 9.90 MB | 8.67 MB | 14 | 2 |

`scripts/measure.ps1 -IdleSeconds 120`, clock, mail and calendar enabled: CPU at rest 0.01 %, private memory 8.23 MB, private working set 6.15 MB: OK.

Manual check of the shared worker (AC2), release build, by the author: with both Outlook 365 components enabled, disabling then enabling one of them leaves the other updating, and the one enabled again comes back without a sign-in dialog.

CPU during animations: **over budget**. `scripts/measure.ps1` now drives the animation with `notch.exe --measure-animation` (the island expands and collapses by itself every 700 ms, the mouse is not moved) and keeps the median of 3 runs of 10 s. With every component enabled (`-IdleSeconds 120`): 3.44 / 2.65 / 3.9 %, median **3.44 %** for a budget of < 2 %. Earlier runs with the clock alone gave 1.17 % and 2.21 % (0.59 % in SKL).

Diagnosis (temporary per-frame timing, removed afterwards): a frame costs about 2 ms, of which the components draw 0.2–0.3 ms. The rest is fixed: `EndDraw` of the software Direct2D target about 1 ms, `UpdateLayeredWindow` about 0.25 ms, whatever the drawn area. Drawing and presenting only the shape's bounds, then binding the render target to them, gave no gain (interleaved runs: 3.4–5.6 % in both cases). Without any component drawn, the animation still costs about 4 %: the cost comes from the animation itself, not from OTC.

Control run (temporary code, removed afterwards): same process, same toggle every 700 ms, the island either animated or switched in one frame, CPU time measured over 20 s, 3 interleaved rounds. Animated: 3.12 / 3.82 / 5.23 %, about 21 frames per second (about 15 frames per transition). Instant: 0.23 / 0.31 / 0.55 %, 1.4 frames per second. The CPU cost of a frame is the same (1.5 to 2.5 ms of CPU time) in both cases: the difference is the number of frames.

Decision (approved): the animation is removed (SKL spec and principles updated). `--measure-animation` becomes `--measure-toggle`. `scripts/measure.ps1 -IdleSeconds 120`, clock, mail and calendar enabled: CPU at rest 0.01 % (< 0.1 %), private memory 7.93 MB (< 10 MB), private working set 5.77 MB (< 8 MB), CPU expanding and collapsing every 700 ms 0.16 / 0.16 / 0 %, median **0.16 %** (< 2 %): every budget OK.
