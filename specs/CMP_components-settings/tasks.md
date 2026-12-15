# CMP — Components and settings panel: tasks

- [x] T1 — `app.manifest` + `build.rs` (Common Controls v6, PerMonitorV2), remove the runtime DPI awareness call
- [x] T2 — `Component` trait, registry and `Components` manager (AC6, AC7, AC10)
- [x] T3 — Renderer draws enabled components after the shape, clipped, grayscale text (AC6, AC7)
- [x] T4 — Settings store in `%APPDATA%\Notch\settings.ini` (AC8, AC9)
- [x] T5 — Tray icon drawn at runtime, `TaskbarCreated`, Settings / Quit menu from tray and island (AC1, AC2, AC3)
- [x] T6 — Settings panel window, single instance, released on close (AC4, AC5, AC6, AC7, AC11)
- [x] T7 — Update spec SKL (AC11 → CMP AC2 / AC3)
- [x] T8 — Check AC1 to AC9 by hand
- [x] T9 — Measure AC10 and AC11, record the results below
- [x] T10 — Settings panel: "Start at sign-in" checkbox, read on open, write on click, revert on failure (AC12, AC13, AC14, AC15, AC16)
- [x] T11 — Check AC12 to AC16 by hand, record the results below
- [x] T12 — `Descriptor::accounts`, `Component::accounts` / `add_account` / `remove_account`, `Response::accounts`, their routing in `Components` and `island.rs`; settings panel: account rows with "Remove", "Add account", `set_accounts`, rows of one or two controls in `layout`. (AC17, AC18, AC19)
- [x] T13 — Check AC9 and AC17 to AC19 by hand with the Gmail component, record the results below
- [x] T14 — Settings panel: "Check for updates" checkbox under "Start at sign-in", only in a copy installed by the installer (spec UPD, design D1), routed to `island.rs` to start or stop the update worker (AC20, AC21, AC22)
- [x] T15 — Check AC20 to AC22 by hand on an installed copy and on a copy outside the install folder, record the results below
- [x] T16 — Gear left of the clock, drawn and hit-tested with the pin; `Frame::gear`; no header highlighted while the panel is shown; `Components::set_settings`, `gear_hit`, `header_hit`, `show_tab`, `panel_data` (AC23, AC24, AC25)
- [x] T17 — `settings::panel`: rows from `Data`, drawing, click targets and commands, scroll and its bar (AC4, AC6, AC7, AC12, AC17 to AC22, AC24, AC26, AC31)
- [x] T18 — Text fields: editing, caret, paste, dots for the token; GitLab's prompt, text options and GitHub's editable list moved from the window, with their tests (AC29, AC33)
- [x] T19 — `island.rs`: `App::panel`, the window's functions as `App` methods, holds, focus and keyboard, wheel, layout for the panel, panel kept across a collapse, "Settings…" and the tray icon; `src/settings/window.rs` and `WM_OPEN_PROMPT` removed (AC27, AC28, AC30, AC32)
- [x] T20 — Update specs SKL (AC5 → AC66, gear, holds), GLB, GHB, OTK and UPD (module names)
- [x] T21 — `scripts/measure.ps1` after opening and closing the panel (AC34); clippy and tests
- [x] T22 — Check AC23 to AC33 by hand, record the results below
- [x] T23 — Review fixes: Alt+F4 does not quit while the island has the focus, a right click ends the typing before the menu, "Start at sign-in" read by the island and set through `Command::Autostart`, the clipboard read bounded by `GlobalSize`, one layout per account change; unit tests of the panel's rows (AC3, AC4, AC6, AC7, AC12 to AC14, AC17, AC19 to AC21, AC27)

## Verification results

Release build (172 KB), driven by window messages (tray left click sent to the island, `BM_CLICK` on the checkbox, `WM_CLOSE` on the panel):

| Check | Result |
| --- | --- |
| Two settings requests → number of `NotchSettings` windows | 1 (AC5 OK) |
| Uncheck "Clock" → `settings.ini` | `clock=0` (AC6, AC8 write OK) |
| Check "Clock" again → `settings.ini` | `clock=1` (AC7, AC8 write OK) |
| `WM_CLOSE` on the panel → window still exists | no (AC11 release OK) |
| No `settings.ini` → clock state at launch | enabled (AC9 OK) |

Memory at rest (private / working set / private working set):

| Configuration | Private | Working set | Private WS |
| --- | --- | --- | --- |
| Skeleton SKL (no tray, no component) | 3.91 MB | 15.17 MB | — |
| CMP with no component in the registry | 4.89 MB | 18.16 MB | 3.49 MB |
| CMP, clock disabled, cold start | 4.93 MB | 18.44 MB | 3.59 MB |
| CMP, clock enabled | 5.63 MB | 20.25 MB | 3.76 MB |
| Same, after 1 to 5 panel open/close cycles | 5.97 MB | 23.08 MB | 4.12 MB |

- AC10 OK: clock disabled vs no component at all, 4.93 vs 4.89 MB private and 3.59 vs 3.49 MB private working set (noise).
- AC11 OK: the first opening loads Common Controls once (+0.34 MB private); cycles 2 to 5 add nothing.
- AC10 and AC11 were reworded (user decision): the first wording compared against the skeleton, which has no tray icon, and against the memory before the first opening.
- Visual and interaction checks (AC1 to AC9) done by the user: OK.

Start at sign-in, checked by hand on Windows by the user (T11):

| Criterion | Result |
| --- | --- |
| AC12 | OK |
| AC13 | OK |
| AC14 | OK, after installing with the "Start Notch at sign-in" task |
| AC15 | OK |
| AC16 | OK |

