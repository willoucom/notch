//! Kept sign-ins (spec GML, design D2 and D7): one per account, its refresh
//! token encrypted with `CryptProtectData` for the current Windows user, in a
//! generic credential `Notch/Gmail/<address>` of the Windows Credential
//! Manager, where the user can see and delete it. The kept sign-ins are the
//! list of accounts.

use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Credentials::{
    CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredEnumerateW, CredFree, CredWriteW,
};
use windows::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};
use windows::core::{HSTRING, PWSTR, Result};

const PREFIX: &str = "Notch/Gmail/";

/// Encrypts and stores the refresh token of `address`, replacing the one kept
/// for it. Returns the encrypted size in bytes.
pub fn save(address: &str, refresh_token: &str) -> Result<usize> {
    let mut blob = protect(refresh_token.as_bytes())?;
    let mut target: Vec<u16> = format!("{PREFIX}{address}").encode_utf16().chain(Some(0)).collect();
    let credential = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target.as_mut_ptr()),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    unsafe { CredWriteW(&credential, 0)? };
    Ok(blob.len())
}

/// Every kept sign-in, `(address, refresh token)`, sorted by address. A
/// credential that cannot be decrypted is left out.
pub fn load_all() -> Vec<(String, String)> {
    let mut count = 0u32;
    let mut credentials: *mut *mut CREDENTIALW = std::ptr::null_mut();
    let filter = HSTRING::from(format!("{PREFIX}*"));
    if unsafe { CredEnumerateW(&filter, None, &mut count, &mut credentials) }.is_err() {
        return Vec::new();
    }
    // SAFETY: CredEnumerateW succeeded: `credentials` points to `count`
    // credentials, freed at once below.
    let mut accounts: Vec<(String, String)> = unsafe {
        let list = std::slice::from_raw_parts(credentials, count as usize)
            .iter()
            .filter_map(|credential| {
                let credential = &**credential;
                let target = credential.TargetName.to_string().ok()?;
                let address = target.strip_prefix(PREFIX)?.to_string();
                let blob = std::slice::from_raw_parts(credential.CredentialBlob, credential.CredentialBlobSize as usize);
                let token = String::from_utf8(unprotect(blob).ok()?).ok()?;
                Some((address, token))
            })
            .collect();
        CredFree(credentials.cast());
        list
    };
    accounts.sort();
    accounts
}

/// Deletes the kept sign-in of `address`; nothing to do when there is none.
pub fn delete(address: &str) {
    unsafe {
        let _ = CredDeleteW(&HSTRING::from(format!("{PREFIX}{address}")), CRED_TYPE_GENERIC, None);
    }
}

/// Deletes every kept sign-in.
pub fn delete_all() {
    for (address, _) in load_all() {
        delete(&address);
    }
}

fn protect(data: &[u8]) -> Result<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr().cast_mut() };
    let mut output = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptProtectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut output)?;
        Ok(take(output))
    }
}

fn unprotect(data: &[u8]) -> Result<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr().cast_mut() };
    let mut output = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut output)?;
        Ok(take(output))
    }
}

/// Copies a blob allocated by DPAPI and frees it.
unsafe fn take(blob: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    unsafe {
        let bytes = std::slice::from_raw_parts(blob.pbData, blob.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(blob.pbData.cast())));
        bytes
    }
}
