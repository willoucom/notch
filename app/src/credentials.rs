//! Kept sign-ins (spec GML, design D2 and D7; spec GLB, design "Kept
//! sign-ins"): one per account, its secret encrypted with `CryptProtectData`
//! for the current Windows user, in a generic credential
//! `<ROOT>/<prefix><address>` of the Windows Credential Manager, where the user
//! can see and delete it. The kept sign-ins of a prefix are the list of
//! accounts of one component (e.g. `Notch/Gmail/`, `Notch/GitLab/` in a release
//! build, `NotchDev/Gmail/`, `NotchDev/GitLab/` in a debug build: spec SKL,
//! "Debug builds kept apart").
//!
//! Self-contained: also compiled by the probes in `examples/`.

use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Credentials::{
    CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredEnumerateW, CredFree, CredWriteW,
};
use windows::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};
use windows::core::{HSTRING, PWSTR, Result};

use crate::storage::ROOT;

/// The target names of the kept sign-ins of `prefix` start with this (SKL AC44).
fn start(prefix: &str) -> String {
    format!("{ROOT}/{prefix}")
}

/// Encrypts and stores the refresh token of `address`, replacing the one kept
/// for it. Returns the encrypted size in bytes.
pub fn save(prefix: &str, address: &str, refresh_token: &str) -> Result<usize> {
    let mut blob = protect(refresh_token.as_bytes())?;
    let mut target: Vec<u16> = format!("{}{address}", start(prefix)).encode_utf16().chain(Some(0)).collect();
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
pub fn load_all(prefix: &str) -> Vec<(String, String)> {
    let mut count = 0u32;
    let mut credentials: *mut *mut CREDENTIALW = std::ptr::null_mut();
    let start = start(prefix);
    let filter = HSTRING::from(format!("{start}*"));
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
                let address = target.strip_prefix(start.as_str())?.to_string();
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
pub fn delete(prefix: &str, address: &str) {
    unsafe {
        let _ = CredDeleteW(&HSTRING::from(format!("{}{address}", start(prefix))), CRED_TYPE_GENERIC, None);
    }
}

/// Deletes every kept sign-in of `prefix`, and only those.
pub fn delete_all(prefix: &str) {
    for (address, _) in load_all(prefix) {
        delete(prefix, &address);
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

// The measurement build has its own name (SKL AC56).
#[cfg(all(test, not(feature = "fixed-data")))]
mod tests {
    use super::*;

    #[test]
    fn debug_builds_keep_their_own_sign_ins() {
        // SKL AC44: tests run in debug builds.
        assert_eq!(start(crate::google::GMAIL.prefix), "NotchDev/Gmail/");
        assert_eq!(start(crate::google::GOOGLE_CALENDAR.prefix), "NotchDev/GoogleCalendar/");
        assert_eq!(start(crate::gitlab::store::PREFIX), "NotchDev/GitLab/");
    }
}