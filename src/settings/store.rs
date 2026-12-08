//! Component and option states, in `%APPDATA%\Notch\settings.ini`
//! (`NotchDev` in a debug build, spec SKL "Debug builds kept apart"):
//! one `id=0|1` line per component and one `id.option=0|1` line per option;
//! then the update checks (spec UPD): `github_updates=0|1` and
//! `github_updates.notified=X.Y.Z`.

use std::path::PathBuf;
use std::{fs, io};

use crate::components::REGISTRY;

pub struct Settings {
    /// One state per `REGISTRY` entry.
    pub enabled: Vec<bool>,
    /// One list per `REGISTRY` entry, one state per option of its descriptor.
    pub options: Vec<Vec<bool>>,
    pub updates: Updates,
}

/// Update checks (spec UPD).
#[derive(Clone, Debug, PartialEq)]
pub struct Updates {
    /// "Check for updates", checked by default (UPD AC8).
    pub check: bool,
    /// The last version notified (UPD AC4).
    pub notified: Option<String>,
}

const UPDATES_KEY: &str = "github_updates";
const NOTIFIED_KEY: &str = "github_updates.notified";

fn path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join(crate::storage::ROOT).join("settings.ini"))
}

fn raw<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().filter_map(|line| line.split_once('=')).find(|(k, _)| k.trim() == key).map(|(_, value)| value.trim())
}

fn value(text: &str, key: &str) -> Option<bool> {
    raw(text, key).map(|value| value != "0")
}

/// A missing file, key or value gives the descriptor's default.
pub fn load() -> Settings {
    parse(&path().and_then(|p| fs::read_to_string(p).ok()).unwrap_or_default())
}

fn parse(text: &str) -> Settings {
    Settings {
        enabled: REGISTRY
            .iter()
            .map(|descriptor| value(text, descriptor.id).unwrap_or(descriptor.enabled_by_default))
            .collect(),
        options: REGISTRY
            .iter()
            .map(|descriptor| {
                descriptor
                    .options
                    .iter()
                    .map(|option| value(text, &format!("{}.{}", descriptor.id, option.id)).unwrap_or(option.default))
                    .collect()
            })
            .collect(),
        updates: Updates {
            check: value(text, UPDATES_KEY).unwrap_or(true),
            notified: raw(text, NOTIFIED_KEY).filter(|version| !version.is_empty()).map(String::from),
        },
    }
}

/// Writes through a temporary file then renames it over the old one
/// (`MoveFileExW` with `MOVEFILE_REPLACE_EXISTING`), so a crash never leaves
/// a half-written file.
pub fn save(enabled: &[bool], options: &[Vec<bool>], updates: &Updates) -> io::Result<()> {
    let path = path().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "APPDATA is not set"))?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let temp = path.with_extension("ini.tmp");
    fs::write(&temp, text(enabled, options, updates))?;
    fs::rename(&temp, &path)
}

fn text(enabled: &[bool], options: &[Vec<bool>], updates: &Updates) -> String {
    let mut text = String::new();
    for ((descriptor, enabled), options) in REGISTRY.iter().zip(enabled).zip(options) {
        text += &format!("{}={}\n", descriptor.id, u8::from(*enabled));
        for (option, value) in descriptor.options.iter().zip(options) {
            text += &format!("{}.{}={}\n", descriptor.id, option.id, u8::from(*value));
        }
    }
    text += &format!("{UPDATES_KEY}={}\n", u8::from(updates.check));
    if let Some(version) = &updates.notified {
        text += &format!("{NOTIFIED_KEY}={version}\n");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_launch_defaults() {
        // CMP AC9: every component enabled, except the ones that sign in.
        let settings = parse("");
        for (descriptor, enabled) in REGISTRY.iter().zip(&settings.enabled) {
            let signs_in = matches!(descriptor.id, "outlook365" | "outlook365_calendar" | "gmail" | "google_calendar");
            assert_eq!(*enabled, !signs_in, "{}", descriptor.id);
        }
    }

    #[test]
    fn states_survive_a_restart() {
        // CMP AC8: what is saved is loaded back, every state flipped from its default.
        let defaults = parse("");
        let enabled: Vec<bool> = defaults.enabled.iter().map(|state| !state).collect();
        let options: Vec<Vec<bool>> =
            defaults.options.iter().map(|states| states.iter().map(|state| !state).collect()).collect();
        let loaded = parse(&text(&enabled, &options, &defaults.updates));
        assert_eq!(loaded.enabled, enabled);
        assert_eq!(loaded.options, options);
    }

    #[test]
    fn debug_builds_keep_their_own_settings() {
        // SKL AC43: tests run in debug builds.
        if let Some(path) = path() {
            assert!(path.ends_with(r"NotchDev\settings.ini"), "{}", path.display());
        }
    }

    #[test]
    fn update_checks_on_at_first_launch() {
        // UPD AC8, CMP AC20: "Check for updates" checked, nothing notified yet.
        assert_eq!(parse("").updates, Updates { check: true, notified: None });
    }

    #[test]
    fn update_settings_survive_a_restart() {
        // CMP AC22: unchecked stays unchecked; UPD AC4: the notified version is kept.
        let defaults = parse("");
        let updates = Updates { check: false, notified: Some("0.2.0".into()) };
        let loaded = parse(&text(&defaults.enabled, &defaults.options, &updates));
        assert_eq!(loaded.updates, updates);
    }
}
