//! ZMK `.keymap` files as bytes plus spans.
//!
//! The bytes are the file. A binding is a span in those bytes. Saving writes
//! the bytes back, so comments and preprocessor lines stay where they were.

mod error;
mod keymap;
mod label;
mod layout;

pub use error::{EditError, LayoutError, ParseError};
pub use keymap::{Directive, DirectiveKind, KeymapFile, Layer};
pub use label::key_label;
pub use layout::{PhysicalKey, PhysicalLayout};
