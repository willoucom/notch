//! Kept sign-ins of the GitHub component (design D7): one generic credential
//! `Notch/GitHub/<login>` per account (`NotchDev/` in a debug build, spec SKL
//! "Debug builds kept apart"), holding two lines encrypted for the current
//! Windows user: the refresh token and the baseline, the Unix time the account
//! was added. The access token is kept in memory only.

use crate::credentials;
use crate::fixed_data;

/// After `storage::ROOT` and a slash.
pub const PREFIX: &str = "GitHub/";

#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub login: String,
    pub refresh: String,
    /// Unix seconds: what happened before is not new (spec AC12).
    pub baseline: i64,
}

impl Kept {
    fn encode(&self) -> String {
        format!("{}\n{}", self.refresh, self.baseline)
    }

    fn decode(login: String, text: &str) -> Option<Self> {
        let (refresh, baseline) = text.split_once('\n')?;
        let baseline = baseline.parse().ok()?;
        (!refresh.is_empty() && !refresh.contains('\n') && !login.is_empty())
            .then(|| Self { login, refresh: refresh.to_string(), baseline })
    }
}

/// Stores `kept`, replacing the sign-in kept for the same login (spec AC3).
/// In fixed-data mode (spec SKL), nothing is written.
pub fn save(kept: &Kept) -> windows::core::Result<()> {
    if fixed_data::active().is_some() {
        return Ok(());
    }
    credentials::save(PREFIX, &kept.login, &kept.encode()).map(|_| ())
}

/// Every kept sign-in, sorted by login; one that cannot be read is left out.
pub fn load_all() -> Vec<Kept> {
    let kept = fixed_data::kept_sign_ins(PREFIX).unwrap_or_else(|| credentials::load_all(PREFIX));
    kept.into_iter().filter_map(|(login, text)| Kept::decode(login, &text)).collect()
}

pub fn delete(login: &str) {
    if fixed_data::active().is_none() {
        credentials::delete(PREFIX, login);
    }
}

pub fn delete_all() {
    if fixed_data::active().is_none() {
        credentials::delete_all(PREFIX);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_sign_in_round_trip() {
        // GHB AC2: what a restart reads back, with no sign-in asked.
        let kept = Kept { login: "octo".into(), refresh: "ghr_secret".into(), baseline: 1_796_848_305 };
        assert_eq!(Kept::decode("octo".into(), &kept.encode()), Some(kept));
    }

    #[test]
    fn unreadable_kept_sign_ins_are_left_out() {
        let decode = |text: &str| Kept::decode("octo".into(), text);
        assert_eq!(decode("ghr_secret"), None);
        assert_eq!(decode("\n1796848305"), None);
        assert_eq!(decode("ghr_secret\nsoon"), None);
        assert_eq!(decode("ghr_secret\n1\nmore"), None);
        assert_eq!(Kept::decode(String::new(), "ghr_secret\n1"), None);
    }
}
