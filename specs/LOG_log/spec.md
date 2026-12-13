# LOG — Log

Depends on: SKL (island skeleton), CMP (access menu)

## Goal

When something goes wrong in the background (a service refuses a request, a check fails, Notch stops unexpectedly), the user only sees an empty or dimmed component, and nothing tells why. Notch keeps a log of what went wrong, which the user opens from the menu, so that an incident can be understood without rebuilding Notch or reproducing it.

## Expected behavior

### What is logged

- One line per event, oldest first, each starting with the local date and time to the second.
- Events logged:
  - Notch starting, with its version, and Notch quitting;
  - a check of a component that fails (Outlook 365, Outlook 365 calendar, Gmail, Google Calendar, GitLab): the component, the account, and the cause as the service gave it (HTTP status, error message of the service) or the network error;
  - a sign-in that fails or is refused, and a kept sign-in the service no longer accepts: the component, the account and the cause;
  - an update check or an update install that fails (spec UPD): the cause;
  - Notch stopping unexpectedly: the reason, before it stops.
- A check that succeeds logs nothing.
- A failure is logged in full the first time. While the same failure repeats, one line per hour says it is still failing, with the number of failures and the time it started. A failure with another cause is logged in full and counted anew. When the check succeeds again, one line says it works again, with the number of failures and the time it started.
- The log never contains a secret (token, password, client secret, authorization code), nor the content of a mail, an event or a merge request (subject, title, body, sender, attendees).

### Where it is kept

- The log is a text file kept with Notch's settings, on the computer only: it is never sent anywhere.
- A debug build keeps its own log, apart from a release build's, as it keeps its own settings (spec SKL, "Debug builds kept apart"). A debug build also shows each line in its console.
- The log never grows beyond 1 MB: when it would, it becomes the previous log, replacing an older one, and a new log starts. At most two logs are kept.

### Debug build only

- A debug build also logs what the issues display (spec ISS) does, so that its behavior can be checked from the log:
  - each notification shown: the source, the account, the column, the issue's project and reference (`acme/app #5`), and "and N more" when there are more;
  - each issue that enters or leaves a column, or the tab: the source, the account, the project and reference, the column it leaves and the one it enters; leaving the tab, only that it leaves it.
- These lines name no title and no content, as every other line of the log.
- A release build never logs them: its log is unchanged.

### Opening it

- The menu that opens when the tray icon or the island is right-clicked (spec CMP, "Access menu") has one more entry, **Open log**, between "Settings…" and "Quit".
- Choosing it opens the log in the default text editor of Windows.
- The island itself shows nothing about the log: no button, no indicator.

## Acceptance criteria

- **AC1** — Given the application is running, when the tray icon or the island is right-clicked, then the menu shows "Settings…", "Open log" and "Quit", in that order (in a debug build, "Simulate new mail" as well, spec SKL).
- **AC2** — Given the menu, when "Open log" is chosen, then the log opens in the default text editor, and its last line is the start of the running Notch, with its version.
- **AC3** — Given Notch was started then quit, when the log is opened, then it shows the start, with the version, then the quit, each with its date and time.
- **AC4** — Given a GitLab account whose instance refuses a query, when a check fails, then the log has one line with the date and time, "GitLab", the account, and GitLab's error message.
- **AC5** — Given a check that fails the same way at every check, when it has failed for 2 hours and 30 minutes at one check per minute, then the log has the first failure in full, then two lines saying it is still failing, each with the number of failures so far and the time it started; when the check succeeds again, then one line says it works again, with the total number of failures and the time it started.
- **AC6** — Given a kept sign-in the service no longer accepts, when the component checks, then the log has one line with the component, the account and the cause.
- **AC7** — Given no network, when a component checks, then the log has one line with the component and the network error.
- **AC8** — Given an update install that fails (spec UPD AC6), then the log has one line with its cause.
- **AC9** — Given Notch stops unexpectedly, when it is started again and the log is opened, then the log shows the reason it stopped, before the new start.
- **AC10** — Given any of the events above, then the log contains no token, password, client secret or authorization code, and no subject, title, body, sender or attendee of a mail, an event or a merge request.
- **AC11** — Given a log about to grow beyond 1 MB, when a new line is written, then it starts a new log; the previous log is kept, an older one is removed, and the two together never exceed 2 MB.
- **AC12** — Given a debug build and a release build on the same computer, when each logs an event, then each event is only in the log of the build that logged it; the debug build also shows it in its console.
- **AC13** — Given every check succeeds, when Notch runs for a day, then the log holds only the start line.
- **AC14** — Given the release build at rest with the components of the P2 measurements enabled, then `scripts/measure.ps1 -IdleSeconds 120` is recorded next to `main`'s; the budgets themselves are reviewed in issue #46.
- **AC15** — Given the expanded and the collapsed island, then neither shows anything about the log.
- **AC16** — Given a failing check, when its cause changes, then the new cause is logged in full and counted from one.
- **AC17** — Given a debug build with GitHub issues enabled, when an issue moves from "Waiting" to "Reply expected" and a notification is shown for it, then the log and the console have one line for the move, with "GitHub issues", the account, the project, the reference and both columns, and one line for the notification, with the column, the project and the reference; neither line holds the issue's title.
- **AC18** — Given a release build, when an issue changes column or a notification is shown, then nothing is logged (AC13 holds).

## Impact on principles

- **P2**: a line is written only when an event happens; between two events, only the failures in progress are kept in memory (their cause, count and start time); no timer and no polling. At rest, nothing changes (AC14).
- **P6**: the user configures nothing; the log is opened from the menu, without looking for a file.

## Impact on existing specs

- **CMP**: the access menu has three entries, "Settings…", "Open log" and "Quit" (CMP AC2 is updated accordingly).
- **SKL**: in a debug build, the menu has a fourth entry, "Simulate new mail"; the debug build's log is kept apart from the release build's, as its settings are ("Debug builds kept apart").
- **OTK**, **OTC**, **GML**, **GCL**, **GLB**: what each shows on a failure is unchanged; each failure is also logged.
- **UPD**: what the user sees is unchanged; failed checks and installs are also logged.
- **ISS**: what the user sees is unchanged; in a debug build, its notifications and the issues changing column are also logged.
