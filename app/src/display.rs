//! What the domains share to display their items.

use slint::{Model, ModelRc};

use crate::ItemColor;

/// The item colors, in the order in which the domains give them.
pub const ITEM_COLORS: [ItemColor; 5] = [
    ItemColor::Blue,
    ItemColor::Red,
    ItemColor::Green,
    ItemColor::Yellow,
    ItemColor::Violet,
];

/// Whether the model does not hold these rows. An equal model is kept: a new
/// one would draw its elements again, and lose the click under way on one of
/// them.
pub fn differs<T: PartialEq + 'static>(model: &ModelRc<T>, rows: &[T]) -> bool {
    model.row_count() != rows.len() || model.iter().zip(rows).any(|(old, new)| old != *new)
}
