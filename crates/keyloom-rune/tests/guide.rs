//! S10: the first-run guide panel (B1-B3, K1).

mod support;

use std::path::{Path, PathBuf};

use keyloom_rune::state::{GUIDE_STEPS, HINT, guide_flag_path, guide_is_dismissed};
use rune::rune_json::Value;
use support::*;

/// Find a keyed node anywhere in the accessibility JSON tree.
fn a11y_find<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    if node.get("key").and_then(Value::as_str) == Some(key) {
        return Some(node);
    }
    node.get("children")
        .and_then(Value::as_array)
        .and_then(|children| children.iter().find_map(|child| a11y_find(child, key)))
}

/// Restore a temp directory's permissions before removing it, even on panic.
struct RestoreTempDir {
    dir: PathBuf,
}

impl Drop for RestoreTempDir {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&self.dir, std::fs::Permissions::from_mode(0o755));
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn fresh_temp_keymap_shows_four_step_guide_hint_and_board() {
    let (_dir, _path, _original, rt) = open_temp("guide-shows");
    assert!(visible(&rt, "guide"), "guide panel on first open");

    let mut step_names = Vec::new();
    for (index, step) in GUIDE_STEPS.iter().enumerate() {
        let key = format!("guide-step-{}", index + 1);
        assert!(visible(&rt, &key), "{key} visible");
        assert_eq!(role(&rt, &key), "text", "{key} role");
        assert_eq!(name(&rt, &key).as_deref(), Some(*step), "{key} name");
        step_names.push(name(&rt, &key).unwrap_or_default());
    }
    assert_eq!(
        step_names,
        [
            "Open a keymap.",
            "Click a key.",
            "Type a plain name such as equals, then press Enter.",
            "Save.",
        ]
    );
    assert!(!visible(&rt, "guide-step-5"), "no fifth guide step");
    let joined = step_names.join(" ");
    assert!(
        joined.len() < 240,
        "the guide is four steps, not a manual: {joined}"
    );
    assert!(
        !joined.to_lowercase().contains("usb"),
        "the guide does not mention USB: {joined}"
    );

    assert!(visible(&rt, "hint"));
    assert_eq!(role(&rt, "hint"), "text");
    assert_eq!(label(&rt, "hint"), HINT);
    assert_eq!(
        el(&rt, "hint").text.as_deref(),
        Some("Type a plain name. Save changes only the selected key.")
    );

    assert_eq!(role(&rt, "status"), "status");
    assert_eq!(label(&rt, "status"), "Open");

    for index in 0..76 {
        let key = format!("key-{index}");
        assert_eq!(role(&rt, &key), "button", "{key} exists as a button");
    }
    let layer_count = ed(&rt).keymap.layers().len();
    assert_eq!(layer_count, 8);
    for index in 0..layer_count {
        let key = format!("layer-{index}");
        assert!(visible(&rt, &key), "{key} tab exists");
    }

    // Rune accessibility tree: every step and the hint are named, and the
    // Dismiss button carries its label.
    let tree = rt.accessibility_json();
    for (index, step) in GUIDE_STEPS.iter().enumerate() {
        let node = a11y_find(&tree, &format!("guide-step-{}", index + 1));
        let node = node.unwrap_or_else(|| panic!("guide-step-{} in a11y tree", index + 1));
        assert_eq!(node["role"], "label", "step {} role", index + 1);
        assert_eq!(node["name"], *step, "step {} name", index + 1);
    }
    let dismiss = a11y_find(&tree, "guide-dismiss").expect("guide-dismiss in a11y tree");
    assert_eq!(dismiss["role"], "button");
    assert_eq!(dismiss["name"], "Dismiss");
    let hint = a11y_find(&tree, "hint").expect("hint in a11y tree");
    assert_eq!(hint["role"], "label");
    assert_eq!(hint["name"], HINT);
}

