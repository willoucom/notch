//! The application described in `specs/structural/app.md`, with the island
//! described in `specs/structural/island.md`, the panel described in
//! `specs/structural/panel.md`, the options described in
//! `specs/structural/options.md`, the update described in
//! `specs/structural/update.md`, the email domain described in
//! `specs/domain/email.md`, the calendar domain described in
//! `specs/domain/calendar.md` and the code review domain described in
//! `specs/domain/code-review.md`.

pub mod calendar;
#[path = "code-review/mod.rs"]
pub mod code_review;
mod credentials;
mod display;
pub mod email;
mod format;
mod github;
mod island;
mod log;
mod microsoft;
mod notifier;
mod oauth;
mod options;
mod system;
pub mod update;
mod windows_system;

slint::include_modules!();

pub use credentials::{Access, KeptSignIn, SignIn};
pub use github::GitHub;
pub use island::start;
pub use log::add_error;
pub use microsoft::Authority;
pub use system::{Panicked, Screen, System};
pub use windows_system::{WindowsSystem, window_attributes};
