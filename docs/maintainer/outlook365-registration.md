# Outlook 365 component: application registration

Done **once, by the author of Notch**. Users never do any of this: they check "Outlook 365" in the settings panel and accept the Windows sign-in dialog.

Microsoft Graph only serves applications registered with Microsoft. Notch is registered in the author's personal Microsoft Entra directory, as an application usable by any organization. Its Application (client) ID is then written in the code; no directory ID is stored in Notch.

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

*API permissions → Add a permission → Microsoft Graph → Delegated permissions* → **Mail.Read** → *Add permissions*. Keep `User.Read`.

## 5. Application ID in the code

Set the Application (client) ID in `CLIENT_ID`, in `src/components/outlook365/auth.rs`, and commit it. It is not a secret: a desktop application has no secret, and its identifier appears in every sign-in page it opens.

## 6. Check

With a Microsoft 365 work account known to Windows:

```powershell
cargo run --example outlook365_probe
```

The probe signs in (Windows dialog on first use), reads the unread counter and the latest unread messages, then signs in again silently. It prints the result and any error; it never prints the token.

In the consent dialog, an administrator of the work account's organization also sees **Consent on behalf of your organization**:

- unchecked: Notch is approved for that account only;
- checked: every user of that organization can use Notch without being asked.
