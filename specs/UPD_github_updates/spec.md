# UPD — Updates from GitHub releases

Depends on: INS (Windows installer), REL (GitHub releases), NTF (notifications), CMP (settings panel)

## Goal

An installed Notch tells the user when a newer version is published on GitHub, and installs it when the user clicks the notification. The user never has to watch the releases page or download an installer by hand.

## Expected behavior

### Which copies check for updates

- Only a Notch installed by the installer (spec INS) checks for updates.
- Any other copy (a build launched by hand, from `cargo run` or from a downloaded executable) never checks for updates and makes no request for them.

### Checking

- The latest version is the one of the latest GitHub release of Notch (spec REL).
- Notch checks the latest version when it starts, then every 2 hours while it runs.
- A check that fails (no network, GitHub unreachable) shows nothing; it is made again as soon as the internet connection comes back, then every 2 hours.

### Notification

- When the latest version is newer than the running one, Notch shows a notification (spec NTF):
  - title: `Notch X.Y.Z is available`;
  - text: `Click to install`.
- Each version is notified once: a version already notified is not notified again, even after a restart. A newer version is notified in turn.
- A latest version equal to or older than the running one shows nothing.

### Update icon

A notification lasts 5 seconds and is shown once per version: the update icon keeps a newer version in sight when its notification was missed.

- While the latest version found by a check is newer than the running one, the expanded island shows an update icon just left of the gear (spec CMP), on every tab, whether its notification was shown or not. The collapsed island shows no update icon; a notification shows none either.
- Clicking the update icon installs that version, as clicking its notification does (see "Installing"); the active window keeps the focus.
- The update icon disappears when Notch runs the latest version, and at once when "Check for updates" is unchecked.

### Installing

- Clicking the notification downloads the installer of that version from its GitHub release and checks it against the SHA-256 checksum published with it (spec REL).
- When the installer matches its checksum, it is run without any window, question or elevation prompt; Notch closes, is upgraded in place as spec INS defines it (settings and start at sign-in kept), then starts again on the new version.
- When the download fails or the installer does not match its checksum, nothing is installed, Notch keeps running, and a notification says `Notch X.Y.Z could not be installed`.
- A check or an install that fails is also written to the log, with its cause (spec LOG); what the user sees is unchanged.

### Setting

- The settings panel has a **Check for updates** checkbox (spec CMP), checked by default.
- Unchecking it stops every check at once; checking it starts a check at once, then every 2 hours.
- The state persists across restarts.
- The checkbox is shown only in a copy that checks for updates (see above).

## Acceptance criteria

- **AC1** — Given Notch X installed by the installer, "Check for updates" checked and release Y newer than X published, when Notch starts, then a notification `Notch Y is available` / `Click to install` shows.
- **AC2** — Replaced by AC13: a check every 2 hours instead of 24.
- **AC3** — Given the notification for Y, when it is clicked, then Notch closes and starts again on version Y with no window, question or elevation prompt, and the user's settings and start at sign-in choice are unchanged.
- **AC4** — Given the notification for Y was shown and not clicked, when Notch restarts or checks again, then it is not shown again; when release Z newer than Y is published, then `Notch Z is available` shows.
- **AC5** — Given the latest release is the running version or an older one, when Notch checks, then nothing shows.
- **AC6** — Given the downloaded installer does not match its published checksum, or the download fails, when the notification is clicked, then nothing is installed, Notch keeps running on X, and `Notch Y could not be installed` shows.
- **AC7** — Given a copy of Notch not installed by the installer, then it makes no update request and the settings panel shows no "Check for updates" checkbox.
- **AC8** — Given a first launch of an installed Notch (no saved settings), then "Check for updates" is checked.
- **AC9** — Given "Check for updates" is unchecked, then Notch makes no update request, including at start; when it is checked again, then a check happens at once.
- **AC10** — Given no network, when Notch checks, then nothing shows and Notch keeps running normally.
- **AC11** — Given an installed Notch with "Check for updates" checked, at rest, then `scripts/measure.ps1 -IdleSeconds 120` meets every P2 budget.
- **AC12** — Given Notch starts before the internet connection is available and a newer release Y is published, when the connection comes back, then `Notch Y is available` shows without waiting 24 hours.
- **AC13** — Given Notch X installed and running, when release Y newer than X is published, then the notification shows within 2 hours, without restarting Notch.
- **AC14** — Given a check found release Y newer than the running X, when the island expands, then the update icon shows just left of the gear, on "Home" and on every other tab; given the island collapsed or a notification shown, then no update icon shows.
- **AC15** — Given the notification for Y was shown and not clicked, when Notch restarts, then the notification does not show again (AC4) and the update icon shows in the expanded island.
- **AC16** — Given the update icon for Y and an active window, when it is clicked, then Notch is updated to Y as in AC3, and the active window keeps the focus until Notch closes.
- **AC17** — Given the update icon for Y, when it is clicked and the download fails or the installer does not match its checksum, then `Notch Y could not be installed` shows as in AC6, and the update icon stays.
- **AC18** — Given the update icon is shown, when "Check for updates" is unchecked, then it disappears at once.
- **AC19** — Given the latest release is the running version or an older one, when the island expands, then no update icon shows.

## Impact on principles

- **P2 exception**: "React to system events rather than polling". Windows sends no event when a GitHub release is published; Notch checks once at start, then once every 2 hours. At-rest CPU is measured as P2 defines it for a component with an approved periodic check (AC11).
- **P6**: the user configures nothing; GitHub releases are public and need no account.

## Impact on existing specs

- **CMP**: the settings panel has a "Check for updates" checkbox, separate from the component list (CMP AC20 to AC22). The update icon shows just left of the gear (AC14); the gear itself is unchanged (CMP AC23).
- **SKL**: the top row of the expanded island holds the update icon, the gear, the clock and the pin, in that order, while a newer version is known (AC14).
- **NTF**: update notifications are NTF notifications sent by Notch itself, outside any component; unchecking "Check for updates" drops the update notifications shown or waiting (NTF AC12).
- **INS**: unchanged; the update runs the installer of the new version, whose upgrade behavior (INS AC5) keeps settings and start at sign-in.
- **REL**: unchanged; each release already publishes the installer and its SHA-256 checksum (REL AC6).
