# Application

The application is the program that displays the island and the panel. It relies on the [design system](../../design-system/README.md).

## Decisions

- **D1.** The application shall be written in Rust. Verification: Review.
- **D2.** The application shall be the `notch` crate, in the folder `app/`. Verification: Review.
- **D3.** The application shall be drawn with Slint, through the `design-system` crate. Verification: Review.
- **D4.** The test bench shall be the tests of the `notch` crate, run by `cargo test`. Verification: Review.
- **D5.** The application shall have two versions: the development version, compiled with the `dev` profile of Cargo, and the production version, compiled with its `release` profile. Verification: Review.
- **D6.** Each domain shall be a folder of `app/src/` with the name of its spec, with one file per data source. Verification: Review.
- **D7.** The application shall send its HTTP requests with the blocking client of the `reqwest` crate. Verification: Review.
- **D8.** The application shall obtain and renew its access to the data sources of Google, of GitHub and of GitLab with the `oauth2` crate, through its integration of the blocking client of `reqwest`, in `app/src/oauth.rs`. Verification: Review.
- **D9.** The identifier of the OAuth client of the application for a data source, except when the user enters this identifier, with its secret when the provider is Google, shall be the ones of the encrypted file of its provider in `secrets/`, decrypted with SOPS when the application is compiled. Verification: Review.
- **D10.** If SOPS cannot decrypt a file of `secrets/` that the application uses, then the compilation of the application shall fail. Verification: Review.
- **D11.** The production version shall keep each sign-in of the user to a data source in a generic credential of the Credential Manager of Windows, with the name `Notch:<data source>:<address of the account>`. Verification: Review.
- **D12.** The development version shall keep each sign-in of the user to a data source in a generic credential of the Credential Manager of Windows, with the name `Notch-dev:<data source>:<address of the account>`. Verification: Review.
- **D13.** The application shall encrypt the content of these credentials with the data protection of Windows, for the current user. Verification: Review.
- **D14.** The application shall receive the answer of a sign-in page of Google at the address `http://127.0.0.1`, on a free port that Windows gives. Verification: Review.
- **D15.** The application shall protect each sign-in to a data source of Google with PKCE, with the method `S256`. Verification: Review.
- **D16.** If a request received at this address does not have the `state` parameter of the sign-in, then the application shall not take it as the answer of the sign-in page. Verification: Review.
- **D17.** The application shall take a kept sign-in to a data source of Google as refused only when the data source answers its renewal with the OAuth error `invalid_grant`. Verification: Review.
- **D18.** The application shall keep the credentials of D11 and D12 with the persistence `CRED_PERSIST_LOCAL_MACHINE` of Windows. Verification: Review.
- **D19.** If the content of one of these credentials cannot be decrypted or read when the application starts, then the application shall start without this sign-in, without displaying any message. Verification: Review.
- **D20.** When the application receives the answer of a sign-in page of Google, the application shall close the port of this sign-in. Verification: Review.
- **D21.** If the application has not received the answer of a sign-in page of Google 10 minutes after the opening of this page, then the application shall close the port of this sign-in. Verification: Review.
- **D22.** The executable of the application shall have the icon `assets/notch.ico`, at the root of the repository. Verification: Review.
- **D23.** The application shall display what the domains add to the island and to the panel in this order of the domains: Email, Calendar, Code review. Verification: Review.
- **D24.** The application shall obtain and renew its access to the data sources of Microsoft with the class `WebAuthenticationCoreManager` of Windows, in `app/src/microsoft.rs`. Verification: Review.
- **D25.** When the user adds an account of a data source of Microsoft, or signs in again to one that Windows does not find, the application shall open the window `AccountsSettingsPane` of Windows, with two providers: the personal accounts of Microsoft, authority `consumers`, and the work or school accounts, authority `organizations`. Verification: Review.
- **D26.** When the user signs in again to an account of a data source of Microsoft that Windows finds, the application shall open the window in which Windows asks for the sign-in of this account. Verification: Review.
- **D27.** A kept sign-in to a data source of Microsoft shall contain the identifier that Windows gives to the account, and no token. Verification: Review.
- **D28.** The application shall take a kept sign-in to a data source of Microsoft as refused only when Windows does not find its account, or answers a request for a token without a window with the status `UserInteractionRequired`. Verification: Review.
- **D29.** The address of an account of a data source of Microsoft shall be the user name that Windows gives to this account. Verification: Review.
- **D30.** The application shall display what the domains add to the options in this order of the domains: Calendar, Email, Code review. Verification: Review.
- **D31.** The application shall be drawn with the software renderer of Slint. Verification: Review.
- **D32.** The log file of the production version shall be `%APPDATA%\Notch\notch.log`. Verification: Review.
- **D33.** The log file of the development version shall be `%APPDATA%\Notch-dev\notch.log`. Verification: Review.
- **D34.** The log file shall be a text encoded in UTF-8, in which each entry starts on a new line with the local date and time of the entry, in the form `YYYY-MM-DD hh:mm:ss` on 24 hours, followed by a space and the text of the entry. Verification: T2, T3, T4, T5.
- **D35.** The address of an account of GitHub shall be its login. Verification: Review.
- **D36.** The application shall keep the access tokens of GitHub in memory only. Verification: Review.
- **D37.** The application shall renew its access to an account of GitHub only when it has no access token for this account, or when GitHub answers a request with the HTTP status 401. Verification: Review.
- **D38.** When GitHub renews an access, the application shall keep the refresh token that GitHub gives in place of the previous one, before it uses the new access token. Verification: Review.
- **D39.** The application shall take a kept sign-in to GitHub as refused only when GitHub answers its renewal with the error `bad_refresh_token` or `incorrect_client_credentials`. Verification: Review.
- **D40.** The application shall sign in to GitHub with the device flow of OAuth (<https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/authorizing-oauth-apps#device-flow>). Verification: Review.
- **D41.** The address of an account of GitLab shall be its username, followed by `@` and by the address of its instance without `https://`. Verification: Review.
- **D42.** The application shall sign in to GitLab, except with a personal access token, with the device authorization grant flow of OAuth (<https://docs.gitlab.com/api/oauth2/#device-authorization-grant-flow>). Verification: Review.
- **D43.** A kept sign-in to GitLab shall contain the address of its instance and, either the identifier of the OAuth client with the refresh token, or the personal access token. Verification: Review.
- **D44.** The application shall keep the access tokens that the OAuth of GitLab gives in memory only. Verification: Review.
- **D45.** The application shall renew its access to an account of GitLab signed in with OAuth only when it has no access token for this account, or when GitLab answers a request with the HTTP status 401. Verification: Review.
- **D46.** When GitLab renews an access, the application shall keep the refresh token that GitLab gives in place of the previous one, before it uses the new access token. Verification: Review.
- **D47.** The application shall take a kept sign-in to GitLab with OAuth as refused only when GitLab answers its renewal with the error `invalid_grant` or `invalid_client`. Verification: Review.
- **D48.** The application shall take a kept sign-in to GitLab with a personal access token as refused only when GitLab answers a request with the HTTP status 401. Verification: Review.

## Function

### Rules

- **F1.** If the application starts while another instance of the same version runs, then the application shall stop without displaying anything. Verification: T1.
- **F2.** While no other instance of the same version runs, when the application starts, the application shall add to the log file the entry `Start` followed by a space and the version of the `notch` crate. Verification: T2.
- **F3.** When the user selects the item `Quit` of the context menu of the island, the application shall add to the log file the entry `Stop`. Verification: T3.
- **F4.** If the code of the application panics, then the application shall add to the log file the entry `Panic at <file>:<line>: <message>`, with the file and the line of the code that panics and the message of the panic. Verification: T4.
- **F5.** If the event loop of Slint stops with an error, then the application shall add to the log file the entry `Error: <message>`, with the message of this error. Verification: Review.
- **F6.** The application shall add each entry at the end of the log file, which it creates with its folder when it is absent. Verification: T2, T3.
- **F7.** When Windows ends the session of the user, to sign them out, to shut down or to restart, the application shall add to the log file the entry `Windows session end`. Verification: T5.
- **F8.** If the log file cannot be written, then the application shall continue without adding the entry, without displaying any message. Verification: L1.

## Tests

The test bench sets the date and the time, and stands in for the log file and for the end of the session.

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T1 | F1 | Another instance of the same version of the application runs | Start the application | The application stops without displaying anything |
| T2 | D34, F2, F6 | Monday 2 March 2026, 14:05:09; version of the `notch` crate `0.1.0`; log file and its folder absent | Start the application | The log file exists; its only line is `2026-03-02 14:05:09 Start 0.1.0` |
| T3 | D34, F3, F6 | Application started; Monday 2 March 2026, 14:05:09; the last line of the log file is `2026-03-02 09:00:00 Start 0.1.0` | The user selects `Quit` in the context menu of the island | The log file has one more line, the last one: `2026-03-02 14:05:09 Stop`; its other lines are unchanged |
| T4 | D34, F4 | Application started; Monday 2 March 2026, 14:05:09 | The code panics with the message `test` | The last line of the log file is `2026-03-02 14:05:09 Panic at <file>:<line>: test`, with the file and the line of the code that panics |
| T5 | D34, F7 | Application started; Monday 2 March 2026, 14:05:09 | Windows ends the session of the user | The last line of the log file is `2026-03-02 14:05:09 Windows session end` |

## Edge cases

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| L1 | F8 | Log file that cannot be written | Start the application | The island is displayed; no message is displayed |
