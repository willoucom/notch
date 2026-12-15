# SKL — Skeleton: tasks

- [x] T1 — Cargo project, optimized release profile (P2)
- [x] T2 — Damped spring `Spring` (AC2, AC3, AC4); removed since, see the spec's Changes
- [x] T3 — Software Direct2D rendering into a DIB + `UpdateLayeredWindow` (AC1, AC6)
- [x] T4 — Topmost non-activating layered window, DPI placement (AC1, AC5, AC7, AC8)
- [x] T5 — Hover, single-frame shape switch, right click to quit (AC2, AC3, AC9, AC10, AC11)
- [x] T6 — Build in debug and release, fix errors
- [x] T7 — Check AC1 to AC8 and AC11 by hand
- [x] T8 — Check AC9 and AC10 with `scripts/measure.ps1`, record the results below
- [x] T9 — `app/src/autostart.rs`: `is_enabled`, `set_enabled`, `Win32_System_Registry` feature; unit test of the `StartupApproved` first-byte rule (AC12, AC13, CMP AC15, CMP AC16)
- [x] T10 — Check AC12 and AC13 by hand: sign out and back in with the option on, then off
- [x] T11 — Check AC14 with `scripts/measure.ps1` on a release build, option on, record the results below
- [x] T12 — "Simulate new mail" menu entry and `MenuCommand::SimulateMail`, debug builds only (AC15)
- [x] T13 — `src/components/simulation.rs`: the simulated card; `Components::simulate` and `Components::end_peek` (AC16, AC18)
- [x] T14 — Island: 10-second one-shot timer, peek unless the mouse is over the island, `end_peek` on collapse (AC16, AC17, AC18)
- [x] T15 — Build in debug and release, `cargo clippy`, fix findings
- [x] T16 — Check AC15 to AC17 by hand on Windows, record the results below
- [x] T17 — Check AC18, record the results below
- [x] T18 — `app/src/fullscreen.rs` and `app/examples/fullscreen_probe.rs`; check with the probe that `ABN_FULLSCREENAPP` comes for borderless and exclusive full screen, on Alt+Tab, and on which monitor; check a topmost window over exclusive full screen (design risk; AC24 to AC28)
- [x] T19 — `LINE` shape, minimized state, double click and held single click (AC19 to AC22)
- [x] T20 — Full-screen minimizing in the island from `app/src/fullscreen.rs` (AC23 to AC28)
- [x] T21 — Build in debug and release, `cargo clippy`, fix findings
- [x] T22 — Check AC19 to AC28 by hand
- [x] T23 — Check AC29 with `scripts/measure.ps1`, record the results below
- [x] T24 — `app/src/components/simulated_mailbox.rs`: `SimulatedMailbox`; `Components::extra`, walked after the registered components (AC32, AC34)
- [x] T25 — `--simulate-mail` argument, `SIMULATE_MAIL_TIMER_ID`, the five-step scenario, debug builds only (AC30, AC31, AC33)
- [x] T26 — Build in debug and release, `cargo clippy --all-targets -- -D warnings`, fix findings
- [x] T27 — Play the scenario with screen captures, check AC30 to AC34, record the results below
- [x] T28 — Tabs (design "Tabs"): tab methods of `Component`, `App::tab`, header row (always shown, hidden during a notification), clicks on headers, canvas size per tab and back to the Home size on collapse; bodies below the header row (AC35 to AC41)
- [x] T29 — Check AC35 to AC42 by hand with the GitLab tab (spec GLB T8), `scripts/measure.ps1` on a release build (AC9, AC10, AC42); record the results below
- [x] T30 — `app/src/storage.rs` (`ROOT`), settings folder and kept sign-in names after it, `Service::prefix` without `Notch/`, probes including `app/src/storage.rs`; unit tests of the debug names (design "Debug builds kept apart"; AC43, AC44). T28 and T29 are the tabs of spec GLB.
- [x] T31 — Build in debug and release, `cargo clippy --all-targets -- -D warnings`, `cargo test`; check AC43 and AC44 by hand next to an installed Notch, check that the installed Notch keeps its accounts, record the results below
- [x] T32 — Check on Windows 11 that the PinnedFill (U+E842) and Pin (U+E718) glyphs of `icon_family` render and differ (design D3); stop and come back to the design if not
- [x] T33 — `app/src/components/pin.rs`: `Pin` (`draw`, `hit`, `hide`); `icon_family` shared; `Frame::pin`, `Components::pin` with the headers' life, `pin_hit`; unit test of a click on the drawn pin (AC45, AC51)
- [x] T34 — Island: `toggle` and its unit test, pin click on `WM_LBUTTONUP`, `Frame::pin` from `shows_headers` and `minimized`; remove `CS_DBLCLKS`, `WM_LBUTTONDBLCLK`, `CLICK_TIMER_ID`, the held click and the skipped button release (AC46 to AC50)
- [x] T35 — Build in debug and release, `cargo clippy --all-targets -- -D warnings`, `cargo test`, fix findings
- [x] T36 — Check AC45 to AC51 by hand, `scripts/measure.ps1` on a release build (AC9, AC10, AC29); record the results below
- [x] T37 — Risk first (design D6, D8): `app/examples/fixed_data/` answering one request over HTTPS through Schannel, with its self-signed certificate and CNG key; a WinHTTP request with the D8 security flags reaches it twice on one connection, one without them is refused, and no key or certificate is left after the server stops or is killed then restarted. Stop and come back to the design if not (AC52, AC57)
- [x] T38 — Feature `fixed-data` in `Cargo.toml`; `app/src/fixed_data/mod.rs`: `parse`, `active`, the `OnceLock` filled by `main.rs`; unit test of the parsing (AC54, AC59)
- [x] T39 — `storage::ROOT` `NotchMeasure` in the measurement build; settings from the mode in `settings::store::load`; unit tests of both (AC54, AC56)
- [x] T40 — `connect_target` and `accept_local_certificate` in the four WinHTTP clients; accounts from the mode in `credentials::load_all` and `gitlab::store::load_all`; fixed Microsoft token without WAM; `is_installed` in fixed-data mode (AC52, AC59, AC60)
- [x] T41 — `app/src/fixed_data/answers.rs`: the data set relative to the launch time; unit tests running the components' parsers and the GitLab board's columns on it (AC52, AC53)
- [x] T42 — The server complete: answers of `answers.rs`, keep-alive connections, matching by method, path, GraphQL query and token, 404 reported, stop on closed standard input (AC52, AC55)
- [x] T43 — `scripts/measure.ps1`: measurement build, answers and server, `-Components`, 120 s at rest with a periodic check, memory checked after the tab switches and `info` never expanded, `-Live`; `AGENTS.md` command (AC57, AC58)
- [x] T44 — Build in debug, release and measurement build, `cargo clippy --all-targets -- -D warnings` with and without the feature, `cargo test`, fix findings
- [x] T45 — Check AC52 to AC56, AC59 and AC60 by hand (island with the fixed data set, two launches, `--fixed-data=clock,gitlab`, a periodic check, installed Notch unchanged, delivered build, no server); record the results below
- [x] T46 — Measure with `scripts/measure.ps1`, medians of 3 runs, for: the clock alone; the clock and Outlook 365; the clock and GitLab; every component; and once with `-Live`. The clock and GitLab at `-Scale` 1, 2 and 4, for what one kept merge request costs. Record the results below (AC57, AC58)
- [x] T47 — `Renderer::reset`; `Component::release_device_resources` and `Components::release_device_resources` (headers, pin, notification card), implemented by the components that hold brushes; the island's pill brush as an `Option`; on the collapse that ends a tab or a notification, brushes released then `Renderer::reset` (design D10, AC42, AC57)
- [x] T48 — `app/examples/d2d_text_memory.rs`, the test bench of text rendering memory; run it and record its figures below (design D10)
- [x] T49 — Build in release and measurement build, `cargo clippy --all-targets -- -D warnings` with and without the feature, `cargo test`, fix findings. With the clock and GitLab on the hidden desktop: the memory sampled during `--measure-tabs` falls back after each collapse that ends the tab; the log shows no drawing error. On screen, with the user's go-ahead: the island, the tab headers, the pin, the GitLab tab and "Home" draw as before after a reset (AC42)
- [x] T50 — Measure the memory with `scripts/measure.ps1 -NoToggle`, full runs as the check makes them (120 s at rest with a periodic check), medians of 3 runs, never expanded and after the tab switches, for: the clock alone; the clock and each of Outlook 365, Gmail, Outlook 365 calendar, Google Calendar and GitLab; every component. Record the results below (AC61, AC62)
- [x] T51 — From T50, propose the base and the share of each component; once approved, write the base in P2 (`specs/principles.md`) and the "Memory share (P2)" line in specs OTK, GML, OTC, GCL and GLB (design D11)
- [x] T52 — `scripts/budgets.ps1`: `Get-MemoryBudget`, the base of P2 plus the shares of the enabled components; `scripts/budgets.Tests.ps1` on sample specs (design D11, AC61, AC62, AC64)
- [x] T53 — `scripts/measure.ps1`: budgets from `budgets.ps1`, shown next to each figure; `-NoTabs` checks the never-expanded memory; `HiddenDesktop.Start` returns the island's `Process`, its exit checked before each measurement; the key of a killed server deleted (design D11 to D14, AC61 to AC65)
- [x] T54 — `app/examples/fixed_data/tls.rs`: the key named `NotchFixedData-<server PID>` (design D8, D14)
- [x] T55 — `cargo clippy --all-targets -- -D warnings` with and without the feature, `cargo test`, `Invoke-Pester scripts`, fix findings
- [x] T56 — Check AC61 to AC65 with `scripts/measure.ps1`: `-Components clock,gitlab`, every component, `-NoTabs`, `-Components clock,unknown`, the island quitting during a measurement; record the results below
- [x] T57 — `app/src/memory.rs`: `give_back`, `HeapSetInformation` with `HeapOptimizeResources` on the process heap; called by `reset_renderer` after `Renderer::reset` (design D15, AC42, AC57)
- [x] T58 — `memory::give_back` after a round, before the worker sleeps, in the GitLab, Google, Microsoft 365, GitHub and update workers (design D15, AC42, AC57)
- [x] T59 — Build in release and measurement build, `cargo clippy --all-targets -- -D warnings` with and without the feature, `cargo test` with and without it, fix findings
- [x] T60 — With the clock and GitLab, the private memory sampled every 0.5 s on the hidden desktop during `--measure-tabs` and 150 s at rest, 5 runs: compare the spread between runs after the tab switches and after each round with `main`'s, measured the same way (issue #64); record the results below (design D15)
- [x] T61 — Measure with `scripts/measure.ps1 -NoToggle -NoBuild`, full runs, 3 runs each: the clock and GitLab, every component; and once `--measure-toggle` with every component, so that AC10 is checked again. Record the results below (AC10, AC42, AC57, AC61, AC62)
- [x] T62 — `app/src/fixed_data/answers.rs`: `DataSet::scenario`, the round count, the scenario's issues and timelines; `--scenario` in `app/examples/fixed_data/main.rs`; a unit test playing each round through GitHub issues' worker and the issues display, citing AC67 (design D16, D17)
- [x] T63 — `scripts/local-server.ps1` from `scripts/measure.ps1`; `scripts/scenario.ps1`: the check build, the server with `--scenario`, the island on its own desktop, the log read and checked (design D18, "`scripts/scenario.ps1`"; AC67, AC68)
- [x] T64 — Verification: `scripts/scenario.ps1`; `scripts/measure.ps1 -Components clock,github,github_issues -IdleSeconds 120 -NoBuild` still passes with the server as before. Record the results below (AC67 to AC69)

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

