//! Parity review verification gaps: D9 pending-field commit edge cases,
//! K2 error status catalogue (open/layout/clear/fill/undo/guide), and
//! negative J5 cases (rejected click on another key/layer).

mod support;

use std::path::PathBuf;

use keyloom_keymap::{BlankBinding, KeymapFile, PhysicalLayout};
use keyloom_rune::state::{EditorState, Screen};
use support::*;

#[test]
fn d9_valid_pending_rename_commits_field_then_renames() {
    let (_dir, path, original, mut rt) = open_temp("gaps-pending-rename");

    click(&mut rt, "key-0");
    assert_eq!(focused_key(&rt).as_deref(), Some("binding"));
    type_text(&mut rt, "&kp Q");
    assert_eq!(field_value(&rt, "binding"), "&kp Q");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));

    click(&mut rt, "layer-name");
    assert_eq!(focused_key(&rt).as_deref(), Some("layer-name"));
    assert_eq!(field_value(&rt, "binding"), "&kp Q");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    replace_field(&mut rt, "layer-name", "Home");
    assert_eq!(field_value(&rt, "layer-name"), "Home");
    assert_eq!(field_value(&rt, "binding"), "&kp Q");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));

    click(&mut rt, "layer-rename");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    assert_eq!(ed(&rt).keymap.layers()[0].display_name(), Some("Home"));
    assert_eq!(ed(&rt).history.undo_available(), 2);
    assert_eq!(ed(&rt).status, with_disk("Edited"));
    assert_eq!(label(&rt, "layer-0"), "Home");
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    rt.update(|s, _| s.ed_mut().undo());
    frame(&mut rt);
    assert_eq!(ed(&rt).keymap.layers()[0].display_name(), Some("Base"));
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    assert_eq!(ed(&rt).history.undo_available(), 1);
    assert_eq!(label(&rt, "layer-0"), "Base");
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    rt.update(|s, _| s.ed_mut().undo());
    frame(&mut rt);
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(ed(&rt).keymap.layers()[0].display_name(), Some("Base"));
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(ed(&rt).history.undo_available(), 0);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}

#[test]
fn d9_pick_discards_dirty_pending_field_by_design() {
    let (_dir, path, original, mut rt) = open_temp("gaps-pick-dirty");

    click(&mut rt, "key-0");
    type_text(&mut rt, "&kp W");
    assert_eq!(field_value(&rt, "binding"), "&kp W");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));

    click(&mut rt, "find-key");
    type_text(&mut rt, "q");
    assert_eq!(label(&rt, "pick-0"), "Q");

    click(&mut rt, "pick-0");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    assert_ne!(ed(&rt).keymap.binding(0, 0), Some("&kp W"));
    assert_eq!(ed(&rt).history.undo_available(), 1);
    assert_eq!(field_value(&rt, "binding"), "&kp Q");
    assert_eq!(ed(&rt).status, with_disk("Edited"));
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    click(&mut rt, "undo");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(field_value(&rt, "binding"), "&kp EQUAL");
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(ed(&rt).history.undo_available(), 0);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}

#[test]
fn d9_rejected_click_on_other_key_refocuses_binding() {
    let (_dir, path, original, mut rt) = open_temp("gaps-rejected-click");

    click(&mut rt, "key-0");
    type_text(&mut rt, "nope;");
    assert_eq!(field_value(&rt, "binding"), "nope;");
    let expected = "Base key 0: a binding must be a behavior or a macro call, with no < > ; or newline. The file was not written.";

    click(&mut rt, "key-1");
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(ed(&rt).status, expected);
    assert_eq!(focused_key(&rt).as_deref(), Some("binding"));
    assert_eq!(field_value(&rt, "binding"), "nope;");
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    click(&mut rt, "layer-1");
    assert_eq!(ed(&rt).layer, 0);
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(ed(&rt).status, expected);
    assert_eq!(field_value(&rt, "binding"), "nope;");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}

#[test]
fn k2_open_parse_and_layout_parse_errors() {
    // (a) The keymap itself does not parse.
    let dir = temp_dir("gaps-bad-keymap");
    let bad_text = "this is not a keymap\n";
    let keymap_oracle = KeymapFile::parse(bad_text)
        .expect_err("bad keymap text must be rejected")
        .to_string();
    assert_ne!(keymap_oracle.len(), 0);
    let bad_path = dir.join("bad.keymap");
    std::fs::write(&bad_path, bad_text).expect("bad keymap");

    assert_eq!(
        EditorState::open(bad_path.clone()).err(),
        Some(keymap_oracle.clone())
    );
    let mut rt = welcome_runtime();
    click(&mut rt, "keymap-path");
    type_text(&mut rt, bad_path.to_str().expect("utf8 path"));
    click(&mut rt, "open-keymap");
    assert_eq!(label(&rt, "status"), keymap_oracle);
    assert_eq!(rt.state.screen, Screen::Welcome);
    assert!(rt.state.editor.is_none());
    assert!(!visible(&rt, "key-0"));

    // (b) The keymap parses but its sibling info.json does not.
    let dir = temp_dir("gaps-bad-layout");
    let layout_text = "{ not json";
    let layout_oracle = PhysicalLayout::parse(layout_text)
        .expect_err("bad layout JSON must be rejected")
        .to_string();
    assert!(layout_oracle.starts_with("layout JSON is invalid: "));
    let path = dir.join("adv360.keymap");
    std::fs::write(&path, STOCK).expect("stock keymap");
    std::fs::write(dir.join("info.json"), layout_text).expect("bad layout");

    assert_eq!(
        EditorState::open(path.clone()).err(),
        Some(layout_oracle.clone())
    );
    let mut rt = welcome_runtime();
    click(&mut rt, "keymap-path");
    type_text(&mut rt, path.to_str().expect("utf8 path"));
    click(&mut rt, "open-keymap");
    assert_eq!(label(&rt, "status"), layout_oracle);
    assert_eq!(rt.state.screen, Screen::Welcome);
    assert!(rt.state.editor.is_none());
    assert!(!visible(&rt, "key-0"));
}

