# UPD — Updates from GitHub releases: design

## Modules

- `app/src/github_updates/mod.rs` (new): the `github_updates` worker thread, its commands and the updates it posts to the island.
- `app/src/github_updates/release.rs` (new): latest version from GitHub's redirect, version comparison, the "notify or not" rule, checksum file parsing.
- `app/src/github_updates/http.rs` (new): WinHTTP client for `github.com` (see D3).
- `app/src/github_updates/install.rs` (new): download, checksum check, installer launch.
- `app/src/components/notifications.rs`: `Sender` becomes an enum, so that update notifications can be dropped (NTF AC12).
- `app/src/island.rs`: starts and stops the worker, handles its updates (`WM_GITHUB_UPDATES`), sends the notifications; keeps the version the update icon offers and handles a click on it (D6).
- `app/src/components/pin.rs`: draws the update icon left of the gear and tells whether a click hits it (D6).
- `app/src/components/mod.rs`: `Frame::update`, whether the update icon is drawn, and `update_hit` (D6).
- `app/src/settings/store.rs`: `github_updates` and `github_updates.notified` keys.
- `app/src/settings/panel.rs`: "Check for updates" checkbox under "Start at sign-in" (CMP AC20, AC21); in `src/settings/window.rs` until issue #44 (spec CMP, design "Settings in the island").
- `app/src/main.rs`: `mod github_updates`.
- `installer/notch.iss`: relaunch after an update (D5).

## Decisions

### D1 — Installed copy only (UPD AC7)

Inno Setup writes the install folder in the per-user uninstall key `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{078E982D-0EB8-4E3D-8203-856ECBB69E6C}_is1`, value `InstallLocation` (the `AppId` of `installer/notch.iss`). Notch checks for updates only when the folder of its own executable (`std::env::current_exe`) is that folder, compared without regard to the case of ASCII letters (both paths come from the same file system entries, with the same case for any other letter) and without the trailing backslash the value ends with. Reading the folder instead of assuming `%LOCALAPPDATA%\Programs\Notch` keeps working if the user picked another folder in the installer.

### D2 — Latest version without the GitHub API

`GET https://github.com/willoucom/notch/releases/latest` with redirects turned off answers `302` with `Location: https://github.com/willoucom/notch/releases/tag/vX.Y.Z`; the version is the last path segment without its `v`. No JSON, and not subject to the rate limit of `api.github.com`. Any other answer (no redirect, no `Location`, a segment that is not `vX.Y.Z`) is a failed check (UPD AC10). Any redirect status (`3xx`) is read the same way: the `Location` must still be a release tag of the repository.

Comparison: `X.Y.Z` parsed as three integers, compared with `env!("CARGO_PKG_VERSION")`, which the release run sets from the tag (spec REL). A notification is sent when the latest version is newer than the running one and differs from `github_updates.notified` (UPD AC1, AC4, AC5).

### D3 — Own WinHTTP client

`app/src/google/http.rs` is tied to Google's hosts and reads text bodies. The updates need another host, redirects turned off for the check (`WINHTTP_OPTION_DISABLE_FEATURE` with `WINHTTP_DISABLE_REDIRECTS`), followed for the download (release files redirect to GitHub's file host), and a binary body written to a file. A small client of its own avoids widening the Google client for a use it does not have. The session is opened for a check or a download and closed right after.

### D4 — Worker thread

A `github_updates` thread, like the `google` worker: it sleeps in `recv_timeout` until the next check (at start, then every 2 hours, UPD AC13; `PERIOD` was 24 hours before the update icon extension, UPD AC2) or a command:

- `Install(version)`: sent by the notification click (UPD AC3) or the update icon click (UPD AC16);
- `Stop`: sent when the worker is dropped.

After a failed check, the next one is due at once when `NetworkInformation::NetworkStatusChanged` reports internet access, as in the `google` worker (UPD AC12); the handler is registered for the thread's lifetime and removed when it stops.

It posts to the island window `WM_GITHUB_UPDATES` (`WM_APP + 4`; `WM_APP + 3` is `WM_APPBAR`) with `Latest(version)` after each successful check, or `InstallFailed(version)`. The island:

- on `Latest`, when the rule of D2 says so: queues the notification `Notch X.Y.Z is available` / `Click to install`, whose click sends `Install`, then saves `github_updates.notified=X.Y.Z` (UPD AC4);
- on `InstallFailed`: queues `Notch X.Y.Z could not be installed`, with no click (UPD AC6).

The worker runs only while the copy is installed (D1) and "Check for updates" is checked. Unchecking it drops the worker, which stops the thread, and drops the update notifications (NTF AC12); checking it starts the worker, which checks at once (UPD AC9).

