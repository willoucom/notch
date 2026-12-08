//! Kept sign-ins of the GitLab component (design "Kept sign-ins"): one
//! generic credential `Notch/GitLab/<username>@<host>` per account (`NotchDev/`
//! in a debug build, spec SKL "Debug builds kept apart"), holding
//! four lines encrypted for the current Windows user: the way in, the base
//! address, the application ID (empty for a token), and the refresh token or
//! the personal access token.

use crate::credentials;

/// After `storage::ROOT` and a slash.
pub const PREFIX: &str = "GitLab/";

#[derive(Clone, Debug, PartialEq)]
pub enum Way {
    /// Browser sign-in with this application ID; the secret is a refresh token.
    OAuth { client_id: String },
    /// The secret is a personal access token.
    Token,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    /// `username@host`, as listed in the settings panel.
    pub account: String,
    pub base: String,
    pub way: Way,
    pub secret: String,
}

impl Kept {
    fn encode(&self) -> String {
        let (way, client_id) = match &self.way {
            Way::OAuth { client_id } => ("oauth", client_id.as_str()),
            Way::Token => ("token", ""),
        };
        format!("{way}\n{}\n{client_id}\n{}", self.base, self.secret)
    }

    fn decode(account: String, text: &str) -> Option<Self> {
        let mut lines = text.split('\n');
        let way = lines.next()?;
        let base = lines.next()?.to_string();
        let client_id = lines.next()?.to_string();
        let secret = lines.next()?.to_string();
        if lines.next().is_some() || base.is_empty() || secret.is_empty() {
            return None;
        }
        let way = match way {
            "oauth" if !client_id.is_empty() => Way::OAuth { client_id },
            "token" => Way::Token,
            _ => return None,
        };
        Some(Self { account, base, way, secret })
    }
}

/// Stores `kept`, replacing the sign-in kept for the same account (spec AC26).
pub fn save(kept: &Kept) -> windows::core::Result<()> {
    credentials::save(PREFIX, &kept.account, &kept.encode()).map(|_| ())
}

/// Every kept sign-in, sorted by account; one that cannot be read is left out.
pub fn load_all() -> Vec<Kept> {
    credentials::load_all(PREFIX).into_iter().filter_map(|(account, text)| Kept::decode(account, &text)).collect()
}

pub fn delete(account: &str) {
    credentials::delete(PREFIX, account);
}

pub fn delete_all() {
    credentials::delete_all(PREFIX);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_sign_in_round_trip() {
        // GLB AC6, AC37: what a restart reads back, with no sign-in and no token to show.
        for way in [Way::OAuth { client_id: "abc".into() }, Way::Token] {
            let kept = Kept {
                account: "ada@example.com/gitlab".into(),
                base: "https://example.com/gitlab".into(),
                way,
                secret: "s3cret".into(),
            };
            assert_eq!(Kept::decode(kept.account.clone(), &kept.encode()), Some(kept));
        }
    }

    #[test]
    fn unreadable_kept_sign_ins_are_left_out() {
        let decode = |text: &str| Kept::decode("a@b".into(), text);
        assert_eq!(decode("oauth\nhttps://gitlab.com\n\nsecret"), None);
        assert_eq!(decode("other\nhttps://gitlab.com\nid\nsecret"), None);
        assert_eq!(decode("token\nhttps://gitlab.com\n\n"), None);
        assert_eq!(decode("token\nhttps://gitlab.com\n\nsecret\nmore"), None);
        assert_eq!(decode("token"), None);
    }
}