- Delay timer: killed when it fires, in `App::simulate` (`app/src/island.rs`).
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

Since spec GLB, the kept sign-ins live in `app/src/credentials.rs`: the AC44 unit test is now `credentials::tests::debug_builds_keep_their_own_sign_ins`, which also checks `NotchDev/GitLab/`.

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
| AC41 | Not checked by hand (no monitor of the author narrower than the 980 DIPs the GitLab tab needs). Unit tests: `island::tests::a_tab_is_no_wider_than_the_monitor` (the island's width within the work area less the margins), `components::kanban_board::tests::rows_shrink_to_fit_a_short_monitor` (the board's width and rows within the size it is given) | OK (unit tests) |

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
| AC41 | `island::tests::a_tab_is_no_wider_than_the_monitor`, `components::kanban_board::tests::rows_shrink_to_fit_a_short_monitor` |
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

### Local server (T37)

`app/examples/fixed_data/` built with `cargo build --release --example fixed_data`, driven by a PowerShell 7.6 script calling WinHTTP through P/Invoke, as the components' clients do (`WINHTTP_FLAG_SECURE`, port of the server's first line of output):

| Check | Result |
| --- | --- |
| Two `GET` on one WinHTTP connection, with the D8 security flags | `200` and the answer, twice |
| The same request without the flags | refused by WinHTTP, `ERROR_WINHTTP_SECURE_FAILURE` (12175) |
| A path with no answer | `404`; the server prints `no answer: GET /nothing` |
| CNG key while the server runs | 1 file in `%APPDATA%\Microsoft\Crypto\Keys` |
| Standard input closed | exits with 0 within 5 s; no key file left |
| Server killed (`Stop-Process -Force`) | its key file is left; at the next start the key is replaced (`NCRYPT_OVERWRITE_KEY_FLAG`), the server answers, and once stopped no key file is left |
| Certificates in `Cert:\CurrentUser\My` | unchanged (4 before, 4 after) |

