use std::{fs, io, path::Path};

use serde_json::{Value, json};

use crate::{IslandWindow, System};

/// The values of the key `theme` of the settings file, in the order of the
/// items of the combo box.
const THEMES: [&str; 4] = ["auto", "light", "dark", "black"];

/// The index of `auto` in `THEMES`.
const AUTO: usize = 0;

/// Gives the island and the panel the theme of the settings file, then keeps
/// in this file the one that the user selects.
pub fn start(island: &IslandWindow, system: &dyn System) {
    let file = system.settings_file();
    island.invoke_choose_theme(read_theme(&file).unwrap_or(AUTO) as i32);
    island.on_theme_selected(move |index| {
        // A file that cannot be written changes nothing for the user: the
        // theme is kept until the application stops.
        let _ = write_theme(&file, index as usize);
    });
}

/// The index of the theme that the settings file gives, if it gives one.
fn read_theme(file: &Path) -> Option<usize> {
    let content = fs::read(file).ok()?;
    let settings: Value = serde_json::from_slice(&content).ok()?;
    let theme = settings.get("theme")?.as_str()?;
    THEMES.iter().position(|name| *name == theme)
}

fn write_theme(file: &Path, index: usize) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(file, json!({ "theme": THEMES[index] }).to_string())
}
