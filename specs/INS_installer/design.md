# INS — Windows installer: design

## Modules

- `installer/notch.iss` (new): Inno Setup 6 script.
- `installer/build.ps1` (new): builds the release executable then the installer.
- `docs/installation.md`: new section "Build the installer" (Inno Setup prerequisite and the script).
- `.gitignore`: `dist/`.

No change to the Rust code of the application. The logo (AC11 to AC13) adds:

- `scripts/logo.ps1` (new): draws the logo and writes `app/assets/notch.svg` and `app/assets/notch.ico`.
- `app/assets/notch.svg`, `app/assets/notch.ico` (new, committed): the logo, for the README and the icons.
- `build.rs`: embeds `app/assets/notch.ico` in `notch.exe`.
- `installer/notch.iss`: `SetupIconFile`.

## Tool: Inno Setup 6

A build-time tool only (not shipped, not linked): it produces a single self-extracting `.exe`, supports per-user installs without elevation, closing a running app, tasks, and a Pascal script for the custom steps below. Free, maintained, installable with `winget install JRSoftware.InnoSetup`. MSI (WiX) was not chosen: per-user MSI installs and closing a tray app are more work for the same result.

## `installer/notch.iss`

- `[Setup]`
  - `AppId` fixed GUID (keeps upgrades in place), `AppName=Notch`, `AppVersion={#AppVersion}` and `VersionInfoVersion={#AppVersion}` from the `/DAppVersion=` command-line define (AC8).
  - `PrivilegesRequired=lowest`, no override: per-user, no UAC prompt (AC1). `DefaultDirName={autopf}\Notch`, which is `%LOCALAPPDATA%\Programs\Notch` in a per-user install.
  - `OutputDir=..\dist`, `OutputBaseFilename=notch-setup-{#AppVersion}` (AC8).
  - `UninstallDisplayIcon={app}\notch.exe`, `DisableProgramGroupPage=yes`, `UsePreviousTasks=no` (see "Start at sign-in").
- `[Files]`: `app\target\release\notch.exe` → `{app}`.
- `[Icons]`: `{autoprograms}\Notch` → `{app}\notch.exe` (AC2).
- `[Tasks]`: `startatsignin`, "Start Notch at sign-in", unchecked.
- `[Run]`: launch Notch, `postinstall nowait skipifsilent`.

### Start at sign-in (AC3, AC4, specs SKL and CMP)

The installer writes exactly what `app/src/autostart.rs` writes, so the panel shows the same state:

- The task is pre-checked when Notch is set to start at sign-in by the same rule as `autostart::is_enabled` (spec SKL): `HKCU\...\Run\Notch` exists and `StartupApproved\Run\Notch` is absent or has an even first byte (`WizardSelectTasks` in `CurPageChanged(wpSelectTasks)`). An upgrade therefore shows and keeps the current choice, including one made in the panel or in Windows Settings after the previous install.
- `CurStepChanged(ssPostInstall)`: task checked → write `Run\Notch` = `"{app}\notch.exe"` and delete `StartupApproved\Run\Notch`; unchecked → delete both, only when the tasks page was shown. A silent install without `/TASKS` (the update of spec UPD) leaves both values as they are, so that the start at sign-in choice is kept (UPD design D5).
- Uninstall deletes both values.

### Closing a running Notch (AC5, AC6)

- `PrepareToInstall` and `InitializeUninstall` find the island window by its class (`FindWindowByClassName('NotchIsland')`), send it `WM_CLOSE` and wait up to 5 s for it to disappear. `WM_CLOSE` goes through the existing `WM_DESTROY` path: the tray icon is removed and the process exits normally. Settings are saved on every change, so nothing is lost.
- `CloseApplications=force` (Restart Manager) stays as a fallback if the window does not close in time.

### Settings on uninstall (AC7)

`CurUninstallStepChanged(usPostUninstall)`: unless the uninstall is silent, a Yes/No message box "Also delete your Notch settings?", **No** being the default button; Yes → `DelTree('{userappdata}\Notch')`.

