# INS — Windows installer: design

## Modules

- `installer/notch.iss` (new): Inno Setup 6 script.
- `installer/build.ps1` (new): builds the release executable then the installer.
- `docs/installation.md`: new section "Build the installer" (Inno Setup prerequisite and the script).
- `.gitignore`: `dist/`.

No change to the Rust code.

## Tool: Inno Setup 6

A build-time tool only (not shipped, not linked): it produces a single self-extracting `.exe`, supports per-user installs without elevation, closing a running app, tasks, and a Pascal script for the custom steps below. Free, maintained, installable with `winget install JRSoftware.InnoSetup`. MSI (WiX) was not chosen: per-user MSI installs and closing a tray app are more work for the same result.

## `installer/notch.iss`

- `[Setup]`
  - `AppId` fixed GUID (keeps upgrades in place), `AppName=Notch`, `AppVersion={#AppVersion}` and `VersionInfoVersion={#AppVersion}` from the `/DAppVersion=` command-line define (AC8).
  - `PrivilegesRequired=lowest`, no override: per-user, no UAC prompt (AC1). `DefaultDirName={autopf}\Notch`, which is `%LOCALAPPDATA%\Programs\Notch` in a per-user install.
  - `OutputDir=..\dist`, `OutputBaseFilename=notch-setup-{#AppVersion}` (AC8).
  - `UninstallDisplayIcon={app}\notch.exe`, `DisableProgramGroupPage=yes`, `UsePreviousTasks=no` (see "Start at sign-in").
- `[Files]`: `target\release\notch.exe` → `{app}`.
- `[Icons]`: `{autoprograms}\Notch` → `{app}\notch.exe` (AC2).
- `[Tasks]`: `startatsignin`, "Start Notch at sign-in", unchecked.
- `[Run]`: launch Notch, `postinstall nowait skipifsilent`.

### Start at sign-in (AC3, AC4, specs SKL and CMP)

The installer writes exactly what `src/autostart.rs` writes, so the panel shows the same state:

- The task is pre-checked when Notch is set to start at sign-in by the same rule as `autostart::is_enabled` (spec SKL): `HKCU\...\Run\Notch` exists and `StartupApproved\Run\Notch` is absent or has an even first byte (`WizardSelectTasks` in `CurPageChanged(wpSelectTasks)`). An upgrade therefore shows and keeps the current choice, including one made in the panel or in Windows Settings after the previous install.
- `CurStepChanged(ssPostInstall)`: task checked → write `Run\Notch` = `"{app}\notch.exe"` and delete `StartupApproved\Run\Notch`; unchecked → delete both.
- Uninstall deletes both values.

### Closing a running Notch (AC5, AC6)

- `PrepareToInstall` and `InitializeUninstall` find the island window by its class (`FindWindowByClassName('NotchIsland')`), send it `WM_CLOSE` and wait up to 5 s for it to disappear. `WM_CLOSE` goes through the existing `WM_DESTROY` path: the tray icon is removed and the process exits normally. Settings are saved on every change, so nothing is lost.
- `CloseApplications=force` (Restart Manager) stays as a fallback if the window does not close in time.

### Settings on uninstall (AC7)

`CurUninstallStepChanged(usPostUninstall)`: unless the uninstall is silent, a Yes/No message box "Also delete your Notch settings?", **No** being the default button; Yes → `DelTree('{userappdata}\Notch')`.

## `installer/build.ps1` (AC9)

1. Version: `-Version` parameter if given (used by CI, spec REL), otherwise the `version` line of the `[package]` section of `Cargo.toml`.
2. `cargo build --release`.
3. Finds `ISCC.exe`: on the `PATH`, then `${env:ProgramFiles(x86)}\Inno Setup 6`, then `$env:LOCALAPPDATA\Programs\Inno Setup 6` (winget per-user install). Clear error naming the winget command if missing.
4. `ISCC /DAppVersion=<version> installer\notch.iss` → `dist\notch-setup-<version>.exe`.
5. Stops on the first failing step (`$ErrorActionPreference = 'Stop'`, exit codes checked).

## Budget impact

None at run time: the installed `notch.exe` is the same release binary (AC10). The installer adds no runtime dependency.
