//! Component and option states, in `%APPDATA%\Notch\settings.ini`
//! (`NotchDev` in a debug build, spec SKL "Debug builds kept apart"): one
//! `id=0|1` line per component, one `id.option=0|1` line per option, one
//! `id.text=<value>` line per text option and, for a component with an item
//! list, `id.ignored=<item>,<item>` (spec GLB "Settings"); then the update
//! checks (spec UPD): `github_updates=0|1` and
//! `github_updates.notified=X.Y.Z`.

use std::path::PathBuf;
use std::{fs, io};

use crate::components::REGISTRY;

pub struct Settings {
    /// One state per `REGISTRY` entry.
    pub enabled: Vec<bool>,
    /// One list per `REGISTRY` entry, one state per option of its descriptor.
    pub options: Vec<Vec<bool>>,
    /// One list per `REGISTRY` entry, one value per text option of its descriptor.
    pub texts: Vec<Vec<String>>,
    /// One list per `REGISTRY` entry: its ignored items (empty without an item list).
    pub ignored: Vec<Vec<String>>,
    /// One pair per `REGISTRY` entry: its editable list's entries and the list
    /// it keeps for itself (`Extras::entries`, `Extras::memory`).
    pub lists: Vec<(Vec<String>, Vec<String>)>,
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
/// Key of the ignored items of a component, after `<component id>.`.
const IGNORED: &str = "ignored";

/// The items of an `ignored` line; an item holds no comma (GitLab project paths).
fn split_items(items: &str) -> Vec<String> {
    items.split(',').map(str::trim).filter(|item| !item.is_empty()).map(String::from).collect()
}

fn path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join(crate::storage::ROOT).join("settings.ini"))
}

fn raw<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().filter_map(|line| line.split_once('=')).find(|(k, _)| k.trim() == key).map(|(_, value)| value.trim())
}

fn value(text: &str, key: &str) -> Option<bool> {
    raw(text, key).map(|value| value != "0")
}

/// A missing file, key or value gives the descriptor's default. In
/// fixed-data mode, the settings come from the mode and the file is not read
/// (spec SKL AC52, AC54).
pub fn load() -> Settings {
    if let Some(mode) = crate::fixed_data::active() {
        return parse(&fixed_data_text(&mode.components));
    }
    parse(&path().and_then(|p| fs::read_to_string(p).ok()).unwrap_or_default())
}

