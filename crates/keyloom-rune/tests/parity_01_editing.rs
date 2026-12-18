//! S11a: first six GPUI editor flow tests ported to the Rune headless harness.
//! Each test keeps its GPUI name and assertions; status strings follow
//! `EditorState::report` (dirty suffix only while source != disk).

mod support;

use keyloom_rune::state::Keyloom;
use rune::{Key, Runtime};
use support::*;

/// GPUI's `replace_binding`: backspace the current field value, then type.
fn replace_binding(rt: &mut Runtime<Keyloom>, text: &str) {
    let length = field_value(rt, "binding").chars().count();
    backspaces(rt, length);
    type_text(rt, text);
}

/// The open-board element assertions from GPUI's `assert_open_board`.
fn assert_open_board(rt: &Runtime<Keyloom>) {
    assert_eq!(role(rt, "status"), "status");
    assert_eq!(label(rt, "status"), "Open");
    assert!(visible(rt, "status"));
    assert!(visible(rt, "key-0"));
    assert!(rect(rt, "key-0")[2] > 0.0);
    assert!(rect(rt, "key-75")[2] > 0.0);
    assert!(!visible(rt, "key-76"));
    for index in 0..76 {
        let key = format!("key-{index}");
        assert_eq!(role(rt, &key), "button", "{key}");
        let text = label(rt, &key);
        assert!(!text.trim().is_empty(), "{key} label: {text:?}");
    }
    assert_eq!(label(rt, "key-0"), "Base key 0: Equals");
    assert_eq!(label(rt, "key-20"), "Base key 20: Do nothing");
    assert_eq!(label(rt, "undo"), "Undo");
    assert_eq!(label(rt, "redo"), "Redo");
    assert_eq!(label(rt, "save"), "Save");
    assert_eq!(label(rt, "zoom-in"), "Zoom in");
    assert_eq!(label(rt, "zoom-out"), "Zoom out");
    assert_eq!(label(rt, "close"), "Close");
    assert!(visible(rt, "layer-0"));
    assert_eq!(label(rt, "replace-from"), "Replace from…");
    assert_eq!(label(rt, "replace-stock"), "Restore bundled V3.0 stock");
    assert_eq!(label(rt, "replace-reload"), "Reload from disk");
    assert!(visible(rt, "find-key"));
    assert!(visible(rt, "hint"));
    assert!(visible(rt, "binding"));
}

