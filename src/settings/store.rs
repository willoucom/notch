//! Component and option states, in `%APPDATA%\Notch\settings.ini`:
//! one `id=0|1` line per component and one `id.option=0|1` line per option.

use std::path::PathBuf;
use std::{fs, io};

use crate::components::REGISTRY;

pub struct Settings {
    /// One state per `REGISTRY` entry.
    pub enabled: Vec<bool>,
    /// One list per `REGISTRY` entry, one state per option of its descriptor.
    pub options: Vec<Vec<bool>>,
}

fn path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("Notch").join("settings.ini"))
}

fn value(text: &str, key: &str) -> Option<bool> {
    text.lines()
        .filter_map(|line| line.split_once('='))
        .find(|(k, _)| k.trim() == key)
        .map(|(_, value)| value.trim() != "0")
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
    }
}

/// Writes through a temporary file then renames it over the old one
/// (`MoveFileExW` with `MOVEFILE_REPLACE_EXISTING`), so a crash never leaves
/// a half-written file.
pub fn save(enabled: &[bool], options: &[Vec<bool>]) -> io::Result<()> {
    let path = path().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "APPDATA is not set"))?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let temp = path.with_extension("ini.tmp");
    fs::write(&temp, text(enabled, options))?;
    fs::rename(&temp, &path)
}

fn text(enabled: &[bool], options: &[Vec<bool>]) -> String {
    let mut text = String::new();
    for ((descriptor, enabled), options) in REGISTRY.iter().zip(enabled).zip(options) {
        text += &format!("{}={}\n", descriptor.id, u8::from(*enabled));
        for (option, value) in descriptor.options.iter().zip(options) {
            text += &format!("{}.{}={}\n", descriptor.id, option.id, u8::from(*value));
        }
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
            let signs_in = matches!(descriptor.id, "outlook365" | "outlook365_calendar" | "gmail");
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
        let loaded = parse(&text(&enabled, &options));
        assert_eq!(loaded.enabled, enabled);
        assert_eq!(loaded.options, options);
    }
}
