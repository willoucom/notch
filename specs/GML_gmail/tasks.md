# GML — Gmail component: tasks

- [x] T1 — `docs/maintainer/gmail-registration.md`; `app/src/google/mod.rs`, `auth.rs`, `store.rs` (one kept sign-in per account, `CredEnumerateW`), `http.rs`; `app/examples/gmail_probe.rs`. With the author's registration and test accounts, check every point of the design's "Risks checked first" and record the results below; stop and come back to the design if one fails. (AC1, AC3, AC4, AC7)
- [x] T2 — `app/src/google/worker.rs`: one round over every account every 60 s, on creation, on resume and when the network comes back; sign-in threads, `AddAccount`, `SignIn(address)`, `Remove`, `Forget`; `Round` and `Accounts` updates. (AC8, AC10, AC11, AC12, AC15, AC18, AC19, AC21)
- [x] T3 — `app/src/components/gmail/`: `inbox.rs` requests and parsing, `Gmail` component with its `Mailbox` and labels, its accounts for the settings panel; `REGISTRY` entry after `outlook365`; settings keys `gmail` and `gmail.notify`; unit tests of the parsing. Needs MBX T6 and CMP T12. (AC2, AC5, AC6, AC7, AC9, AC13, AC17, AC20)
- [x] T4 — `Component::on_disable`, called by `Components::set_enabled` before the drop; `Gmail` deletes every kept sign-in there, not when Notch quits. (AC16)
- [x] T5 — Build in debug and release, `cargo clippy --all-targets -- -D warnings`, `cargo test`, fix findings.
- [x] T6 — Check AC1 to AC21 with a personal Gmail account and a Google Workspace account; `scripts/measure.ps1 -IdleSeconds 120` on a release build with Gmail enabled and both accounts signed in; record the results below.
- [x] T7 — Check first, with SOPS v3.13.3 and age v1.4.0: a key made by `age-keygen` is accepted by SOPS; the command that decrypts a dotenv file to standard output. Record the results below; stop and come back to the design if one fails. (D6)
- [x] T8 — With the author: age key, `.sops.yaml`, `secrets/google.enc.env`, `.gitattributes`; `build.rs` decrypts it into `cargo:rustc-env`, empty values and a warning without SOPS or key; `auth.rs` reads `option_env!`. No commit of the branch holds the client ID or secret in clear: the local commit is rewritten. (D6, AC1)
- [x] T9 — `docs/installation.md`: SOPS, optional, and the key for a build that signs in to Gmail; `docs/maintainer/gmail-registration.md`: key, encryption, GitHub secret `SOPS_AGE_KEY`. (D6)
- [x] T10 — Check: a build without the key warns and passes clippy and the tests; with the key, `gmail_probe` signs in; GitHub accepts the push; the CI run of the pull request decrypts with `SOPS_AGE_KEY`. Record the results below. Needs REL T10. (D6, AC1)

## Verification results

`cargo run --example gmail_probe`, then `gmail_probe add`, with a personal Gmail account and a Google Workspace account (test users):

