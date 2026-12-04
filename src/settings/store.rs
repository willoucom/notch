//! Enabled state of each component, in `%APPDATA%\Notch\settings.ini`:
//! one `id=0|1` line per component.

use std::path::PathBuf;
use std::{fs, io};

use crate::components::REGISTRY;

fn path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("Notch").join("settings.ini"))
}

/// One state per `REGISTRY` entry. Missing file, key or value means enabled.
pub fn load() -> Vec<bool> {
    let text = path().and_then(|p| fs::read_to_string(p).ok()).unwrap_or_default();
    REGISTRY
        .iter()
        .map(|descriptor| {
            text.lines()
                .filter_map(|line| line.split_once('='))
                .find(|(key, _)| key.trim() == descriptor.id)
                .map_or(true, |(_, value)| value.trim() != "0")
        })
        .collect()
}

/// Writes through a temporary file then renames it over the old one
/// (`MoveFileExW` with `MOVEFILE_REPLACE_EXISTING`), so a crash never leaves
/// a half-written file.
pub fn save(states: &[bool]) -> io::Result<()> {
    let path = path().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "APPDATA is not set"))?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let text: String = REGISTRY
        .iter()
        .zip(states)
        .map(|(descriptor, enabled)| format!("{}={}\n", descriptor.id, u8::from(*enabled)))
        .collect();
    let temp = path.with_extension("ini.tmp");
    fs::write(&temp, text)?;
    fs::rename(&temp, &path)
}