#[test]
fn k2_clear_and_fill_error_statuses() {
    let (_dir, path, original, mut rt) = open_temp("gaps-clear-fill-errors");

    let clear_oracle = {
        let mut oracle = ed(&rt).keymap.clone();
        oracle
            .clear_layer(99, BlankBinding::Trans)
            .expect_err("clear on a missing layer is rejected")
            .to_string()
    };
    let clear_expected = ed(&rt).report(&clear_oracle);
    rt.update(|s, _| {
        let state = s.ed_mut();
        state.layer = 99;
        state.apply_clear(BlankBinding::Trans);
    });
    frame(&mut rt);
    assert_eq!(ed(&rt).status, clear_expected);
    assert_eq!(ed(&rt).status, "that layer or key is not in the keymap");
    assert_eq!(ed(&rt).keymap.source(), original);

    let fill_source_oracle = {
        let mut oracle = ed(&rt).keymap.clone();
        oracle
            .fill_layer(0, 99)
            .expect_err("fill from a missing layer is rejected")
            .to_string()
    };
    let fill_source_expected = ed(&rt).report(&fill_source_oracle);
    rt.update(|s, _| {
        let state = s.ed_mut();
        state.layer = 0;
        state.apply_fill(99);
    });
    frame(&mut rt);
    assert_eq!(ed(&rt).status, fill_source_expected);
    assert_eq!(ed(&rt).status, "that layer or key is not in the keymap");
    assert_eq!(ed(&rt).keymap.source(), original);

    let fill_same_oracle = {
        let mut oracle = ed(&rt).keymap.clone();
        oracle
            .fill_layer(0, 0)
            .expect_err("fill from the same non-empty layer is rejected")
            .to_string()
    };
    let fill_same_expected = ed(&rt).report(&fill_same_oracle);
    rt.update(|s, _| s.ed_mut().apply_fill(0));
    frame(&mut rt);
    assert_eq!(ed(&rt).status, fill_same_expected);
    assert_eq!(ed(&rt).status, "that layer edit is not available");
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(ed(&rt).history.undo_available(), 0);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}

#[test]
fn k2_undo_and_redo_failure_statuses() {
    let (_dir, path, original, mut rt) = open_temp("gaps-undo-failure");
    let bad_snapshot = "not a keymap template {{{";
    let parse_error = KeymapFile::parse(bad_snapshot)
        .expect_err("bad snapshot must not parse")
        .to_string();
    assert_ne!(parse_error.len(), 0);

    // `record` stores the before snapshot in `past`, so seeding it with an
    // unparseable keymap makes the next undo fail.
    rt.update(|s, _| {
        let state = s.ed_mut();
        let current = state.keymap.source().to_owned();
        state.history.record(bad_snapshot, &current);
    });
    frame(&mut rt);
    assert_eq!(ed(&rt).history.undo_available(), 1);

    click(&mut rt, "undo");
    let undo_expected = ed(&rt).report(&format!("Undo failed: {parse_error}"));
    assert_eq!(ed(&rt).status, undo_expected);
    assert_eq!(label(&rt, "status"), undo_expected);
    assert!(ed(&rt).status.starts_with("Undo failed: "));
    assert!(ed(&rt).status.contains(&parse_error));
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(ed(&rt).history.undo_available(), 0);
    assert_eq!(ed(&rt).history.redo_available(), 0);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    // Redo failure cannot be constructed through EditHistory's public API:
    // `future` is only ever filled by `undo` with the prior `KeymapFile`
    // source, which always parses, while `record` seeds only `past`. So after
    // the failed undo the redo branch is empty and reports Nothing to redo.
    click(&mut rt, "redo");
    assert_eq!(ed(&rt).status, "Nothing to redo");
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}

#[test]
fn k2_guide_flag_without_file_name_status() {
    let (_dir, path, original, mut rt) = open_temp("gaps-guide-no-name");
    assert!(ed(&rt).show_guide);
    assert!(visible(&rt, "guide"));

    rt.update(|s, _| {
        s.ed_mut().path = PathBuf::from("/");
    });
    frame(&mut rt);
    assert_eq!(ed(&rt).keymap.source(), ed(&rt).disk);

    click(&mut rt, "guide-dismiss");
    assert!(ed(&rt).show_guide);
    assert_eq!(ed(&rt).status, "Could not save the guide flag");
    assert_eq!(label(&rt, "status"), "Could not save the guide flag");
    assert!(visible(&rt, "guide"));
    assert!(visible(&rt, "guide-step-1"));
    assert_eq!(ed(&rt).keymap.source(), ed(&rt).disk);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}
