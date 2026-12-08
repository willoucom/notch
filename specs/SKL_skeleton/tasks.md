# SKL — Skeleton: tasks

- [x] T1 — Cargo project, optimized release profile (P2)
- [x] T2 — Damped spring `Spring` (AC2, AC3, AC4); removed since, see the spec's Changes
- [x] T3 — Software Direct2D rendering into a DIB + `UpdateLayeredWindow` (AC1, AC6)
- [x] T4 — Topmost non-activating layered window, DPI placement (AC1, AC5, AC7, AC8)
- [x] T5 — Hover, single-frame shape switch, right click to quit (AC2, AC3, AC9, AC10, AC11)
- [x] T6 — Build in debug and release, fix errors
- [x] T7 — Check AC1 to AC8 and AC11 by hand
- [x] T8 — Check AC9 and AC10 with `scripts/measure.ps1`, record the results below
- [x] T9 — `src/autostart.rs`: `is_enabled`, `set_enabled`, `Win32_System_Registry` feature; unit test of the `StartupApproved` first-byte rule (AC12, AC13, CMP AC15, CMP AC16)
- [x] T10 — Check AC12 and AC13 by hand: sign out and back in with the option on, then off
- [x] T11 — Check AC14 with `scripts/measure.ps1` on a release build, option on, record the results below
- [x] T12 — "Simulate new mail" menu entry and `MenuCommand::SimulateMail`, debug builds only (AC15)
- [x] T13 — `src/components/simulation.rs`: the simulated card; `Components::simulate` and `Components::end_peek` (AC16, AC18)
- [x] T14 — Island: 10-second one-shot timer, peek unless the mouse is over the island, `end_peek` on collapse (AC16, AC17, AC18)
- [x] T15 — Build in debug and release, `cargo clippy`, fix findings
- [x] T16 — Check AC15 to AC17 by hand on Windows, record the results below
- [x] T17 — Check AC18, record the results below
- [x] T18 — `src/fullscreen.rs` and `examples/fullscreen_probe.rs`; check with the probe that `ABN_FULLSCREENAPP` comes for borderless and exclusive full screen, on Alt+Tab, and on which monitor; check a topmost window over exclusive full screen (design risk; AC24 to AC28)
- [x] T19 — `LINE` shape, minimized state, double click and held single click (AC19 to AC22)
- [x] T20 — Full-screen minimizing in the island from `src/fullscreen.rs` (AC23 to AC28)
- [x] T21 — Build in debug and release, `cargo clippy`, fix findings
- [x] T22 — Check AC19 to AC28 by hand
- [x] T23 — Check AC29 with `scripts/measure.ps1`, record the results below
- [x] T24 — `src/components/simulated_mailbox.rs`: `SimulatedMailbox`; `Components::extra`, walked after the registered components (AC32, AC34)
- [x] T25 — `--simulate-mail` argument, `SIMULATE_MAIL_TIMER_ID`, the five-step scenario, debug builds only (AC30, AC31, AC33)
- [x] T26 — Build in debug and release, `cargo clippy --all-targets -- -D warnings`, fix findings
- [x] T27 — Play the scenario with screen captures, check AC30 to AC34, record the results below
- [x] T30 — `src/storage.rs` (`ROOT`), settings folder and kept sign-in names after it, `Service::prefix` without `Notch/`, probes including `src/storage.rs`; unit tests of the debug names (design "Debug builds kept apart"; AC43, AC44). T28 and T29 are the tabs of spec GLB.
- [x] T31 — Build in debug and release, `cargo clippy --all-targets -- -D warnings`, `cargo test`; check AC43 and AC44 by hand next to an installed Notch, check that the installed Notch keeps its accounts, record the results below

## Verification results

Release build (127 KB), `scripts/measure.ps1 -NoAnimation`:

