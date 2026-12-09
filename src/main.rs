// No console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod components;
mod credentials;
mod fullscreen;
mod github_updates;
mod gitlab;
mod google;
mod island;
mod log;
mod microsoft365;
mod oauth;
mod render;
mod settings;
mod storage;
mod tray;

fn main() -> windows::core::Result<()> {
    // LOG AC9: the reason of an unexpected stop, before it stops (design D4).
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log::stopped(&log::panic_reason(info));
        default_hook(info);
    }));
    // Only used by scripts/measure.ps1.
    let measure_toggle = std::env::args().any(|arg| arg == "--measure-toggle");
    let measure_tabs = std::env::args().any(|arg| arg == "--measure-tabs");
    // Debug builds only (spec SKL, AC30); release builds ignore it.
    let simulate_mail = std::env::args().any(|arg| arg == "--simulate-mail");
    island::run(measure_toggle, measure_tabs, simulate_mail)
}
