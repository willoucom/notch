use std::{fs, io, path::Path, rc::Rc};

use serde_json::{Value, json};
use slint::ComponentHandle;

use crate::{IslandWindow, System};

/// The values of the key `theme` of the settings file, in the order of the
/// items of the combo box.
const THEMES: [&str; 4] = ["auto", "light", "dark", "black"];

/// The index of `auto` in `THEMES`.
const AUTO: usize = 0;

/// Gives the application the theme and the automatic start of the settings
/// file, then keeps in this file the ones that the user chooses.
pub fn start(island: &IslandWindow, system: Rc<dyn System>) {
    let file = system.settings_file();
    let settings = read_settings(&file);
    island.invoke_choose_theme(theme(&settings).unwrap_or(AUTO) as i32);
    island.set_startup(settings["startup"].as_bool().unwrap_or(true));
    update_startup_entry(island, &*system);

    let weak = island.as_weak();
    let theme_file = file.clone();
    island.on_theme_selected(move || save(&weak.unwrap(), &theme_file));

    let weak = island.as_weak();
    island.on_startup_changed(move || {
        let island = weak.unwrap();
        save(&island, &file);
        update_startup_entry(&island, &*system);
    });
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