The refused request shows in the server's output as `connection: … (os error 10054)`: WinHTTP closes the connection during the handshake.

### Fixed data set (T38 to T45)

| AC | How it was checked | Result |
| --- | --- | --- |
| AC52 | Unit tests `outlook365::inbox::tests::reads_the_fixed_data_set`, `outlook365_calendar::events::tests::reads_the_fixed_data_set`, `gmail::inbox::tests::reads_the_fixed_data_set`, `google_calendar::events::tests::reads_the_fixed_data_set`, `gitlab::graphql::tests::reads_the_fixed_data_set`, `gitlab::store::tests::fixed_data_accounts_are_two_tokens`, `fixed_data::tests::no_list_enables_every_component`. By hand: the measurement build with `--fixed-data --measure-tabs` and the local server, screen captures without moving the mouse | Collapsed: `now` on the left, `99+` for GitLab and both mailboxes. Home: 5 messages in each mailbox, senders and subjects cut with an ellipsis; 3 events in each calendar, the first `now–…`. GitLab tab: `GitLab 99+`; columns 40, 24, 24 (mine) and 40, 40, 24 (others'), each ending with "N more". The server answered every request; the log shows no failure |
| AC53 | Unit test `fixed_data::answers::tests::two_launches_show_the_same_rows` (launches 3 days 5 hours 17 minutes apart) | Same answers once times are set aside |
| AC54 | Unit tests `fixed_data::tests::a_list_enables_only_its_components_and_the_clock`, `settings::store::tests::fixed_data_settings_enable_the_listed_components`. By hand: `--fixed-data=clock,gitlab` for 75 s | The clock and `99+` for GitLab only; the server only got GitLab queries and the update check |
| AC55 | By hand, same run: captures every 0.6 s from 60 s to 69 s | The periodic check ran (36 GitLab queries: 30 at the first round, 6 at the second); the island stayed collapsed, no notification |
| AC56 | Unit tests `storage::tests::the_measurement_build_keeps_its_own_folder` and `autostart::tests::the_measurement_build_keeps_its_own_start_at_sign_in` (with `--features fixed-data`). By hand, same run: hash of `%APPDATA%\Notch\settings.ini` and `cmdkey /list` before and after | Settings file unchanged; 3 Notch credentials before and after, none under `NotchMeasure`; `%APPDATA%\NotchMeasure` holds only `notch.log` |
| AC59 | Unit test `fixed_data::tests::without_the_argument_the_mode_is_off`. The delivered `app/target/release/notch.exe` searched for the mode's strings (`NotchMeasure`, `fixed-data-port`, `gitlab-a.example.test`); not run with `--fixed-data`, as it would use the user's own accounts and log | None of the strings in the delivered build (851,456 bytes); all three in the measurement build (863,744 bytes) |
| AC60 | Unit test `fixed_data::tests::without_a_port_connections_are_refused`. By hand: `--fixed-data` without a server, 14 s | Every component logs `network: 0x80072efd` (cannot connect), as with the network cut; the island shows the clock only |

`cargo build`, `cargo build --release`, the measurement build, `cargo clippy --all-targets -- -D warnings` with and without `--features fixed-data`, and `cargo test` with and without it (191 and 189 tests) pass (T44).

### Memory after the tab switches (T46)

Measurement build with the local server, `scripts/measure.ps1 -NoBuild`; `-MemoryOnly` where the table says so (never expanded after 30 s at rest, then 10 s at rest after `--measure-tabs`). Memory in MB, private memory / private working set; median of the runs.

| Configuration | Runs | Never expanded | After the tab switches | CPU at rest | CPU expanding and collapsing |
| --- | --- | --- | --- | --- | --- |
| The clock alone | 3 full, `-NoToggle` | 7.73 / 5.68 | 9.59 / 6.30 | 0 % (10 s) | — |
| The clock and Outlook 365 | 2 full, `-NoToggle`; 1 `-MemoryOnly` | 8.69 / 6.49 | 11.59 / 7.91 | 0 to 0.01 % (120 s) | — |
| The clock and GitLab, 192 merge requests | 3 `-MemoryOnly` | 10.07 / 7.71 | 25.98 / 16.78 | — | — |
| The clock and GitLab, 384 (`-Scale 2`) | 2 `-MemoryOnly` | 11.46 / 9.11 | 25.39 / 16.65 | — | — |
| The clock and GitLab, 768 (`-Scale 4`) | 2 `-MemoryOnly` | 13.92 / 11.10 | 26.55 / 18.65 | — | — |
| Every component | 3 full, 1 with `--measure-toggle` | 13.84 / 10.90 | 30.80 / 20.85 | 0.04 to 0.08 % (120 s) | 0.16 % (runs 0.94 / 0 / 0.16) |
| `-Live`, the user's own accounts (AC58) | 1 `-MemoryOnly` | 13.38 / 8.09 | 14.50 / 9.06 | — | — |

The short measurement agrees with the full one: the clock and Outlook 365 gave 11.59 / 7.79 with `-MemoryOnly`, 11.66 / 7.91 and 11.50 / 7.99 with full runs.

One kept merge request, from 192 to 768: never expanded, 6.8 KB of private memory and 6.0 KB of private working set; after the tab switches, 1 KB and 3.3 KB. With the same rows shown at every scale (10 per column and "N more"), the memory after the tab switches barely depends on the number of kept merge requests: GitLab's 16 MB over the clock alone come from showing its expanded tab.

### Text rendering memory (T47, T48)

`app/examples/d2d_text_memory.rs`, release build. Private memory in MB after each step; the large surface is 964 × 1392 px unless said otherwise.

| Run | Surface cleared | After the frames | Back to the small surface | Render target released | Direct2D factory released |
| --- | --- | --- | --- | --- | --- |
| 150 texts | 8.33 | 18.68 | 13.55 | 13.55 | 4.16 |
| 150 texts, 964 × 350 px | 4.54 | 14.87 | 13.57 | 13.57 | 4.05 |
| 600 texts | 8.36 | 47.16 | 42.03 | 42.03 | 5.03 |
| 150 texts, 3 frames of new layouts | 8.36 | 18.70 / 18.97 / 19.00 | 13.88 | 13.88 | 4.36 |
| 150 times the same text | 8.43 | 18.47 | 13.34 | 13.34 | 4.16 |
| 150 texts, `Flush` every 10 | 8.37 | 18.86 | 13.73 | 13.73 | 4.41 |
| No text | 8.36 | 8.38 | 3.27 | 3.27 | 2.76 |

About 65 KB per text drawn in one frame stay until the Direct2D factory is released, whatever the surface size and the text; they do not grow from frame to frame; `Flush` changes nothing. Releasing the DirectWrite factory gives nothing more back.

With D10, the measurement build with the clock and GitLab on the hidden desktop, private memory sampled every 0.5 s during `--measure-tabs`: up to 31 to 33 MB while the GitLab tab is shown, as before; after each collapse that ends the tab, 11.7 to 16 MB instead of 23 to 26 MB; at rest after the cycles, 14.9 MB instead of 26 MB.

Checks of T49: `cargo build`, `cargo build --release`, the measurement build, `cargo clippy --all-targets -- -D warnings` with and without `--features fixed-data`, `cargo test` with and without it (192 and 190 tests, with `fixed_data::answers::tests::a_scale_multiplies_the_merge_requests`) pass. The measurement build's log holds only its starts. On screen, with the user's go-ahead, `--fixed-data=clock,gitlab --measure-tabs` for 27 s, captured every 0.35 s without moving the mouse: after the first collapse that ends the tab, "Home" (clock, pin, GitLab counter, headers), the GitLab tab (headers, pin, both lanes, dim and strong parts, Copy buttons) and the collapsed island draw as before the reset (AC42). The fixed data set shows no notification: the card's brushes are released by the same call as the others.

### Memory after the tab switches with D10 (T49)

Measurement build with D10, `scripts/measure.ps1 -NoBuild` on the hidden desktop. Memory in MB, private memory / private working set; median of the runs, or their mean for 2 runs. The figures before D10 are those of T46.

| Configuration | Runs | Never expanded | After the tab switches | Before D10, after the tab switches | CPU at rest |
| --- | --- | --- | --- | --- | --- |
| The clock alone | 3 full, `-NoToggle` | 7.81 / 5.68 | 9.76 / 6.34 | 9.59 / 6.30 | 0 % (10 s) |
| The clock and Outlook 365 | 3 full, `-NoToggle` | 8.75 / 6.55 | 11.59 / 7.89 | 11.59 / 7.91 | 0 to 0.01 % (120 s) |
| The clock and GitLab, 192 merge requests | 2 full, `-NoToggle` | 10.85 / 8.40 | 14.11 / 11.70 | 25.98 / 16.78 | 0.01 to 0.04 % (120 s) |
| Every component | 3 `-MemoryOnly` | 13.33 / 10.67 | 21.63 / 14.93 | 30.80 / 20.85 | — |

D10 changes neither the CPU at rest nor the path of AC10 (no reset on a plain switch between collapsed and "Home"): the CPU figures of T46 stand, 0.04 to 0.08 % at rest over 120 s and 0.16 % expanding and collapsing, every component.

### Memory per component (T50)

Measurement build, `scripts/measure.ps1 -NoToggle -NoBuild` on the hidden desktop: full runs, at rest 120 s with a component that has a periodic check, 10 s for the clock alone. 3 runs per configuration. Memory in MB, private memory / private working set; median of the 3 runs. The share is the median after the tab switches minus the clock alone's.

| Configuration | Never expanded | After the tab switches | Runs after the tab switches, private memory | Share |
| --- | --- | --- | --- | --- |
| The clock alone | 7.69 / 5.65 | 9.79 / 6.39 | 9.79 / 9.72 / 9.86 | — |
| The clock and Outlook 365 | 9.12 / 6.90 | 11.80 / 8.12 | 11.80 / 11.62 / 12.06 | 2.01 / 1.73 |
| The clock and Gmail | 9.33 / 6.95 | 11.75 / 8.19 | 11.75 / 11.92 / 11.58 | 1.96 / 1.80 |
| The clock and Outlook 365 calendar | 8.91 / 6.68 | 11.15 / 7.70 | 11.31 / 11.03 / 11.15 | 1.36 / 1.31 |
| The clock and Google Calendar | 9.15 / 6.78 | 11.53 / 7.74 | 11.19 / 11.70 / 11.53 | 1.74 / 1.35 |
| The clock and GitLab | 11.23 / 8.91 | 15.55 / 13.11 | 15.09 / 18.75 / 15.55 | 5.76 / 6.72 |
| Every component | 14.84 / 11.79 | 20.84 / 17.03 | 24.91 / 19.09 / 20.84 | — |

Every component: 20.84 / 17.03, against 22.62 / 19.30 for the clock alone plus the sum of the five shares. GitLab's runs part by 3.7 MB of private memory, every component's by 5.8 MB; the other components' by 0.7 MB at most (issue #64).

CPU at rest: two runs over budget, the clock alone never expanded once (0.16 %, budget 0 %) and every component after the tab switches once (0.1 %, budget < 0.1 %); the 40 other measurements are within budget.

The same configurations with `scripts/measure.ps1 -MemoryOnly -NoBuild` (10 s at rest after the tab switches) gave the figures below. GitLab's differ from the full runs': the shares are taken from the full runs, the protocol of the check.

| Configuration | Never expanded | After the tab switches | Runs after the tab switches, private memory | Share |
| --- | --- | --- | --- | --- |
| The clock alone | 7.69 / 5.69 | 9.75 / 6.37 | 9.54 / 9.81 / 9.75 | — |
| The clock and Outlook 365 | 9.13 / 6.78 | 12.11 / 8.11 | 11.79 / 12.11 / 12.22 | 2.36 / 1.74 |
| The clock and Gmail | 9.62 / 7.17 | 12.14 / 8.28 | 12.14 / 12.45 / 12.12 | 2.39 / 1.91 |
| The clock and Outlook 365 calendar | 9.18 / 6.64 | 11.69 / 7.91 | 11.95 / 11.50 / 11.69 | 1.94 / 1.54 |
| The clock and Google Calendar | 9.45 / 6.82 | 11.63 / 7.86 | 11.71 / 11.63 / 11.63 | 1.88 / 1.49 |
| The clock and GitLab | 10.49 / 8.11 | 17.60 / 13.07 | 16.85 / 18.48 / 17.60 | 7.85 / 6.70 |
| Every component | 13.43 / 10.57 | 24.33 / 17.55 | 23.49 / 24.41 / 24.33 | — |

Every component: 24.33 / 17.55, against 26.17 / 19.75 for the clock alone plus the sum of the five shares.

### Budgets per component (T51)

From the full runs of T50: the base and each share are the median plus 1 MB, rounded up to a whole MB. GitLab's share starts from its highest run instead of its median, so that no measured run is over (issue #64): 18.75 − 9.79 + 1 for private memory, 14.59 − 6.39 + 1 for the private working set.

| | Private memory | Private working set |
| --- | --- | --- |
| Base (P2) | < 11 MB | < 8 MB |
| OTK | < 4 MB | < 3 MB |
| GML | < 3 MB | < 3 MB |
| OTC | < 3 MB | < 3 MB |
| GCL | < 3 MB | < 3 MB |
| GLB | < 10 MB | < 10 MB |

### Memory budget per component (T52 to T56)

| AC | How it was checked | Result |
| --- | --- | --- |
| AC61 | Pester `budgets.Tests.ps1`, "adds the share of an enabled component". `scripts/measure.ps1 -Components clock,gitlab -NoBuild -MemoryOnly` | Budget 21 / 18 MB shown and checked after the tab switches; 16.71 / 11.89 MB, OK; exit code 0 |
| AC62 | Pester `budgets.Tests.ps1`, "adds the shares of every enabled component". `scripts/measure.ps1 -NoBuild -NoToggle`, every component | Budget 34 / 30 MB; 19.56 / 16.05 MB after the tab switches, OK; CPU at rest 0.03 % and 0.07 % over 120 s; exit code 0 |
| AC63 | `scripts/measure.ps1 -Components clock -NoBuild -NoToggle -NoTabs` | The never-expanded memory is checked: 8.07 / 5.95 MB against 11 / 8 MB, OK instead of `info` |
| AC64 | Pester `budgets.Tests.ps1`, "stops on an unknown component". `scripts/measure.ps1 -Components clock,unknown -NoBuild` | Stops before starting the server: "Unknown component: unknown (no spec folder specs/CODE_unknown)"; exit code 1 |
| AC65 | `scripts/measure.ps1 -Components clock -NoBuild -NoToggle -IdleSeconds 3 -Exe C:\Windows\System32\whoami.exe`: a program that quits at once with an error, in place of the island | "notch.exe quit with exit code 1" before any measurement; exit code 1. The same `HiddenDesktop` class with a 2 s pause before `GetProcessById`, so that the program has quit when it is looked up: `GetProcessById` fails and the start fails with "notch.exe quit with exit code 1", read from the kept handle |

Design D14: the local server started by hand, then killed with `Stop-Process -Force`. `certutil -user -csp "Microsoft Software Key Storage Provider" -key` lists `NotchFixedData-<server PID>` while it runs and after the kill; after `[FixedDataKey]::Delete`, the class of `scripts/measure.ps1`, it lists no `NotchFixedData` key. No key was left by the 42 runs of T50.

`cargo clippy --all-targets -- -D warnings` with and without `--features fixed-data`, `cargo test` with and without it (192 and 190 tests), and `Invoke-Pester scripts` (24 tests) pass (T55).

### Heap memory given back (T57 to T61)

`cargo build --release`, the measurement build, `cargo clippy --all-targets -- -D warnings` with and without `--features fixed-data`, and `cargo test` with and without it (235 and 233 tests) pass (T59).

T60: the measurement build with the clock and GitLab on the hidden desktop, `--measure-tabs`, the private memory and private working set read every 0.5 s (`GetProcessMemoryInfo`) for 150 s, 5 runs, on `main` and on the branch with the same local server. The GitLab rounds come at about 0, 60 and 120 s. Private memory in MB; the spread is the highest run minus the lowest.

| After launch | `main`, the 5 runs | Spread | Branch, the 5 runs | Spread |
| --- | --- | --- | --- | --- |
| 25 s, at rest after the tab switches | 14.47 / 16.39 / 16.55 / 18.37 / 16.01 | 3.90 | 12.08 / 12.37 / 12.25 / 12.26 / 12.67 | 0.59 |
| 50 s | 14.54 / 16.39 / 16.75 / 18.37 / 16.05 | 3.83 | 12.15 / 12.37 / 12.37 / 12.26 / 12.74 | 0.59 |
| 70 s, after the second round | 15.70 / 14.77 / 13.53 / 15.27 / 17.56 | 4.03 | 12.02 / 12.59 / 12.08 / 12.54 / 12.51 | 0.57 |
| 125 s, after the third round | 14.20 / 13.64 / 13.44 / 15.17 / 14.96 | 1.73 | 12.20 / 12.33 / 11.94 / 12.28 / 12.64 | 0.70 |
| 145 s | 15.87 / 13.32 / 13.99 / 15.17 / 14.79 | 2.55 | 12.08 / 13.53 / 12.01 / 12.08 / 12.36 | 1.52 |

Private working set at 25 s: 11.04 to 12.37 MB on `main`, 9.88 to 10.21 MB on the branch.

On the branch, one run rose by 1.2 MB of private memory at 134 s, between two rounds, while its private working set went down: memory committed and not touched, outside what the heap gives back (D15); the other four stayed within 0.4 MB of their figure at 125 s. On `main`, steps of the same kind showed between rounds too (runs 1 and 3 between 125 and 145 s).

T61: the measurement build, `scripts/measure.ps1 -NoBuild -NoToggle`, full runs on the hidden desktop (120 s at rest), 3 runs per configuration, then one run of every component with `--measure-toggle`. The clock and GitLab were measured on the branch before its rebase on the GitHub component (spec GHB), which moved GitLab's HTTP client to `app/src/http.rs`; every component, GitHub included, on the rebased branch and on `origin/main` with GHB, the same way. Memory in MB, private memory / private working set; median of the 3 runs. The clock and GitLab before D15 are the medians of the full runs of T50.

| Configuration | Never expanded | After the tab switches | Runs after the tab switches, private memory | Before D15, after the tab switches | Budget |
| --- | --- | --- | --- | --- | --- |
| The clock and GitLab | 10.34 / 7.92 | 12.38 / 10.22 | 12.51 / 12.38 / 12.35 | 15.55 / 13.11 (T50, runs 15.09 / 18.75 / 15.55) | < 21 / < 18, OK (AC42, AC57, AC61) |
| Every component | 13.60 / 10.61 | 15.76 / 13.36 | 16.20 / 15.65 / 15.76 | 19.11 / 15.84 (`origin/main`, runs 19.92 / 18.73 / 19.11); never expanded 15.36 / 12.12 | < 38 / < 34, OK (AC42, AC57, AC62) |

The run with `--measure-toggle` gave 15.61 / 13.27 after the tab switches, and 0.47 % expanding and collapsing (median of 0.47 / 0.31 / 0.62 %, budget < 2 %, OK, AC10); D15 is not on that path. The runs of GitLab now part by 0.16 MB of private memory, every component's by 0.59 MB over the four runs, against 3.7 MB for GitLab in T50 and 1.19 MB for every component on `origin/main`.

CPU at rest over 120 s, budget < 0.1 %:

| Configuration | Never expanded | After the tab switches |
| --- | --- | --- |
| The clock and GitLab, branch | 0.04 / 0.05 / 0.05 % | 0.05 / 0.07 / 0.07 % |
| Every component, branch (the fourth run with `--measure-toggle`) | 0.03 / 0.12 / 0.09 / 0.05 % | 0.03 / 0.12 / 0.05 / 0.04 % |
| Every component, `origin/main` | 0.13 / 0.04 / 0.04 % | 0.07 / 0.05 / 0.05 % |

Over the budget: 2 of the branch's 14 measurements, both in the second run of every component, and 1 of `origin/main`'s 6; T50, before D15, had one too (0.1 %). The same single overruns show without D15: they are not caused by it, and are left to issue #68. D15 adds one `HeapSetInformation` per round, measured at 0.3 to 0.8 ms: with every component, 4 to 5 calls a minute, under 0.01 % of one core.

### Scenario with the fixed data set (T62 to T64)

| AC | How it was checked | Result |
| --- | --- | --- |
| AC67 | `scripts/scenario.ps1`, the check build on the hidden desktop, one round a minute; unit test `github_issues::worker::tests::the_scenario_round_by_round` | The 9 expected lines OK, in the order of the rounds; no line names `#4`; exit code 0 |
| AC68 | Same run | The first notification is round 2's; the local server answered every request |
| AC69 | `scripts/measure.ps1 -Components clock,github,github_issues -IdleSeconds 120`, the server started without `--scenario` | Every budget OK: 0.01 % at rest never expanded and after the tab switches, 0 % expanding and collapsing; 14.55 / 9.57 MB after the tab switches, budget < 20 / < 15 MB |
