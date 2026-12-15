# Google components: application registration

Done **once, by the author of Notch**. Users never do any of this: they check "Gmail" or "Google Calendar" in the settings panel and accept Google's sign-in page in their browser.

The Gmail API and the Google Calendar API only serve applications registered with Google. Both components use the same registration. Notch is registered in a Google Cloud project of the author, as an application for any Google account ("External"). Its client ID and secret are then committed encrypted with SOPS (spec GML, design D6).

Google changes its console from time to time: the menu names below are those of Google's guides, linked in each step.

## 1. Project

[Create a Google Cloud project](https://developers.google.com/workspace/guides/create-project):

1. *Menu → IAM & Admin → Create a Project*.
2. Project name: `Notch`. The project ID cannot be changed afterwards. *Create*.

## 2. APIs

[Enable the APIs](https://developers.google.com/workspace/guides/enable-apis), in the `Notch` project:

1. *Menu → APIs & Services → Library*.
2. **Gmail API** → *Enable*.
3. **Google Calendar API** → *Enable*.

## 3. Google Auth platform

[Configure the OAuth consent](https://developers.google.com/workspace/guides/configure-oauth-consent):

1. *Menu → Google Auth platform → Branding*: app name `Notch`, user support email. *Next*.
2. *Audience*: user type **External**. *Next*.
3. *Contact Information*, then *Finish*: agree to the Google API Services User Data Policy. *Create*.
4. *Audience → Test users → Add users*: the Google accounts that test Notch (a personal Gmail account and a Google Workspace account). *Save*.
5. *Data Access → Add or Remove Scopes*, then *Save*:
   - `https://www.googleapis.com/auth/gmail.metadata` (spec GML, design D1);
   - `https://www.googleapis.com/auth/calendar.events.owned.readonly`, `openid` and `email` (spec GCL, design D1 and D2). The console lists `email` as `.../auth/userinfo.email`, and sorts the scopes as non-sensitive (`openid`, `userinfo.email`), sensitive (`calendar.events.owned.readonly`) and restricted (`gmail.metadata`).

The consent screen cannot be removed once configured.

Until Google has verified Notch for these scopes, Google shows an "unverified app" warning, caps the number of users and makes the sign-in expire after 7 days (spec GML, "Impact on principles"). The verification is a separate step (issue #26).

## 4. Desktop client

[Create the OAuth client](https://developers.google.com/workspace/guides/create-credentials), section "Desktop app":

1. *Menu → Google Auth platform → Clients → Create Client*.
2. Application type: **Desktop app**. Name: `Notch`. *Create*.
3. Download the client's JSON file: it holds the client ID (`client_id`) and the client secret (`client_secret`).

No redirect URI to register: Notch receives the sign-in on `http://127.0.0.1` on a port chosen at each sign-in (spec GML, design "Sign-in").

## 5. Encrypted client ID and secret

Google requires the client secret even for a desktop application, and GitHub refuses a push that holds it in clear. Both values live in `secrets/google.enc.env`, encrypted by [SOPS](https://getsops.io/) for an age key reserved for Notch. `build.rs` decrypts them at each build (`docs/installation.md`, section 3).

### Key

Install age (`winget install --id FiloSottile.age`) and SOPS (section 3 of `docs/installation.md`), then create the key where SOPS looks for it on Windows:

```powershell
New-Item -ItemType Directory -Force "$env:APPDATA\sops\age"
age-keygen -o "$env:APPDATA\sops\age\keys.txt"
```

`age-keygen` prints the public key (`age1pq1…`): set it as the `age` recipient in `.sops.yaml`. Keep a copy of `keys.txt` out of the repository: without it, the values can no longer be decrypted, only encrypted again.

### Values

Write the two values in a file outside the repository, one per line:

```text
NOTCH_GOOGLE_CLIENT_ID=<client_id>
NOTCH_GOOGLE_CLIENT_SECRET=<client_secret>
```

From the repository root, encrypt it with the rule of `.sops.yaml`, then delete the file in clear:

```powershell
sops encrypt --filename-override secrets/google.enc.env --output secrets/google.enc.env <file>
```

Commit `secrets/google.enc.env`. To change a value later: `sops edit secrets/google.enc.env`.

### Continuous integration

The `build` job decrypts with the GitHub secret `SOPS_AGE_KEY` (spec REL). Set it to the key's `AGE-SECRET-KEY-…` line:

```powershell
gh secret set SOPS_AGE_KEY --repo willoucom/notch --body (Select-String '^AGE-SECRET-KEY' "$env:APPDATA\sops\age\keys.txt").Line
```

Pass the key with `--body`: the same line piped to `gh secret set` from Windows PowerShell gave a secret the CI could not decrypt with.

## 6. Check

With a test user's account:

```powershell
cd app
cargo run --example gmail_probe
```

The browser opens Google's sign-in page; once accepted, the probe keeps the sign-in, refreshes it, calls the Gmail API and opens the newest unread message in Gmail on the web. It prints neither a token nor any message content, and ends with `All checks passed.` The next runs start from the kept sign-ins, one generic credential `NotchDev/Gmail/<address>` per account in the Windows Credential Manager (the probe is a debug build, spec SKL "Debug builds kept apart"), and check every account. `cargo run --example gmail_probe add` signs in one more account first.

```powershell
cargo run --example google_calendar_probe
```

The same for Google Calendar: the probe reads the account's address from the sign-in, lists the events of the next 7 days of the primary calendar (their type, status, time zone and link shape, no title or location) and opens the first timed event in Google Calendar on the web, in its own account. Its kept sign-ins are the generic credentials `NotchDev/GoogleCalendar/<address>`. `cargo run --example google_calendar_probe add` signs in one more account first.