Accounts in the settings panel (T13), checked by hand by the author with the Gmail component (spec GML) and two Google accounts:

| Criterion | Result |
| --- | --- |
| AC9 | OK: with no saved setting for it, "Gmail" is unchecked |
| AC17 | OK: both addresses listed under "Gmail", each with "Remove", then "Add account" |
| AC18 | OK: the new account appears without reopening the panel |
| AC19 | OK: the removed account leaves the list and the island at once, and stays signed out after a restart |

"Check for updates" (T15), checked by hand on Windows by the user, with `notch-setup-0.1.0.exe` built from the branch of spec UPD:

| Criterion | Result |
| --- | --- |
| AC20 | OK: shown under "Start at sign-in" in the installed copy, checked; the user's `settings.ini` had no `github_updates` key, and the first launch wrote `github_updates=1` (unit test `settings::store::tests::update_checks_on_at_first_launch`) |
| AC21 | OK: absent from the panel of `app\target\release\notch.exe`, outside the install folder |
| AC22 | OK: unchecked, then still unchecked after a restart (unit test `settings::store::tests::update_settings_survive_a_restart`) |

Unit tests of the settings store: AC8 `settings::store::tests::states_survive_a_restart`, AC9 `settings::store::tests::first_launch_defaults`.

AC19, Gmail and Google Calendar: the removed account's data used to stay in the island until the worker's next round of checks, which first checks the remaining accounts over the network. It now leaves as soon as the worker lists the accounts again (unit test `components::mailbox::tests::removed_account_leaves_before_the_next_round`; `Calendar::retain` follows the same rule, read in the code).

Settings in the island (T16 to T21, issue #44):

| Criterion | Result |
| --- | --- |
| AC23 | Unit test `components::pin::tests::the_gear_mirrors_the_pin`: drawn left of the clock, hit there, not on the clock nor the pin; hidden with the headers during a notification |
| AC29 | Unit test `settings::panel::tests::keys_edit_the_field_at_the_caret`: typing (with a surrogate pair), Backspace, Delete, Left, Right, Home, End, Enter running "Add", Esc |
| AC31 | Unit test `settings::panel::tests::the_wheel_scrolls_within_the_panel` |
| AC33 | Unit test `settings::panel::tests::a_token_shows_as_dots` |
| Text option kept | Unit test `settings::panel::tests::a_text_option_is_kept_when_the_typing_ends` |
| GLB AC23 in the panel | Unit test `settings::panel::tests::unchecking_an_item_ignores_it` |
| AC4, AC6, AC7 in the panel | Unit test `settings::panel::tests::one_checkbox_per_component_reflecting_its_state`: one checkbox per component, checked when enabled, a click asks for the other state |
| Options dimmed | Unit test `settings::panel::tests::options_are_dimmed_while_the_component_is_unchecked` |
| AC17, AC19 in the panel | Unit test `settings::panel::tests::accounts_are_listed_with_remove_then_add_account`: each address with "Remove", then "Add account"; "Remove" asks to remove that address |
| AC12 to AC14, AC20, AC21 in the panel | Unit test `settings::panel::tests::start_at_sign_in_and_check_for_updates`: "Start at sign-in" shows the state read on opening and asks for the other; "Check for updates" only in an installed copy |
| AC27, the panel's part | Unit test `settings::panel::tests::the_panel_keeps_its_state_across_a_collapse`: scroll, typed text and field kept, resources released |
| Look of the rows | Panel drawn off screen into the renderer's DIB with the fixed rows (checkboxes, options, an account, the GitLab prompt on its token, a typed token as dots with the caret, the project list, a device code, the watched repositories, "Start at sign-in", "Check for updates"), checked on the image: legible, aligned, nothing overlapping |
| AC34 | `scripts/measure.ps1`, every component, fixed data set, the panel opened and closed 6 times by `--measure-tabs`: CPU at rest 0.03 % (never expanded) and 0.07 % (after the cycles), CPU expanding and collapsing 0 %, private memory 21.47 MB < 38 MB, private working set 15.15 MB < 34 MB after the cycles: OK |

After the review fixes (T23), checked by hand on the debug build, the installed copy running beside it:

| Criterion | Check | Result |
| --- | --- | --- |
| AC3 | The island opened from the tray icon, then while a field is typed in: Alt+F4 does not quit Notch | OK |
| AC26 | With another window active, "Add account", "Remove" and "Add" do what they did in the window; the other window keeps the focus | OK |
| AC28 | Opened by "Settings…": stays expanded with the mouse away; collapses once the mouse entered and left; opened again, collapses when another window is clicked | OK |
| AC30 | Typing in a field, the mouse leaves: stays expanded; Esc: collapses, the previous window has the focus again | OK |
| AC32 | "Settings…" again with the panel shown: the same panel, no window | OK |
| Text option kept on "Quit" | A review command typed, then right click and "Quit": kept in the settings file and shown again after a restart | OK |
| AC27 | Text typed in a field, not kept, the mouse leaves then comes back: the island expands on the panel with the same text | OK |
| AC27, AC31 scroll | Not seen on screen: the panel fits the author's monitor; covered by `settings::panel::tests::the_panel_keeps_its_state_across_a_collapse` and `the_wheel_scrolls_within_the_panel` | Unit tests |

AC24 to AC28, AC30 and AC32, checked by hand on the debug build (T22): the gear opens the panel below the headers and closes it to "Home", a header closes it to its tab; a checkbox clicked while another window is active leaves that window the focus; a click in a text field takes the focus, Esc gives it back; the wheel scrolls the panel; "Settings…" and a left click on the tray icon open the island on the panel.