`Sender` in `notifications.rs` becomes `enum Sender { Component(usize), Simulation, Updates }`; `drop_sender` takes a `Sender`.

### D5 — Install and relaunch (UPD AC3, AC6)

1. Download `https://github.com/willoucom/notch/releases/download/vX.Y.Z/notch-setup-X.Y.Z.exe` and `notch-setup-X.Y.Z.exe.sha256` (written by `sha256sum` in the release run: the hash in hexadecimal, then the file name) into memory.
2. Hash the downloaded installer with SHA-256 over CNG (`BCryptHash` with the `BCRYPT_SHA256_ALG_HANDLE` pseudo-handle; the `Win32_Security_Cryptography` feature is already enabled) and compare it with the first field of the checksum file. Only a matching installer is written to `%TEMP%\Notch\`, after deleting what a previous update left there. On any failure, nothing is left there and the worker posts `InstallFailed`.
3. Start the installer with `ShellExecuteW` (the `Win32_UI_Shell` feature is already enabled): `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /RELAUNCH=1`. The install is per-user, so no elevation prompt; the installer closes Notch itself (INS, `CloseNotch`) and keeps the start at sign-in choice in a silent install (`installer/notch.iss`, `CurStepChanged`).
4. `installer/notch.iss`: a second `[Run]` entry starts `{app}\notch.exe` (`nowait`) when `{param:relaunch|0}` is `1`. The existing `postinstall skipifsilent` entry stays for interactive installs.

The checksum comes from the same release as the installer: it detects a corrupted or truncated download, not a release replaced by someone who controls the repository. Checking the installer's Authenticode signature is left to the SignPath Foundation signing (issue #34).

### D6 — Update icon (UPD AC14 to AC19)

Added by the update icon extension: a missed notification left no trace of the newer version.

- **State.** The island keeps `available: Option<Version>`, in memory only. On `Latest(version)`, it becomes `Some(version)` when `version` is newer than the running one, whatever `github_updates.notified` says, and `None` otherwise (UPD AC14, AC15, AC19); the notification rule of D2 is unchanged. Nothing is saved: after a restart, the check at start sets it again (UPD AC15), and a Notch updated to the latest version starts with `None`. Dropping the worker when "Check for updates" is unchecked sets it to `None` and redraws (UPD AC18). `InstallFailed` leaves it as it is (UPD AC17).
- **Drawing.** `Frame` gets `update: bool`, true only with the tab headers (so never collapsed nor on a notification, as the gear) and while `available` is `Some` (UPD AC14). `Pin` draws it as it draws the gear, with the same text format and white brush, one target further left: its left edge is `center - (OFFSET + 2 * TARGET) * scale`, so that the update icon, the gear, the clock and the pin sit in that order. Glyph: "Download", `0xE896`, present in both Segoe Fluent Icons and Segoe MDL2 Assets, the fonts `list::icon_family` chooses from. No new brush, format or font is created.
- **Click.** `Island::click` tests `update_hit` before the gear; a hit sends `Install(version)` to the worker, as the notification's click does (`Worker::install_action`), and changes nothing else in the island: the click takes no focus, like every click outside a text field (CMP). A second click while the first install runs queues a second `Install`, which the worker runs after the first; the installer closes Notch first in the normal case, so no guard is added.

## System APIs

- WinHTTP: `WinHttpOpen`, `WinHttpConnect`, `WinHttpOpenRequest`, `WinHttpSetOption` (`WINHTTP_OPTION_DISABLE_FEATURE`), `WinHttpSendRequest`, `WinHttpReceiveResponse`, `WinHttpQueryHeaders` (`WINHTTP_QUERY_LOCATION`, status), `WinHttpReadData`.
- CNG: `BCryptHash` (D5).
- WinRT: `NetworkInformation::NetworkStatusChanged`, `GetInternetConnectionProfile` (D4).
- Registry: `RegGetValueW` (D1). Process: `ShellExecuteW` (D5).

## Budget impact

- At rest: one thread parked in `recv_timeout` (no CPU); no WinHTTP session kept between checks. One check every 2 hours is the approved periodic check of UPD; measured with `scripts/measure.ps1 -IdleSeconds 120` on an installed copy (UPD AC11). Going from 24 to 2 hours changes neither the thread nor the memory kept between checks; only the number of checks grows, each one a single request whose session is closed right after.
- Update icon: one `Option<Version>` in the island and one more glyph drawn with the resources the gear already uses; nothing drawn or kept while no newer version is known.
- A copy that is not installed, or with "Check for updates" unchecked, starts no thread and opens nothing (UPD AC7, AC9).
- No new dependency.
