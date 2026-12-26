use std::{
    cell::RefCell,
    fs, io,
    path::{Path, PathBuf},
    rc::Rc,
};

use serde_json::{Map, Value, json};
use slint::{ComponentHandle, Weak};

use crate::{IslandWindow, NotificationWindow, Palette, System, Theme};

/// The values of the key `theme` of the settings file, in the order of the
/// items of the combo box.
const THEMES: [&str; 4] = ["auto", "light", "dark", "black"];

/// The index of `auto` in `THEMES`.
const AUTO: usize = 0;

/// The settings file, for the domains that add keys to it.
pub struct Options {
    island: Weak<IslandWindow>,
    file: PathBuf,
    /// The content of the settings file when the application starts, or `Null`
    /// when it gives no JSON.
    initial: Value,
    /// The keys that the domains add, with their current values.
    domain_values: RefCell<Map<String, Value>>,
}

impl Options {
    /// The value that the settings file gives for this key when the application
    /// starts, or `Null` when it gives none.
    pub fn initial_value(&self, key: &str) -> &Value {
        &self.initial[key]
    }

    /// Gives this key of a domain its value, which the next `save` writes.
    pub fn set_domain_value(&self, key: &str, value: Value) {
        self.domain_values.borrow_mut().insert(key.into(), value);
    }

    /// Writes the settings file.
    pub fn save(&self) {
        let island = self.island.unwrap();
        let mut settings = self.domain_values.borrow().clone();
        settings.insert("theme".into(), json!(THEMES[island.get_theme() as usize]));
        settings.insert("startup".into(), json!(island.get_startup()));
        settings.insert("reduced".into(), json!(island.get_permanent_reduction()));
        // A file that cannot be written changes nothing for the user: the
        // options are kept until the application stops.
        let _ = write_settings(&self.file, &Value::Object(settings));
    }
}

/// Gives the application the theme, the automatic start and the permanent
/// reduction of the settings file, then keeps in this file the ones that the
/// user chooses.
pub fn start(
    island: &IslandWindow,
    notification: &NotificationWindow,
    system: Rc<dyn System>,
) -> Rc<Options> {
    let file = system.settings_file();
    let options = Rc::new(Options {
        island: island.as_weak(),
        initial: read_settings(&file),
        file,
        domain_values: RefCell::default(),
    });
    let settings = &options.initial;
    island.invoke_choose_theme(theme(settings).unwrap_or(AUTO) as i32);
    share_theme(island, notification);
    island.set_startup(settings["startup"].as_bool().unwrap_or(true));
    update_startup_entry(island, &*system);
    island.set_permanent_reduction(settings["reduced"].as_bool().unwrap_or(false));

    let weak = island.as_weak();
    let weak_notification = notification.as_weak();
    let saving = options.clone();
    island.on_theme_selected(move || {
        share_theme(&weak.unwrap(), &weak_notification.unwrap());
        saving.save();
    });

    let weak = island.as_weak();
    let saving = options.clone();
    island.on_startup_changed(move || {
        saving.save();
        update_startup_entry(&weak.unwrap(), &*system);
    });

    let saving = options.clone();
    island.on_permanent_reduction_changed(move || saving.save());

    options
}

/// Gives the notification the theme of the island and of the panel: each window
/// has its own `Palette` and its own `Theme`.
fn share_theme(island: &IslandWindow, notification: &NotificationWindow) {
    notification
        .global::<Palette>()
        .set_color_scheme(island.global::<Palette>().get_color_scheme());
    notification
        .global::<Theme>()
        .set_black(island.global::<Theme>().get_black());
}

/// The content of the settings file, or `Null` when it gives no JSON.
fn read_settings(file: &Path) -> Value {
    fs::read(file)
        .ok()
        .and_then(|content| serde_json::from_slice(&content).ok())
        .unwrap_or_default()
}

/// The index of the theme that the settings give, if they give one.
fn theme(settings: &Value) -> Option<usize> {
    let theme = settings["theme"].as_str()?;
    THEMES.iter().position(|name| *name == theme)
}

/// Writes or deletes the startup entry, as the automatic start is on or off.
fn update_startup_entry(island: &IslandWindow, system: &dyn System) {
    if island.get_startup() {
        system.write_startup_entry();
    } else {
        system.delete_startup_entry();
    }
}

fn write_settings(file: &Path, settings: &Value) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(file, settings.to_string())
}
