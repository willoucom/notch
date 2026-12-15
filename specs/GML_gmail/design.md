# GML — Gmail component: design

## Decisions

- **D1 — Scope**: `https://www.googleapis.com/auth/gmail.metadata`, the narrowest scope that reads headers: labels and headers, not the message body (<https://developers.google.com/workspace/gmail/api/auth/scopes>). It forbids the `q` search parameter of `messages.list`; the `labelIds` filter is enough (<https://developers.google.com/workspace/gmail/api/reference/rest/v1/users.messages/list>).
- **D2 — Kept sign-in**: one per account. The refresh token is encrypted with `CryptProtectData`, whose protection is documented ("only a user with the same logon credential as the user who encrypted the data can decrypt the data", <https://learn.microsoft.com/en-us/windows/win32/api/dpapi/nf-dpapi-cryptprotectdata>), then stored as a generic credential of the Windows Credential Manager (`CredWriteW`, `CRED_PERSIST_LOCAL_MACHINE`), where the user can see and delete it. Microsoft only says a generic credential is "stored securely" (<https://learn.microsoft.com/en-us/windows/win32/api/wincred/ns-wincred-credentialw>), hence the encryption first. A refresh token is at most 512 bytes (<https://developers.google.com/identity/protocols/oauth2>, "Token size"); a credential blob at most 2,560 bytes (`CRED_MAX_CREDENTIAL_BLOB_SIZE`). The encryption overhead is not documented: T1 measures the encrypted size.
- **D3 — Own thread**: a `google` worker thread with the same structure as the `microsoft365` one, and its own WinHTTP client. WAM and Graph on one side, the loopback flow and the Gmail API on the other share almost nothing; OTK and OTC are left untouched.
- **D4 — Icon**: "MailFill" (U+E8A8), the filled envelope, next to the outline "Mail" (U+E715) of Outlook 365; both exist in "Segoe Fluent Icons" and "Segoe MDL2 Assets" (<https://learn.microsoft.com/en-us/windows/apps/design/style/segoe-fluent-icons-font>).
- **D5 — Order**: Gmail comes right after Outlook 365 in `REGISTRY`, so the two mail components are next to each other in the settings panel, in the island and in the lists.
- **D6 — Client ID and secret, encrypted with SOPS**: Google's token endpoint answers `invalid_request: client_secret is missing.` without the secret (measured in T1), although its guide marks it "Optional". Google does not treat it as confidential for a desktop application ("In this context, the client secret is obviously not treated as a secret", <https://developers.google.com/identity/protocols/oauth2>; "Desktop apps are public clients and cannot keep secrets confidential", <https://developers.google.com/identity/protocols/oauth2/native-app>), but GitHub's push protection rejects a commit that holds the client ID or the secret ("Google OAuth Client ID", "Google OAuth Client Secret"). Both are therefore kept encrypted in the repository with SOPS (<https://getsops.io/docs/>) and given to the compiler at build time (section "Client ID and secret"). They still end up in `notch.exe`, readable by anyone who has it: SOPS keeps them out of the repository and its history only.
- **D7 — Several accounts**: the list of accounts is the list of kept sign-ins (`CredEnumerateW` on the `Notch/Gmail/` prefix), with no second copy in `settings.ini` that could disagree with it. One worker thread checks every account in turn; one round of checks posts one update holding every account, so that the mailbox detects new mail across accounts at once (MBX "Several accounts").

## Risks checked first (task T1)

Not settled by any official source; checked with `app/examples/gmail_probe.rs` and the author's test accounts before any other task. If one fails, implementation stops and the design comes back for a decision.

- **Client secret**: Google marks it "Optional" in the token requests of a desktop app (<https://developers.google.com/identity/protocols/oauth2/native-app>). The probe exchanges a code without it. Google requires it: decision D6.
- **Firewall**: the probe listens on `127.0.0.1` on a port chosen by Windows; no Windows Defender Firewall prompt may appear (P6).
- **Message link**: Google documents no URL that opens a message in Gmail on the web. The probe opens a candidate, `https://mail.google.com/mail/?authuser=<email>#all/<message id>`, for a personal and a Workspace account. The link then moved to `#inbox/<message id>`, so that the message opens in the Inbox view rather than in All Mail; checked by hand with both accounts.
- **Received time**: the documentation of `format=metadata` lists the id, the labels and the headers, not `internalDate` (<https://developers.google.com/workspace/gmail/api/reference/rest/v1/Format>). The probe checks whether `internalDate` is returned; otherwise the `Date` header is used.
- **Blocked application**: whether `admin_policy_enforced` reaches the loopback redirect as `error=…` or only shows on Google's page.
- **Encrypted size**: size of the `CryptProtectData` output for a refresh token, against the 2,560-byte limit.

## Modules

| File | Role |
| --- | --- |
| `app/src/google/mod.rs` | Google access for the Gmail component; self-contained (no `crate::` import), so that `app/examples/gmail_probe.rs` compiles it. `open_link`: opens a `https://mail.google.com/` link only. |
| `app/src/google/auth.rs` | Loopback sign-in, code exchange, token refresh. |
| `app/src/google/store.rs` | Kept sign-ins, one per account: `CryptProtectData` / `CryptUnprotectData`, `CredWriteW` / `CredEnumerateW` / `CredDeleteW`. |
| `app/src/google/http.rs` | WinHTTP client for `oauth2.googleapis.com` and `gmail.googleapis.com`, one session kept by the worker. |
| `app/src/google/worker.rs` | `google` worker thread: every account's tokens and checks. |
| `app/src/components/gmail/mod.rs` | `Gmail` component: a `Mailbox` (spec MBX) with its labels (`Labels::open` is `google::open_link`), fed by the worker; its accounts for the settings panel (CMP AC17 to AC19). Its new mail notifications go through spec NTF, as those of every mailbox. |
| `app/src/components/gmail/inbox.rs` | Gmail requests and their parsing. |
| `app/src/components/mod.rs` | `REGISTRY` entry after `outlook365`; `Component::on_disable`; the account methods of spec CMP. |
| `app/src/main.rs` | `mod google`. |
| `app/examples/gmail_probe.rs` | T1 checks. |
| `docs/maintainer/gmail-registration.md` | Registration with Google, done once by the author. |

## Client ID and secret (D6)

- `secrets/google.enc.env`: `NOTCH_GOOGLE_CLIENT_ID` and `NOTCH_GOOGLE_CLIENT_SECRET`, encrypted by SOPS for one age recipient, a post-quantum key made for Notch only, so that the GitHub secret can decrypt nothing else of the author's. `.sops.yaml` at the root holds the creation rule (`path_regex` on `secrets/`, the `age` public key), so that `sops encrypt` and `sops edit` need no option (<https://getsops.io/docs/usage/identities/config-file/>).
- The age private key is held by the author only: in `%AppData%\sops\age\keys.txt`, where SOPS looks by default on Windows, and in the GitHub secret `SOPS_AGE_KEY`, an environment variable SOPS reads (<https://getsops.io/docs/usage/identities/age/>).
- `.gitattributes` marks `secrets/*.enc.env` as `-text`: SOPS fails to decrypt the file with CRLF line endings (task T7), and Git on a Windows checkout may convert them.
- `build.rs` runs `sops decrypt --input-type dotenv --output-type dotenv ../secrets/google.enc.env` and passes both values to rustc with `cargo:rustc-env`; `auth.rs` reads them with `option_env!`. Without `sops` on the `PATH`, without the key, or when decryption fails, the build goes on with empty values and `build.rs` prints a `cargo:warning`: clippy and the tests pass, only the Gmail sign-in fails (Google refuses an unknown client). `cargo:rerun-if-changed=../secrets/google.enc.env` and `cargo:rerun-if-env-changed` on `SOPS_AGE_KEY` and `SOPS_AGE_KEY_FILE`.
- The values never appear in the build output: `cargo:rustc-env` lines are not printed without `-vv`, and `build.rs` prints neither value in its warning.
- The probe (`app/examples/gmail_probe.rs`) compiles `app/src/google` with the same values.
- New build tool, optional: SOPS (v3.13.3, <https://github.com/getsops/sops/releases>). age (v1.4.0, <https://github.com/FiloSottile/age/releases>) only generates the author's key, once. No crate.
- Checked first (task T7): SOPS v3.13.3 accepts a post-quantum key made by `age-keygen` v1.4.0, although SOPS documents "age X25519 identities"; the decrypt command above prints the dotenv file to standard output.

## Sign-in (`auth.rs`)

- Authorization endpoint `https://accounts.google.com/o/oauth2/v2/auth`, token endpoint `https://oauth2.googleapis.com/token`, `response_type=code`, PKCE `S256`, a random `state` (<https://developers.google.com/identity/protocols/oauth2/native-app>).
- PKCE verifier: 32 random bytes (`BCryptGenRandom`), base64url; challenge: SHA-256 (`BCryptHash`), base64url. No crate.
- Redirect: a `std::net::TcpListener` (Winsock underneath, no `unsafe` code) bound to `127.0.0.1` port 0, the port read back with `local_addr`; `redirect_uri=http://127.0.0.1:<port>`. The HTTP Server API is not used: registering a URL needs a reservation made by an administrator (<https://learn.microsoft.com/en-us/windows/win32/http/namespace-reservations-registrations-and-routing>).
- The authorization URL opens in the default browser (`ShellExecuteW`). The listener runs on a short-lived thread, accepts one request whose `state` matches, answers a small HTML page saying the user can close it and go back to Notch (spec "Account and access"), and closes. It gives up after 5 minutes.
- Then the code is exchanged for an access token and a refresh token (always returned to installed apps, same page), with the client secret (D6). `GET /profile` gives the account's address; the refresh token goes to `store.rs` under that address, the access token stays in worker memory until it expires (`expires_in`).
- Signing in again an account in error passes its address as `login_hint`, so that Google's page offers that account (<https://developers.google.com/identity/protocols/oauth2/native-app>, step 2).
- A sign-in blocks until the browser comes back: it runs on its own short-lived thread with its own `http::Client`, so the worker keeps checking the other accounts meanwhile. It hands its result (address, tokens, or the error) to the worker, which alone writes the kept sign-ins. Several sign-ins may wait at the same time, each on its own port; a result that arrives after the component was disabled finds no worker and is dropped.
- `error=access_denied` (the user declined) → nothing changes for the accounts already signed in; with none, `NeedsSignIn`. `invalid_grant` on refresh (expired or revoked) → that account's kept sign-in is kept, the account shows `NeedsSignIn` (MBX AC21) until it signs in again. `admin_policy_enforced` → `AdminApproval` (T1 checks where it arrives).
- When the component is restored at launch (`Host::by_user` false) without a kept sign-in, it shows `NeedsSignIn` and opens no page, as OTK does with its dialog. Enabled by the user with no kept sign-in, it starts a sign-in (spec AC1).

## Kept sign-ins (`store.rs`)

- One generic credential per account: target name `Notch/Gmail/<address>`, `CRED_TYPE_GENERIC`, `CRED_PERSIST_LOCAL_MACHINE`; blob: the `CryptProtectData` output of the refresh token. Signing in an account already kept overwrites its credential (`CredWriteW` on the same target): it is listed once (spec AC19).
- `load_all`: `CredEnumerateW` with the filter `Notch/Gmail/*` (<https://learn.microsoft.com/en-us/windows/win32/api/wincred/nf-wincred-credenumeratew>), sorted by address, so that the order of the accounts does not change from one launch to the next.
- `delete(address)` on "Remove" (CMP AC19); `delete_all` when the component is disabled (spec "Disabled"). Quitting Notch keeps them. Components are also dropped when Notch quits, so the deletion cannot sit in `Drop`: new `Component::on_disable(&mut self)`, default empty, called by `Components::set_enabled(index, false, …)` just before the drop, next to `Notifications::drop_sender` (spec NTF). `Gmail::on_disable` deletes every credential itself, on the UI thread (a few local Credential Manager calls), then asks the worker to do it again and stop: a worker still in a round of checks only reads `Forget` after it, and enabling the component again meanwhile would otherwise load the old accounts (spec AC16). The worker's own deletion covers a refresh token it saved during that round.

## Worker thread (`worker.rs`)

- Same structure as `microsoft365::worker`: started with the component, stopped when it is dropped, `recv_timeout(60 s)` between rounds of checks, `CheckNow` on creation, on `SystemEvent::Resumed` and when the internet connection comes back (`NetworkInformation::NetworkStatusChanged`).
- Holds one `Account { address, refresh, access, expiry }` per kept sign-in, loaded at start.
- Commands: `CheckNow`; `AddAccount` ("Add account", or a click on the sign-in text with no account); `SignIn(address)` (a click on an account's sign-in text); `Remove(address)`; `Forget` (disable); `SignedIn(result)` from a sign-in thread.
- One round checks every account in turn and posts one `Round { accounts: Vec<(address, Result<Inbox, Problem>)>, signed_in: Option<address> }`; with no account, one entry with an empty address and the sign-in text, or the approval text after a sign-in blocked by the organization. `signed_in` names the account that has just signed in, so that its messages already there do not notify (MBX AC8). `Problem` is the worker's own enum, so that `google` imports nothing from `components`; `Gmail` maps it to `mailbox::Problem`.
- The worker posts `Accounts(Vec<address>)` for the settings panel when it starts and at every change of the account list (sign-in of an account, `Remove`), then starts a round.
- The Gmail requests are a `fetch` function given to the worker (`inbox::fetch`), which receives the account's previous result, as `microsoft365::worker` receives its jobs' `fetch`.

## Gmail requests (`inbox.rs`)

All on `https://gmail.googleapis.com/gmail/v1/users/me` (<https://developers.google.com/workspace/gmail/api/reference/rest>):

- `GET /labels/INBOX` → `messagesUnread`, "The number of unread messages with the label" (<https://developers.google.com/workspace/gmail/api/reference/rest/v1/users.labels>).
- `GET /messages?labelIds=INBOX&labelIds=UNREAD&maxResults=5` → ids, newest first (<https://developers.google.com/workspace/gmail/api/guides/list-messages>).
- `GET /messages/{id}?format=metadata&metadataHeaders=From&metadataHeaders=Subject`, only for ids not known from the previous check: a regular check costs two light requests. The received time is `internalDate`, milliseconds since 1970 (returned with `format=metadata`: checked in T1).
- `GET /profile` → `emailAddress`, once per sign-in, for the account in the message link: `google::message_link`.
- Sender: the display name of `From`, or its address when it has none. JSON read with `Windows.Data.Json`, as Graph.
- HTTP 401 → one token refresh, then `NeedsSignIn`; 403 rate limit, 429, 5xx → `Unavailable`.

## Settings

- `gmail=0|1` and `gmail.notify=0|1` (default 1). Disabled on first launch (CMP AC9).

## System APIs

- WinHTTP, `Windows.Data.Json`, `NetworkInformation` (as OTK).
- Loopback listener: `std::net::TcpListener` and `TcpStream` of the Rust standard library, only during a sign-in.
- `BCryptGenRandom`, `BCryptHash`; `CryptProtectData`, `CryptUnprotectData`, `LocalFree`; `CredWriteW`, `CredEnumerateW`, `CredDeleteW`, `CredFree`; `ShellExecuteW`.

## Budget impact

- At rest: one sleeping thread, one WinHTTP session, one access token per account, five text layouts (spec MBX). No listener outside a sign-in.
- Per round: two HTTPS requests of a few KB per account, plus one per new message.
- Disabled: nothing (spec AC15).
- No new crate. New `windows` features: `Win32_Security_Credentials`, `Win32_Security_Cryptography`. New optional build tool: SOPS (D6).

## Registration (`docs/maintainer/gmail-registration.md`)

Done once by the author, in the Google Cloud console (<https://developers.google.com/workspace/guides/create-project>, <https://developers.google.com/workspace/guides/enable-apis>, <https://developers.google.com/workspace/guides/configure-oauth-consent>, <https://developers.google.com/workspace/guides/create-credentials>): create a project, enable the Gmail API, configure the Google Auth platform (Branding, Audience **External** with the test users, Data Access with `gmail.metadata`), create a client of type **Desktop app**; then generate the age key, encrypt the client ID and secret into `secrets/google.enc.env` and store the key in the GitHub secret `SOPS_AGE_KEY` (D6). Google's verification of Notch is tracked apart (issue #26).
