# Update

The update replaces the application with its latest version, published on GitHub, without any action of the user or when the user asks for it. It relies on the [application](app.md), on the [installer](installer.md), on the [options](options.md), on the [panel](panel.md) and on the [design system](../../design-system/README.md).

## Decisions

A published version is a production version compiled by GitHub Actions for a release of the GitHub repository `willoucom/notch`. `<version>` is the version of the release: `<year>.<month>.<number>`, three integers without leading zero.

- **D1.** The version of the `notch` crate shall be `<version>` in a published version, and `0.1.0` in any other version of the application. Verification: Review.
- **D2.** The tag of a release shall be `v<version>`. Verification: Review.
- **D3.** A release shall contain two files: the installer, `notch-setup-<version>.exe`, and its checksum, `notch-setup-<version>.exe.sha256`. Verification: Review.
- **D4.** The checksum shall be a text that starts with the SHA-256 hash of the installer, in 64 hexadecimal digits, followed by a space. Verification: Review.
- **D5.** The update shall read the latest version in the tag of the address to which `https://github.com/willoucom/notch/releases/latest` redirects. Verification: Review.
- **D6.** The update shall download the files of a release from `https://github.com/willoucom/notch/releases/download/v<version>/`. Verification: Review.
- **D7.** The update shall write the downloaded installer in the folder `%TEMP%\Notch`. Verification: Review.
- **D8.** The update shall start the installer with the parameters `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART`. Verification: Review.

## Life cycle

A search starts when the update asks GitHub for the latest version. It is manual when F9 runs it, and automatic when F1 or F2 runs it.

- **C1.** While none, when the application starts, the update shall be Ready. Verification: T7.
- **C2.** While Ready, Up to date or Failed, when a search starts, the update shall be Searching. Verification: T8, T9, T14.
- **C3.** While Searching, when a manual search gives a latest version that is not more recent than the version of the application, the update shall be Up to date. Verification: T10, T14, T16.
- **C4.** While Searching, when F7 applies to a manual search, the update shall be Failed. Verification: L8, L9, L10, L11, L12, L13.
- **C5.** While Searching, when an automatic search gives a latest version that is not more recent than the version of the application, or when F7 applies to an automatic search, the update shall be Ready. Verification: T6, L4, L5, L6, L7.
- **C6.** While Up to date or Failed, when the panel becomes none, the update shall be Ready. Verification: T12, T15.
- **C7.** While Searching, when 10 seconds have passed since the update started the installer, the update shall be Ready. Verification: T17.

## Function

### Data received

| Data | Origin | Possible values |
| --- | --- | --- |
| Version of the application | The `notch` crate | `0.1.0`, or the version of a release |
| Latest version | GitHub, at each search | The version of the latest release, or none when GitHub does not answer or does not give a tag of the form of D2 |
| Installer, checksum | The release of the latest version | The content of the file, or none when it cannot be downloaded |

### Rules

- **F1.** While the application is a published version, when it starts, the update shall run a search. Verification: T1.
- **F2.** While the application is a published version, when 2 hours have passed since the last search, the update shall run a search. Verification: T2, T13.
- **F3.** While the application is not a published version, the update shall run no search. Verification: T3.
- **F4.** When a search gives a latest version more recent than the version of the application, the update shall download the installer and the checksum of the latest version. Verification: T1, T2, T4, T11, L1, L2, L3.
- **F5.** The update shall compare two versions by their year, then by their month, then by their number, as integers. Verification: L1, L2, L3.
- **F6.** When the SHA-256 hash of the downloaded installer is the one of the checksum, the update shall start the installer. Verification: T1, T2, T11.
- **F7.** If the search gives no latest version, a file cannot be downloaded, the hash of the installer is not the one of the checksum, or the installer cannot be written or started, then the update shall install nothing, without displaying any message other than the text of its button. Verification: L4, L5, L6, L7, L8, L9, L10, L11, L12, L13.
- **F8.** When the update writes the downloaded installer, the update shall delete every other file of the folder `%TEMP%\Notch`. Verification: T5.
- **F9.** When the user clicks the button of the update, the update shall run a search. Verification: T9, T10, T11, T14.

