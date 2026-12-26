# Update

The update replaces the application with its latest version, published on GitHub, without any action of the user. It relies on the [application](app.md) and on the [installer](installer.md).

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

## Function

### Data received

| Data | Origin | Possible values |
| --- | --- | --- |
| Version of the application | The `notch` crate | `0.1.0`, or the version of a release |
| Latest version | GitHub, at each search | The version of the latest release, or none when GitHub does not answer or does not give a tag of the form of D2 |
| Installer, checksum | The release of the latest version | The content of the file, or none when it cannot be downloaded |

### Rules

A search asks GitHub for the latest version.

- **F1.** While the application is a published version, when it starts, the update shall run a search. Verification: T1.
- **F2.** While the application is a published version, when 2 hours have passed since the last search, the update shall run a search. Verification: T2.
- **F3.** While the application is not a published version, the update shall run no search. Verification: T3.
- **F4.** When a search gives a latest version more recent than the version of the application, the update shall download the installer and the checksum of the latest version. Verification: T1, T2, T4, L1, L2, L3.
- **F5.** The update shall compare two versions by their year, then by their month, then by their number, as integers. Verification: L1, L2, L3.
- **F6.** When the SHA-256 hash of the downloaded installer is the one of the checksum, the update shall start the installer. Verification: T1, T2.
- **F7.** If the search gives no latest version, a file cannot be downloaded or the hash of the installer is not the one of the checksum, then the update shall start no installer, without displaying any message. Verification: L4, L5, L6, L7.
- **F8.** When the update writes the downloaded installer, the update shall delete every other file of the folder `%TEMP%\Notch`. Verification: T5.

## Tests

The test bench sets the data received, and stands in for GitHub, for the folder `%TEMP%\Notch` and for the start of the installer. The checksum is the one of the installer, unless stated otherwise.

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T1 | F1, F4, F6 | Version of the application `2026.12.12`; latest version `2026.12.13` | Start the application | The installer of `2026.12.13` is started |
| T2 | F2, F4, F6 | Application started; version of the application `2026.12.12`; latest version given by the last search `2026.12.12`; the latest version is now `2026.12.13` | 2 hours pass since the last search | The installer of `2026.12.13` is started |
| T3 | F3 | Version of the application `0.1.0`; latest version `2026.12.13` | Start the application | GitHub receives no request; no installer is started |
| T4 | F4 | Version of the application `2026.12.12`; latest version `2026.12.12` | Start the application | No file is downloaded; no installer is started |
| T5 | F8 | Version of the application `2026.12.12`; latest version `2026.12.13`; the folder `%TEMP%\Notch` contains `notch-setup-2026.12.11.exe` and `notch-setup-2026.12.12.exe` | Start the application | The folder `%TEMP%\Notch` contains only `notch-setup-2026.12.13.exe` |

## Edge cases

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| L1 | F4, F5 | Version of the application `2026.12.9`; latest version `2026.12.10` | Start the application | The installer of `2026.12.10` is started |
| L2 | F4, F5 | Version of the application `2026.12.10`; latest version `2027.1.0` | Start the application | The installer of `2027.1.0` is started |
| L3 | F4, F5 | Version of the application `2026.12.0`; latest version `2026.9.1` | Start the application | No file is downloaded; no installer is started |
| L4 | F7 | Version of the application `2026.12.12`; GitHub does not answer | Start the application | No installer is started; no message is displayed |
| L5 | F7 | Version of the application `2026.12.12`; latest version `2026.12.13`; the installer cannot be downloaded | Start the application | No installer is started; no message is displayed |
| L6 | F7 | Version of the application `2026.12.12`; latest version `2026.12.13`; the checksum cannot be downloaded | Start the application | No installer is started; no message is displayed |
| L7 | F7 | Version of the application `2026.12.12`; latest version `2026.12.13`; the checksum is the one of another file | Start the application | No installer is started; no message is displayed |
