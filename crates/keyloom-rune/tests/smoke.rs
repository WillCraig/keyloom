//! S12: headless binary smoke tests (`--list-scenes`, scene snapshots/trees,
//! and scripted input/disk behavior).

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

const BIN: &str = env!("CARGO_BIN_EXE_keyloom-rune");
const SCENES: [&str; 8] = [
    "welcome",
    "board",
    "finder",
    "modifiers",
    "quick",
    "replace",
    "guide",
    "close-prompt",
];
const HINT: &str = "Type a plain name. Save changes only the selected key.";
const UNDONE: &str = "Undone. The file on disk is unchanged.";
const DISK_UNCHANGED: &str = "The file on disk is unchanged.";

const SCRIPT: &str = r#"{
  "events": [
    {"t": 0.10, "type": "tap", "key": "key-0"},
    {"t": 0.35, "type": "mark", "name": "selected"},
    {"t": 0.45, "type": "key", "name": "a", "cmd": true},
    {"t": 0.60, "type": "type", "text": "&kp Q", "every": 0.03},
    {"t": 0.90, "type": "mark", "name": "typed"},
    {"t": 1.00, "type": "tap", "key": "save"},
    {"t": 1.25, "type": "mark", "name": "saved"},
    {"t": 1.35, "type": "tap", "key": "layer-1"},
    {"t": 1.60, "type": "mark", "name": "layer1"},
    {"t": 1.70, "type": "tap", "key": "undo"},
    {"t": 1.95, "type": "mark", "name": "undone"}
  ]
}"#;

const CLOSE_SCRIPT: &str = r#"{
  "events": [
    {"t": 0.10, "type": "tap", "key": "key-0"},
    {"t": 0.30, "type": "type", "text": "&kp Q", "every": 0.03},
    {"t": 0.90, "type": "tap", "key": "close"}
  ]
}"#;

const CLOSE_KEEP_SCRIPT: &str = r#"{
  "events": [
    {"t": 0.10, "type": "tap", "key": "key-0"},
    {"t": 0.30, "type": "type", "text": "&kp Q", "every": 0.03},
    {"t": 0.90, "type": "tap", "key": "close"},
    {"t": 1.10, "type": "tap", "key": "close-keep"}
  ]
}"#;

