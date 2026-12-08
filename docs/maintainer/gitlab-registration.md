# GitLab component: GitLab.com application registration

Done **once, by the author of Notch**. Users of GitLab.com never do any of this: they check "GitLab" in the settings panel, keep `https://gitlab.com` and accept GitLab's sign-in page in their browser.

On a self-managed instance, GitLab gives Notch no application of its own: the instance's administrator creates one, or the user pastes a personal access token, as the settings panel explains (spec GLB, "Self-managed instances"). This page only covers GitLab.com.

Notch signs in to GitLab.com with an OAuth application owned by the author's GitLab.com account. Its application ID is committed encrypted with SOPS (spec GLB, design D7), as Google's client ID is (`gmail-registration.md`).

## 1. Application

[Create a user-owned application](https://docs.gitlab.com/integration/oauth_provider/), signed in to GitLab.com with the author's account:

1. Avatar → *Edit profile* → *Applications* → *Add new application*.
2. Name: `Notch`.
3. Redirect URI: `http://127.0.0.1:7180/callback` (spec GLB, design D8).
4. **Confidential**: unchecked. Notch is installed on users' computers and cannot keep a secret; it signs in with PKCE (<https://docs.gitlab.com/api/oauth2/>).
5. Scopes: `read_api` only (spec GLB, design D1).
6. *Save application*, then copy the **Application ID**. There is no secret to keep: the secret GitLab shows is not used by a non-confidential application.

## 2. Encrypted application ID

The application ID lives in `secrets/gitlab.enc.env`, encrypted by SOPS for the same age key as `secrets/google.enc.env` (`gmail-registration.md`, section 5). `build.rs` decrypts it at each build; continuous integration uses the same `SOPS_AGE_KEY` secret.

Write the value in a file outside the repository:

```text
NOTCH_GITLAB_CLIENT_ID=<application ID>
```

From the repository root, encrypt it with the rule of `.sops.yaml`, then delete the file in clear:

```powershell
sops encrypt --filename-override secrets/gitlab.enc.env --output secrets/gitlab.enc.env <file>
```

Commit `secrets/gitlab.enc.env`; `.gitattributes` already keeps `secrets/*.enc.env` with LF line endings. To change the value later: `sops edit secrets/gitlab.enc.env`. Continuous integration needs nothing more: the `SOPS_AGE_KEY` secret is the same.
