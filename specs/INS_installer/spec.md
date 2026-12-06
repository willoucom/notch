# INS — Windows installer

## Goal

Users install Notch with a single installer file instead of building it from source. The installer needs no administrator rights, can turn on start at sign-in (spec SKL), and upgrades or removes Notch cleanly.

## Expected behavior

### Install

- One `.exe` installer, named with the Notch version (e.g. `notch-setup-0.1.0.exe`).
- Installs for the current user only, without administrator rights and without an elevation prompt, into `%LOCALAPPDATA%\Programs\Notch`.
- Adds a **Notch** shortcut to the user's Start menu.
- Offers an optional **Start Notch at sign-in** task, unchecked by default. Checking it has exactly the same effect as checking the settings panel option (spec CMP): the panel then shows it checked.
- Offers to launch Notch at the end of the installation.
- The installer shows the same version number as `Cargo.toml`, and Windows' installed apps list shows Notch with that version.

### Logo

- Notch has a logo: the island's black pill with a light outline, centered in a square with rounded corners.
- `notch.exe` carries the logo as its icon, sharp at every size Windows shows it (16 px in a list up to 256 px in large icon views). The Start menu shortcut shows it too.
- The installer file carries the same logo as its icon.

### Upgrade

- Running a newer installer over an existing install replaces Notch in place, keeps the user's settings and keeps the start at sign-in choice unless the user changes it in the installer.
- If Notch is running, the installer closes it before replacing the files, without asking the user to do it by hand.

### Uninstall

- Notch appears in Windows' installed apps list and can be uninstalled from there, without administrator rights.
- Uninstalling closes a running Notch first, removes the program files, the Start menu shortcut and the start at sign-in entry.
- Uninstalling asks whether to also delete the user's settings (`%APPDATA%\Notch`); the default answer keeps them. A silent uninstall keeps them.

### Building the installer

- A single script builds the release executable and the installer from a clean checkout.
- The script and its prerequisites are documented in `docs/installation.md`.

## Acceptance criteria

- **AC1** — Given a standard user account with no Notch installed, when the installer is run, then it completes without any elevation prompt and Notch is in `%LOCALAPPDATA%\Programs\Notch`.
- **AC2** — Given the installation is done, then the Start menu has a "Notch" shortcut that starts Notch.
- **AC3** — Given the installer, when "Start Notch at sign-in" is left unchecked, then Notch does not start at the next sign-in and the settings panel option (CMP AC12) is unchecked.
- **AC4** — Given the installer, when "Start Notch at sign-in" is checked, then Notch starts at the next sign-in and the settings panel option is checked.
- **AC5** — Given Notch is installed and running, when a newer installer is run, then Notch is closed, replaced, and the user's component settings are unchanged after it restarts.
- **AC6** — Given Notch is installed and running, when it is uninstalled, then Notch is closed and its program files, Start menu shortcut and start at sign-in entry are gone.
- **AC7** — Given an uninstall, when the user declines deleting settings, then `%APPDATA%\Notch` is kept; when the user accepts, it is deleted.
- **AC8** — Given `Cargo.toml` has version X.Y.Z, when the installer is built, then the installer file name, its properties and Windows' installed apps list all show X.Y.Z.
- **AC9** — Given a clean checkout on a machine with the documented prerequisites, when the build script is run, then it produces the installer without any manual step.
- **AC10** — Given Notch installed by the installer, then at rest it meets the P2 budgets measured by `scripts/measure.ps1`.
- **AC11** — Given the release `notch.exe`, when it is shown in File Explorer in the details view and in the extra large icons view, then it shows the Notch logo, sharp in both.
- **AC12** — Given the installation is done, then the "Notch" Start menu shortcut shows the Notch logo.
- **AC13** — Given the built installer, when it is shown in File Explorer, then the installer file shows the Notch logo.

## Impact on existing specs

- **SKL**, **CMP**: the installer's "Start Notch at sign-in" task turns on the same start at sign-in (SKL AC12) as the panel checkbox (CMP AC14).