/// Unique temp directory under the system temp dir, removed on drop.
struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(name: &str) -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "keyloom-rune-smoke-{name}-{}-{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    /// Copy the Adv360 stock keymap and its sibling info.json into a fresh
    /// `kit/` directory and return the temp keymap path.
    fn kit(&self) -> PathBuf {
        let kit = self.path.join("kit");
        fs::create_dir_all(&kit).expect("create kit dir");
        let keymap = kit.join("stock.keymap");
        fs::copy(fixture_keymap(), &keymap).expect("copy stock fixture");
        fs::copy(fixture_info(), kit.join("info.json")).expect("copy info fixture");
        keymap
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn fixture_keymap() -> PathBuf {
    repo_root()
        .join("fixtures")
        .join("adv360")
        .join("stock.keymap")
}

fn fixture_info() -> PathBuf {
    repo_root()
        .join("fixtures")
        .join("adv360")
        .join("info.json")
}

fn run_bin(args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .output()
        .expect("run keyloom-rune")
}

fn assert_success(output: &Output, what: &str) {
    assert!(
        output.status.success(),
        "{what} failed with {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Verify PNG signature and IHDR: 1240x760, 8-bit RGBA (color type 6).
fn assert_png(path: &Path, min_bytes: u64) {
    let data = fs::read(path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
    assert!(
        data.len() as u64 > min_bytes,
        "{} is {} bytes, expected > {min_bytes}",
        path.display(),
        data.len()
    );
    assert_eq!(
        &data[..8],
        b"\x89PNG\r\n\x1a\n",
        "{} PNG signature",
        path.display()
    );
    assert_eq!(&data[12..16], b"IHDR", "{} first chunk", path.display());
    assert_eq!(
        u32::from_be_bytes(data[8..12].try_into().expect("IHDR length bytes")),
        13,
        "{} IHDR length",
        path.display()
    );
    let width = u32::from_be_bytes(data[16..20].try_into().expect("width bytes"));
    let height = u32::from_be_bytes(data[20..24].try_into().expect("height bytes"));
    assert_eq!(
        (width, height),
        (1240, 760),
        "{} dimensions",
        path.display()
    );
    assert_eq!(data[24], 8, "{} bit depth", path.display());
    assert_eq!(data[25], 6, "{} color type (RGBA)", path.display());
    assert_eq!(data[26], 0, "{} compression", path.display());
    assert_eq!(data[27], 0, "{} filter", path.display());
    assert_eq!(data[28], 0, "{} interlace", path.display());
}

fn load_tree(path: &Path) -> Value {
    let text =
        fs::read_to_string(path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("parse {}: {error}", path.display()))
}

fn elements_by_key(tree: &Value) -> HashMap<&str, &Value> {
    tree["elements"]
        .as_array()
        .expect("elements array")
        .iter()
        .filter_map(|element| Some((element.get("key")?.as_str()?, element)))
        .collect()
}

fn warnings(tree: &Value) -> Vec<&str> {
    tree["warnings"]
        .as_array()
        .expect("warnings array")
        .iter()
        .map(|warning| warning.as_str().expect("warning string"))
        .collect()
}

fn assert_viewport(tree: &Value) {
    let viewport = tree["viewport"].as_array().expect("viewport array");
    assert_eq!(viewport.len(), 2, "viewport length");
    assert_eq!(viewport[0].as_f64(), Some(1240.0), "viewport width");
    assert_eq!(viewport[1].as_f64(), Some(760.0), "viewport height");
}

fn focused_keys(tree: &Value) -> Vec<&str> {
    tree["elements"]
        .as_array()
        .expect("elements array")
        .iter()
        .filter(|element| element.get("focused").and_then(Value::as_bool) == Some(true))
        .map(|element| {
            element
                .get("key")
                .and_then(Value::as_str)
                .unwrap_or("<unkeyed>")
        })
        .collect()
}

/// Look up an element by key and assert the requested fields.
#[track_caller]
fn assert_el(
    by: &HashMap<&str, &Value>,
    key: &str,
    role: Option<&str>,
    label: Option<&str>,
    text: Option<&str>,
    focused: Option<bool>,
) {
    let element = by
        .get(key)
        .unwrap_or_else(|| panic!("missing element {key}"));
    if let Some(role) = role {
        assert_eq!(
            element.get("role").and_then(Value::as_str),
            Some(role),
            "{key} role"
        );
    }
    if let Some(label) = label {
        assert_eq!(
            element.get("label").and_then(Value::as_str),
            Some(label),
            "{key} label"
        );
    }
    if let Some(text) = text {
        assert_eq!(
            element.get("text").and_then(Value::as_str),
            Some(text),
            "{key} text"
        );
    }
    if let Some(focused) = focused {
        assert_eq!(
            element.get("focused").and_then(Value::as_bool),
            Some(focused),
            "{key} focused"
        );
    }
}

#[track_caller]
fn assert_inert(by: &HashMap<&str, &Value>, key: &str, expected: bool) {
    let element = by
        .get(key)
        .unwrap_or_else(|| panic!("missing element {key}"));
    assert_eq!(
        element.get("inert").and_then(Value::as_bool),
        Some(expected),
        "{key} inert"
    );
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack
            .windows(needle.len())
            .any(|window| window == needle)
}

fn count(haystack: &[u8], needle: &[u8]) -> usize {
    haystack
        .windows(needle.len())
        .filter(|window| *window == needle)
        .count()
}

fn replace_first(haystack: &[u8], from: &[u8], to: &[u8]) -> Option<Vec<u8>> {
    let at = haystack
        .windows(from.len())
        .position(|window| window == from)?;
    let mut out = Vec::with_capacity(haystack.len() - from.len() + to.len());
    out.extend_from_slice(&haystack[..at]);
    out.extend_from_slice(to);
    out.extend_from_slice(&haystack[at + from.len()..]);
    Some(out)
}

#[test]
fn cli_lists_scenes() {
    let output = run_bin(&["--list-scenes"]);
    assert_success(&output, "--list-scenes");
    let stdout = String::from_utf8(output.stdout).expect("utf8 stdout");
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.as_slice(), SCENES.as_slice(), "--list-scenes output");
}

#[test]
#[allow(clippy::too_many_lines)]
fn scene_snapshots_and_trees_cover_every_screen() {
    let dir = TempDir::new("scenes");
    for scene in SCENES {
        let png = dir.path().join(format!("{scene}.png"));
        let json = dir.path().join(format!("{scene}.json"));
        let output = Command::new(BIN)
            .args([
                "--scene",
                scene,
                "--snap",
                png.to_str().expect("utf8 png path"),
                "--tree",
                json.to_str().expect("utf8 json path"),
                "--scale",
                "1",
            ])
            .output()
            .expect("run scene");
        assert_success(&output, &format!("scene {scene}"));

        // Welcome is a sparse form on the empty canvas: observed PNG is ~13.6 KB
        // with 3.66% non-background pixels, below the 20 KB / 5% editor bound.
        let min_bytes = if scene == "welcome" { 10_000 } else { 20_000 };
        assert_png(&png, min_bytes);

        let tree = load_tree(&json);
        assert_viewport(&tree);
        assert_eq!(tree["scale"].as_f64(), Some(1.0), "{scene} scale");
        let scene_warnings = warnings(&tree);
        assert!(
            scene_warnings.is_empty(),
            "{scene} warnings: {scene_warnings:?}"
        );
        let by = elements_by_key(&tree);

        match scene {
            "welcome" => {
                assert_el(
                    &by,
                    "keymap-path",
                    Some("textbox"),
                    Some("Keymap path"),
                    None,
                    Some(true),
                );
                assert_el(&by, "open-keymap", Some("button"), Some("Open"), None, None);
                assert_el(
                    &by,
                    "status",
                    Some("status"),
                    Some("Open a keymap."),
                    Some("Open a keymap."),
                    None,
                );
                assert_eq!(focused_keys(&tree), ["keymap-path"], "welcome focus");
            }
            "board" => {
                for index in 0..76 {
                    let key = format!("key-{index}");
                    assert!(by.contains_key(key.as_str()), "board missing keycap {key}");
                    assert_el(&by, &key, Some("button"), None, None, None);
                }
                assert_el(
                    &by,
                    "key-0",
                    Some("button"),
                    Some("Base key 0: Equals"),
                    None,
                    None,
                );
                assert!(by.contains_key("key-75"), "board missing key-75");
                assert!(
                    !by.contains_key("key-76"),
                    "board should not contain key-76"
                );
                let cap_count = by
                    .keys()
                    .filter(|key| {
                        key.strip_prefix("key-").is_some_and(|rest| {
                            !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit())
                        })
                    })
                    .count();
                assert_eq!(cap_count, 76, "board keycap count");
                assert_el(
                    &by,
                    "status",
                    Some("status"),
                    Some("Open"),
                    Some("Open"),
                    None,
                );
                assert_eq!(focused_keys(&tree), ["board"], "board focus");
            }
            "finder" => {
                assert_el(
                    &by,
                    "find-key",
                    Some("textbox"),
                    Some("Search keys"),
                    Some("q"),
                    Some(true),
                );
                assert_el(&by, "pick-0", Some("button"), Some("Q"), None, None);
                assert_el(
                    &by,
                    "binding-name",
                    Some("text"),
                    Some("Equals"),
                    None,
                    None,
                );
                assert_el(&by, "hint", Some("text"), Some(HINT), None, None);
                assert_eq!(focused_keys(&tree), ["find-key"], "finder focus");
            }
            "modifiers" => {
                assert_el(
                    &by,
                    "mod-lshft",
                    Some("button"),
                    Some("Left Shift on"),
                    None,
                    None,
                );
                assert_el(
                    &by,
                    "mod-lctrl",
                    Some("button"),
                    Some("Left Control"),
                    None,
                    None,
                );
                assert_el(&by, "style-tap", Some("button"), Some("Tap"), None, None);
                assert_eq!(focused_keys(&tree), ["board"], "modifiers focus");
            }
            "quick" => {
                assert!(
                    by.contains_key("quick-preview"),
                    "quick missing quick-preview"
                );
                let changes: Vec<&str> = by
                    .keys()
                    .copied()
                    .filter(|key| key.starts_with("preview-change-"))
                    .collect();
                assert!(!changes.is_empty(), "quick missing a preview-change-* row");
                assert_el(
                    &by,
                    "preview-apply",
                    Some("button"),
                    Some("Apply"),
                    None,
                    None,
                );
                assert!(
                    by.contains_key("preview-rows"),
                    "quick missing bounded preview-rows"
                );
                let preview_rows = by
                    .get("preview-rows")
                    .and_then(|el| el.get("rect"))
                    .and_then(|rect| rect.as_array())
                    .unwrap_or_else(|| panic!("preview-rows rect missing"));
                let height = preview_rows[3].as_f64().unwrap_or(0.0);
                assert!(
                    height > 0.0 && height <= 181.0,
                    "preview-rows height {height}"
                );
                let board = by
                    .get("board")
                    .and_then(|el| el.get("rect"))
                    .and_then(|rect| rect.as_array())
                    .unwrap_or_else(|| panic!("quick missing board rect"));
                assert!(
                    board[3].as_f64().unwrap_or(0.0) > 0.0,
                    "quick board should stay visible: {board:?}"
                );
                assert_eq!(focused_keys(&tree), ["board"], "quick focus");
            }
            "replace" => {
                assert!(
                    by.contains_key("replace-preview"),
                    "replace missing replace-preview"
                );
                let source = by
                    .get("replace-source")
                    .unwrap_or_else(|| panic!("replace missing replace-source"));
                let label = source
                    .get("label")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                assert!(
                    label.contains("the file on disk (fixtures/adv360/stock.keymap)"),
                    "replace-source label: {label:?}"
                );
                assert_el(
                    &by,
                    "replace-change-0-0",
                    Some("text"),
                    Some("Base key 0: &kp Q -> &kp EQUAL"),
                    None,
                    None,
                );
                assert_el(
                    &by,
                    "replace-count",
                    Some("text"),
                    Some("1 binding changes, 0 layer changes."),
                    None,
                    None,
                );
                assert_eq!(focused_keys(&tree), ["board"], "replace focus");
            }
            "guide" => {
                let steps = [
                    ("guide-step-1", "Open a keymap."),
                    ("guide-step-2", "Click a key."),
                    (
                        "guide-step-3",
                        "Type a plain name such as equals, then press Enter.",
                    ),
                    ("guide-step-4", "Save."),
                ];
                for (key, label) in steps {
                    assert_el(&by, key, Some("text"), Some(label), Some(label), None);
                }
                assert_el(
                    &by,
                    "guide-dismiss",
                    Some("button"),
                    Some("Dismiss"),
                    None,
                    None,
                );
                assert_eq!(focused_keys(&tree), ["board"], "guide focus");
            }
            "close-prompt" => {
                assert_el(
                    &by,
                    "close-prompt",
                    Some("dialog"),
                    Some("Discard unsaved keymap bytes?"),
                    None,
                    None,
                );
                assert_el(
                    &by,
                    "close-keep",
                    Some("button"),
                    Some("Keep open"),
                    None,
                    Some(true),
                );
                assert_el(
                    &by,
                    "close-discard",
                    Some("button"),
                    Some("Discard"),
                    None,
                    None,
                );
                assert_el(
                    &by,
                    "close-body",
                    Some("text"),
                    Some(DISK_UNCHANGED),
                    Some(DISK_UNCHANGED),
                    None,
                );
                assert_inert(&by, "close-prompt", false);
                assert_inert(&by, "close-keep", false);
                assert_inert(&by, "board", true);
                assert_inert(&by, "key-0", true);
                assert_eq!(focused_keys(&tree), ["close-keep"], "close-prompt focus");
            }
            other => panic!("unexpected scene {other}"),
        }
    }
}

#[test]
#[allow(clippy::too_many_lines)]
fn scripted_select_edit_save_layer_undo_proves_input_and_disk() {
    let dir = TempDir::new("scripted");
    let keymap = dir.kit();
    let original = fs::read(fixture_keymap()).expect("read fixture");
    let script = dir.path().join("script.json");
    fs::write(&script, SCRIPT).expect("write script");
    let tree_path = dir.path().join("final.json");
    let png_path = dir.path().join("final.png");
    let output = Command::new(BIN)
        .args([
            "--script",
            script.to_str().expect("utf8 script path"),
            "--tree",
            tree_path.to_str().expect("utf8 tree path"),
            "--snap",
            png_path.to_str().expect("utf8 png path"),
            "--scale",
            "1",
            keymap.to_str().expect("utf8 keymap path"),
        ])
        .output()
        .expect("run scripted flow");
    assert_success(&output, "scripted flow");

    let tree = load_tree(&tree_path);
    assert_viewport(&tree);
    assert_eq!(tree["scale"].as_f64(), Some(1.0), "scripted scale");
    let script_warnings = warnings(&tree);
    assert!(
        script_warnings.is_empty(),
        "scripted warnings: {script_warnings:?}"
    );
    let by = elements_by_key(&tree);
    assert_el(
        &by,
        "status",
        Some("status"),
        Some(UNDONE),
        Some(UNDONE),
        None,
    );
    assert_el(
        &by,
        "key-0",
        Some("button"),
        Some("Kp key 0: Equals"),
        None,
        None,
    );
    assert_eq!(
        by.get("key-0")
            .and_then(|element| element.get("fill"))
            .and_then(Value::as_str),
        Some("#2a2833ff"),
        "key-0 final fill"
    );
    assert_el(&by, "layer-1", Some("button"), Some("Kp"), None, None);
    assert_eq!(
        by.get("layer-1")
            .and_then(|element| element.get("fill"))
            .and_then(Value::as_str),
        Some("#e2a14aff"),
        "layer-1 final fill"
    );
    assert_eq!(
        by.get("layer-0")
            .and_then(|element| element.get("fill"))
            .and_then(Value::as_str),
        Some("#2a2833ff"),
        "layer-0 final fill"
    );
    assert_el(
        &by,
        "binding",
        Some("textbox"),
        Some("Binding"),
        Some("&kp Q"),
        Some(true),
    );
    assert_el(&by, "board", None, None, None, Some(false));
    assert_eq!(
        focused_keys(&tree),
        ["binding"],
        "exactly one focused element"
    );

    let saved = fs::read(&keymap).expect("read saved temp keymap");
    let fixture_after = fs::read(fixture_keymap()).expect("read fixture after run");
    assert_eq!(fixture_after, original, "fixture must stay unchanged");
    assert_ne!(saved, original, "temp keymap must differ from fixture");
    assert_eq!(
        saved.len() + 4,
        original.len(),
        "saved file must be fixture length - 4"
    );
    assert!(
        contains(&saved, b"&kp Q &kp N1"),
        "saved missing '&kp Q &kp N1'"
    );
    assert!(
        !contains(&original, b"&kp Q &kp N1"),
        "fixture unexpectedly contains '&kp Q &kp N1'"
    );
    assert_eq!(
        count(&saved, b"&kp Q"),
        count(&original, b"&kp Q") + 1,
        "saved must have exactly one extra '&kp Q'"
    );
    let expected = replace_first(&original, b"&kp EQUAL &kp N1", b"&kp Q &kp N1")
        .expect("fixture contains the first base binding");
    assert_eq!(
        saved, expected,
        "saved keymap must differ from fixture only at the first base binding"
    );
    let start = original
        .iter()
        .zip(&saved)
        .position(|(before, after)| before != after)
        .expect("saved and fixture differ");
    assert!(
        original[..start].ends_with(b"&kp "),
        "splice should follow '&kp '"
    );
    assert_eq!(
        &original[start..start + 5],
        b"EQUAL",
        "fixture span at splice"
    );
    assert_eq!(&saved[start..=start], b"Q", "saved span at splice");
    assert_eq!(
        &saved[start + 1..],
        &original[start + 5..],
        "bytes after splice must match fixture"
    );

    assert_png(&png_path, 20_000);
}

#[test]
#[allow(clippy::too_many_lines)]
fn close_prompt_via_close_button_script() {
    let original = fs::read(fixture_keymap()).expect("read fixture");

    // Phase A: dirty edit + Close opens the prompt; disk and fixture stay untouched.
    let dir = TempDir::new("close-prompt");
    let keymap = dir.kit();
    let script = dir.path().join("script.json");
    fs::write(&script, CLOSE_SCRIPT).expect("write close script");
    let tree_path = dir.path().join("tree.json");
    let output = Command::new(BIN)
        .args([
            "--script",
            script.to_str().expect("utf8 script path"),
            "--tree",
            tree_path.to_str().expect("utf8 tree path"),
            "--scale",
            "1",
            keymap.to_str().expect("utf8 keymap path"),
        ])
        .output()
        .expect("run close script");
    assert_success(&output, "close script");

    let tree = load_tree(&tree_path);
    assert_viewport(&tree);
    let close_warnings = warnings(&tree);
    assert!(
        close_warnings.is_empty(),
        "close prompt warnings: {close_warnings:?}"
    );
    let by = elements_by_key(&tree);
    assert_el(
        &by,
        "close-prompt",
        Some("dialog"),
        Some("Discard unsaved keymap bytes?"),
        None,
        None,
    );
    assert_el(
        &by,
        "close-keep",
        Some("button"),
        Some("Keep open"),
        None,
        Some(true),
    );
    assert_el(
        &by,
        "close-discard",
        Some("button"),
        Some("Discard"),
        None,
        None,
    );
    assert_el(
        &by,
        "close-body",
        Some("text"),
        Some(DISK_UNCHANGED),
        Some(DISK_UNCHANGED),
        None,
    );
    assert_el(
        &by,
        "status",
        Some("status"),
        Some("Open"),
        Some("Open"),
        None,
    );
    assert_el(
        &by,
        "binding",
        Some("textbox"),
        Some("Binding"),
        Some("&kp Q"),
        Some(false),
    );
    assert_el(
        &by,
        "key-0",
        Some("button"),
        Some("Base key 0: Equals"),
        None,
        None,
    );
    assert_inert(&by, "close-prompt", false);
    assert_inert(&by, "close-keep", false);
    assert_inert(&by, "close-discard", false);
    assert_inert(&by, "close-body", false);
    assert_inert(&by, "board", true);
    assert_inert(&by, "key-0", true);
    assert_inert(&by, "status", true);
    assert_inert(&by, "binding", true);
    assert_eq!(focused_keys(&tree), ["close-keep"], "close prompt focus");
    let on_disk = fs::read(&keymap).expect("read temp keymap");
    assert_eq!(on_disk, original, "close prompt must not write the keymap");
    assert_eq!(
        fs::read(fixture_keymap()).expect("read fixture after close prompt"),
        original,
        "fixture must stay unchanged"
    );

    // Phase B: fresh copy, Close then Keep open dismisses the prompt and returns
    // to the edited field without writing the file.
    let dir = TempDir::new("close-keep");
    let keymap = dir.kit();
    let script = dir.path().join("script.json");
    fs::write(&script, CLOSE_KEEP_SCRIPT).expect("write close-keep script");
    let tree_path = dir.path().join("tree.json");
    let output = Command::new(BIN)
        .args([
            "--script",
            script.to_str().expect("utf8 script path"),
            "--tree",
            tree_path.to_str().expect("utf8 tree path"),
            "--scale",
            "1",
            keymap.to_str().expect("utf8 keymap path"),
        ])
        .output()
        .expect("run close-keep script");
    assert_success(&output, "close-keep script");

    let tree = load_tree(&tree_path);
    assert_viewport(&tree);
    let keep_warnings = warnings(&tree);
    assert!(
        keep_warnings.is_empty(),
        "close-keep warnings: {keep_warnings:?}"
    );
    let by = elements_by_key(&tree);
    assert!(
        !by.contains_key("close-prompt"),
        "close-keep must dismiss the dialog"
    );
    assert!(
        !by.contains_key("close-keep"),
        "close-keep button must be gone"
    );
    assert!(
        !by.contains_key("close-discard"),
        "close-discard button must be gone"
    );
    assert_el(
        &by,
        "status",
        Some("status"),
        Some("Open"),
        Some("Open"),
        None,
    );
    assert_el(
        &by,
        "binding",
        Some("textbox"),
        Some("Binding"),
        Some("&kp Q"),
        Some(true),
    );
    assert_el(
        &by,
        "key-0",
        Some("button"),
        Some("Base key 0: Equals"),
        None,
        None,
    );
    assert_inert(&by, "board", false);
    assert_inert(&by, "key-0", false);
    assert_inert(&by, "binding", false);
    assert_eq!(
        focused_keys(&tree),
        ["binding"],
        "focus returns to the binding field"
    );
    let on_disk = fs::read(&keymap).expect("read temp keymap");
    assert_eq!(
        on_disk, original,
        "Keep open must leave the keymap bytes unchanged"
    );
    assert_eq!(
        fs::read(fixture_keymap()).expect("read fixture after keep open"),
        original,
        "fixture must stay unchanged"
    );
}
