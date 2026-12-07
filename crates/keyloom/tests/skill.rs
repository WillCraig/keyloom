mod common;

use std::collections::HashMap;

use serde_json::Value;

const SKILL_LINES: &[&str] = &[
    "keyloom inspect <file.keymap> --json",
    "keyloom get <file.keymap> --layer <n> --key <pos|name> --json",
    "keyloom set <file.keymap> --layer <n> --key <pos|name> --binding \"<text>\" --dry-run --json",
    "keyloom diff <file.keymap> [keymap.json] --json",
    "keyloom validate <file.keymap> --json",
    "keyloom render <file.keymap> --out layout.svg",
    "keyloom import <config-dir> [--out <file.keymap>] --dry-run --json",
];

#[test]
fn the_skill_lists_the_headless_commands() {
    let skill = include_str!("../../../skills/keyloom/SKILL.md");
    for line in SKILL_LINES {
        assert!(skill.contains(line), "skill is missing {line}");
    }
    assert!(skill.contains("Do not open the window"));
    assert!(skill.contains("Bare `keyloom` opens the window"));
    assert!(skill.contains("An agent passes a subcommand"));
    assert!(skill.contains("studio"));

    let (code, stdout, stderr) = common::run(&["help"]);
    assert_eq!(code, 0, "{stderr}");
    for name in [
        "inspect", "get", "set", "diff", "validate", "render", "import",
    ] {
        assert!(
            stdout.contains(&format!("keyloom {name}")),
            "help is missing {name}\n{stdout}"
        );
    }
}

#[test]
fn the_skill_commands_run_on_stock_and_mouse() {
    for name in ["adv360/stock.keymap", "adv360/mouse.keymap"] {
        exercise_skill(name);
    }
}

fn exercise_skill(name: &str) {
    let (scratch, path, source) = common::copy_adv360(&name.replace('/', "-"), name);
    let path_str = common::utf8(&path);
    let (code, stdout, stderr) = common::run(&["inspect", path_str, "--json"]);
    assert_eq!(code, 0, "{name}\n{stderr}");
    assert!(
        stdout.contains("\"layout_matches\": true"),
        "{name}\n{stdout}"
    );
    let inspect: Value = serde_json::from_str(&stdout).expect("inspect json");
    let unique = unique_binding(&inspect);

    let (code, stdout, stderr) =
        common::run(&["get", path_str, "--layer", "0", "--key", "0", "--json"]);
    assert_eq!(code, 0, "{name}\n{stderr}");
    assert!(stdout.contains("\"binding\": \"&kp EQUAL\""), "{stdout}");

    let (code, stdout, stderr) =
        common::run(&["get", path_str, "--layer", "0", "--key", "EQUAL", "--json"]);
    assert_eq!(code, 0, "{name}\n{stderr}\n{stdout}");
    assert!(stdout.contains("\"key\": 0"), "{stdout}");

    let (code, stdout, stderr) =
        common::run(&["get", path_str, "--layer", "0", "--key", "&none", "--json"]);
    assert_eq!(code, 1, "{name}\n{stderr}");
    assert!(stdout.contains("more than one key"), "{name}\n{stdout}");

    let (code, stdout, stderr) = common::run(&[
        "get",
        path_str,
        "--layer",
        "0",
        "--key",
        unique.as_str(),
        "--json",
    ]);
    assert_eq!(code, 0, "{name} {unique}\n{stderr}\n{stdout}");
    assert!(
        stdout.contains(&format!("\"binding\": \"{unique}\"")),
        "{stdout}"
    );

    let (code, stdout, _) = common::run(&["diff", path_str, "--json"]);
    assert_eq!(code, 0);
    assert!(stdout.contains("\"compared\": false"));

    let (code, stdout, _) = common::run(&["validate", path_str, "--json"]);
    assert_eq!(code, 0, "{stdout}");
    assert!(stdout.contains("\"ok\": true"));
    edit_render_and_import(name, &scratch, &path, &source, path_str);
}

fn edit_render_and_import(
    name: &str,
    scratch: &common::Scratch,
    path: &std::path::Path,
    source: &[u8],
    path_str: &str,
) {
    let svg = scratch.dir.join("layout.svg");
    let (code, _, stderr) = common::run(&["render", path_str, "--out", common::utf8(&svg)]);
    assert_eq!(code, 0, "{stderr}");
    let picture = std::fs::read_to_string(&svg).expect("svg");
    assert!(picture.contains("<svg "));
    assert!(picture.contains(">=</text>"), "{name}");
    if name.ends_with("mouse.keymap") {
        assert!(picture.contains("M↑"), "{picture}");
    }

    let (code, stdout, stderr) = common::run(&[
        "set",
        path_str,
        "--layer",
        "0",
        "--key",
        "0",
        "--binding",
        "&kp Q",
        "--dry-run",
        "--json",
    ]);
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.contains("\"wrote\": false"));
    assert_eq!(std::fs::read(path).expect("untouched"), source);

    let (code, _, stderr) = common::run(&[
        "set",
        path_str,
        "--layer",
        "0",
        "--key",
        "0",
        "--binding",
        "&kp Q",
    ]);
    assert_eq!(code, 0, "{stderr}");
    assert_ne!(std::fs::read(path).expect("written"), source);
    let (code, stdout, _) = common::run(&["validate", path_str]);
    assert_eq!(code, 0, "{stdout}");

    let out = scratch.dir.join("copy.keymap");
    let (code, stdout, stderr) = common::run(&[
        "import",
        common::utf8(&scratch.dir),
        "--out",
        common::utf8(&out),
        "--dry-run",
        "--json",
    ]);
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.contains("\"wrote\": false"));
    assert!(!out.exists());

    let (code, _, stderr) = common::run(&[
        "import",
        common::utf8(&scratch.dir),
        "--out",
        common::utf8(&out),
    ]);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        std::fs::read(&out).expect("copy"),
        std::fs::read(path).expect("edited")
    );
}

fn unique_binding(inspect: &Value) -> String {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    let bindings = inspect["layers"][0]["bindings"]
        .as_array()
        .expect("layer 0 bindings");
    for key in bindings {
        let Some(binding) = key["binding"].as_str() else {
            continue;
        };
        if binding.is_empty() {
            continue;
        }
        *counts.entry(binding).or_default() += 1;
    }
    counts
        .into_iter()
        .find(|(_, count)| *count == 1)
        .map(|(binding, _)| binding.to_owned())
        .expect("one unique binding on layer 0")
}
