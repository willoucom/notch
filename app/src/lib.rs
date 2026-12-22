//! The application described in `specs/structural/app.md`, with the island
//! described in `specs/structural/island.md` and the panel described in
//! `specs/structural/panel.md`.

mod island;
mod system;
mod windows_system;

slint::include_modules!();

pub use island::start;
pub use system::System;
pub use windows_system::WindowsSystem;
