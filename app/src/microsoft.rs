//! The access of the application to the data sources of Microsoft, through the
//! accounts of Windows.

use std::sync::{Arc, Mutex};

use windows::{
    Foundation::TypedEventHandler,
    Security::{
        Authentication::Web::Core::{
            WebAuthenticationCoreManager, WebTokenRequest, WebTokenRequestPromptType,
            WebTokenRequestResult, WebTokenRequestStatus,
        },
        Credentials::{WebAccount, WebAccountProvider},
    },
    UI::ApplicationSettings::{
        AccountsSettingsPane, AccountsSettingsPaneCommandsRequestedEventArgs,
        WebAccountProviderCommand, WebAccountProviderCommandInvokedHandler,
    },
    Win32::{
        Foundation::{E_FAIL, HWND, S_OK},
        System::WinRT::{IAccountsSettingsPaneInterop, IWebAuthenticationCoreManagerInterop},
    },
    core::{HSTRING, Result, factory, h},
};
use windows_future::{IAsyncAction, IAsyncOperation};

use crate::{IslandWindow, SignIn, credentials::Access, oauth::RenewalError, windows_system};

const CLIENT_ID: &str = env!("NOTCH_MICROSOFT_CLIENT_ID");

/// The accounts of Microsoft that a provider of Windows signs in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Authority {
    /// The personal accounts.
    Consumers,
    /// The work or school accounts.
    Organizations,
}

impl Authority {
    /// In the order of the sign-in window.
    const ALL: [Self; 2] = [Self::Consumers, Self::Organizations];

    pub fn name(self) -> &'static str {
        match self {
            Self::Consumers => "consumers",
            Self::Organizations => "organizations",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|authority| authority.name() == name)
    }

    fn find_provider(self) -> Result<IAsyncOperation<WebAccountProvider>> {
        WebAuthenticationCoreManager::FindAccountProviderWithAuthorityAsync(
            h!("https://login.microsoft.com"),
            &self.name().into(),
        )
    }
}

/// An access token for `scope`, without a window, for the account of this kept
/// sign-in. Waits for Windows: not to be called from the thread of the event
/// loop.
pub fn access_token(sign_in: &SignIn, scope: &str) -> std::result::Result<String, RenewalError> {
    let (account_id, authority) = windows_account(sign_in);
    let failed = |_| RenewalError::Failed;
    let provider = authority
        .find_provider()
        .and_then(|finding| finding.join())
        .map_err(failed)?;
    let account = WebAuthenticationCoreManager::FindAccountAsync(&provider, &account_id.into())
        .and_then(|finding| found(finding.join()))
        .map_err(failed)?
        .ok_or(RenewalError::Refused)?;
    let result = request(
        &provider,
        authority,
        scope,
        WebTokenRequestPromptType::Default,
    )
    .and_then(|request| {
        WebAuthenticationCoreManager::GetTokenSilentlyWithWebAccountAsync(&request, &account)
    })
    .and_then(|answering| answering.join())
    .map_err(failed)?;
    match result.ResponseStatus().map_err(failed)? {
        WebTokenRequestStatus::Success => result
            .ResponseData()
            .and_then(|responses| responses.GetAt(0))
            .and_then(|response| response.Token())
            .map(|token| token.to_string_lossy())
            .map_err(failed),
        WebTokenRequestStatus::UserInteractionRequired => Err(RenewalError::Refused),
        _ => Err(RenewalError::Failed),
    }
}

/// Opens the sign-in window of Windows in front of the island, for reading
/// `scope`, for the account of the sign-in `again`, or for the one that the user
/// chooses. Once the user has answered, `answered` receives the sign-in, or
/// `None` when they declined or closed the window. It is not called when the
/// sign-in fails.
pub fn open_sign_in_window(
    island: &IslandWindow,
    scope: &'static str,
    again: Option<&SignIn>,
    answered: impl FnOnce(Option<SignIn>) + 'static,
) {
    // The user has just clicked in the window of the island.
    let window = windows_system::window_of(island).expect("Windows has created the window");
    let again = again.cloned();
    slint::spawn_local(async move {
        if let Ok(answer) = sign_in(window, scope, again).await {
            answered(answer);
        }
    })
    .expect("the event loop is available");
}

