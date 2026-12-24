//! The dates and the times in the formats of Windows.

use windows::{
    Win32::{
        Foundation::SYSTEMTIME,
        Globalization::{
            ENUM_DATE_FORMATS_FLAGS, GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS,
        },
    },
    core::{HSTRING, PCWSTR},
};

/// `time` in the short time format `format`, without its seconds.
pub fn short_time(time: &SYSTEMTIME, format: &str) -> String {
    let mut text = [0u16; 128];
    let length = unsafe {
        GetTimeFormatEx(
            // The locale of the user, which names the time markers.
            PCWSTR::null(),
            TIME_NOSECONDS,
            Some(time),
            &HSTRING::from(format),
            Some(&mut text),
        )
    };
    assert!(length > 0, "Windows formats the time with {format:?}");
    String::from_utf16_lossy(&text[..length as usize - 1])
}

/// The day of `time` in the short date format `format`.
pub fn short_date(time: &SYSTEMTIME, format: &str) -> String {
    let mut text = [0u16; 128];
    let length = unsafe {
        GetDateFormatEx(
            // The locale of the user, which names the days and the months.
            PCWSTR::null(),
            ENUM_DATE_FORMATS_FLAGS::default(),
            Some(time),
            &HSTRING::from(format),
            Some(&mut text),
            PCWSTR::null(),
        )
    };
    assert!(length > 0, "Windows formats the date with {format:?}");
    String::from_utf16_lossy(&text[..length as usize - 1])
}
