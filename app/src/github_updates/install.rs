//! Download, checksum check and launch of a new installer (spec UPD, design D5).

use std::fs;
use std::path::Path;

use windows::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
use windows::core::{HSTRING, PCWSTR, w};

use super::http::Client;
use super::release::{self, Version};

/// Silent, no message box, and Notch started again once installed
/// (`installer/notch.iss`, `/RELAUNCH`).
const ARGUMENTS: PCWSTR = w!("/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /RELAUNCH=1");

/// Downloads the installer of `version`, checks it and starts it; the
/// installer then closes Notch. The cause when nothing was started (UPD AC6,
/// LOG AC8).
pub fn install(version: Version) -> Result<(), String> {
    let dir = std::env::temp_dir().join("Notch");
    // What a previous update left.
    let _ = fs::remove_dir_all(&dir);
    let started = download_and_start(&dir, version);
    if started.is_err() {
        let _ = fs::remove_dir_all(&dir);
    }
    started
}

fn download_and_start(dir: &Path, version: Version) -> Result<(), String> {
    let network = |error: windows::core::Error| format!("{:#010x} {}", error.code().0, error.message());
    let client = Client::new().map_err(network)?;
    let name = format!("notch-setup-{version}.exe");
    let path = format!("/willoucom/notch/releases/download/v{version}/{name}");
    let installer = client.get(&path).map_err(|error| format!("installer: {}", network(error)))?;
    let checksum = client.get(&format!("{path}.sha256")).map_err(|error| format!("checksum: {}", network(error)))?;
    let expected = std::str::from_utf8(&checksum).ok().and_then(release::checksum).ok_or("checksum file not readable")?;
    if !matches(&installer, &expected) {
        return Err("the installer does not match its checksum".into());
    }
    fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    let file = dir.join(name);
    fs::write(&file, &installer).map_err(|error| error.to_string())?;
    let instance =
        unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(file.as_os_str()), ARGUMENTS, PCWSTR::null(), SW_HIDE) };
    // Above 32: started.
    if instance.0 as isize > 32 { Ok(()) } else { Err(format!("the installer could not start ({})", instance.0 as isize)) }
}

/// True when the SHA-256 of `data` is `expected`.
fn matches(data: &[u8], expected: &[u8; 32]) -> bool {
    let mut hash = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut hash) }.is_ok() && hash == *expected
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installer_is_checked_against_its_checksum() {
        // UPD AC6: the SHA-256 of "abc" (FIPS 180-2 test vector) matches, any other does not.
        let expected =
            release::checksum("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  abc").unwrap();
        assert!(matches(b"abc", &expected));
        assert!(!matches(b"abd", &expected));
    }
}