## Display

- **A1.** The update shall add to the options one group box of the design system, which contains one button, and whose title is `Version` followed by a space and the version of the application. Verification: T6, T7.
- **A2.** While Ready, the update shall display the button with the text `Check for updates`. Verification: T6, T7, T12, T15, T17.
- **A3.** While Searching, the update shall display the button with the text `Checking…`. Verification: T8, T9, T11.
- **A4.** While Up to date, the update shall display the button with the text `Up to date`. Verification: T10, T14, T16.
- **A5.** While Failed, the update shall display the button with the text `Update failed`. Verification: L8, L9, L10, L11, L12, L13.
- **A6.** While Searching, the update shall display the button disabled. Verification: T8, T9, T11.
- **A7.** While the application is not a published version, the update shall display the button disabled. Verification: T7.
- **A8.** While the application is a published version and the update is Ready, Up to date or Failed, the update shall display the button enabled. Verification: T6, T10, T17, L8.

## Tests

The test bench sets the data received, and stands in for GitHub, for the folder `%TEMP%\Notch` and for the start of the installer. The checksum is the one of the installer, unless stated otherwise. The group box and the button of the update are observed in the panel, displayed with its tab of the options selected, unless stated otherwise.

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T1 | F1, F4, F6 | Version of the application `2026.12.12`; latest version `2026.12.13` | Start the application | The installer of `2026.12.13` is started |
| T2 | F2, F4, F6 | Application started; version of the application `2026.12.12`; latest version given by the last search `2026.12.12`; the latest version is now `2026.12.13` | 2 hours pass since the last search | The installer of `2026.12.13` is started |
| T3 | F3 | Version of the application `0.1.0`; latest version `2026.12.13` | Start the application | GitHub receives no request; no installer is started |
| T4 | F4 | Version of the application `2026.12.12`; latest version `2026.12.12` | Start the application | No file is downloaded; no installer is started |
| T5 | F8 | Version of the application `2026.12.12`; latest version `2026.12.13`; the folder `%TEMP%\Notch` contains `notch-setup-2026.12.11.exe` and `notch-setup-2026.12.12.exe` | Start the application | The folder `%TEMP%\Notch` contains only `notch-setup-2026.12.13.exe` |
| T6 | C5, A1, A2, A8 | Version of the application `2026.12.12`; latest version `2026.12.12` | Start the application | The last group box of the options has the title `Version 2026.12.12` and contains one button, enabled, with the text `Check for updates` |
| T7 | C1, A1, A2, A7 | Version of the application `0.1.0` | Start the application | The last group box of the options has the title `Version 0.1.0` and contains one button, disabled, with the text `Check for updates` |
| T8 | C2, A3, A6 | Version of the application `2026.12.12`; GitHub has not answered yet | Start the application | The button of the update is disabled, with the text `Checking…` |
| T9 | C2, F9, A3, A6 | Application started; version of the application `2026.12.12`; update Ready; GitHub has not answered the next search yet | The user clicks the button of the update | GitHub receives one request of the latest version; the button is disabled, with the text `Checking…` |
| T10 | C3, F9, A4, A8 | Application started; version of the application `2026.12.12`; update Ready; latest version `2026.12.12` | The user clicks the button of the update | No installer is started; the button is enabled, with the text `Up to date` |
| T11 | F4, F6, F9, A3, A6 | Application started; version of the application `2026.12.12`; update Ready; latest version `2026.12.13` | The user clicks the button of the update | The installer of `2026.12.13` is started; the button is disabled, with the text `Checking…` |
| T12 | C6, A2 | Application started; version of the application `2026.12.12`; update Up to date | The pointer leaves the panel, then enters the island; the user clicks the tab of the options | The button of the update has the text `Check for updates` |
| T13 | F2 | Application started; version of the application `2026.12.12`; latest version `2026.12.12`; a manual search run 1 hour after the start of the application | 2 hours pass since the manual search | GitHub receives no request of the latest version before the end of the 2 hours, and one at their end |
| T14 | C2, C3, F9, A4 | Application started; version of the application `2026.12.12`; update Failed; latest version `2026.12.12` | The user clicks the button of the update | The button has the text `Up to date` |
| T15 | C6, A2 | Application started; version of the application `2026.12.12`; update Failed | The pointer leaves the panel, then enters the island; the user clicks the tab of the options | The button of the update has the text `Check for updates` |
| T16 | C3, A4 | Application started; version of the application `2026.12.12`; manual search that GitHub has not answered yet; panel none | GitHub gives the latest version `2026.12.12`; the pointer enters the island; the user clicks the tab of the options | The button of the update has the text `Up to date` |
| T17 | C7, A2, A8 | Application started; version of the application `2026.12.12`; installer of `2026.12.13` started by a manual search | 10 seconds pass since the start of the installer | The button of the update is enabled, with the text `Check for updates` |

