# Outlook 365 components: application registration

Done **once, by the author of Notch**. Users never do any of this: they check "Outlook 365" or "Outlook 365 calendar" in the settings panel and accept the Windows sign-in dialog.

Microsoft Graph only serves applications registered with Microsoft. Notch is registered in the author's personal Microsoft Entra directory, as an application usable by any organization. Its Application (client) ID is then committed encrypted with SOPS (spec OTK, design D2), as Google's client ID is (`gmail-registration.md`); no directory ID is stored in Notch.

## 1. Personal directory

Notch is a personal project: its registration lives in a directory that belongs to the author's personal Microsoft account, not to an employer.

1. Sign in to the [Azure free account](https://azure.microsoft.com/free) page with the personal Microsoft account and create the account. Microsoft asks for a bank card to verify identity; registering applications is free.
2. This creates a directory ("Default Directory") owned by the personal account.

Microsoft changes these sign-up conditions from time to time: follow the current page.

## 2. Register Notch

In the [Microsoft Entra admin center](https://entra.microsoft.com), signed in with the personal account, in that directory:

1. *Identity → Applications → App registrations → New registration*.
2. Name: `Notch`.
3. Supported account types: **Accounts in any organizational directory (Any Microsoft Entra ID tenant — Multitenant)**.
4. Leave the redirect URI empty. *Register*.
5. Copy the **Application (client) ID** from the *Overview* page.

## 3. Authentication

1. *Authentication → Add a platform → Mobile and desktop applications*.
2. Custom redirect URI: `ms-appx-web://microsoft.aad.brokerplugin/<client id>`. *Configure*.
3. *Advanced settings → Allow public client flows*: **Yes**. *Save*.

## 4. Permission

*API permissions → Add a permission → Microsoft Graph → Delegated permissions* → **Mail.Read** and **Calendars.Read** → *Add permissions*. Keep `User.Read`.

Each component asks for its own permission when it is first enabled: Mail.Read for Outlook 365, Calendars.Read for Outlook 365 calendar.

## 5. Encrypted application ID

The Application (client) ID lives in `secrets/microsoft.enc.env`, encrypted by SOPS for the same age key as `secrets/google.enc.env` (`gmail-registration.md`, section 5). `build.rs` decrypts it at each build; continuous integration uses the same `SOPS_AGE_KEY` secret.

Write the value in a file outside the repository:

```text
NOTCH_MICROSOFT_CLIENT_ID=<Application (client) ID>
```

From the repository root, encrypt it with the rule of `.sops.yaml`, then delete the file in clear:

```powershell
sops encrypt --filename-override secrets/microsoft.enc.env --output secrets/microsoft.enc.env <file>
```

Commit `secrets/microsoft.enc.env`; `.gitattributes` already keeps `secrets/*.enc.env` with LF line endings. To change the value later: `sops edit secrets/microsoft.enc.env`. Continuous integration needs nothing more: the `SOPS_AGE_KEY` secret is the same.

## 6. Check

With a Microsoft 365 work account known to Windows:

```powershell
cd app
cargo run --example outlook365_probe
```

For each permission, the probe signs in (Windows dialog on first use) and again silently, then reads the unread counter and the latest unread messages, then the events of the next 7 days. It prints counts, times and link hosts, and any error; it never prints the token nor any message or event content.

In the consent dialog, an administrator of the work account's organization also sees **Consent on behalf of your organization**:

- unchecked: Notch is approved for that account only;
- checked: every user of that organization can use Notch without being asked.
