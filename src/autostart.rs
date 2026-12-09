//! Start at sign-in (spec SKL). Windows' own registry values are the only
//! source of truth, shared with the installer (spec INS) and with Windows
//! Settings > Apps > Startup: nothing is stored in `settings.ini`.

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, MAX_PATH, WIN32_ERROR};
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Registry::*;
use windows::core::{PCWSTR, Result, w};

/// Per-user list of programs Windows starts at sign-in.
const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
/// Written by Windows Settings and Task Manager when a startup app is turned off or on.
const STARTUP_APPROVED: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run");
/// Value name in both keys, `storage::ROOT`: `installer/notch.iss` writes
/// `Notch`, and a debug build (SKL "Debug builds kept apart") or the
/// measurement build (SKL AC56) leaves it alone.
const VALUE_NAME: PCWSTR = if cfg!(feature = "fixed-data") {
    w!("NotchMeasure")
} else if cfg!(debug_assertions) {
    w!("NotchDev")
} else {
    w!("Notch")
};

/// True when Notch will start at the next sign-in: the `Run` value exists and
/// Windows does not mark it as turned off (CMP AC14, AC15).
pub fn is_enabled() -> bool {
    let exists = unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, VALUE_NAME, RRF_RT_REG_SZ, None, None, None) }.is_ok();
    exists && approved(startup_approved_flag())
}

/// Turns start at sign-in on with the running executable, or off (SKL AC12, AC13).
/// Per-user keys only: no elevation (CMP AC16).
pub fn set_enabled(enabled: bool) -> Result<()> {
    if enabled {
        let command: Vec<u16> = format!("\"{}\"", current_exe()?).encode_utf16().chain(Some(0)).collect();
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN,
                VALUE_NAME,
                REG_SZ.0,
                Some(command.as_ptr().cast()),
                (command.len() * size_of::<u16>()) as u32,
            )
        }
        .ok()?;
    } else {
        delete(RUN)?;
    }
    // Enabling clears a previous "off" from Windows Settings, which would
    // otherwise silently override the box.
    delete(STARTUP_APPROVED)
}

fn delete(key: PCWSTR) -> Result<()> {
    let error = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key, VALUE_NAME) };
    if error == ERROR_FILE_NOT_FOUND { Ok(()) } else { error.ok() }
}

fn current_exe() -> Result<String> {
    let mut buffer = vec![0u16; MAX_PATH as usize];
    loop {
        let len = unsafe { GetModuleFileNameW(None, &mut buffer) } as usize;
        if len == 0 {
            return Err(windows::core::Error::from_thread());
        }
        if len < buffer.len() {
            return Ok(String::from_utf16_lossy(&buffer[..len]));
        }
        buffer.resize(buffer.len() * 2, 0);
    }
}

/// First byte of the `StartupApproved` value, if any.
fn startup_approved_flag() -> Option<u8> {
    let mut data = [0u8; 12];
    let mut size = data.len() as u32;
    let error: WIN32_ERROR = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            STARTUP_APPROVED,
            VALUE_NAME,
            RRF_RT_REG_BINARY,
            None,
            Some(data.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    (error.is_ok() && size > 0).then_some(data[0])
}

/// An absent value or an even first byte (`02`, `06`) means enabled; an odd
/// one (`03`, `07`) means the user turned Notch off in Windows Settings.
fn approved(flag: Option<u8>) -> bool {
    flag.is_none_or(|byte| byte & 1 == 0)
}

#[cfg(test)]
mod tests {
    use super::{VALUE_NAME, approved};

    #[test]
    fn startup_approved_flag() {
        assert!(approved(None));
        assert!(approved(Some(0x02)));
        assert!(approved(Some(0x06)));
        assert!(!approved(Some(0x03)));
        assert!(!approved(Some(0x07)));
    }

    #[test]
    #[cfg(not(feature = "fixed-data"))]
    fn debug_builds_keep_their_own_start_at_sign_in() {
        // SKL "Debug builds kept apart": the tests run a debug build.
        assert_eq!(unsafe { VALUE_NAME.to_string() }.unwrap(), "NotchDev");
    }

    #[test]
    #[cfg(feature = "fixed-data")]
    fn the_measurement_build_keeps_its_own_start_at_sign_in() {
        // SKL AC56: its settings panel never turns the installed Notch's on or off.
        assert_eq!(unsafe { VALUE_NAME.to_string() }.unwrap(), "NotchMeasure");
    }
}
