# UPD — Updates from GitHub releases: tasks

- [x] T1 — On a copy installed by `notch-setup-0.2.0.exe`, check that the uninstall key of design D1 holds `InstallLocation` with the install folder; otherwise update design D1 before going on (AC7)
- [x] T2 — `app/src/github_updates/release.rs`: version from the `Location` of `releases/latest`, `X.Y.Z` comparison, "notify or not" rule with `github_updates.notified`, first field of a `.sha256` file; unit tests citing the ACs (AC1, AC4, AC5, AC6, AC10)
- [x] T3 — `app/src/github_updates/http.rs`: WinHTTP client for `github.com`, redirects off for the check, followed for the download (AC1, AC3)
- [x] T4 — `app/src/github_updates/install.rs`: download of the installer and its `.sha256`, SHA-256 over CNG, installer written to `%TEMP%\Notch\` once checked, `ShellExecuteW` with `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /RELAUNCH=1`; unit test of the checksum comparison (AC3, AC6)
- [x] T5 — `installer/notch.iss`: `[Run]` entry that starts Notch when `/RELAUNCH=1` is given (AC3)
- [x] T6 — `app/src/github_updates/mod.rs`: worker thread, check at start then every 24 hours, check again when the internet connection comes back after a failure, `Install` and `Stop`; installed copy check of design D1 (AC2, AC7, AC9, AC10, AC12)
- [x] T7 — `app/src/settings/store.rs`: `github_updates` (default checked) and `github_updates.notified`; unit tests (AC4, AC8)
- [x] T8 — `app/src/island.rs`: worker started at launch or when the box is checked, dropped when it is unchecked; `WM_GITHUB_UPDATES`: "available" and "could not be installed" notifications, `notified` saved (AC1, AC4, AC6, AC9)
- [x] T9 — Spec NTF, tasks T9 and T10: `Sender` enum, update notifications dropped when the box is unchecked
- [x] T10 — Spec CMP, tasks T14 and T15: "Check for updates" checkbox
- [x] T11 — Check the ACs by hand on a copy of this branch installed with `installer/build.ps1` (version 0.1.0 of `Cargo.toml`), updating to the latest release (v0.2.0); the worker loop is split from the network (`serve`) so that AC10 and AC12 have unit tests; record the results below
- [x] T12 — Measure AC11 (`scripts/measure.ps1 -IdleSeconds 120`, installed release build), record the results below
- [x] T13 — `app/src/github_updates/mod.rs`: `PERIOD` of 2 hours (design D4; AC13)
- [x] T14 — `app/src/github_updates/release.rs`: "newer than the running version" rule of the update icon, apart from `notified`; unit test citing the ACs (design D6; AC14, AC15, AC19)
- [x] T15 — `app/src/components/pin.rs`, `app/src/components/mod.rs`: update icon drawn left of the gear with the "Download" glyph, `Frame::update`, `update_hit`; unit test of its place and hit (design D6; AC14)
- [x] T16 — `app/src/island.rs`: `available` set on `Latest`, kept on `InstallFailed`, cleared when the worker is dropped; `Frame::update` with the headers only; a click on the icon sends `Install` (design D6; AC14 to AC19)
- [x] T17 — Check AC13 to AC19 by hand on a copy of this branch installed with `installer/build.ps1`, against the latest release; record the results below
- [x] T18 — Measure AC11 again (`scripts/measure.ps1 -IdleSeconds 120`), record the results below

## Verification results

Unit tests (`cargo test`):

| Criterion | Test |
| --- | --- |
| AC1 | `release::tests::latest_version_from_the_redirect`, `release::tests::newer_version_is_notified`, `tests::checks_at_start` |
| AC2 | Not checked by hand (24 hours): the next check is due `PERIOD` after the previous one (`serve`), read in the code |
| AC4 | `release::tests::a_version_is_notified_once`, `settings::store::tests::update_settings_survive_a_restart` |
| AC5 | `release::tests::same_or_older_version_is_not_notified` |
| AC6 | `install::tests::installer_is_checked_against_its_checksum`, `release::tests::checksum_file_of_sha256sum`, `tests::failed_install_is_posted` |
| AC7 | `tests::installed_folder_matches_its_uninstall_entry` |
| AC8 | `settings::store::tests::update_checks_on_at_first_launch` |
| AC10 | `release::tests::unexpected_redirect_is_a_failed_check`, `tests::failed_check_shows_nothing` |
| AC12 | `tests::failed_check_is_made_again_when_the_network_comes_back`, `tests::network_back_after_a_successful_check_changes_nothing` |

Checked by hand on Windows by the user, with `notch-setup-0.1.0.exe` built from this branch and installed over Notch 0.2.0; results read in `settings.ini` and the uninstall entry:

| Criterion | Result |
| --- | --- |
| AC1 | OK: at start, the notification "Notch 0.2.0 is available" / "Click to install" shows, and `github_updates.notified=0.2.0` is saved |
| AC3 | OK: the click downloads `notch-setup-0.2.0.exe` into `%TEMP%\Notch\`, installs it with no window, question or elevation prompt, and closes Notch; the installed version is 0.2.0, component settings and `Run\Notch` unchanged. The v0.2.0 installer has no `/RELAUNCH` entry, so Notch 0.2.0 did not start again; the entry was checked with the installer of this branch run with `/VERYSILENT /RELAUNCH=1`, which started Notch again |
| AC4 | OK: after a restart with `notified=0.2.0`, no notification |
| AC6 | The checksum mismatch cannot be produced without a forged release: unit tests above |
| AC7 | OK: `app\target\release\notch.exe`, outside the install folder, with the box checked and no `notified`, writes no `notified` within 15 s and shows no notification |
| AC8 | OK: the user's `settings.ini` had no `github_updates` key; the first launch wrote `github_updates=1` |
| AC9 | OK: box unchecked, restart without `notified`: no notification and no `notified` written within 15 s; box checked again: the notification shows at once and `notified=0.2.0` is saved |
| AC10, AC12 | Not checked by hand (the network could not be cut): unit tests above |

`scripts/measure.ps1 -Exe "$env:LOCALAPPDATA\Programs\Notch\notch.exe" -IdleSeconds 120`, installed copy of this branch, "Check for updates" checked, Clock and Gmail enabled:

| Measure | Value | Budget | Result |
| --- | --- | --- | --- |
| CPU at rest (120 s, periodic check) | 0 % | < 0.1 % | OK (AC11) |
| Private memory at rest | 7.85 MB | < 10 MB | OK (AC11) |
| Private working set at rest | 5.5 MB | < 8 MB | OK (AC11) |
| CPU expanding and collapsing (median of 3 runs) | 0.16 % | < 2 % | OK |

Update icon and 2-hour check (T13 to T18), unit tests (`cargo test`):

| Criterion | Test |
| --- | --- |
| AC13 | Not checked by hand (2 hours): the next check is due `PERIOD` after the previous one (`serve`), read in the code |
| AC14 | `release::tests::newer_version_is_offered_even_once_notified`, `pin::tests::the_update_icon_is_left_of_the_gear` |
| AC15 | `release::tests::newer_version_is_offered_even_once_notified` |
| AC19 | `release::tests::newer_version_is_offered_even_once_notified` |

Checked by hand on Windows by the user, with `notch-setup-0.1.0.exe` built from this branch and installed over Notch 2026.12.8, whose `settings.ini` already held `github_updates.notified=2026.12.8`; results read in `settings.ini`, the log, the uninstall entry and `Run\Notch`:

| Criterion | Result |
| --- | --- |
| AC14 | OK: the update icon shows just left of the gear on "Home" and on another tab, and not in the collapsed island |
| AC15 | OK: at start, no notification and `notified` unchanged; the update icon shows in the expanded island |
| AC16 | OK: clicking the update icon closes Notch, which starts again on 2026.12.8 with no window or question (log, uninstall entry); `github_updates` settings and `Run\Notch` unchanged |
| AC17 | Not checked by hand (a failed install cannot be produced without a forged release): `InstallFailed` leaves `available` unchanged, read in `Island::on_update` |
| AC18 | OK: unchecking "Check for updates" hides the update icon at once; checking it again shows it back after the check |
| AC19 | OK: on 2026.12.8, the expanded island shows no update icon |

`scripts/measure.ps1 -IdleSeconds 120`, fixed data set, every component (the update check runs in this mode):

| Measure | Value | Budget | Result |
| --- | --- | --- | --- |
| CPU at rest (120 s, periodic check), never expanded | 0.03 % | < 0.1 % | OK (AC11) |
| CPU expanding and collapsing (median of 3 runs) | 0.16 % | < 2 % | OK |
| CPU at rest (120 s, periodic check) after tab switches | 0.03 % | < 0.1 % | OK (AC11) |
| Private memory at rest after tab switches | 23.01 MB | < 38 MB | OK (AC11) |
| Private working set at rest after tab switches | 16.15 MB | < 34 MB | OK (AC11) |
