//! Keyloom's keymap editor on Rune (alongside the GPUI implementation until cutover).
//!
//! `crates/keyloom-rune` is the new implementation from the audit's slice list
//! (docs/rune-migration/PARITY.md). It owns no file-format logic: all parsing,
//! splicing and saving goes through `keyloom-keymap`. GPUI stays the default
//! `keyloom` binary until the S13 cutover is approved.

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
pub mod welcome;

pub use shell::{app, app_with_editor, run, run_ask, spec};
