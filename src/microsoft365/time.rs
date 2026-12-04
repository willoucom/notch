//! Times exchanged with Microsoft Graph: UTC `SYSTEMTIME`, `FILETIME` ticks
//! (100 ns since 1601) for arithmetic, ISO 8601 text.

use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTime};

pub const SECOND: u64 = 10_000_000;
pub const MINUTE: u64 = 60 * SECOND;
pub const DAY: u64 = 24 * 60 * MINUTE;

/// Current UTC time in ticks.
pub fn now() -> u64 {
    let time = unsafe { GetSystemTimeAsFileTime() };
    (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)
}

pub fn ticks(time: &SYSTEMTIME) -> Option<u64> {
    let mut file = FILETIME::default();
    unsafe { SystemTimeToFileTime(time, &mut file) }.ok()?;
    Some((u64::from(file.dwHighDateTime) << 32) | u64::from(file.dwLowDateTime))
}

pub fn system(ticks: u64) -> SYSTEMTIME {
    let file = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let mut time = SYSTEMTIME::default();
    let _ = unsafe { FileTimeToSystemTime(&file, &mut time) };
    time
}

/// Local time of a UTC time (the UTC time itself if the conversion fails).
pub fn local(utc: &SYSTEMTIME) -> SYSTEMTIME {
    let mut local = SYSTEMTIME::default();
    match unsafe { SystemTimeToTzSpecificLocalTime(None, utc, &mut local) } {
        Ok(()) => local,
        Err(_) => *utc,
    }
}

/// `2026-12-04T10:15:00Z`.
pub fn iso(time: &SYSTEMTIME) -> String {
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        time.wYear, time.wMonth, time.wDay, time.wHour, time.wMinute, time.wSecond
    )
}

/// `2026-12-04T10:15:00Z` or `2026-12-04T10:15:00.0000000` (Graph returns UTC;
/// fractions and suffix are ignored).
pub fn parse_utc(text: &str) -> Option<SYSTEMTIME> {
    let number = |range: std::ops::Range<usize>| text.get(range)?.parse::<u16>().ok();
    if text.get(4..5) != Some("-") || text.get(10..11) != Some("T") {
        return None;
    }
    Some(SYSTEMTIME {
        wYear: number(0..4)?,
        wMonth: number(5..7)?,
        wDay: number(8..10)?,
        wHour: number(11..13)?,
        wMinute: number(14..16)?,
        wSecond: number(17..19)?,
        wMilliseconds: 0,
        wDayOfWeek: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_graph_dates() {
        let t = parse_utc("2026-12-04T09:05:33Z").unwrap();
        assert_eq!((t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond), (2026, 12, 4, 9, 5, 33));
        let t = parse_utc("2026-12-04T14:30:00.0000000").unwrap();
        assert_eq!((t.wHour, t.wMinute), (14, 30));
        assert!(parse_utc("garbage").is_none());
    }

    #[test]
    fn ticks_round_trip() {
        let t = parse_utc("2026-12-04T09:05:33Z").unwrap();
        let later = ticks(&t).unwrap() + DAY + MINUTE;
        assert_eq!(iso(&system(later)), "2026-12-05T09:06:33Z");
    }
}