/// The settings of fixed-data mode, as a settings file: the listed components
/// enabled, the others disabled, options at their default, GitLab's review
/// command set so that the Copy buttons show, update checks on.
#[cfg_attr(not(any(test, feature = "fixed-data")), allow(dead_code))]
fn fixed_data_text(components: &[&str]) -> String {
    let mut text: String =
        REGISTRY.iter().map(|descriptor| format!("{}={}
", descriptor.id, u8::from(components.contains(&descriptor.id)))).collect();
    text += "gitlab.review_command=/review
";
    text += &format!("{UPDATES_KEY}=1
");
    text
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
        texts: REGISTRY
            .iter()
            .map(|descriptor| {
                let texts = descriptor.extras.texts.iter();
                texts.map(|option| raw(text, &format!("{}.{}", descriptor.id, option.id)).unwrap_or_default().to_string()).collect()
            })
            .collect(),
        ignored: REGISTRY
            .iter()
            .map(|descriptor| match descriptor.extras.items {
                Some(_) => raw(text, &format!("{}.{IGNORED}", descriptor.id)).map(split_items).unwrap_or_default(),
                None => Vec::new(),
            })
            .collect(),
        lists: REGISTRY
            .iter()
            .map(|descriptor| {
                let list = |id: Option<&str>| id.and_then(|id| raw(text, &format!("{}.{id}", descriptor.id))).map(split_items).unwrap_or_default();
                (list(descriptor.extras.entries.as_ref().map(|entries| entries.id)), list(descriptor.extras.memory))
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
pub fn save(settings: &Settings) -> io::Result<()> {
    let path = path().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "APPDATA is not set"))?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let temp = path.with_extension("ini.tmp");
    fs::write(&temp, text(settings))?;
    fs::rename(&temp, &path)
}

fn text(settings: &Settings) -> String {
    let Settings { enabled, options, texts, ignored, lists, updates } = settings;
    let mut text = String::new();
    for (index, descriptor) in REGISTRY.iter().enumerate() {
        let id = descriptor.id;
        text += &format!("{id}={}\n", u8::from(enabled.get(index).copied().unwrap_or(false)));
        for (option, value) in descriptor.options.iter().zip(options.get(index).into_iter().flatten()) {
            text += &format!("{id}.{}={}\n", option.id, u8::from(*value));
        }
        for (option, value) in descriptor.extras.texts.iter().zip(texts.get(index).into_iter().flatten()) {
            // A line ends the value: an edit control gives none.
            text += &format!("{id}.{}={}\n", option.id, value.replace(['\r', '\n'], " "));
        }
        if descriptor.extras.items.is_some() {
            text += &format!("{id}.{IGNORED}={}\n", ignored.get(index).map(|items| items.join(",")).unwrap_or_default());
        }
        let (entries, memory) = lists.get(index).cloned().unwrap_or_default();
        if let Some(list) = &descriptor.extras.entries {
            text += &format!("{id}.{}={}\n", list.id, entries.join(","));
        }
        if let Some(key) = descriptor.extras.memory {
            text += &format!("{id}.{key}={}\n", memory.join(","));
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
    fn fixed_data_settings_enable_the_listed_components() {
        // SKL AC54: only the listed components are enabled; SKL AC52: GitLab shows its Copy buttons.
        let settings = parse(&fixed_data_text(&["clock", "gitlab"]));
        let enabled: Vec<&str> =
            REGISTRY.iter().zip(&settings.enabled).filter(|(_, on)| **on).map(|(descriptor, _)| descriptor.id).collect();
        assert_eq!(enabled, ["clock", "gitlab"]);
        let gitlab = REGISTRY.iter().position(|descriptor| descriptor.id == "gitlab").unwrap();
        assert_eq!(settings.texts[gitlab], ["/review"]);
        assert!(settings.options.iter().zip(REGISTRY).all(|(options, descriptor)| {
            options.iter().zip(descriptor.options).all(|(value, option)| *value == option.default)
        }));
        assert_eq!(settings.updates, Updates { check: true, notified: None });
    }

    #[test]
    fn first_launch_defaults() {
        // CMP AC9: every component enabled, except the ones that sign in.
        let settings = parse("");
        for (descriptor, enabled) in REGISTRY.iter().zip(&settings.enabled) {
            let signs_in = matches!(descriptor.id, "outlook365" | "outlook365_calendar" | "gmail" | "google_calendar" | "gitlab" | "github" | "github_issues");
            assert_eq!(*enabled, !signs_in, "{}", descriptor.id);
        }
    }

    #[test]
    fn github_lists_survive_a_restart() {
        // GHB AC21: the watched repositories, and the issues opened from Notch.
        let index = REGISTRY.iter().position(|descriptor| descriptor.id == "github").unwrap();
        let mut settings = parse("");
        settings.lists[index] = (vec!["acme/app@1796848305".into(), "o/n@1".into()], vec!["me:I_1".into()]);
        let saved = text(&settings);
        assert!(saved.contains("github.repos=acme/app@1796848305,o/n@1\n"));
        assert!(saved.contains("github.opened=me:I_1\n"));
        assert_eq!(parse(&saved).lists[index], settings.lists[index]);
    }

    #[test]
    fn states_survive_a_restart() {
        // CMP AC8: what is saved is loaded back, every state flipped from its default.
        let defaults = parse("");
        let enabled: Vec<bool> = defaults.enabled.iter().map(|state| !state).collect();
        let options: Vec<Vec<bool>> =
            defaults.options.iter().map(|states| states.iter().map(|state| !state).collect()).collect();
        let loaded = parse(&text(&Settings { enabled: enabled.clone(), options: options.clone(), ..defaults }));
        assert_eq!(loaded.enabled, enabled);
        assert_eq!(loaded.options, options);
    }

    // The measurement build has its own name (SKL AC56).
    #[cfg(not(feature = "fixed-data"))]
    #[test]
    fn debug_builds_keep_their_own_settings() {
        // SKL AC43: tests run in debug builds.
        if let Some(path) = path() {
            assert!(path.ends_with(r"NotchDev\settings.ini"), "{}", path.display());
        }
    }

    #[test]
    fn texts_and_ignored_items_survive_a_restart() {
        // GLB AC17, AC23: the review command and the ignored projects are kept,
        // empty by default.
        let defaults = parse("");
        let gitlab = REGISTRY.iter().position(|descriptor| descriptor.id == "gitlab").unwrap();
        assert_eq!(defaults.texts[gitlab], [String::new()]);
        assert!(defaults.ignored[gitlab].is_empty());
        let mut settings = parse("");
        settings.texts[gitlab] = vec!["/review --deep".into()];
        settings.ignored[gitlab] = vec!["group/one".into(), "group/sub/two".into()];
        let loaded = parse(&text(&settings));
        assert_eq!(loaded.texts, settings.texts);
        assert_eq!(loaded.ignored, settings.ignored);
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
        let loaded = parse(&text(&Settings { updates: updates.clone(), ..defaults }));
        assert_eq!(loaded.updates, updates);
    }
}
