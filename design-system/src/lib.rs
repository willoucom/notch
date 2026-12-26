//! The design system described in `README.md`: the island, the panel, the
//! notification, the email item, the event item, the kanban, the home block
//! and the tab widget, as components of Slint.

/// The Slint file of the design system, which exports the island, the panel,
/// the notification, the email item, the event item, the kanban and its
/// ticket, the home block and the tab widget: a build script imports them from
/// it.
pub const SLINT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/ui/design-system.slint");
