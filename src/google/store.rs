//! Kept sign-ins of the Google components: the shared credential store, under
//! each component's `Service::prefix`.

pub use crate::credentials::{delete, delete_all, load_all, save};