## `installer/build.ps1` (AC9)

1. Version: `-Version` parameter if given (used by CI, spec REL), otherwise the `version` line of the `[package]` section of `app/Cargo.toml`.
2. `cargo build --release`, in `app/`.
3. Finds `ISCC.exe`: on the `PATH`, then `${env:ProgramFiles(x86)}\Inno Setup 6`, then `$env:LOCALAPPDATA\Programs\Inno Setup 6` (winget per-user install). Clear error naming the winget command if missing.
4. `ISCC /DAppVersion=<version> installer\notch.iss` → `dist\notch-setup-<version>.exe`.
5. Stops on the first failing step (`$ErrorActionPreference = 'Stop'`, exit codes checked).

## Logo (AC11, AC12, AC13)

### Drawing: `scripts/logo.ps1`

The logo is pure geometry: a rounded square and a pill. The script holds its dimensions once, on a 256-unit grid, and writes both files from them, so the SVG and the icon cannot drift apart.

- Rounded square filled with solid blue `#2563EB`, so that both the black pill and its light outline stand out; inside it, the island's black pill with a light outline, centered.
- `app/assets/notch.svg`: the same shapes as SVG text, for the README.
- `app/assets/notch.ico`: one image per size Windows asks for (16, 20, 24, 32, 40, 48, 64, 256 px), each drawn at its own size with antialiasing by GDI+ (`System.Drawing`, present in Windows PowerShell 5.1), so the outline stays sharp at 16 px instead of being a downscaled 256 px image. Each image is stored as PNG inside the ICO, which Windows supports for every size since Windows Vista.
- Both files are committed. The script only runs when the logo changes, so building Notch needs no image tool and `docs/installation.md` gets no new prerequisite.

### Embedding in `notch.exe`: `build.rs` (AC11, AC12)

`build.rs` already embeds the manifest "with no resource compiler, no build dependency". It keeps that rule: it writes a compiled resource file (`.res`) itself into `OUT_DIR` and passes it to the MSVC linker, which accepts `.res` files as input (`cargo:rustc-link-arg-bins=<path>.res`).

- The `.res` file follows the documented format (`RESOURCEHEADER`, <https://learn.microsoft.com/en-us/windows/win32/menurc/resourceheader>): the empty leading entry, then one `RT_ICON` per image of the ICO and one `RT_GROUP_ICON` (id 1) listing them with `GRPICONDIRENTRY` (<https://learn.microsoft.com/en-us/windows/win32/menurc/newheader>, <https://learn.microsoft.com/en-us/windows/win32/menurc/resdir>). It is a reshuffle of the ICO's bytes: the images are copied as they are.
- Explorer shows the first icon group of an executable: id 1 is the only one.
- The Start menu shortcut points to `{app}\notch.exe` with no icon of its own, so it shows the executable's icon (AC12) with no change to `[Icons]`.
- `cargo:rerun-if-changed=assets/notch.ico`.
- Rejected: the `embed-resource` crate (a new build dependency to call `rc.exe`) and calling `rc.exe` from the Windows SDK directly (its path depends on the installed SDK version). Both work; neither is needed for a single icon group.

### Installer icon: `installer/notch.iss` (AC13)

`SetupIconFile=..\app\assets\notch.ico` in `[Setup]`. The uninstall entry already uses `UninstallDisplayIcon={app}\notch.exe`, so it shows the logo too.

### Tray icon

Unchanged: the notification area icon stays the white pill drawn at run time (spec CMP).

## Budget impact

None at run time: the installed `notch.exe` is the same release binary (AC10). The installer adds no runtime dependency.

The logo adds icon resources to `notch.exe` on disk. Notch never loads them itself (the tray icon is drawn at run time); Explorer reads them from the file. They are not loaded into Notch's private memory, so the P2 figures do not move; `scripts/measure.ps1` checks it again (AC10).
