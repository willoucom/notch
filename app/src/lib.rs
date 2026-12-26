//! The application described in `specs/structural/app.md`, with the island
//! described in `specs/structural/island.md`, the panel described in
//! `specs/structural/panel.md`, the options described in
//! `specs/structural/options.md`, the update described in
//! `specs/structural/update.md` and the email domain described in
//! `specs/domain/email.md`.

mod credentials;
pub mod email;
mod format;
mod github;
mod island;
mod oauth;
mod options;
mod system;
pub mod update;
mod windows_system;

slint::include_modules!();

pub use github::GitHub;
pub use island::start;
pub use system::{Screen, System};
pub use windows_system::{WindowsSystem, window_attributes};
