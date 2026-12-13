mod cli;
mod editor;
mod picture;

/// The git-derived `MAJOR.MINOR.PATCH` for this build.
///
/// Computed at build time by `build.rs` from first-parent commit counts
/// (see `AGENTS.md` "Versioning (hard rule)"). Falls back to
/// `MAJOR.MINOR.0+unknown` without git history. Never edit by hand.
pub const VERSION: &str = env!("KEYLOOM_VERSION");

pub use cli::{Launch, launch};
pub use editor::{run, run_ask};
