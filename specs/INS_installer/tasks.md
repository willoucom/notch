# INS — Windows installer: tasks

- [x] T1 — `installer/notch.iss`: setup, files, Start menu shortcut, post-install launch (AC1, AC2, AC8)
- [x] T2 — Start at sign-in task, pre-checked from the registry, written and removed like `app/src/autostart.rs` (spec SKL) (AC3, AC4)
- [x] T3 — Close a running Notch before install and uninstall (AC5, AC6)
- [x] T4 — Uninstall prompt to delete `%APPDATA%\Notch` (AC7)
- [x] T5 — `installer/build.ps1`, `.gitignore`, `docs/installation.md` (AC8, AC9)
- [x] T6 — Manual check on Windows with a standard user: install, upgrade over a running Notch, uninstall both ways; `scripts/measure.ps1` on the installed exe (AC1–AC10)
- [x] T7 — Pre-check the start at sign-in task with the same rule as `autostart::is_enabled`, so that an upgrade keeps a "turned off" from Windows Settings; check it by hand (AC3, AC4, "Upgrade")
- [x] T8 — `scripts/logo.ps1`, generated `app/assets/notch.svg` and `app/assets/notch.ico` (AC11, AC12, AC13)
- [x] T9 — `build.rs`: write the icon `.res` from `app/assets/notch.ico` and link it into `notch.exe` (AC11, AC12)
- [x] T10 — `installer/notch.iss`: `SetupIconFile` (AC13)
- [x] T11 — Logo at the top of `README.md`
- [x] T12 — Manual check in File Explorer and the Start menu; `scripts/measure.ps1` on the release build (AC10–AC13)

## Verification results

Windows 11, standard user, installer `notch-setup-0.1.0.exe` built by the CI (SHA-256 checked against its `.sha256`), silent runs:

- Upgrade over a running Notch (AC5): the running process was closed, setup exited 0, no elevation (manifest `asInvoker`), files in place, `Run\Notch` and `settings.ini` (hash) unchanged.
- Uninstall over a running Notch (AC6, AC7 silent): process closed, uninstaller exited 0; install folder, Start menu shortcut, `Run\Notch`, `StartupApproved\Run\Notch` and uninstall entry removed; `%APPDATA%\Notch\settings.ini` kept, same hash.
- Install with `/TASKS="startatsignin"` (AC1, AC8): `%LOCALAPPDATA%\Programs\Notch\notch.exe` and the shortcut present; `Run\Notch` = quoted installed path; uninstall entry under HKCU (none under HKLM) with DisplayVersion 0.1.0; setup ProductVersion and FileVersion 0.1.0.
- AC9: the CI builds the installer from a clean checkout with `installer/build.ps1` (spec REL).

Checked by hand on Windows by the user:

| Criterion | Result |
| --- | --- |
| AC2 | OK, the shortcut starts Notch |
| AC3 | OK |
| AC4 | OK, Notch starts at the next sign-in and the panel box is checked |
| AC7 | OK, interactive uninstall answered Yes then No |

`scripts/measure.ps1 -Exe "$env:LOCALAPPDATA\Programs\Notch\notch.exe"`, on the `notch.exe` installed by `notch-setup-0.1.0.exe`:

| Measure | Value | Budget | Result |
| --- | --- | --- | --- |
| CPU at rest | 0 % | <= 0 % | OK (AC10) |
| Private memory at rest | 5.55 MB | < 10 MB | OK (AC10) |
| Private working set at rest | 3.65 MB | < 8 MB | OK (AC10) |
| CPU expanding and collapsing every 700 ms (median of 3 runs) | 0 % | < 2 % | OK (AC10) |

Installer built locally by `installer/build.ps1` (Inno Setup 6.7.3), interactive runs checked by hand on Windows by the user (T7):

| Step | Result |
| --- | --- |
| Install with "Start Notch at sign-in" checked, then Notch turned off in Windows Settings > Apps > Startup | — |
| Installer run again | Task unchecked: OK |
| Installation finished with the task unchecked, settings panel opened | "Start at sign-in" unchecked: OK |
| Box checked in the panel, installer run again | Task checked: OK |

Logo (T8 to T12):

- `scripts/logo.ps1` output inspected at 16, 32 and 256 px: blue rounded square, black pill, light outline visible at every size.
- `[System.Drawing.Icon]::ExtractAssociatedIcon` on `app\target\release\notch.exe` (AC11) and on `dist\notch-setup-0.1.0.exe` built by `installer/build.ps1` (AC13) returns the logo.

Checked by hand on Windows by the user:

| Criterion | Result |
| --- | --- |
| AC11 | OK, `notch.exe` shows the logo, sharp in the details and extra large icons views |
| AC12 | OK, the Start menu shortcut shows the logo after installing `notch-setup-0.1.0.exe` |
| AC13 | OK, `notch-setup-0.1.0.exe` shows the logo in File Explorer |

`scripts/measure.ps1` on the release build with the embedded icon:

| Measure | Value | Budget | Result |
| --- | --- | --- | --- |
| CPU at rest | 0 % | <= 0 % | OK (AC10) |
| Private memory at rest | 7.54 MB | < 10 MB | OK (AC10) |
| Private working set at rest | 5.24 MB | < 8 MB | OK (AC10) |
| CPU expanding and collapsing every 700 ms (median of 3 runs) | 0.16 % | < 2 % | OK (AC10) |
