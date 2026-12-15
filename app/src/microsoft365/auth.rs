//! Graph access token through the Windows account broker (WAM), for a
//! Microsoft 365 work account known to Windows. Nothing is stored by Notch:
//! WAM keeps the account and refresh state. Each component asks for its own
//! scope (spec OTC, D2).

use std::fmt;

use windows_future::IAsyncOperation;
use windows::Security::Authentication::Web::Core::*;
use windows::Security::Credentials::{WebAccount, WebAccountProvider};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::IWebAuthenticationCoreManagerInterop;
use windows::core::{HSTRING, factory};

/// Application (client) ID of Notch's registration, made once by the author
/// (`docs/maintainer/outlook365-registration.md`), decrypted by `build.rs`
/// (spec OTK, design D2). Empty in a build without it: the sign-in then fails.
pub const CLIENT_ID: &str = match option_env!("NOTCH_MICROSOFT_CLIENT_ID") {
    Some(id) => id,
    None => "",
};

/// Generic endpoint: Microsoft resolves the user's own directory from the account.
const AUTHORITY: &str = "https://login.microsoftonline.com/organizations";
/// Entra error codes meaning that the user's organization requires an
/// administrator to approve the application.
const ADMIN_APPROVAL_CODES: [&str; 2] = ["AADSTS65001", "AADSTS90094"];

#[derive(Debug)]
pub enum TokenError {
    /// The user must sign in or consent through the interactive dialog.
    NeedsSignIn,
    /// The user's organization requires an administrator to approve Notch.
    AdminApprovalRequired,
    /// The user closed the dialog.
    Cancelled,
    Failed(String),
}

impl fmt::Display for TokenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NeedsSignIn => f.write_str("sign-in required"),
            Self::AdminApprovalRequired => f.write_str("administrator approval required"),
            Self::Cancelled => f.write_str("sign-in cancelled"),
            Self::Failed(message) => f.write_str(message),
        }
    }
}

impl From<windows::core::Error> for TokenError {
    fn from(error: windows::core::Error) -> Self {
        Self::Failed(format!("{:#010x} {}", error.code().0, error.message()))
    }
}

pub struct Auth {
    provider: WebAccountProvider,
    /// Graph permission, e.g. `https://graph.microsoft.com/Mail.Read`.
    scope: &'static str,
    /// Account of the last successful request, for later silent requests.
    account: Option<WebAccount>,
}

impl Auth {
    /// Blocks: call from a worker thread initialized for WinRT.
    pub fn new(scope: &'static str) -> Result<Self, TokenError> {
        if CLIENT_ID.is_empty() {
            return Err(TokenError::Failed(
                "CLIENT_ID is not set (docs/installation.md)".into(),
            ));
        }
        let provider = WebAuthenticationCoreManager::FindAccountProviderWithAuthorityAsync(
            &HSTRING::from("https://login.microsoft.com"),
            &HSTRING::from("organizations"),
        )?
        .join()?;
        Ok(Self { provider, scope, account: None })
    }

    fn request(&self) -> Result<WebTokenRequest, TokenError> {
        let request = WebTokenRequest::CreateWithPromptType(
            &self.provider,
            &HSTRING::from(self.scope),
            &HSTRING::from(CLIENT_ID),
            WebTokenRequestPromptType::Default,
        )?;
        let properties = request.Properties()?;
        // Microsoft identity platform (v2) scopes.
        properties.Insert(&HSTRING::from("wam_compat"), &HSTRING::from("2.0"))?;
        properties.Insert(&HSTRING::from("authority"), &HSTRING::from(AUTHORITY))?;
        Ok(request)
    }

    /// Token without any dialog. Blocks.
    pub fn silent(&mut self) -> Result<String, TokenError> {
        let request = self.request()?;
        let operation = match &self.account {
            Some(account) => WebAuthenticationCoreManager::GetTokenSilentlyWithWebAccountAsync(&request, account)?,
            None => WebAuthenticationCoreManager::GetTokenSilentlyAsync(&request)?,
        };
        self.complete(operation.join()?)
    }

    /// Token through the Windows sign-in / consent dialog, owned by `owner`. Blocks.
    pub fn interactive(&mut self, owner: HWND) -> Result<String, TokenError> {
        let request = self.request()?;
        let interop = factory::<WebAuthenticationCoreManager, IWebAuthenticationCoreManagerInterop>()?;
        let operation: IAsyncOperation<WebTokenRequestResult> =
            unsafe { interop.RequestTokenForWindowAsync(owner, &request)? };
        self.complete(operation.join()?)
    }

    fn complete(&mut self, result: WebTokenRequestResult) -> Result<String, TokenError> {
        match result.ResponseStatus()? {
            WebTokenRequestStatus::Success => {
                let response = result.ResponseData()?.GetAt(0)?;
                self.account = response.WebAccount().ok();
                Ok(response.Token()?.to_string())
            }
            WebTokenRequestStatus::UserInteractionRequired => Err(TokenError::NeedsSignIn),
            WebTokenRequestStatus::UserCancel => Err(TokenError::Cancelled),
            status => {
                let detail = result
                    .ResponseError()
                    .and_then(|e| Ok(format!("{:#010x} {}", e.ErrorCode()?, e.ErrorMessage()?)))
                    .unwrap_or_default();
                if ADMIN_APPROVAL_CODES.iter().any(|code| detail.contains(code)) {
                    Err(TokenError::AdminApprovalRequired)
                } else {
                    Err(TokenError::Failed(format!("WAM status {}: {detail}", status.0)))
                }
            }
        }
    }
}