## Edge cases

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| L1 | F4, F5 | Version of the application `2026.12.9`; latest version `2026.12.10` | Start the application | The installer of `2026.12.10` is started |
| L2 | F4, F5 | Version of the application `2026.12.10`; latest version `2027.1.0` | Start the application | The installer of `2027.1.0` is started |
| L3 | F4, F5 | Version of the application `2026.12.0`; latest version `2026.9.1` | Start the application | No file is downloaded; no installer is started |
| L4 | C5, F7 | Version of the application `2026.12.12`; GitHub does not answer | Start the application | No installer is started; no message is displayed; the button of the update has the text `Check for updates` |
| L5 | C5, F7 | Version of the application `2026.12.12`; latest version `2026.12.13`; the installer cannot be downloaded | Start the application | No installer is started; no message is displayed; the button of the update has the text `Check for updates` |
| L6 | C5, F7 | Version of the application `2026.12.12`; latest version `2026.12.13`; the checksum cannot be downloaded | Start the application | No installer is started; no message is displayed; the button of the update has the text `Check for updates` |
| L7 | C5, F7 | Version of the application `2026.12.12`; latest version `2026.12.13`; the checksum is the one of another file | Start the application | No installer is started; no message is displayed; the button of the update has the text `Check for updates` |
| L8 | F7, C4, A5, A8 | Application started; version of the application `2026.12.12`; update Ready; GitHub does not answer | The user clicks the button of the update | No installer is started; the button is enabled, with the text `Update failed` |
| L9 | F7, C4, A5 | Application started; version of the application `2026.12.12`; update Ready; latest version `2026.12.13`; the installer cannot be downloaded | The user clicks the button of the update | No installer is started; the button has the text `Update failed` |
| L10 | F7, C4, A5 | Application started; version of the application `2026.12.12`; update Ready; latest version `2026.12.13`; the checksum cannot be downloaded | The user clicks the button of the update | No installer is started; the button has the text `Update failed` |
| L11 | F7, C4, A5 | Application started; version of the application `2026.12.12`; update Ready; latest version `2026.12.13`; the checksum is the one of another file | The user clicks the button of the update | No installer is started; the button has the text `Update failed` |
| L12 | F7, C4, A5 | Application started; version of the application `2026.12.12`; update Ready; latest version `2026.12.13`; the installer cannot be written in the folder `%TEMP%\Notch` | The user clicks the button of the update | No installer is started; the button has the text `Update failed` |
| L13 | F7, C4, A5 | Application started; version of the application `2026.12.12`; update Ready; latest version `2026.12.13`; the installer cannot be started | The user clicks the button of the update | No installer is started; the button has the text `Update failed` |
