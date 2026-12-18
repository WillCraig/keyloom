//! `keyloom-rune [FILE.keymap]` — the Rune build of the Keyloom window.
//!
//! Bare, it opens the welcome screen. With one keymap path it opens the editor.
//! Rune's own headless tooling flags (`--snap`, `--tree`, `--script`,
//! `--scene`, `--list-scenes`, ...) are parsed by the runtime in debug builds
//! (release builds need the `tooling` feature) and are not treated as a path.

use std::path::PathBuf;

use rune::tooling::{FlagSpec, FlagValue, flags};

/// Corner names Rune's `--keys` accepts as an optional value
/// (`crates/rune-host/src/input/keycaps.rs` `Corner::parse`).
const KEY_CORNERS: [&str; 6] = [
    "bottom-left",
    "bottom",
    "bottom-right",
    "top-left",
    "top",
    "top-right",
];

fn lookup<'a>(specs: &'a [FlagSpec], arg: &str) -> Option<&'a FlagSpec> {
    specs
        .iter()
        .find(|flag| flag.name == arg || flag.short == Some(arg))
}

/// Whether the flag at `arg` consumes the following argument, mirroring
/// Rune's own CLI parser (`rune-devtools/src/tooling/args.rs`), including its
/// three optional-value flags.
fn consumes_next(specs: &[FlagSpec], args: &[String], index: usize) -> bool {
    let Some(flag) = lookup(specs, &args[index]) else {
        return false;
    };
    let next = args.get(index + 1);
    match flag.value {
        FlagValue::Required(_) => true,
        FlagValue::Optional(_) => match flag.name {
            "--keys" => next.is_some_and(|value| KEY_CORNERS.contains(&value.as_str())),
            "--playground" | "--list-stories" => next.is_some_and(|value| !value.starts_with("--")),
            _ => next.is_some_and(|value| !value.starts_with('-')),
        },
        _ => false,
    }
}

/// The first positional argument after skipping Rune's tooling flags; this is
/// the keymap path to open.
pub fn keymap_arg(args: &[String]) -> Option<PathBuf> {
    let specs = flags();
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        if lookup(specs, arg).is_some() {
            if consumes_next(specs, args, index) {
                index += 1;
            }
        } else if !arg.starts_with('-') {
            return Some(PathBuf::from(arg));
        }
        index += 1;
    }
    None
}

/// Tooling invocations that do not need an editor opened from a path:
/// help/listing exits before the app exists, and `--scene` replaces the
/// initial state anyway (a scene is a deterministic fixture snapshot).
fn ignores_editor_path(args: &[String]) -> bool {
    args.iter().any(|arg| {
        matches!(
            arg.as_str(),
            "--scene" | "--help" | "-h" | "--list-scenes" | "--list-stories" | "--list-windows"
        )
    })
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() == 1 && (args[0] == "--version" || args[0] == "-V") {
        println!("keyloom-rune {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let result = match keymap_arg(&args) {
        Some(path) if !ignores_editor_path(&args) => keyloom_rune::run(path),
        _ => keyloom_rune::run_ask(),
    };
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| (*item).to_owned()).collect()
    }

    #[test]
    fn bare_invocation_has_no_keymap_path() {
        assert_eq!(keymap_arg(&args(&[])), None);
    }

    #[test]
    fn plain_path_is_the_keymap() {
        assert_eq!(
            keymap_arg(&args(&["adv360.keymap"])),
            Some(PathBuf::from("adv360.keymap"))
        );
    }

    #[test]
    fn tooling_flags_with_values_are_skipped() {
        assert_eq!(
            keymap_arg(&args(&[
                "--snap",
                "out.png",
                "--scene",
                "board",
                "--scale",
                "1",
                "stock.keymap"
            ])),
            Some(PathBuf::from("stock.keymap"))
        );
        assert_eq!(
            keymap_arg(&args(&[
                "--plan",
                "p.json",
                "--window-script",
                "w.json",
                "--cpu-boot",
                "x",
                "--cpu-boot-threads",
                "2",
                "stock.keymap"
            ])),
            Some(PathBuf::from("stock.keymap"))
        );
    }

    #[test]
    fn pointer_and_keys_switches_do_not_eat_the_next_flag() {
        assert_eq!(
            keymap_arg(&args(&["--pointer", "--snap", "out.png", "stock.keymap"])),
            Some(PathBuf::from("stock.keymap"))
        );
        assert_eq!(
            keymap_arg(&args(&["--keys", "--snap", "out.png", "stock.keymap"])),
            Some(PathBuf::from("stock.keymap"))
        );
        assert_eq!(
            keymap_arg(&args(&["--keys", "stock.keymap"])),
            Some(PathBuf::from("stock.keymap"))
        );
        assert_eq!(
            keymap_arg(&args(&[
                "--keys",
                "bottom-left",
                "--snap",
                "out.png",
                "stock.keymap"
            ])),
            Some(PathBuf::from("stock.keymap"))
        );
    }

    #[test]
    fn optional_playground_and_story_flags_skip_their_value() {
        assert_eq!(
            keymap_arg(&args(&["--playground", "Story", "stock.keymap"])),
            Some(PathBuf::from("stock.keymap"))
        );
        assert_eq!(
            keymap_arg(&args(&[
                "--playground",
                "--snap",
                "out.png",
                "stock.keymap"
            ])),
            Some(PathBuf::from("stock.keymap"))
        );
        assert_eq!(
            keymap_arg(&args(&["--list-stories", "stories.json", "stock.keymap"])),
            Some(PathBuf::from("stock.keymap"))
        );
    }

    #[test]
    fn missing_required_value_leaves_no_path() {
        assert_eq!(keymap_arg(&args(&["--snap"])), None);
    }

    #[test]
    fn scenes_and_info_flags_ignore_an_editor_path() {
        assert!(ignores_editor_path(&args(&[
            "--scene",
            "board",
            "/bad.keymap"
        ])));
        assert!(ignores_editor_path(&args(&[
            "--list-scenes",
            "/bad.keymap"
        ])));
        assert!(ignores_editor_path(&args(&["--help", "/bad.keymap"])));
        assert!(!ignores_editor_path(&args(&[
            "--snap",
            "out.png",
            "stock.keymap"
        ])));
        assert!(!ignores_editor_path(&args(&["stock.keymap"])));
    }
}