async fn sign_in(window: HWND, scope: &str, again: Option<SignIn>) -> Result<Option<SignIn>> {
    let known = match &again {
        Some(sign_in) => find_account(sign_in).await.ok().flatten(),
        None => None,
    };
    let interop = factory::<WebAuthenticationCoreManager, IWebAuthenticationCoreManagerInterop>()?;
    let (authority, answering) = match known {
        Some((authority, provider, account)) => {
            // Otherwise, Windows can answer without opening its window.
            let prompt = WebTokenRequestPromptType::ForceAuthentication;
            let request = request(&provider, authority, scope, prompt)?;
            let answering: IAsyncOperation<WebTokenRequestResult> = unsafe {
                interop.RequestTokenWithWebAccountForWindowAsync(window, &request, &account)
            }?;
            (authority, answering)
        }
        None => {
            let Some((authority, provider)) = choose_provider(window).await? else {
                return Ok(None);
            };
            // Otherwise, Windows can take the account of its own session without
            // asking: the user could not add another one.
            let prompt = WebTokenRequestPromptType::ForceAuthentication;
            let request = request(&provider, authority, scope, prompt)?;
            let properties = request.Properties()?;
            if authority == Authority::Consumers {
                properties.Insert(h!("Client_uiflow"), h!("new_account"))?;
            }
            if let Some(sign_in) = &again {
                properties.Insert(h!("LoginHint"), &HSTRING::from(&sign_in.address))?;
            }
            let answering: IAsyncOperation<WebTokenRequestResult> =
                unsafe { interop.RequestTokenForWindowAsync(window, &request) }?;
            (authority, answering)
        }
    };
    let result = answering.await?;
    match result.ResponseStatus()? {
        // The user can take another account than the one of the request.
        WebTokenRequestStatus::Success | WebTokenRequestStatus::AccountSwitch => {
            let account = result.ResponseData()?.GetAt(0)?.WebAccount()?;
            Ok(Some(SignIn {
                address: account.UserName()?.to_string_lossy(),
                access: Access::WindowsAccount {
                    id: account.Id()?.to_string_lossy(),
                    authority,
                },
            }))
        }
        WebTokenRequestStatus::UserCancel => Ok(None),
        _ => Err(E_FAIL.into()),
    }
}

/// The account of this sign-in, with its provider, or `None` when Windows does
/// not find it.
async fn find_account(
    sign_in: &SignIn,
) -> Result<Option<(Authority, WebAccountProvider, WebAccount)>> {
    let (account_id, authority) = windows_account(sign_in);
    let provider = authority.find_provider()?.await?;
    let finding = WebAuthenticationCoreManager::FindAccountAsync(&provider, &account_id.into())?;
    let account = found(finding.await)?;
    Ok(account.map(|account| (authority, provider, account)))
}

/// Opens the window in which the user chooses the kind of their account, and
/// returns the provider of this kind, or `None` when they close the window.
async fn choose_provider(window: HWND) -> Result<Option<(Authority, WebAccountProvider)>> {
    let mut providers = Vec::new();
    for authority in Authority::ALL {
        providers.push((authority, authority.find_provider()?.await?));
    }
    let chosen = Arc::new(Mutex::new(None));
    let choosing = chosen.clone();
    let commands_requested = TypedEventHandler::<
        AccountsSettingsPane,
        AccountsSettingsPaneCommandsRequestedEventArgs,
    >::new(move |_, arguments| {
        let commands = arguments.ok()?.WebAccountProviderCommands()?;
        for (authority, provider) in &providers {
            let (choosing, choice) = (choosing.clone(), (*authority, provider.clone()));
            let invoked = WebAccountProviderCommandInvokedHandler::new(move |_| {
                *choosing.lock().unwrap() = Some(choice.clone());
                Ok(())
            });
            commands.Append(&WebAccountProviderCommand::CreateWebAccountProviderCommand(
                provider, &invoked,
            )?)?;
        }
        Ok(())
    });

    let interop = factory::<AccountsSettingsPane, IAccountsSettingsPaneInterop>()?;
    let pane: AccountsSettingsPane = unsafe { interop.GetForWindow(window) }?;
    let registration = pane.AccountCommandsRequested(&commands_requested)?;
    let showing: Result<IAsyncAction> = unsafe { interop.ShowAddAccountForWindowAsync(window) };
    let closed = match showing {
        Ok(showing) => showing.await,
        Err(error) => Err(error),
    };
    // Windows keeps the pane of the window for the next sign-in.
    pane.RemoveAccountCommandsRequested(registration)?;
    closed?;
    Ok(chosen.lock().unwrap().take())
}

/// The request of a token for `scope`. Its property is the one with which the
/// authentication library of Microsoft asks Windows for a token of its current
/// identity platform.
fn request(
    provider: &WebAccountProvider,
    authority: Authority,
    scope: &str,
    prompt: WebTokenRequestPromptType,
) -> Result<WebTokenRequest> {
    let request =
        WebTokenRequest::CreateWithPromptType(provider, &scope.into(), &CLIENT_ID.into(), prompt)?;
    let properties = request.Properties()?;
    let version = match authority {
        Authority::Consumers => h!("api-version"),
        Authority::Organizations => h!("wam_compat"),
    };
    properties.Insert(version, h!("2.0"))?;
    Ok(request)
}

/// The object that Windows gives, or `None` when it gives none: `windows`
/// returns a null object as an error without a failure code.
fn found<T>(result: Result<T>) -> Result<Option<T>> {
    match result {
        Ok(object) => Ok(Some(object)),
        Err(error) if error.code() == S_OK => Ok(None),
        Err(error) => Err(error),
    }
}

/// The identifier that Windows gives to the account, with its authority.
fn windows_account(sign_in: &SignIn) -> (&str, Authority) {
    let Access::WindowsAccount { id, authority } = &sign_in.access else {
        unreachable!("a sign-in to a data source of Microsoft is an account of Windows");
    };
    (id, *authority)
}
