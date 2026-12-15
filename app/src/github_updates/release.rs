//! What GitHub says about the latest release (spec UPD, design D2, D5).

use std::fmt;

/// Where `releases/latest` redirects to, before the tag.
const TAG_PREFIX: &str = "https://github.com/willoucom/notch/releases/tag/";

/// `X.Y.Z`, ordered as three numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(u32, u32, u32);

impl Version {
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('.').map(|part| part.parse::<u32>().ok());
        let version = Self(parts.next()??, parts.next()??, parts.next()??);
        parts.next().is_none().then_some(version)
    }

    /// The version of this build: the release run sets it from the tag (spec REL).
    pub fn running() -> Option<Self> {
        Self::parse(env!("CARGO_PKG_VERSION"))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// The version of the latest release, from the `Location` that
/// `releases/latest` redirects to. `None` for anything else (UPD AC10).
pub fn from_location(location: &str) -> Option<Version> {
    Version::parse(location.strip_prefix(TAG_PREFIX)?.strip_prefix('v')?)
}

/// A newer version is notified once (UPD AC1, AC4, AC5).
pub fn should_notify(running: Version, latest: Version, notified: Option<Version>) -> bool {
    latest > running && notified != Some(latest)
}

/// The version the update icon offers: the latest one while it is newer,
/// whether it was notified or not (UPD AC14, AC15, AC19).
pub fn available(running: Version, latest: Version) -> Option<Version> {
    (latest > running).then_some(latest)
}

/// The hash in a `.sha256` file written by `sha256sum`: its first field, in
/// hexadecimal.
pub fn checksum(file: &str) -> Option<[u8; 32]> {
    let hex = file.split_whitespace().next()?.as_bytes();
    if hex.len() != 64 {
        return None;
    }
    let mut hash = [0u8; 32];
    for (byte, pair) in hash.iter_mut().zip(hex.chunks(2)) {
        *byte = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
    }
    Some(hash)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(version("0.10.0") > version("0.9.9"));
        assert!(version("1.0.0") > version("0.99.99"));
        // REL: calendar versions are newer than the earlier 0.x ones and
        // compare month by month as numbers.
        assert!(version("2026.12.0") > version("0.2.0"));
        assert!(version("2026.12.0") > version("2026.9.0"));
        assert!(version("2027.1.0") > version("2026.12.10"));
        assert_eq!(version("0.2.0").to_string(), "0.2.0");
        assert_eq!(Version::parse("0.2"), None);
        assert_eq!(Version::parse("0.2.0.1"), None);
        assert_eq!(Version::parse("0.2.x"), None);
    }

    #[test]
    fn running_version_parses() {
        assert!(Version::running().is_some());
    }

    #[test]
    fn latest_version_from_the_redirect() {
        // UPD AC1: the tag GitHub redirects to gives the latest version.
        let location = "https://github.com/willoucom/notch/releases/tag/v0.2.0";
        assert_eq!(from_location(location), Some(version("0.2.0")));
    }

    #[test]
    fn unexpected_redirect_is_a_failed_check() {
        // UPD AC10: anything else than a release tag of Notch gives no version.
        assert_eq!(from_location("https://github.com/willoucom/notch/releases"), None);
        assert_eq!(from_location("https://github.com/other/notch/releases/tag/v0.2.0"), None);
        assert_eq!(from_location("https://github.com/willoucom/notch/releases/tag/test"), None);
        assert_eq!(from_location("https://github.com/willoucom/notch/releases/tag/0.2.0"), None);
    }

    #[test]
    fn newer_version_is_notified() {
        // UPD AC1.
        assert!(should_notify(version("0.1.0"), version("0.2.0"), None));
    }

    #[test]
    fn same_or_older_version_is_not_notified() {
        // UPD AC5.
        assert!(!should_notify(version("0.2.0"), version("0.2.0"), None));
        assert!(!should_notify(version("0.3.0"), version("0.2.0"), None));
    }

    #[test]
    fn a_version_is_notified_once() {
        // UPD AC4: not again for the same version, again for a newer one.
        assert!(!should_notify(version("0.1.0"), version("0.2.0"), Some(version("0.2.0"))));
        assert!(should_notify(version("0.1.0"), version("0.3.0"), Some(version("0.2.0"))));
    }

    #[test]
    fn newer_version_is_offered_even_once_notified() {
        // UPD AC14, AC15: the icon offers a newer version, notified or not.
        assert_eq!(available(version("0.1.0"), version("0.2.0")), Some(version("0.2.0")));
        // UPD AC19: none for the running version or an older one.
        assert_eq!(available(version("0.2.0"), version("0.2.0")), None);
        assert_eq!(available(version("0.3.0"), version("0.2.0")), None);
    }

    #[test]
    fn checksum_file_of_sha256sum() {
        // UPD AC6: the published hash is read from the `.sha256` file.
        let hex = "00ff".repeat(16);
        let hash = checksum(&format!("{hex}  notch-setup-0.2.0.exe\n")).unwrap();
        assert_eq!(hash[0], 0x00);
        assert_eq!(hash[1], 0xff);
        assert_eq!(checksum("abc  notch-setup-0.2.0.exe"), None);
        assert_eq!(checksum(&format!("{}  file", "zz".repeat(32))), None);
        assert_eq!(checksum(""), None);
    }
}
