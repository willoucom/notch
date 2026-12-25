use std::{fs, io, path::Path, rc::Rc};

use serde_json::{Value, json};
use slint::ComponentHandle;

use crate::{IslandWindow, NotificationWindow, Palette, System, Theme};

/// The values of the key `theme` of the settings file, in the order of the
/// items of the combo box.
const THEMES: [&str; 4] = ["auto", "light", "dark", "black"];

/// The index of `auto` in `THEMES`.
const AUTO: usize = 0;

/// Gives the application the theme, the automatic start and the permanent
/// reduction of the settings file, then keeps in this file the ones that the
/// user chooses.
pub fn start(island: &IslandWindow, notification: &NotificationWindow, system: Rc<dyn System>) {
    let file = system.settings_file();
    let settings = read_settings(&file);
    island.invoke_choose_theme(theme(&settings).unwrap_or(AUTO) as i32);
    share_theme(island, notification);
    island.set_startup(settings["startup"].as_bool().unwrap_or(true));
    update_startup_entry(island, &*system);
    island.set_permanent_reduction(settings["reduced"].as_bool().unwrap_or(false));

    let weak = island.as_weak();
    let weak_notification = notification.as_weak();
    let theme_file = file.clone();
    island.on_theme_selected(move || {
        let island = weak.unwrap();
        share_theme(&island, &weak_notification.unwrap());
        save(&island, &theme_file);
    });

    let weak = island.as_weak();
    let startup_file = file.clone();
    island.on_startup_changed(move || {
        let island = weak.unwrap();
        save(&island, &startup_file);
        update_startup_entry(&island, &*system);
    });

    let weak = island.as_weak();
    island.on_permanent_reduction_changed(move || save(&weak.unwrap(), &file));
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

fn save(island: &IslandWindow, file: &Path) {
    let settings = json!({
        "theme": THEMES[island.get_theme() as usize],
        "startup": island.get_startup(),
        "reduced": island.get_permanent_reduction(),
    });
    // A file that cannot be written changes nothing for the user: the options
    // are kept until the application stops.
    let _ = write_settings(file, &settings);
}

fn write_settings(file: &Path, settings: &Value) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(file, settings.to_string())
}