| Risk | Observed | Result |
| --- | --- | --- |
| Client secret | Without it, the code exchange answers `HTTP 400 invalid_request: client_secret is missing.` | Required: design D6 |
| Firewall | No Windows Defender Firewall prompt during the sign-in | OK |
| Unverified application | Google shows its "unverified app" warning, then the consent, for both accounts | As expected (spec, "Impact on principles") |
| Message link | `https://mail.google.com/mail/?authuser=<address>#all/<message id>` opens the newest unread message, in its own account, for both accounts | OK |
| Blocked application | Not checked: no Google Workspace organization that blocks Notch is available (author's decision) | Not checked |
| Received time | `internalDate` returned by `format=metadata`, with the `From`, `Subject` and `Date` headers | OK |
| Order | `messages.list` returns the newest first | OK |
| Encrypted size | 342 bytes, limit 2,560 | OK |
| Kept sign-in | Read back, then refreshed at the next run without the browser | OK |
| Several accounts | Two kept sign-ins, one per account, each refreshed and checked | OK |

`cargo clippy --all-targets -- -D warnings` (debug and release): no finding; `cargo test`: 33 passed.

Debug build, checked by hand by the author with a personal Gmail account and a Google Workspace account, Outlook 365 disabled:

| Criterion | Result |
| --- | --- |
| AC1, AC2 | OK: checking "Gmail" opens Google's page once; after accepting, the icon and the counter show |
| AC3 | OK: both accounts |
| AC4 | Not checked: no Google Workspace organization that blocks Notch is available (author's decision) |
| AC5 | OK: Gmail without the Outlook 365 components |
| AC6, AC7 | OK |
| AC8 | OK: a message read in Gmail lowers the counter |
| AC9 | OK: a message marked unread notifies |
| AC10, AC21 | OK: access withdrawn in one Google account |
| AC11, AC12 | OK: network cut and back, sleep and resume |
| AC13 | Not checked by hand: no Microsoft 365 account on the test computer; both components use the same `Mailbox` (unit test `mailboxes_share_one_layout`) |
| AC16 to AC20 | OK by hand; AC19 also by the unit test `google::worker::tests::account_signed_in_again_is_listed_once` |

Release build, `scripts/measure.ps1 -IdleSeconds 120`, Gmail enabled with both accounts signed in (AC14):

| Measure | Value | Budget | Result |
| --- | --- | --- | --- |
| CPU at rest (120 s, periodic check) | 0.01 % | < 0.1 % | OK |
| Private memory at rest | 8.07 MB | < 10 MB | OK |
| Private working set at rest | 5.72 MB | < 8 MB | OK |
| CPU expanding and collapsing every 700 ms (median of 0, 0, 0.16) | 0 % | < 2 % | OK |

AC4 applies with no account signed in only: the spec was aligned with the design, read in the code (`google/worker.rs`, `SignedIn(Err)`).

AC16: the kept sign-ins are now deleted by `Gmail::on_disable` itself, so that enabling Gmail again during a round of checks finds none; read in the code, not checked by hand again.

AC15: release build started with `gmail=0`, then with `gmail=1` and the same kept sign-ins; established TCP connections of the process after 15 s (`Get-NetTCPConnection`): 0, then 2. OK.

T7, SOPS 3.13.3 on Windows, a throwaway key made by `age-keygen` 1.4.0 (a post-quantum `age1pq1…` key) and a two-line dotenv file:

| Check | Observed | Result |
| --- | --- | --- |
| Encryption to the key | `sops encrypt --age <public key> --input-type dotenv --output-type dotenv --output <file>`; the variable names stay in clear, the values are encrypted | OK |
| Decryption to standard output | `sops decrypt --input-type dotenv --output-type dotenv <file>` prints the two lines, exit code 0, with the key in `SOPS_AGE_KEY_FILE` and with the key in `SOPS_AGE_KEY` | OK |
| Without the key | `Failed to get the data key required to decrypt the SOPS file.`, exit code 128 | OK: `build.rs` falls back to empty values |
| Line endings | The same file with CRLF line endings fails to decrypt (`parsing time "…\x0d": extra text`) | The encrypted file must keep LF line endings in every checkout |

T10, debug builds on the author's computer:

| Check | Observed | Result |
| --- | --- | --- |
| With the key | No warning; the client ID is in `notch.exe`; clippy: no finding; `cargo test`: 33 passed | OK |
| Without the key (`APPDATA` and `SOPS_AGE_KEY_FILE` pointing elsewhere) | Warning `Gmail sign-in disabled in this build: sops could not decrypt secrets/google.enc.env`; the client ID is not in `notch.exe`; clippy: no finding; `cargo test`: 33 passed | OK |
| Without SOPS on the `PATH` | Warning `Gmail sign-in disabled in this build: sops was not found` | OK |
| `gmail_probe` with the key | Both kept sign-ins refreshed, `All checks passed.` | OK |
| Push | GitHub accepted the branch: no push protection block | OK |
| CI of the pull request | With `SOPS_AGE_KEY` set by `gh secret set --body`, no `build.rs` warning, and the client ID is in the uploaded `notch-<version>.exe`. The first run, with the key piped to `gh secret set` from Windows PowerShell, could not decrypt (`docs/maintainer/gmail-registration.md` now uses `--body`) | OK |

Message link moved to `#inbox`, debug build, checked by hand by the author with a personal Gmail account and a Google Workspace account:

| Criterion | Observed | Result |
| --- | --- | --- |
| AC7 | `https://mail.google.com/mail/?authuser=<address>#inbox/<message id>` opens the clicked message in the Inbox view, in its own account, for both accounts | OK |
