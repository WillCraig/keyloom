//! ZMK `.keymap` files as bytes plus spans.
//!
//! The bytes are the file. A binding is a span in those bytes. Saving writes
//! the bytes back, so comments and preprocessor lines stay where they were.

mod catalog;
mod error;
mod history;
mod keymap;
mod label;
mod layout;
mod modifiers;
mod quick;
mod replace;

pub use catalog::{KeyAction, action_for_binding, describe_binding, search_actions};
pub use error::{EditError, LayoutError, ParseError};
pub use history::{EditHistory, HistoryStep};
pub use keymap::{BlankBinding, Directive, DirectiveKind, KeymapFile, Layer, LayerNotice};
pub use label::key_label;
pub use layout::{PhysicalKey, PhysicalLayout};
pub use modifiers::{Modifier, ModifierOutcome, ModifierSet, ModifierStyle, modifier_list};
pub use quick::{
    LetterLayout, QuickEdit, QuickPreview, alt_gui_preview, function_preview,
    function_row_available, letter_preview, transparent_preview,
};
pub use replace::{BindingChange, LayerChange, LayerChangeKind, ReplacePreview, replace_preview};
