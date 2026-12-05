// No console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod components;
mod fullscreen;
mod island;
mod microsoft365;
mod render;
mod settings;
mod tray;

fn main() -> windows::core::Result<()> {
    // Only used by scripts/measure.ps1.
    let measure_toggle = std::env::args().any(|arg| arg == "--measure-toggle");
    island::run(measure_toggle)
}
