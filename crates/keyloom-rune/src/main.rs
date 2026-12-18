//! `keyloom-rune [FILE.keymap]` — the Rune build of the Keyloom window.
//!
//! Bare, it opens the welcome screen. With one keymap path it opens the editor.
//! Rune's own headless tooling flags (`--snap`, `--tree`, `--script`,
//! `--scene`, `--list-scenes`, ...) are parsed by the runtime in debug builds
//! (release builds need the `tooling` feature) and are not treated as a path.

use std::path::PathBuf;

/// Rune tooling flags that take a value, so the value is not mistaken for the
/// keymap path.
const RUNE_VALUE_FLAGS: &[&str] = &[
    "--snap",
    "--scene",
    "--script",
    "--tree",
    "--tree-at",
    "--at",
    "--scale",
    "--size",
    "--fps",
    "--frames",
    "--theme",
    "--html",
    "--html-template",
    "--html-widths",
    "--variant",
    "--stage",
    "--prefer",
    "--text-scale",
    "--scroll-bars",
    "--font-smoothing",
    "--start",
    "--shutter",
    "--out",
    "--video",
    "--codec",
    "--prores",
    "--crf",
    "--bitrate",
    "--duration",
    "--keys",
    "--keys-theme",
    "--pointer",
    "--desktop",
    "--strip",
    "--crop",
    "--every",
    "--cols",
    "--trace",
    "--trace-all",
    "--seed",
    "--window",
];

fn keymap_arg(args: &[String]) -> Option<PathBuf> {
    let mut skip_next = false;
    for arg in args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if RUNE_VALUE_FLAGS.contains(&arg.as_str()) {
            skip_next = true;
            continue;
        }
        if arg.starts_with('-') {
            continue;
        }
        return Some(PathBuf::from(arg));
    }
    None
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("keyloom-rune {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let result = match keymap_arg(&args) {
        Some(path) => keyloom_rune::run(path),
        None => keyloom_rune::run_ask(),
    };
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
