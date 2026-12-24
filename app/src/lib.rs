//! The application described in `specs/structural/app.md`, with the island
//! described in `specs/structural/island.md`, the panel described in
//! `specs/structural/panel.md` and the options described in
//! `specs/structural/options.md`.

mod island;
mod options;
mod system;
mod windows_system;

slint::include_modules!();

pub use island::start;
pub use system::System;
pub use windows_system::{VERSION_NAME, WindowsSystem};
