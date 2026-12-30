# Registration of the application with GitLab

GitLab only signs users in to applications registered with it, and each instance of GitLab has its own registrations. The maintainer registers Notch once with GitLab.com, as an application of their GitLab.com account; the users only enter the code that Notch gives them on the sign-in page of GitLab.com, then accept. For a self-managed instance, its administrator [registers Notch with it](#4-self-managed-instance).

The registration with GitLab.com gives an application ID, kept encrypted in `secrets/gitlab.enc.env`.

The data source GitLab, of the merge requests, uses this registration.

## 1. Application of GitLab.com

[Create the application](https://docs.gitlab.com/integration/oauth_provider/#create-a-user-owned-application), signed in to GitLab.com with the account of the maintainer:

1. Select the avatar, then **Edit profile**. Open **Access > Applications**, then select **Add new application**.
2. Enter the name `Notch`.
3. Enter the redirect URI `https://github.com/willoucom/notch`: the form asks for one, but the device authorization grant flow does not use it.
4. Clear **Confidential**: a desktop application cannot keep a secret.
5. Select **Device authorization grant**, which allows the [flow](https://docs.gitlab.com/api/oauth2/#device-authorization-grant-flow) that Notch uses.
6. Select the scope `read_api`, and no other one.
7. Select **Save application**, then keep the **Application ID** for the next step. Notch does not use the secret.

### Scope

Notch asks for the scope at each sign-in, in `app/src/code-review/gitlab.rs`, and GitLab displays it to the user. The application must have it too.

| Scope | What it gives |
| --- | --- |
| `read_api` | The [read access to the API](https://docs.gitlab.com/integration/oauth_provider/#view-all-authorized-applications), including all the groups and projects of the user, with their merge requests |

## 2. Encrypted application ID

SOPS encrypts the application ID for the age key of `.sops.yaml`, the same as for Google: [Registration of the application with Google](google-registration.md#5-encrypted-client) describes this key and its use by GitHub Actions.

1. Write the value in a file outside the repository:

   ```text
   NOTCH_GITLAB_CLIENT_ID=<Application ID>
   ```

2. From the root of the repository, encrypt this file, then delete it:

   ```powershell
   sops encrypt --filename-override secrets/gitlab.enc.env --output secrets/gitlab.enc.env <file>
   ```

3. Commit `secrets/gitlab.enc.env`.

To change the value later, run `sops edit secrets/gitlab.enc.env`.

## 3. Check

1. Compile and start Notch: `cargo run --manifest-path app/Cargo.toml`.
2. In the options, click `Add a GitLab.com account` in the group box `GitLab`. The sign-in page of GitLab.com opens, and the code is in the clipboard.
3. Paste the code on the sign-in page, then accept.
4. The tab `GitLab MR` of the panel contains the merge requests of this account.

## 4. Self-managed instance

The application ID of a self-managed instance is not kept in the repository: the users enter it in Notch. The instance must be available at an address that starts with `https://`, and have GitLab 17.9 or later, where the [device authorization grant flow](https://docs.gitlab.com/api/oauth2/#device-authorization-grant-flow) is generally available.

The administrator of the instance [creates an instance-wide application](https://docs.gitlab.com/integration/oauth_provider/#create-an-instance-wide-application):

1. Open **Admin > Applications**, then select **New application**.
2. Fill in the form as for [GitLab.com](#1-application-of-gitlabcom): the same name, redirect URI, options and scope.
3. Save the application, then give its **Application ID** to the users. It is not a secret.

Each user then adds their account:

1. In the options, in the group box `GitLab`, enter the address of the instance in the text field `Address of the GitLab instance`, and the application ID in the text field `Personal access token or application ID`.
2. Click `Add with an application ID`. The sign-in page of the instance opens, and the code is in the clipboard.
3. Paste the code on the sign-in page, then accept.

Without an application on the instance, a user can add their account with a [personal access token](https://docs.gitlab.com/user/profile/personal_access_tokens/) that has the scope `read_api`, and the button `Add with a personal access token`.
