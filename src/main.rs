// No console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod anim;
mod island;
mod render;

fn main() -> windows::core::Result<()> {
    island::run()
}
