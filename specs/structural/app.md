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
- **D8.** The application shall obtain and renew its access to the data sources of Google with the `oauth2` crate, through its integration of the blocking client of `reqwest`, in `app/src/oauth.rs`. Verification: Review.
- **D9.** The identifier of the OAuth client of the application for a data source, with its secret when the provider is Google, shall be the ones of the encrypted file of its provider in `secrets/`, decrypted with SOPS when the application is compiled. Verification: Review.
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
- **D23.** The application shall display what the domains add to the island and to the panel in this order of the domains: Email, Calendar. Verification: Review.
- **D24.** The application shall obtain and renew its access to the data sources of Microsoft with the class `WebAuthenticationCoreManager` of Windows, in `app/src/microsoft.rs`. Verification: Review.
- **D25.** When the user adds an account of a data source of Microsoft, or signs in again to one that Windows does not find, the application shall open the window `AccountsSettingsPane` of Windows, with two providers: the personal accounts of Microsoft, authority `consumers`, and the work or school accounts, authority `organizations`. Verification: Review.
- **D26.** When the user signs in again to an account of a data source of Microsoft that Windows finds, the application shall open the window in which Windows asks for the sign-in of this account. Verification: Review.
- **D27.** A kept sign-in to a data source of Microsoft shall contain the identifier that Windows gives to the account, and no token. Verification: Review.
- **D28.** The application shall take a kept sign-in to a data source of Microsoft as refused only when Windows does not find its account, or answers a request for a token without a window with the status `UserInteractionRequired`. Verification: Review.
- **D29.** The address of an account of a data source of Microsoft shall be the user name that Windows gives to this account. Verification: Review.
- **D30.** The application shall display what the domains add to the options in this order of the domains: Calendar, Email. Verification: Review.

## Function

### Rules

- **F1.** If the application starts while another instance of the same version runs, then the application shall stop without displaying anything. Verification: T1.

## Tests

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T1 | F1 | Another instance of the same version of the application runs | Start the application | The application stops without displaying anything |
