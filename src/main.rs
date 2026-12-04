// No console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod anim;
mod components;
mod island;
mod render;
mod settings;
mod tray;

fn main() -> windows::core::Result<()> {
    island::run()
}
