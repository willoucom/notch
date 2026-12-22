//! The design system described in `README.md`: the island, the panel and the
//! notification, as components of Slint.

/// The Slint file of the design system, which exports the island, the panel
/// and the notification: a build script imports them from it.
pub const SLINT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/ui/design-system.slint");
