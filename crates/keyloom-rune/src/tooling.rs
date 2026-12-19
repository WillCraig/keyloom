//! Routing of Rune's headless tooling flags on the `keyloom` command line.
//!
//! Debug and CI builds expose Rune's `--snap`, `--tree`, `--script`, `--scene`,
//! `--list-scenes`, ... flags through Rune's default `devtools` feature. The
//! default `keyloom` binary detects such an invocation before its file-command
//! parser and opens the editor (or the requested scene) so the Rune runtime
//! consumes the flags. Release builds without Rune's `tooling` feature report
//! no tooling flags, so every invocation goes through the normal CLI/window
//! path.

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

/// The file-command subcommands parsed by `keyloom`'s CLI. An invocation that
/// names one stays in the CLI even when it also carries a flag Rune's tooling
/// table happens to know (for example `render --out layout.svg`).
const CLI_COMMANDS: [&str; 11] = [
    "inspect", "get", "set", "diff", "validate", "render", "import", "help", "version", "studio",
    "mcp",
];

/// Flags that belong to the `keyloom` CLI (or are shared spellings) and must
/// never by themselves turn an invocation into a Rune tooling run.
const CLI_FLAGS: [&str; 6] = ["--json", "--dry-run", "--help", "-h", "--version", "-V"];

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

/// Whether this invocation asks for Rune's headless tooling rather than a
/// file-command or a normal window open. False in release builds that do not
/// enable Rune's tooling flags (their flag table is empty).
pub fn is_tooling_invocation(args: &[String]) -> bool {
    if args.iter().any(|arg| CLI_COMMANDS.contains(&arg.as_str())) {
        return false;
    }
    let specs = flags();
    args.iter().any(|arg| {
        !CLI_FLAGS.contains(&arg.as_str()) && arg.starts_with('-') && lookup(specs, arg).is_some()
    })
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
pub fn ignores_editor_path(args: &[String]) -> bool {
    args.iter().any(|arg| {
        matches!(
            arg.as_str(),
            "--scene" | "--help" | "-h" | "--list-scenes" | "--list-stories" | "--list-windows"
        )
    })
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

    #[test]
    fn tooling_invocation_is_separate_from_cli_commands() {
        assert!(is_tooling_invocation(&args(&["--list-scenes"])));
        assert!(is_tooling_invocation(&args(&["--scene", "board"])));
        assert!(is_tooling_invocation(&args(&[
            "--script",
            "s.json",
            "--snap",
            "out.png",
            "stock.keymap"
        ])));
        assert!(!is_tooling_invocation(&args(&[])));
        assert!(!is_tooling_invocation(&args(&["stock.keymap"])));
        assert!(!is_tooling_invocation(&args(&["--help"])));
        assert!(!is_tooling_invocation(&args(&["--version"])));
        assert!(!is_tooling_invocation(&args(&[
            "render",
            "stock.keymap",
            "--out",
            "layout.svg"
        ])));
        assert!(!is_tooling_invocation(&args(&[
            "inspect",
            "stock.keymap",
            "--json"
        ])));
    }
}
