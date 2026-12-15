# OTK — Outlook 365 component: tasks

- [x] T1 — `auth.rs` (WAM silent + interactive, `organizations` authority, `CLIENT_ID` constant) and `graph.rs` (WinHTTP `$batch`, JSON parsing), checked end to end with `app/examples/outlook365_probe.rs` on the author's machine (design risk; AC1)
- [x] T2 — One-time registration procedure for the author in `docs/maintainer/outlook365-registration.md`; Application ID set in `CLIENT_ID` (AC1, AC1b)
- [x] T3 — Framework: layout regions, body height, row slots, click / hover routing, component messages, `Response` with peek, options (AC5, AC6, AC8)
- [x] T4 — Store and settings panel: component options (AC11)
- [x] T5 — Worker thread: 60 s loop, `CheckNow` on create / resume / network return, stop on drop (AC7, AC12, AC13, AC15)
- [x] T6 — `Outlook365` component: states, collapsed indicator, expanded list, link opening (AC2, AC3, AC4, AC5, AC6)
- [x] T7 — New message detection and notification peek (AC8, AC9, AC10, AC11)
- [x] T8 — Error states: sign-in needed, administrator approval required, offline, service error (AC1c, AC12)
- [x] T9 — Update specs SKL and CMP (variable expanded height, component options)
- [x] T10 — Check AC1 to AC13 (with AC1b, AC1c) by hand
- [x] T11 — Measure AC14 (`measure.ps1 -IdleSeconds 120`) and AC15, record the results below
- [x] T12 — `secrets/microsoft.enc.env`, decrypted by `build.rs` with its own warning; `auth.rs` reads `CLIENT_ID` with `option_env!`; registration and installation docs, `app/examples/outlook365_probe.rs`. Check a build with and without the key; record the results below (D2; AC1, AC1b)

## Verification results

`app/examples/outlook365_probe.rs`, Notch registered in the author's personal directory (multitenant), work account of another organization (the author's employer):

| Step | Result |
| --- | --- |
| Silent sign-in, first run | sign-in required → Windows dialog opened from an unpackaged process (MTA thread) |
| Interactive sign-in and consent (for the account only) | OK, token obtained |
| Graph `$batch` (counter + 5 latest unread) | OK, counter and 5 messages parsed; links on `outlook.office365.com` |
| Second silent sign-in | OK |

The design risk (WAM from an unpackaged Win32 process) is cleared.

### Manual checks (T10)

Release build, by the author: enabling from the settings panel, sign-in dialog, counter, list, row opening in Outlook on the web and new mail notification work as specified.

Per criterion (the display moved to spec MBX afterwards, whose unit tests cover its logic, MBX AC15):

| AC | Covered by |
| --- | --- |
| AC1, AC1b | Probe above (dialog once, then silent; no setup); manual check (T10) |
| AC1c | Read in the code: `AADSTS65001` / `AADSTS90094` map to `AdminApproval` (`microsoft365/auth.rs`); no organization requiring approval available |
| AC2 | Manual check (T10); unit test `components::outlook365::inbox::tests::parses_counter_and_messages` |
| AC3 | Unit test `components::mailbox::tests::counter_caps_at_99` |
| AC4 | Unit test `components::mailbox::tests::no_unread_mail` |
| AC5 | Manual check (T10); unit tests `components::outlook365::inbox::tests::parses_counter_and_messages`, `keeps_five_messages` |
| AC6 | Manual check (T10); `microsoft365::tests::only_outlook_web_links_open` |
| AC7 | Read in the code: 60 s period (`outlook365/mod.rs`) |
| AC8, AC9 | Manual check (T10); unit tests `components::mailbox::tests::new_mail_sends_one_notification`, `detects_new_messages` |
| AC10 | Unit test `components::mailbox::tests::no_notification_at_start` |
| AC11 | Unit tests `components::mailbox::tests::no_notification_when_turned_off`, `settings::store::tests::states_survive_a_restart` |
| AC12 | Unit test `components::mailbox::tests::network_cut_keeps_last_state`; the check when the network comes back is read in the code (`microsoft365/worker.rs`) |
| AC13 | Read in the code: `CheckNow` on resume and when the network comes back |
| AC14, AC15 | Measured below |

Throttling: the `Retry-After` of a throttled sub-response inside the `$batch` is now honored (design "Graph request"), unit test `components::outlook365::inbox::tests::maps_failed_responses`.

### Budgets (T11)

Release build, Outlook 365 and clock enabled, `scripts/measure.ps1 -IdleSeconds 120` (the script now applies the periodic-check budget from 120 s):

| Measure | Value | Budget | Result |
| --- | --- | --- | --- |
| CPU at rest (120 s, periodic check) | 0 % | < 0.1 % | OK |
| Private memory at rest | 8.16 MB | < 10 MB | OK |
| Private working set at rest | 5.99 MB | < 8 MB | OK |
| CPU during animations | 0.88 % | < 2 % | OK |

AC15, 8 s after launch:

| Settings | TCP connections | Private memory | Threads |
| --- | --- | --- | --- |
| Outlook 365 enabled | 2 | 8.39 MB | 13 |
| Outlook 365 disabled (clock enabled) | 0 | 5.67 MB | 7 |
| Every component disabled | 0 | 4.85 MB | 8 |

Every component disabled: 4.85 MB, against 4.89 MB for the build without components measured for CMP AC10: CMP AC10 holds.

### Encrypted application ID (T12)

| Build | Result |
| --- | --- |
| Release, with the key | No `build.rs` warning; the client ID is in `notch.exe`; clippy (`--all-targets`): no finding; `cargo test`: all passed |
| Release, without the key (`APPDATA` and `SOPS_AGE_KEY_FILE` pointing elsewhere) | Warning `Outlook 365 sign-in disabled in this build: sops could not decrypt secrets/microsoft.enc.env`, next to the Gmail and GitLab.com ones; the client ID is not in `notch.exe` |