| Measure | Value | Budget | Result |
| --- | --- | --- | --- |
| CPU at rest | 0 % | <= 0 % | OK (AC9) |
| Private memory at rest | 3.85 MB | < 10 MB | OK (AC9) |
| Working set at rest | 15.87 MB | < 20 MB | OK (AC9) |

Release build, `scripts/measure.ps1` (cursor moved in and out of the island every 700 ms for 10 s):

| Measure | Value | Budget | Result |
| --- | --- | --- | --- |
| CPU at rest | 0 % | <= 0 % | OK (AC9) |
| Private memory at rest | 3.91 MB | < 10 MB | OK (AC9) |
| Working set at rest | 15.17 MB | < 20 MB | OK (AC9) |
| CPU during animations | 0.59 % | < 2 % | OK (AC10) |

Release build, `scripts/measure.ps1`, against the current P2 budgets (the working set budget of the two measurements above no longer exists):

| Measure | Value | Budget | Result |
| --- | --- | --- | --- |
| CPU at rest | 0 % | <= 0 % | OK (AC9) |
| Private memory at rest | 5.57 MB | < 10 MB | OK (AC9) |
| Private working set at rest | 3.71 MB | < 8 MB | OK (AC9) |
| CPU expanding and collapsing every 700 ms (median of 3 runs) | 0 % | < 2 % | OK (AC10) |

Checked by hand on Windows by the user:

| Criterion | Result |
| --- | --- |
| AC1 to AC8 | OK |
| AC11 | Covered by CMP AC2 and CMP AC3 (spec CMP) |

Start at sign-in, checked by hand on Windows by the user (T10):

| Criterion | Result |
| --- | --- |
| AC12 | OK |
| AC13 | OK |

Start at sign-in, Windows 11, release build, `scripts/measure.ps1`, option on (`Run\Notch` set) (T11):

| Measure | Value | Budget | Result |
| --- | --- | --- | --- |
| CPU at rest | 0 % | <= 0 % | OK (AC14) |
| CPU expanding and collapsing every 700 ms | 0.16 % (median of 0, 0.16, 0.16) | < 2 % | OK (AC14) |
| Private memory at rest | 5.6 MB | < 10 MB | OK (AC14) |
| Private working set at rest | 3.7 MB | < 8 MB | OK (AC14) |

Simulated notifications, debug build checked by hand on Windows by the user (T16):

| Criterion | Result |
| --- | --- |
| AC15 | OK |
| AC16 | OK |
| AC17 | OK |

Simulated notifications, AC18 checked in the code (T17): timers and the card are not observable from outside the process.

- Delay timer: killed when it fires, in `App::simulate` (`src/island.rs`).
- Peek timer: armed only by `App::peek`, killed when it first fires, in `App::end_peek_timer`, whether the mouse is over the island or not.
- Card: dropped by `Components::end_peek` (`self.simulation.take()`), called from `App::set_expanded(false)` on every collapse after a peek: end of the peek, mouse leaving the island after it, or a double click that minimizes.

### Full-screen probe (T18)

`cargo run --example fullscreen_probe`, two monitors:

| Case | `ABN_FULLSCREENAPP` received | Topmost probe window |
| --- | --- | --- |
| Borderless full-screen window opened on the primary monitor, then closed | `TRUE` (foreground: that window, primary monitor), then `FALSE` | Visible over it |
| Alt+Tab away from that window, then back | `FALSE`, then `TRUE` | — |
| Borderless full-screen window on the secondary monitor, opened then closed | None | — |
| Game in exclusive full screen (by the user): start, Alt+Tab away and back, quit | `TRUE`, `FALSE`, `TRUE` at start; `FALSE` then `TRUE` on Alt+Tab; `FALSE` on quit | Visible over it |

### Manual checks (T22)

Release build, scripted borderless full-screen window, screenshots of the top of the primary monitor:

