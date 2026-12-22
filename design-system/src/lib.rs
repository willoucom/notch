//! The design system described in `README.md`: the island, the panel, the
//! notification, the email item, the event item and the kanban, as components
//! of Slint.

/// The Slint file of the design system, which exports the island, the panel,
/// the notification, the email item, the event item and the kanban: a build
/// script imports them from it.
pub const SLINT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/ui/design-system.slint");
