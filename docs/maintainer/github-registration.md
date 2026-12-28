# Registration of the application with GitHub

GitHub only signs users in to applications registered with it. The maintainer registers Notch once, as an OAuth app of their GitHub account; the users only enter the code that Notch gives them on the sign-in page of GitHub, then accept.

The registration gives a client ID, kept encrypted in `secrets/github.enc.env`.

The data source GitHub, of the pull requests, uses this registration.

## 1. OAuth app

[Create the OAuth app](https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/creating-an-oauth-app), signed in to GitHub with the account of the maintainer:

1. Open **Settings > Developer settings > OAuth Apps**, then select **New OAuth App**.
2. Enter the application name `Notch`.
3. Enter the homepage URL `https://github.com/willoucom/notch`.
4. Enter the same URL as authorization callback URL: the form asks for one, but the device flow does not use it.
5. Select **Enable Device Flow**: without it, GitHub [refuses to give a code](https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/authorizing-oauth-apps#error-codes-for-the-device-flow).
6. When **Expire user access tokens** is available, keep it selected.
7. Select **Register application**, then keep the **Client ID** for the next step.

Create no client secret: the device flow [does not need it](https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/authorizing-oauth-apps#device-flow).

### Scopes

The scopes are not registered: Notch asks for them at each sign-in, in `app/src/code_review/github.rs`, and GitHub displays them to the user.

| Scope | What it gives |
| --- | --- |
| `repo` | The repositories of the user, public and private, with their pull requests. It also allows writing: GitHub has [no read-only scope](https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/scopes-for-oauth-apps) for the private repositories. Notch only reads |
| `read:org` | The organizations and the teams of the user, for the reviews requested from a team |
| `offline_access` | A refresh token, which renews the access without a new sign-in |

An organization can [restrict the OAuth apps](https://docs.github.com/en/organizations/managing-oauth-access-to-your-organizations-data/about-oauth-app-access-restrictions): its private repositories are then not available to Notch until one of its owners approves it.

## 2. Encrypted client ID

SOPS encrypts the client ID for the age key of `.sops.yaml`, the same as for Google: [Registration of the application with Google](google-registration.md#5-encrypted-client) describes this key and its use by GitHub Actions.

1. Write the value in a file outside the repository:

   ```text
   NOTCH_GITHUB_CLIENT_ID=<Client ID>
   ```

2. From the root of the repository, encrypt this file, then delete it:

   ```powershell
   sops encrypt --filename-override secrets/github.enc.env --output secrets/github.enc.env <file>
   ```

3. Commit `secrets/github.enc.env`.

To change the value later, run `sops edit secrets/github.enc.env`.

## 3. Check

1. Compile and start Notch: `cargo run --manifest-path app/Cargo.toml`.
2. In the options, click `Add a GitHub account` in the group box `Code review`. The sign-in page of GitHub opens, and the code is in the clipboard.
3. Paste the code on the sign-in page, then accept.
4. The tab `GitHub PR` of the panel contains the pull requests of this account.
