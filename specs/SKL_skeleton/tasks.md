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
- [x] T28 — Tabs (design "Tabs"): tab methods of `Component`, `App::tab`, header row (always shown, hidden during a notification), clicks on headers, canvas size per tab and back to the Home size on collapse; bodies below the header row (AC35 to AC41)
- [x] T29 — Check AC35 to AC42 by hand with the GitLab tab (spec GLB T8), `scripts/measure.ps1` on a release build (AC9, AC10, AC42); record the results below
- [x] T30 — `src/storage.rs` (`ROOT`), settings folder and kept sign-in names after it, `Service::prefix` without `Notch/`, probes including `src/storage.rs`; unit tests of the debug names (design "Debug builds kept apart"; AC43, AC44). T28 and T29 are the tabs of spec GLB.
- [x] T31 — Build in debug and release, `cargo clippy --all-targets -- -D warnings`, `cargo test`; check AC43 and AC44 by hand next to an installed Notch, check that the installed Notch keeps its accounts, record the results below
- [x] T32 — Check on Windows 11 that the PinnedFill (U+E842) and Pin (U+E718) glyphs of `icon_family` render and differ (design D3); stop and come back to the design if not
- [x] T33 — `src/components/pin.rs`: `Pin` (`draw`, `hit`, `hide`); `icon_family` shared; `Frame::pin`, `Components::pin` with the headers' life, `pin_hit`; unit test of a click on the drawn pin (AC45, AC51)
- [x] T34 — Island: `toggle` and its unit test, pin click on `WM_LBUTTONUP`, `Frame::pin` from `shows_headers` and `minimized`; remove `CS_DBLCLKS`, `WM_LBUTTONDBLCLK`, `CLICK_TIMER_ID`, the held click and the skipped button release (AC46 to AC50)
- [x] T35 — Build in debug and release, `cargo clippy --all-targets -- -D warnings`, `cargo test`, fix findings
- [x] T36 — Check AC45 to AC51 by hand, `scripts/measure.ps1` on a release build (AC9, AC10, AC29); record the results below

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

Since spec NTF, these names are gone; the same holds in the code of today: the display timer `PEEK_TIMER_ID` is killed in `App::end_notification` when it fires, and by `App::set_expanded(false)` on any collapse; the card is released by `Notifications::end`, called from `App::set_expanded(false)` through `Components::end_notification`.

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

Since spec GLB, the kept sign-ins live in `src/credentials.rs`: the AC44 unit test is now `credentials::tests::debug_builds_keep_their_own_sign_ins`, which also checks `NotchDev/GitLab/`.

Start at sign-in in a debug build: the `Run` value is now `NotchDev`, so that ticking or unticking "Start at sign-in" in a debug build leaves the installed Notch's `Notch` value alone (spec "Debug builds kept apart"), unit test `autostart::tests::debug_builds_keep_their_own_start_at_sign_in`.

### Tabs (T29)

Debug build with the GitLab component (spec GLB, T8):

| Criterion | Check | Result |
| --- | --- | --- |
| AC35 | GitLab disabled, island expanded: the "Home" header alone, highlighted | OK |
| AC36 | GitLab enabled, island expanded: "Home" and "GitLab" below the clock, "Home" highlighted, the main tab as before | OK |
| AC37 | "GitLab" header clicked: the GitLab tab at once, the island resized and centered, the active window keeps the focus | OK |
| AC38 | GitLab tab shown, mouse out of the island and back: the island expands on the main tab | OK |
| AC39 | GitLab enabled, "Simulate new mail" in the menu: the clock and the notification card, no tab header | OK |
| AC40 | GitLab tab shown, mouse on the island, "GitLab" unchecked with the keyboard in the panel: the island shows the main tab at once | OK |
| AC41 | Not checked by hand (no monitor of the author narrower than the 980 DIPs the GitLab tab needs). Unit tests: `island::tests::a_tab_is_no_wider_than_the_monitor` (the island's width within the work area less the margins), `components::gitlab::board::tests::rows_shrink_to_fit_a_short_monitor` (the board's width and rows within the size it is given) | OK (unit tests) |

`scripts/measure.ps1` on a release build with the tabs, clock and update checks enabled (the "Home" header alone):

| Measure | Value | Budget | Result |
| --- | --- | --- | --- |
| CPU at rest | 0 % | <= 0 % | OK (AC9) |
| Private memory at rest | 5.68 MB | < 10 MB | OK (AC9) |
| Private working set at rest | 3.66 MB | < 8 MB | OK (AC9) |
| CPU expanding and collapsing every 700 ms (median of 0.16 / 0.31 / 0.47 %) | 0.31 % | < 2 % | OK (AC10) |

`scripts/measure.ps1 -IdleSeconds 120` on a release build, clock, update checks and GitLab enabled (two accounts), with the `--measure-tabs` phase added for AC42:

