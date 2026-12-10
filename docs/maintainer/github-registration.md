# GitHub component: OAuth App registration

Done **once, by the author of Notch**. Users never do any of this: they check "GitHub" in the settings panel, type the code Notch shows on GitHub's page and accept.

Notch signs in to GitHub with an OAuth App owned by the author's GitHub account, through the device flow (spec GHB, design D1 and D2). Its client ID is committed encrypted with SOPS (design D8), as the other services' are (`gmail-registration.md`).

## 1. OAuth App

[Create an OAuth App](https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/creating-an-oauth-app), signed in to GitHub with the author's account:

1. Avatar → *Settings* → *Developer settings* → *OAuth Apps* → *New OAuth App*.
2. Application name: `Notch`.
3. Homepage URL: `https://github.com/willoucom/notch`.
4. Authorization callback URL: `https://github.com/willoucom/notch`. The device flow never redirects; GitHub requires the field all the same.
5. **Enable Device Flow**: checked. Without it, GitHub refuses Notch's device code request.
6. *Register application*, then copy the **Client ID**. Do not generate a client secret: the device flow does not use one, and Notch, installed on users' computers, could not keep it.

Why an OAuth App rather than a GitHub App, and why the `repo` scope although Notch only reads: spec GHB, design D1. Users see the scopes on GitHub's consent page.

An organization that restricts OAuth Apps asks its owner to approve Notch the first time one of its members signs in; nothing is needed from the author for that.

## 2. Encrypted client ID

The client ID lives in `secrets/github.enc.env`, encrypted by SOPS for the same age key as `secrets/google.enc.env` (`gmail-registration.md`, section 5). `build.rs` decrypts it at each build; continuous integration uses the same `SOPS_AGE_KEY` secret.

Write the value in a file outside the repository:

```text
NOTCH_GITHUB_CLIENT_ID=<client ID>
```

From the repository root, encrypt it with the rule of `.sops.yaml`, then delete the file in clear:

```powershell
sops encrypt --filename-override secrets/github.enc.env --output secrets/github.enc.env <file>
```

Commit `secrets/github.enc.env`; `.gitattributes` already keeps `secrets/*.enc.env` with LF line endings. To change the value later: `sops edit secrets/github.enc.env`. Continuous integration needs nothing more: the `SOPS_AGE_KEY` secret is the same.
