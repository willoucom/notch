# INS — Windows installer: tasks

- [x] T1 — `installer/notch.iss`: setup, files, Start menu shortcut, post-install launch (AC1, AC2, AC8)
- [x] T2 — Start at sign-in task, pre-checked from the registry, written and removed like spec AST (AC3, AC4)
- [x] T3 — Close a running Notch before install and uninstall (AC5, AC6)
- [x] T4 — Uninstall prompt to delete `%APPDATA%\Notch` (AC7)
- [x] T5 — `installer/build.ps1`, `.gitignore`, `docs/installation.md` (AC8, AC9)
- [ ] T6 — Manual check on Windows with a standard user: install, upgrade over a running Notch, uninstall both ways; `scripts/measure.ps1` on the installed exe (AC1–AC10)

## Verification results

2026-12-05, Windows 11, standard user, installer `notch-setup-0.1.0.exe` from the v0.1.0 release (SHA-256 checked against its `.sha256`), silent runs:

- Upgrade over a running Notch (AC5): the running process was closed, setup exited 0, no elevation (manifest `asInvoker`), files in place, `Run\Notch` and `settings.ini` (hash) unchanged.
- Uninstall over a running Notch (AC6, AC7 silent): process closed, uninstaller exited 0; install folder, Start menu shortcut, `Run\Notch`, `StartupApproved\Run\Notch` and uninstall entry removed; `%APPDATA%\Notch\settings.ini` kept, same hash.
- Install with `/TASKS="startatsignin"` (AC1, AC2, AC4, AC8): `%LOCALAPPDATA%\Programs\Notch\notch.exe` and the shortcut present; `Run\Notch` = quoted installed path; uninstall entry under HKCU (none under HKLM) with DisplayVersion 0.1.0; setup ProductVersion and FileVersion 0.1.0.
- AC9: the CI builds the installer from a clean checkout with `installer/build.ps1` (REL runs). AC10: same binary as measured in spec AST (budgets met).
- Still to check by hand: install without the task (AC3); interactive uninstall, answering Yes then No to the settings prompt (AC7).