#[test]
fn selecting_a_key_and_saving_changes_only_that_binding() {
    let (dir, path, original, mut rt) = open_temp("parity01-select-save");
    click(&mut rt, "key-0");
    assert_eq!(
        ed(&rt).keymap.binding(0, 0),
        Some("&kp EQUAL"),
        "stored binding"
    );
    assert_eq!(field_value(&rt, "binding"), "&kp EQUAL");
    let length = field_value(&rt, "binding").chars().count();
    backspaces(&mut rt, length);
    type_text(&mut rt, "&kp Q");
    assert_eq!(field_value(&rt, "binding"), "&kp Q");
    click(&mut rt, "save");
    assert_eq!(label(&rt, "status"), "Saved");

    let saved = std::fs::read_to_string(&path).expect("saved keymap");
    let (start, end_before, end_after) = changed_ends(&original, &saved);
    assert!(original[..start].ends_with("&kp "));
    assert_eq!(&original[start..end_before], "EQUAL");
    assert_eq!(&saved[start..end_after], "Q");
    assert_eq!(saved.len(), original.len() - "EQUAL".len() + 1);
    assert!(saved.contains("#include <behaviors.dtsi>"));
    assert!(saved.contains("#include \"macros.dtsi\""));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn searching_for_a_key_and_saving_changes_only_that_binding() {
    let (dir, path, original, mut rt) = open_temp("parity01-search-save");
    click(&mut rt, "key-0");
    click(&mut rt, "find-key");
    type_text(&mut rt, "q");
    assert_eq!(label(&rt, "pick-0"), "Q");
    click(&mut rt, "pick-0");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    click(&mut rt, "save");
    assert_eq!(label(&rt, "status"), "Saved");

    let saved = std::fs::read_to_string(&path).expect("saved keymap");
    let (start, end_before, end_after) = changed_ends(&original, &saved);
    assert!(original[..start].ends_with("&kp "));
    assert_eq!(&original[start..end_before], "EQUAL");
    assert_eq!(&saved[start..end_after], "Q");
    assert!(saved.contains("#include <behaviors.dtsi>"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn undo_after_save_writes_the_earlier_bytes() {
    let (dir, path, original, mut rt) = open_temp("parity01-undo-save");
    assert_eq!(label(&rt, "undo"), "Undo");
    assert_eq!(label(&rt, "redo"), "Redo");
    click(&mut rt, "key-0");
    click(&mut rt, "find-key");
    type_text(&mut rt, "q");
    assert_eq!(label(&rt, "pick-0"), "Q");
    click(&mut rt, "pick-0");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    click(&mut rt, "save");
    assert_eq!(label(&rt, "status"), "Saved");
    let edited = std::fs::read_to_string(&path).expect("edited keymap");
    assert_ne!(edited, original);
    click(&mut rt, "undo");
    // Save moved the disk baseline to the edited bytes; undo restores the
    // original source, so source != disk and the report carries the suffix.
    let undone = with_disk("Undone");
    assert_eq!(label(&rt, "status"), undone.as_str());
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(field_value(&rt, "binding"), "&kp EQUAL");
    assert_eq!(
        std::fs::read_to_string(&path).expect("keymap"),
        edited,
        "undo leaves the saved file alone"
    );
    click(&mut rt, "save");
    assert_eq!(label(&rt, "status"), "Saved");
    assert_eq!(
        std::fs::read_to_string(&path).expect("saved keymap"),
        original
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn redo_reapplies_an_edit_until_a_new_one() {
    let (dir, path, original, mut rt) = open_temp("parity01-redo");
    click(&mut rt, "key-0");
    replace_binding(&mut rt, "&kp Q");
    click(&mut rt, "key-1");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    assert_eq!(field_value(&rt, "binding"), "&kp N1");
    click(&mut rt, "undo");
    // Undo restores the loaded bytes, which equal disk, so no dirty suffix.
    assert_eq!(label(&rt, "status"), "Undone");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(field_value(&rt, "binding"), "&kp N1");
    click(&mut rt, "redo");
    // Redo leaves source != disk (still the original loaded bytes).
    let redone = with_disk("Redone");
    assert_eq!(label(&rt, "status"), redone.as_str());
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    click(&mut rt, "undo");
    click(&mut rt, "key-1");
    replace_binding(&mut rt, "&kp W");
    click(&mut rt, "key-2");
    assert_eq!(ed(&rt).keymap.binding(0, 1), Some("&kp W"));
    click(&mut rt, "redo");
    // A new edit dropped the redo branch; source still differs from disk.
    let stuck = with_disk("Nothing to redo");
    assert_eq!(label(&rt, "status"), stuck.as_str());
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(ed(&rt).keymap.binding(0, 1), Some("&kp W"));
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn undo_keeps_uncommitted_text_until_a_binding_is_stored() {
    let (dir, path, original, mut rt) = open_temp("parity01-undo-field");
    click(&mut rt, "undo");
    assert_eq!(label(&rt, "status"), "Nothing to undo");
    click(&mut rt, "redo");
    assert_eq!(label(&rt, "status"), "Nothing to redo");
    click(&mut rt, "key-0");
    replace_binding(&mut rt, "&kp Q");
    click(&mut rt, "undo");
    assert_eq!(label(&rt, "status"), "Nothing to undo");
    assert_eq!(field_value(&rt, "binding"), "&kp Q");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    click(&mut rt, "layer-1");
    assert_eq!(ed(&rt).layer, 1);
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    click(&mut rt, "undo");
    // Restored original bytes equal disk, so the report has no dirty suffix.
    assert_eq!(label(&rt, "status"), "Undone");
    assert_eq!(ed(&rt).layer, 1);
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
    click(&mut rt, "redo");
    let redone = with_disk("Redone");
    assert_eq!(label(&rt, "status"), redone.as_str());
    assert_eq!(ed(&rt).layer, 1);
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    click(&mut rt, "layer-0");
    click(&mut rt, "key-0");
    assert_eq!(field_value(&rt, "binding"), "&kp Q");
    replace_binding(&mut rt, "&kp W");
    click(&mut rt, "undo");
    assert_eq!(label(&rt, "status"), "Undone");
    assert_eq!(ed(&rt).layer, 0);
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(field_value(&rt, "binding"), "&kp EQUAL");
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn search_enter_undo_redo_and_save_round_trip_the_bytes() {
    let (dir, path, original, mut rt) = open_temp("parity01-enter");
    assert_open_board(&rt);
    click(&mut rt, "key-0");
    assert_eq!(field_value(&rt, "binding"), "&kp EQUAL");
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));

    click(&mut rt, "find-key");
    type_text(&mut rt, "q");
    assert_eq!(field_value(&rt, "find-key"), "q");
    assert_eq!(focused_key(&rt).as_deref(), Some("find-key"));
    assert!(visible(&rt, "pick-0"));
    assert_eq!(label(&rt, "pick-0"), "Q");
    press(&mut rt, Key::Enter);

    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    assert_eq!(field_value(&rt, "binding"), "&kp Q");
    // The edit differs from the loaded bytes, so report appends the suffix.
    let edited = with_disk("Edited");
    assert_eq!(label(&rt, "status"), edited.as_str());
    assert!(visible(&rt, "key-0"));
    click(&mut rt, "save");
    assert_eq!(label(&rt, "status"), "Saved");
    let saved = std::fs::read_to_string(&path).expect("saved keymap");
    assert_binding_splice(&original, &saved, "EQUAL", "Q");

    click(&mut rt, "undo");
    // Save moved disk to the saved bytes; undo restores the original source.
    let undone = with_disk("Undone");
    assert_eq!(label(&rt, "status"), undone.as_str());
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(field_value(&rt, "binding"), "&kp EQUAL");
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), saved);

    click(&mut rt, "redo");
    // Redo returns source to the saved bytes, matching disk: plain "Redone".
    assert_eq!(label(&rt, "status"), "Redone");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    assert_eq!(field_value(&rt, "binding"), "&kp Q");
    assert_eq!(label(&rt, "redo"), "Redo");

    click(&mut rt, "undo");
    let undone_again = with_disk("Undone");
    assert_eq!(label(&rt, "status"), undone_again.as_str());
    click(&mut rt, "save");
    assert_eq!(label(&rt, "status"), "Saved");
    assert_eq!(
        std::fs::read_to_string(&path).expect("restored keymap"),
        original
    );
    let _ = std::fs::remove_dir_all(&dir);
}
