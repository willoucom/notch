# Registration of the application with Microsoft

Microsoft Graph, which gives the emails and the events of Outlook, only answers applications registered with Microsoft. The maintainer registers Notch once, in a Microsoft Entra directory; the users only accept the access in the sign-in window of Windows.

The registration gives an application ID, kept encrypted in `secrets/microsoft.enc.env`.

No data source of the application uses this registration yet.

## 1. Directory

Use a directory that belongs to a personal Microsoft account of the maintainer, not to an employer: a registration [cannot be moved to another directory](https://learn.microsoft.com/en-us/entra/identity-platform/quickstart-register-app). An [Azure account](https://azure.microsoft.com/free) created with this personal account has such a directory, **Default Directory**.

## 2. Application

[Register the application](https://learn.microsoft.com/en-us/entra/identity-platform/quickstart-register-app) in the [Microsoft Entra admin center](https://entra.microsoft.com), signed in with this personal account:

1. Open **Entra ID > App registrations**, then select **New registration**.
2. Enter the name `Notch`.
3. In **Supported account types**, select **Any Entra ID Tenant + Personal Microsoft accounts**: the work and school accounts of every organization and the personal Microsoft accounts can sign in.
4. Select **Register**.
5. In **Overview**, keep the **Application (client) ID** for step 5.

Create no client secret: Microsoft [forbids it](https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-auth-code-flow) to an application installed on the computer of the user.

## 3. Redirect URI

Windows signs the users in, with its [account broker](https://learn.microsoft.com/en-us/entra/msal/dotnet/acquiring-tokens/desktop-mobile/wam), which has its own redirect URI.

1. In the application, open **Authentication**, select **Add a platform**, then **Mobile and desktop applications**.
2. Enter the custom redirect URI `ms-appx-web://microsoft.aad.brokerplugin/<Application (client) ID>`, then select **Configure**.
3. Set **Allow public client flows** to **Yes**, then save.

## 4. Permissions

In **API permissions**, select **Add a permission > Microsoft Graph > Delegated permissions**, then add:

| Permission | What it gives |
| --- | --- |
| `Mail.ReadBasic` | The emails of the user, without their body and without their attachments |
| `Calendars.ReadBasic` | The calendars and the events of the user, without the body and the attachments of the events |

Keep `User.Read`, which Microsoft adds to every registration.

An organization can forbid its users to accept an application by themselves: its administrator then accepts Notch for them. This is the case of the organizations that [restrict the applications of unverified publishers](https://learn.microsoft.com/en-us/entra/identity-platform/publisher-verification-overview).

## 5. Encrypted application ID

SOPS encrypts the application ID for the age key of `.sops.yaml`, the same as for Google: [Registration of the application with Google](google-registration.md#5-encrypted-client) describes this key and its use by GitHub Actions.

1. Write the value in a file outside the repository:

   ```text
   NOTCH_MICROSOFT_CLIENT_ID=<Application (client) ID>
   ```

2. From the root of the repository, encrypt this file, then delete it:

   ```powershell
   sops encrypt --filename-override secrets/microsoft.enc.env --output secrets/microsoft.enc.env <file>
   ```

3. Commit `secrets/microsoft.enc.env`.

To change the value later, run `sops edit secrets/microsoft.enc.env`.
