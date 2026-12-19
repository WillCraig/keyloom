//! Keyloom's keymap editor on Rune.
//!
//! `crates/keyloom-rune` is the Rune UI library: the window state machine,
//! views, scenes and headless entry points. `crates/keyloom` is the default
//! `keyloom` binary, sharing the file-command CLI and `build.rs` version with
//! this window. It owns no file-format logic: all parsing, splicing and saving
//! goes through `keyloom-keymap`.

#![forbid(unsafe_code)]

pub mod board;
pub mod close;
pub mod fields;
pub mod finder;
pub mod focus;
pub mod guide;
pub mod keys;
pub mod layers;
pub mod modifiers;
pub mod quick;
pub mod replace;
pub mod shell;
pub mod state;
pub mod theme;
pub mod toolbar;
pub mod tooling;
pub mod welcome;

pub use shell::{app, app_with_editor, run, run_ask, spec};