#[test]
fn dismiss_hides_guide_writes_flag_and_leaves_keymap_alone() {
    let (dir, path, original, mut rt) = open_temp("guide-dismiss");
    assert_eq!(focused_key(&rt).as_deref(), Some("board"));

    click(&mut rt, "guide-dismiss");
    assert!(!visible(&rt, "guide"), "guide hidden after Dismiss");
    for index in 1..=4 {
        assert!(
            !visible(&rt, &format!("guide-step-{index}")),
            "guide-step-{index} hidden"
        );
    }
    assert!(visible(&rt, "hint"), "hint stays visible");
    assert_eq!(label(&rt, "hint"), HINT);
    assert_eq!(
        focused_key(&rt).as_deref(),
        Some("board"),
        "Dismiss preserves board focus"
    );
    assert_eq!(label(&rt, "status"), "Open", "status unchanged");
    assert_eq!(rt.state.ed().history.undo_available(), 0);

    let saved = std::fs::read_to_string(&path).expect("keymap");
    assert_eq!(saved, original, "dismiss does not change keymap bytes");

    let flag = dir.join(".adv360.keymap.keyloom-guide");
    assert!(flag.is_file(), "dismiss writes a flag outside the keymap");
    assert_ne!(flag, path);
    assert_eq!(
        std::fs::read_to_string(&flag).expect("flag contents"),
        "dismissed\n"
    );
    assert!(guide_is_dismissed(&path));
    assert_eq!(guide_flag_path(&path), Some(flag));
}

#[test]
fn second_launch_stays_quiet_without_guide() {
    let (dir, path, original, mut rt) = open_temp("guide-second");
    click(&mut rt, "guide-dismiss");
    assert!(dir.join(".adv360.keymap.keyloom-guide").is_file());
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    let rt = runtime_for_path(&path);
    assert!(!visible(&rt, "guide"), "the next launch stays quiet");
    for index in 1..=4 {
        assert!(!visible(&rt, &format!("guide-step-{index}")));
    }
    assert!(visible(&rt, "hint"));
    assert_eq!(label(&rt, "hint"), HINT);
    assert_eq!(role(&rt, "status"), "status");
    assert_eq!(label(&rt, "status"), "Open");
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
    assert_eq!(rt.state.ed().history.undo_available(), 0);
}

#[test]
fn guide_flag_write_failure_reports_and_keeps_guide() {
    use std::os::unix::fs::PermissionsExt;

    let (dir, path, original) = temp_adv360("guide-fail");
    let _guard = RestoreTempDir { dir: dir.clone() };
    let flag = dir.join(".adv360.keymap.keyloom-guide");
    assert_eq!(guide_flag_path(&path), Some(flag.clone()));
    assert!(!guide_is_dismissed(&path));

    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555))
        .expect("make directory read-only");

    let mut rt = runtime_for_path(&path);
    assert!(visible(&rt, "guide"));
    click(&mut rt, "guide-dismiss");

    // Root can still write into a 0555 directory; treat that as an
    // environment limitation rather than a Keyloom failure.
    if !ed(&rt).show_guide && flag.is_file() {
        eprintln!(
            "skipping guide flag failure assertions: the directory stayed writable (running as root?)"
        );
        return;
    }

    assert!(ed(&rt).show_guide, "guide stays visible on write failure");
    assert!(visible(&rt, "guide"));
    assert!(visible(&rt, "guide-step-1"));
    let status = label(&rt, "status");
    assert!(
        status.starts_with("Could not save the guide flag: "),
        "status {status:?}"
    );
    let detail = status
        .strip_prefix("Could not save the guide flag: ")
        .expect("prefix");
    assert!(!detail.is_empty(), "status names the OS error: {status:?}");
    assert!(
        detail.to_lowercase().contains("permission")
            || detail.contains("os error")
            || detail.to_lowercase().contains("denied"),
        "status names the OS error: {status:?}"
    );
    assert!(!flag.exists(), "no flag file on failure");
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
    assert_eq!(rt.state.ed().history.undo_available(), 0);
    assert!(!guide_is_dismissed(&path));
}

#[test]
fn welcome_has_no_guide_and_flag_path_needs_a_file_name() {
    let rt = welcome_runtime();
    assert!(!visible(&rt, "guide"));
    for index in 1..=4 {
        assert!(!visible(&rt, &format!("guide-step-{index}")));
    }
    assert!(!visible(&rt, "hint"));

    assert_eq!(guide_flag_path(Path::new("/")), None);
    assert_eq!(guide_flag_path(Path::new("")), None);
    assert!(!guide_is_dismissed(Path::new("/")));
    assert_eq!(
        guide_flag_path(Path::new("/tmp/adv360.keymap")),
        Some(PathBuf::from("/tmp/.adv360.keymap.keyloom-guide"))
    );
}
