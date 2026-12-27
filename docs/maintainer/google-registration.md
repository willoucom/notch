# Registration of the application with Google

The Gmail API and the Google Calendar API only answer applications registered with Google. The maintainer registers Notch once, in a Google Cloud project; the users only accept the sign-in page of Google in their browser.

The registration gives an OAuth client, whose identifier and secret are kept encrypted in `secrets/google.enc.env`.

## 1. Project

[Create a Google Cloud project](https://developers.google.com/workspace/guides/create-project):

1. Open **Menu > IAM & Admin > Create a Project**.
2. Enter the project name `Notch`, then select **Create**.

## 2. APIs

[Enable the APIs](https://developers.google.com/workspace/guides/enable-apis) in the project, from **Menu > APIs & Services > Library**:

- Gmail API;
- Google Calendar API.

## 3. Consent screen

[Configure the OAuth consent](https://developers.google.com/workspace/guides/configure-oauth-consent):

1. Open **Menu > Google Auth platform > Branding**. Enter the app name `Notch` and a support email.
2. In **Audience**, select **External**.
3. Enter a contact email, agree to the user data policy, then select **Create**.
4. In **Audience**, under **Test users**, add the Google accounts that test Notch.
5. In **Data Access**, select **Add or Remove Scopes**, add these scopes, then save:

| Scope | What it gives | Requested in |
| --- | --- | --- |
| `https://www.googleapis.com/auth/gmail.metadata` | The labels and the headers of the emails, not their body | `app/src/email/gmail.rs` |
| `https://www.googleapis.com/auth/calendar.calendarlist.readonly` | The list of the calendars | `app/src/calendar/google_calendar.rs` |
| `https://www.googleapis.com/auth/calendar.events.readonly` | The events of the calendars | `app/src/calendar/google_calendar.rs` |

A change of the scopes in the code is also made here.

### Limits set by Google

The publishing status, in **Audience**, sets [who can sign in](https://support.google.com/cloud/answer/15549945):

| Publishing status | Who can sign in | Expiry |
| --- | --- | --- |
| Testing | The test users only, 100 at most | A sign-in expires 7 days after the consent: the account becomes Disconnected in Notch |
| In production, not verified by Google | Any Google account, after a warning, within 100 new users over the lifetime of the project | No expiry after 7 days |

`gmail.metadata` is a [restricted scope](https://developers.google.com/workspace/gmail/api/auth/scopes): the warning and the limit of users of the second row remain until Google has verified the application.

## 4. OAuth client

[Create the OAuth client](https://developers.google.com/workspace/guides/create-credentials):

1. Open **Menu > Google Auth platform > Clients**, then select **Create Client**.
2. Select the application type **Desktop app**, enter the name `Notch`, then select **Create**.
3. Keep the client ID and the client secret for the next step.

A client of this type has no redirect URI to register: Notch receives the answer of the sign-in page on `127.0.0.1`, on a port chosen at each sign-in.

## 5. Encrypted client

SOPS encrypts the client for the age key of `.sops.yaml`.

### Key

Skip this part when you already have the private key of `.sops.yaml`.

1. Install the tools:

   ```powershell
   winget install --id FiloSottile.age
   winget install --id SecretsOPerationS.SOPS
   ```

2. Create the key where SOPS looks for it on Windows:

   ```powershell
   New-Item -ItemType Directory -Force "$env:APPDATA\sops\age"
   age-keygen -o "$env:APPDATA\sops\age\keys.txt"
   ```

3. Set the public key that `age-keygen` prints as the `age` recipient in `.sops.yaml`.
4. Keep a copy of `keys.txt` outside the repository: without it, no file of `secrets/` can be decrypted.

A new key does not decrypt the files encrypted for the previous one: encrypt every file of `secrets/` again.

### Values

1. Write the two values in a file outside the repository:

   ```text
   NOTCH_GOOGLE_CLIENT_ID=<client ID>
   NOTCH_GOOGLE_CLIENT_SECRET=<client secret>
   ```

2. From the root of the repository, encrypt this file, then delete it:

   ```powershell
   sops encrypt --filename-override secrets/google.enc.env --output secrets/google.enc.env <file>
   ```

3. Commit `secrets/google.enc.env`.

To change a value later, run `sops edit secrets/google.enc.env`.

### GitHub Actions

The workflows decrypt the file with the secret `SOPS_AGE_KEY` of the GitHub repository. Set it to the private key:

```powershell
gh secret set SOPS_AGE_KEY --repo willoucom/notch --body (Select-String '^AGE-SECRET-KEY' "$env:APPDATA\sops\age\keys.txt").Line
```

Pass the key with `--body`: piped from Windows PowerShell, it gives a secret that does not decrypt the file.

## 6. Check

1. Compile and start Notch: `cargo run --manifest-path app/Cargo.toml`.
2. In the options, click `Add a Gmail account` in the group box `Email`, then `Add a Google account` in the group box `Calendar`, and accept each sign-in page with a Google account that the publishing status allows.
3. The tabs `Email` and `Calendar` of the panel contain the unread emails and the next events of this account.