| Measure | Value | Budget | Result |
| --- | --- | --- | --- |
| CPU at rest (120 s, periodic check) | 0.01 % | < 0.1 % | OK |
| Private memory at rest | 8.48 MB | < 10 MB | OK |
| Private working set at rest | 5.68 MB | < 8 MB | OK |
| CPU expanding and collapsing every 700 ms (median of 0 / 0.31 / 0.16 %) | 0.16 % | < 2 % | OK |
| CPU at rest after tab switches (120 s, periodic check) | 0.01 % | < 0.1 % | OK (AC42) |
| Private memory at rest after tab switches | 12.09 MB | < 10 MB | Over (AC42) |
| Private working set at rest after tab switches | 7.29 MB | < 8 MB | OK (AC42) |

AC42 is over on private memory. It is not a leak: over 30 cycles of `--measure-tabs` private memory stays between 12 and 14.5 MB without growing. The first expansion alone costs about 2.2 MB (clock and update checks only: 5.6 MB never expanded, 7.8 MB after expansions), the GitLab tab's larger surface about 1.7 MB and drawing its board about 1.5 MB; this memory is not given back when the island collapses (the surface shrinks back, the board is released, the heap stays committed). The budgets were so far measured on a never-expanded island: the state and budgets of the P2 memory measurement are revised in issue #46.

#### Tabs: unit tests

As for spec GLB, every tab criterion has unit tests; the headers are drawn into an off-screen surface to click on them.

| Criterion | Tests |
| --- | --- |
| AC35 | `components::tabs::tests::home_comes_first_and_always`, `components::tests::disabling_the_shown_tab_goes_back_home` |
| AC36 | `components::tabs::tests::home_comes_first_and_always` |
| AC37 | `components::tabs::tests::a_click_on_a_header_names_its_tab`, `components::tests::a_header_click_shows_its_tab` |
| AC38 | `components::tests::collapsing_goes_back_home` |
| AC39 | `island::tests::no_headers_during_a_notification` |
| AC40 | `components::tests::disabling_the_shown_tab_goes_back_home` |
| AC41 | `island::tests::a_tab_is_no_wider_than_the_monitor`, `components::gitlab::board::tests::rows_shrink_to_fit_a_short_monitor` |
| AC42 | Measured (`scripts/measure.ps1`, above; issue #46) |

### Pin (T32 to T36)

Glyphs (T32): the pin glyphs of Segoe Fluent Icons and Segoe MDL2 Assets drawn with WPF `FormattedText` into a PNG, Windows 11. In Segoe Fluent Icons, Pin (U+E718) and Pinned (U+E840) are the same outlined pin, so the pin first designed did not change when clicked (found by the user in T36); PinnedFill (U+E842) is a filled pin in both fonts, kept for the pushed-in state (design D3).

`cargo build`, `cargo build --release`, `cargo clippy --all-targets -- -D warnings` and `cargo test` (155 tests) pass.

Release build, checked by hand on Windows by the user:

| Criterion | Result |
| --- | --- |
| AC45 | OK |
| AC46 | OK |
| AC47 | OK |
| AC48 | OK |
| AC49 | OK |
| AC50 | OK |
| AC51 | OK, debug build, "Simulate new mail" |

Unit tests:

| Criterion | Tests |
| --- | --- |
| AC45, AC51 | `components::pin::tests::a_click_on_the_drawn_pin_hits_it` |
| AC46, AC47, AC48 | `island::tests::the_pin_minimizes_and_restores` |

`scripts/measure.ps1` on release builds of the branch and of `main`, the same settings:

| Measure | `main` | Branch | Budget | Result |
| --- | --- | --- | --- | --- |
| CPU at rest | 0 % | 0 % | <= 0 % | OK (AC9) |
| Private memory at rest | 9.72 MB | 9.21 MB | < 10 MB | OK (AC9) |
| Private working set at rest | 7.03 MB | 6.64 MB | < 8 MB | OK (AC9) |
| CPU expanding and collapsing every 700 ms (median of 3 runs) | 0.47 % | 0.16 % | < 2 % | OK (AC10) |
| Private memory at rest after tab switches | 12.77 MB | 12.56 MB | < 10 MB | Over, as on `main` (AC42, issue #46) |
| Private working set at rest after tab switches | 8.51 MB | 8.46 MB | < 8 MB | Over, as on `main` (AC42, issue #46) |

The pin adds nothing measurable after tab switches: the branch with the pin drawn in the text font instead of the icon font (12.6 MB, 8.43 MB) and the branch with the pin never drawn (12.91 MB, 8.59 MB) measured the same, and `main` varied between 11.57 and 12.77 MB over three runs.

AC29 is not measured again: the minimized state and the line are unchanged in the code, and the pin is only drawn on the expanded island.