| Criterion | Step | Island |
| --- | --- | --- |
| AC22 | Notch started | Collapsed, normal state |
| AC25 | Full-screen window in the foreground on the primary monitor | Line |
| AC26 | Alt+Tab away | Collapsed, normal state |
| AC25 | Alt+Tab back to the full-screen window | Line |
| AC26 | Full-screen window closed | Collapsed, normal state |
| AC28 | Full-screen window in the foreground on the secondary monitor | Collapsed, normal state |

Release build, checked by hand on Windows by the user:

| Criterion | Result |
| --- | --- |
| AC19 to AC21 | OK |
| AC27 | OK |

Debug build, notification simulated with "Simulate new mail" (AC15 to AC17), checked by hand on Windows by the user:

| Criterion | Result |
| --- | --- |
| AC23 | OK |
| AC24 | OK, over a game in exclusive full screen |

### Budgets (T23)

Release build, `scripts/measure.ps1 -NoToggle`, island minimized by a scripted borderless full-screen window opened during the settle delay (line checked on a screenshot during the measurement):

| Measure | Value | Budget | Result |
| --- | --- | --- | --- |
| CPU at rest | 0 % | <= 0 % | OK (AC29) |
| Private memory at rest | 5.8 MB | < 10 MB | OK (AC29) |
| Private working set at rest | 3.91 MB | < 8 MB | OK (AC29) |

### Simulated mailboxes (T27)

Debug build started with `--simulate-mail` by a script: screenshots of the top of the primary monitor at each step, cursor moved over the island and clicked by `SetCursorPos` and `mouse_event`, console redirected to a file:

| Criterion | Observed | Result |
| --- | --- | --- |
| AC30 | Collapsed island: clock, `99+` (B) and `3` (A); no notification; console: `Simulation step 1` | OK |
| AC31 | Console: steps 1 to 5, 10 seconds apart; island as described for each step (results of spec MBX, T5) | OK |
| AC32 | Click on A's first row: nothing opens, console `Simulated click: simulated:A/3`; click on B's sign-in text: console `Simulated click: sign in (Simulated B)` | OK |
| AC33 | Release build started with `--simulate-mail`: no simulated mailbox 3 and 13 seconds after launch | OK |
| AC34 | `settings.ini` identical before and after (`Get-FileHash`) | OK |

### Debug builds kept apart (T31)

`cargo build`, `cargo build --release`, `cargo clippy --all-targets -- -D warnings` and `cargo test` (79 tests) pass. Debug build of the branch started next to a running installed Notch, with Gmail and Google Calendar enabled and signed in to one account each:

| Criterion | Check | Observed | Result |
| --- | --- | --- | --- |
| AC43 | Unit test `settings::store::tests::debug_builds_keep_their_own_settings` | Path ends with `NotchDev\settings.ini` | OK |
| AC43 | Debug build started, one setting changed in its panel; `Get-FileHash` of `%APPDATA%\Notch\settings.ini` before and after | Default settings shown; `%APPDATA%\NotchDev\settings.ini` created; `%APPDATA%\Notch\settings.ini` identical, same date | OK |
| AC44 | Unit test `google::store::tests::debug_builds_keep_their_own_sign_ins` | `NotchDev/Gmail/`, `NotchDev/GoogleCalendar/` | OK |
| AC44 | Temporary test, not kept: `store::save`, `load_all` and `delete` with a made-up address on the real Credential Manager, `cmdkey /list` | Saved as `NotchDev/Gmail/<address>`, listed back, deleted; the `Notch/` credentials unchanged | OK |
| AC44 | Gmail enabled in the debug build's panel, signed in, then disabled; `cmdkey /list` after each step | Sign-in asked; kept as `NotchDev/Gmail/<address>`; deleted when Gmail is disabled; `Notch/Gmail/<address>` and `Notch/GoogleCalendar/<address>` unchanged throughout | OK |
| AC43, AC44 | Debug build quit, installed Notch quit and restarted | Its own settings shown; its Gmail account shown without a sign-in | OK |
