//! Focus target keys shared by handlers and views.

use rune::Tx;

pub const BOARD: &str = "board";
pub const BINDING: &str = "binding";
pub const FIND: &str = "find-key";
pub const LAYER_NAME: &str = "layer-name";
pub const REPLACE_PATH: &str = "replace-path";
pub const WELCOME_PATH: &str = "keymap-path";
pub const CLOSE_KEEP: &str = "close-keep";
pub const CLOSE_DISCARD: &str = "close-discard";

/// Apply a focus target returned by a state method.
pub fn apply(tx: &mut Tx, target: Option<&'static str>) {
    if let Some(key) = target {
        tx.focus(key, false);
    }
}

/// Focus a known key (no-op for `None`).
pub fn focus_key(tx: &mut Tx, key: &str) {
    tx.focus(key, false);
}
