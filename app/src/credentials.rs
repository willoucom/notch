//! The kept sign-ins, in the Credential Manager of Windows.

use std::{
    ptr, slice,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde_json::{Value, json};
use windows::{
    Win32::{
        Foundation::{ERROR_NOT_FOUND, HLOCAL, LocalFree},
        Security::{
            Credentials::{
                CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW,
                CredEnumerateW, CredFree, CredWriteW,
            },
            Cryptography::{CRYPT_INTEGER_BLOB, CryptProtectData, CryptUnprotectData},
        },
    },
    core::{HSTRING, PCWSTR, PWSTR, Result},
};

use crate::{microsoft::Authority, windows_system::VERSION_NAME};

/// The accepted sign-in to an account of a data source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignIn {
    pub address: String,
    pub access: Access,
}

/// What gives access to an account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Access {
    /// For a data source of Google or of GitHub.
    RefreshToken(String),
    /// For a data source of Microsoft: the identifier that Windows gives to the
    /// account.
    WindowsAccount { id: String, authority: Authority },
    /// For GitLab, signed in with an OAuth client of the instance of this
    /// address.
    GitLabClient {
        instance: String,
        client_id: String,
        refresh_token: String,
    },
    /// For GitLab, a personal access token of the instance of this address.
    GitLabToken { instance: String, token: String },
}

/// A sign-in, as the application keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptSignIn {
    pub sign_in: SignIn,
    /// The date and the time of the addition of the account.
    pub added: SystemTime,
}

/// The sign-ins kept for this data source, without the ones whose content
/// cannot be read.
pub fn read_all(source: &str) -> Vec<KeptSignIn> {
    let filter = HSTRING::from(credential_name(source, "*"));
    let mut count = 0;
    let mut credentials = ptr::null_mut();
    let found = unsafe { CredEnumerateW(&filter, None, &mut count, &mut credentials) };
    if let Err(error) = found {
        assert!(
            error.code() == ERROR_NOT_FOUND.to_hresult(),
            "Windows lists the credentials: {error}"
        );
        return Vec::new();
    }
    let sign_ins = unsafe { slice::from_raw_parts(credentials, count as usize) }
        .iter()
        .filter_map(|credential| read(source, unsafe { &**credential }))
        .collect();
    unsafe { CredFree(credentials.cast()) };
    sign_ins
}

/// Keeps the sign-in to this data source, in place of the one of the same
/// address.
pub fn write(source: &str, kept: &KeptSignIn) {
    let added = kept
        .added
        .duration_since(UNIX_EPOCH)
        .expect("the clock of Windows is after 1970");
    let mut content = match &kept.sign_in.access {
        Access::RefreshToken(token) => json!({"refresh_token": token}),
        Access::WindowsAccount { id, authority } => {
            json!({"account_id": id, "authority": authority.name()})
        }
        Access::GitLabClient {
            instance,
            client_id,
            refresh_token,
        } => json!({
            "instance": instance,
            "client_id": client_id,
            "refresh_token": refresh_token,
        }),
        Access::GitLabToken { instance, token } => {
            json!({"instance": instance, "personal_access_token": token})
        }
    };
    content["added"] = json!(added.as_millis() as u64);
    let mut content = protect(content.to_string().as_bytes());
    let name = HSTRING::from(credential_name(source, &kept.sign_in.address));
    let user = HSTRING::from(&kept.sign_in.address);
    let credential = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        // Windows only reads these two texts.
        TargetName: PWSTR(name.as_ptr().cast_mut()),
        UserName: PWSTR(user.as_ptr().cast_mut()),
        CredentialBlobSize: content.len() as u32,
        CredentialBlob: content.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    unsafe { CredWriteW(&credential, 0) }.expect("Windows keeps the credential");
}

/// Deletes the sign-in of this address kept for this data source, whether it
/// exists or not.
pub fn delete(source: &str, address: &str) {
    let name = HSTRING::from(credential_name(source, address));
    if let Err(error) = unsafe { CredDeleteW(&name, CRED_TYPE_GENERIC, None) } {
        assert!(
            error.code() == ERROR_NOT_FOUND.to_hresult(),
            "Windows deletes the credential: {error}"
        );
    }
}

fn credential_name(source: &str, address: &str) -> String {
    format!("{VERSION_NAME}:{source}:{address}")
}

fn read(source: &str, credential: &CREDENTIALW) -> Option<KeptSignIn> {
    let name = unsafe { credential.TargetName.to_string() }.ok()?;
    let address = name.strip_prefix(&credential_name(source, ""))?;
    // Windows gives no pointer to an empty content.
    if credential.CredentialBlob.is_null() {
        return None;
    }
    let content = unsafe {
        slice::from_raw_parts(
            credential.CredentialBlob,
            credential.CredentialBlobSize as usize,
        )
    };
    let content: Value = serde_json::from_slice(&unprotect(content).ok()?).ok()?;
    Some(KeptSignIn {
        sign_in: SignIn {
            address: address.into(),
            access: read_access(&content)?,
        },
        added: UNIX_EPOCH.checked_add(Duration::from_millis(content["added"].as_u64()?))?,
    })
}

fn read_access(content: &Value) -> Option<Access> {
    let text = |name| content[name].as_str().map(String::from);
    Some(match (text("instance"), text("refresh_token")) {
        (Some(instance), Some(refresh_token)) => Access::GitLabClient {
            instance,
            client_id: text("client_id")?,
            refresh_token,
        },
        (Some(instance), None) => Access::GitLabToken {
            instance,
            token: text("personal_access_token")?,
        },
        (None, Some(refresh_token)) => Access::RefreshToken(refresh_token),
        (None, None) => Access::WindowsAccount {
            id: text("account_id")?,
            authority: Authority::from_name(&text("authority")?)?,
        },
    })
}

/// Encrypts the content with the data protection of Windows, for the current
/// user.
fn protect(content: &[u8]) -> Vec<u8> {
    let mut protected = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptProtectData(
            &blob(content),
            PCWSTR::null(),
            None,
            None,
            None,
            0,
            &mut protected,
        )
    }
    .expect("Windows encrypts the content");
    take(protected)
}

/// Decrypts what `protect` encrypted.
fn unprotect(content: &[u8]) -> Result<Vec<u8>> {
    let mut clear = CRYPT_INTEGER_BLOB::default();
    unsafe { CryptUnprotectData(&blob(content), None, None, None, None, 0, &mut clear) }?;
    Ok(take(clear))
}

/// The content as Windows reads it.
fn blob(content: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB {
        cbData: content.len() as u32,
        pbData: content.as_ptr().cast_mut(),
    }
}

/// Copies the content that Windows allocated, then frees it.
fn take(blob: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    unsafe {
        let content = slice::from_raw_parts(blob.pbData, blob.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(blob.pbData.cast())));
        content
    }
}
