//! S11d: last six GPUI editor tests ported to the Rune headless harness.
//! Each test keeps its GPUI name and assertions; status strings follow
//! `EditorState::report` (dirty suffix only while source != disk).

mod support;

use keyloom_keymap::{KeymapFile, replace_preview};
use keyloom_rune::state::Keyloom;
use rune::{Key, Runtime, Shell};
use support::*;

fn parsed(source: &str) -> KeymapFile {
    KeymapFile::parse(source).expect("keymap parses")
}

fn count_label(oracle: &keyloom_keymap::ReplacePreview) -> String {
    format!(
        "{} binding changes, {} layer changes.",
        oracle.bindings.len(),
        oracle.layers.len()
    )
}

/// GPUI's `replace_binding`: backspace the current field value, then type.
fn replace_binding(rt: &mut Runtime<Keyloom>, text: &str) {
    let length = field_value(rt, "binding").chars().count();
    backspaces(rt, length);
    type_text(rt, text);
}

/// GPUI's `editor.read(cx).focus.clone().focus(window, cx)`.
fn focus_board(rt: &mut Runtime<Keyloom>) {
    rt.update(|_, tx| tx.focus("board", false));
    frame(rt);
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
fn replace_from_file_previews_cancels_applies_and_undoes_in_one_step() {
    let (dir, path, original) = temp_adv360("replace-file");
    let source_path = dir.join("mouse.keymap");
    std::fs::write(&source_path, MOUSE).expect("candidate");
    let expected = replace_preview(&parsed(&original), &parsed(MOUSE));
    let first = expected.bindings.first().expect("a binding change").clone();
    let expected_count = count_label(&expected);

    let mut rt = runtime_for_path(&path);
    click(&mut rt, "key-0");
    assert_eq!(ed(&rt).selected, Some(0));
    replace_field(&mut rt, "replace-path", &source_path.to_string_lossy());
    // Enter submits the single-line Replace path field (J5).
    press(&mut rt, Key::Enter);

    assert_eq!(ed(&rt).keymap.source(), original, "preview mutates nothing");
    assert_eq!(ed(&rt).history.undo_available(), 0);
    assert_eq!(label(&rt, "status"), "Replace preview");
    let source_label = label(&rt, "replace-source");
    assert!(
        source_label.contains(&source_path.display().to_string()),
        "{source_label}"
    );
    let dest_label = label(&rt, "replace-dest");
    assert!(
        dest_label.contains(&path.display().to_string()),
        "{dest_label}"
    );
    assert_eq!(label(&rt, "replace-count"), expected_count);
    assert_eq!(
        label(
            &rt,
            &format!("replace-change-{}-{}", first.layer, first.index)
        ),
        first.label()
    );

    click(&mut rt, "replace-cancel");
    assert_eq!(label(&rt, "status"), "Canceled");
    assert!(ed(&rt).replacement.is_none());
    assert!(!visible(&rt, "replace-preview"));
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(ed(&rt).layer, 0);
    assert_eq!(ed(&rt).history.undo_available(), 0);
    assert_eq!(ed(&rt).history.redo_available(), 0);
    assert!(!ed(&rt).differs_from_disk());
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
    assert_eq!(
        std::fs::read_to_string(&source_path).expect("candidate"),
        MOUSE
    );

    click(&mut rt, "replace-from");
    assert!(ed(&rt).replacement.is_some());
    assert!(visible(&rt, "replace-preview"));
    click(&mut rt, "replace-apply");
    assert_eq!(ed(&rt).keymap.source(), MOUSE);
    assert_eq!(ed(&rt).path, path);
    assert_eq!(ed(&rt).disk, original);
    assert_eq!(ed(&rt).history.undo_available(), 1);
    assert_eq!(ed(&rt).selected, None);
    assert_eq!(ed(&rt).layer, 0);
    assert!(ed(&rt).preview.is_none());
    assert_eq!(field_value(&rt, "binding"), "");
    assert_eq!(field_value(&rt, "layer-name"), "Base");
    let replaced = with_disk("Replaced");
    assert_eq!(label(&rt, "status"), replaced.as_str());
    assert!(ed(&rt).replacement.is_none());
    assert!(!visible(&rt, "replace-preview"));
    assert_eq!(
        std::fs::read_to_string(&path).expect("keymap"),
        original,
        "apply does not write the open file"
    );
    assert_eq!(
        std::fs::read_to_string(&source_path).expect("candidate"),
        MOUSE,
        "apply does not write the source file"
    );

    click(&mut rt, "undo");
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(label(&rt, "status"), "Undone");
    click(&mut rt, "redo");
    assert_eq!(ed(&rt).keymap.source(), MOUSE);
    let redone = with_disk("Redone");
    assert_eq!(label(&rt, "status"), redone.as_str());

    click(&mut rt, "save");
    assert_eq!(label(&rt, "status"), "Saved");
    assert_eq!(std::fs::read_to_string(&path).expect("saved"), MOUSE);
    assert_eq!(
        std::fs::read_to_string(&source_path).expect("candidate"),
        MOUSE
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn replace_stock_and_invalid_candidates_leave_the_window_alone() {
    let (dir, path, original) = temp_adv360("replace-invalid");
    let same_path = dir.join("same.keymap");
    std::fs::write(&same_path, &original).expect("identical candidate");
    let bad_path = dir.join("bad.keymap");
    std::fs::write(&bad_path, "this is not a keymap\n").expect("bad candidate");
    let short_path = dir.join("short.keymap");
    std::fs::write(
        &short_path,
        "/ {\n    keymap {\n        compatible = \"zmk,keymap\";\n        default_layer {\n            display-name = \"Base\";\n            bindings = < &kp A &kp B >;\n        };\n    };\n};\n",
    )
    .expect("short candidate");

    let mut rt = runtime_for_path(&path);
    replace_field(&mut rt, "replace-path", &same_path.to_string_lossy());
    click(&mut rt, "replace-from");
    assert_eq!(label(&rt, "status"), "Nothing to change");
    assert!(ed(&rt).replacement.is_none());
    assert!(!visible(&rt, "replace-preview"));

    replace_field(
        &mut rt,
        "replace-path",
        &dir.join("missing.keymap").to_string_lossy(),
    );
    click(&mut rt, "replace-from");
    let missing = label(&rt, "status");
    assert!(missing.starts_with("Replace failed:"), "{missing}");
    assert!(missing.ends_with("The file was not written."), "{missing}");
    assert!(ed(&rt).replacement.is_none());
    assert!(!visible(&rt, "replace-preview"));

    replace_field(&mut rt, "replace-path", &bad_path.to_string_lossy());
    click(&mut rt, "replace-from");
    let bad = label(&rt, "status");
    assert!(bad.starts_with("Replace failed:"), "{bad}");
    assert!(bad.ends_with("The file was not written."), "{bad}");
    assert!(ed(&rt).replacement.is_none());
    assert!(!visible(&rt, "replace-preview"));

    let short_text = short_path.to_string_lossy().into_owned();
    replace_field(&mut rt, "replace-path", &short_text);
    assert_eq!(field_value(&rt, "replace-path"), short_text);
    assert!(short_path.is_file());
    click(&mut rt, "replace-from");
    assert_eq!(
        label(&rt, "status"),
        "Replace: Base has 2 keys. The layout has 76 keys. The file was not written."
    );
    assert!(ed(&rt).replacement.is_none());
    assert!(!visible(&rt, "replace-preview"));
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(ed(&rt).history.undo_available(), 0);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    click(&mut rt, "key-0");
    replace_binding(&mut rt, "&kp Q");
    click(&mut rt, "key-1");
    assert_eq!(ed(&rt).history.undo_available(), 1);
    click(&mut rt, "replace-stock");
    assert_eq!(
        label(&rt, "status"),
        "Replace preview. The file on disk is unchanged."
    );
    let stock_source = label(&rt, "replace-source");
    assert!(
        stock_source.contains("bundled V3.0 stock keymap"),
        "{stock_source}"
    );
    assert!(
        stock_source.contains("stock.keymap in the repo"),
        "{stock_source}"
    );
    assert!(
        stock_source.contains("not the firmware on the keyboard"),
        "{stock_source}"
    );
    assert_eq!(
        label(&rt, "replace-change-0-0"),
        "Base key 0: &kp Q -> &kp EQUAL"
    );
    click(&mut rt, "replace-apply");
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(ed(&rt).history.undo_available(), 2);
    assert_eq!(label(&rt, "status"), "Replaced");
    click(&mut rt, "undo");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    let undone_edited = with_disk("Undone");
    assert_eq!(label(&rt, "status"), undone_edited.as_str());
    click(&mut rt, "undo");
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(label(&rt, "status"), "Undone");
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn replace_commits_a_dirty_field_and_clamps_to_fewer_layers() {
    let (dir, path, original) = temp_adv360("replace-dirty");
    let bindings = (0..76).map(|_| "&kp A").collect::<Vec<_>>().join(" ");
    let candidate_text = format!(
        "/ {{\n    keymap {{\n        compatible = \"zmk,keymap\";\n        only_layer {{\n            display-name = \"Only\";\n            bindings = < {bindings} >;\n        }};\n    }};\n}};\n"
    );
    let candidate_path = dir.join("only.keymap");
    std::fs::write(&candidate_path, &candidate_text).expect("candidate");

    let mut rt = runtime_for_path(&path);
    click(&mut rt, "layer-2");
    click(&mut rt, "key-0");
    replace_binding(&mut rt, "&kp Q");
    assert_eq!(field_value(&rt, "binding"), "&kp Q");
    assert_ne!(ed(&rt).keymap.binding(2, 0), Some("&kp Q"));

    replace_field(&mut rt, "replace-path", &candidate_path.to_string_lossy());
    click(&mut rt, "replace-from");
    assert_eq!(
        ed(&rt).keymap.binding(2, 0),
        Some("&kp Q"),
        "replace commits the pending field first"
    );
    assert_eq!(ed(&rt).history.undo_available(), 1);
    assert_eq!(ed(&rt).layer, 2);
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(
        label(&rt, "status"),
        "Replace preview. The file on disk is unchanged."
    );
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    click(&mut rt, "replace-cancel");
    assert_eq!(
        label(&rt, "status"),
        "Canceled. The file on disk is unchanged."
    );
    assert!(ed(&rt).replacement.is_none());
    assert_eq!(ed(&rt).keymap.binding(2, 0), Some("&kp Q"));
    assert_eq!(ed(&rt).history.undo_available(), 1);

    click(&mut rt, "replace-from");
    click(&mut rt, "replace-apply");
    assert_eq!(ed(&rt).keymap.source(), candidate_text);
    assert_eq!(ed(&rt).keymap.layers().len(), 1);
    assert_eq!(ed(&rt).layer, 0, "layer clamps into the new file");
    assert_eq!(ed(&rt).selected, None);
    assert_eq!(field_value(&rt, "binding"), "");
    assert_eq!(field_value(&rt, "layer-name"), "Only");
    assert_eq!(ed(&rt).history.undo_available(), 2);
    assert_eq!(
        label(&rt, "status"),
        "Replaced. The file on disk is unchanged."
    );

    click(&mut rt, "undo");
    assert_eq!(ed(&rt).keymap.layers().len(), 8);
    assert_eq!(ed(&rt).keymap.binding(2, 0), Some("&kp Q"));
    assert_eq!(
        label(&rt, "status"),
        "Undone. The file on disk is unchanged."
    );
    click(&mut rt, "undo");
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(label(&rt, "status"), "Undone");
    click(&mut rt, "redo");
    assert_eq!(
        label(&rt, "status"),
        "Redone. The file on disk is unchanged."
    );
    click(&mut rt, "redo");
    assert_eq!(ed(&rt).keymap.source(), candidate_text);
    assert_eq!(
        label(&rt, "status"),
        "Redone. The file on disk is unchanged."
    );

    click(&mut rt, "close");
    assert!(ed(&rt).close_prompt);
    assert!(visible(&rt, "close-prompt"));
    assert_eq!(role(&rt, "close-prompt"), "dialog");
    assert_eq!(label(&rt, "close-title"), "Discard unsaved keymap bytes?");
    assert_eq!(label(&rt, "close-body"), "The file on disk is unchanged.");
    assert_eq!(label(&rt, "close-keep"), "Keep open");
    assert_eq!(label(&rt, "close-discard"), "Discard");
    assert_eq!(rt.shell_request, None);
    click(&mut rt, "close-discard");
    assert!(!ed(&rt).close_prompt);
    assert!(!visible(&rt, "close-prompt"));
    assert_eq!(rt.shell_request, Some(Shell::Close));
    assert_eq!(
        std::fs::read_to_string(&path).expect("discard leaves disk"),
        original
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn keyboard_moves_undo_and_redo_without_writing() {
    let (dir, path, original) = temp_adv360("keys");
    let mut rt = runtime_for_path(&path);
    let on_disk = |path: &std::path::Path| std::fs::read_to_string(path).expect("keymap");

    assert_eq!(focused_key(&rt).as_deref(), Some("board"));
    assert_eq!(ed(&rt).selected, None);

    press(&mut rt, Key::Right);
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(field_value(&rt, "binding"), "&kp EQUAL");
    assert_eq!(focused_key(&rt).as_deref(), Some("board"));
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));

    press(&mut rt, Key::Right);
    assert_eq!(ed(&rt).selected, Some(1));
    assert_eq!(field_value(&rt, "binding"), "&kp N1");
    assert_eq!(on_disk(&path), original, "moving does not write");

    press(&mut rt, Key::Left);
    assert_eq!(ed(&rt).selected, Some(0));
    press(&mut rt, Key::Left);
    assert_eq!(ed(&rt).selected, Some(0));

    click(&mut rt, "binding");
    replace_binding(&mut rt, "nope;");
    focus_board(&mut rt);
    press(&mut rt, Key::Right);
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(
        label(&rt, "status"),
        "Base key 0: a binding must be a behavior or a macro call, with no < > ; or newline. The file was not written."
    );
    assert_eq!(on_disk(&path), original);

    click(&mut rt, "binding");
    replace_binding(&mut rt, "&kp Q");
    assert_eq!(field_value(&rt, "binding"), "&kp Q");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    press(&mut rt, Key::Right);
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(field_value(&rt, "binding"), "&kp Q");
    assert_eq!(focused_key(&rt).as_deref(), Some("binding"));
    let len = field_value(&rt, "binding").chars().count();
    assert_eq!(
        (ed(&rt).binding.anchor, ed(&rt).binding.focus),
        (len, len),
        "Right was consumed by the focused Binding field, leaving its caret at the end"
    );

    focus_board(&mut rt);
    press(&mut rt, Key::Right);
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    assert_eq!(ed(&rt).selected, Some(1));
    let edited = with_disk("Edited");
    assert_eq!(label(&rt, "status"), edited.as_str());
    assert_eq!(on_disk(&path), original);

    click(&mut rt, "find-key");
    type_text(&mut rt, "q");
    assert_eq!(field_value(&rt, "find-key"), "q");
    assert_eq!(focused_key(&rt).as_deref(), Some("find-key"));
    assert_eq!(label(&rt, "pick-0"), "Q");
    press(&mut rt, Key::Right);
    assert_eq!(field_value(&rt, "find-key"), "q");
    assert_eq!(ed(&rt).selected, Some(1));
    assert_eq!(focused_key(&rt).as_deref(), Some("find-key"));
    let status_before = label(&rt, "status");
    press_event(&mut rt, command_event('z', false));
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    assert_eq!(ed(&rt).selected, Some(1));
    assert_eq!(focused_key(&rt).as_deref(), Some("find-key"));
    assert_eq!(
        label(&rt, "status"),
        status_before,
        "board undo did not run"
    );
    assert_eq!(field_value(&rt, "find-key"), "");
    assert_eq!(on_disk(&path), original);

    focus_board(&mut rt);
    press_event(&mut rt, command_event('z', false));
    assert_eq!(label(&rt, "status"), "Undone");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(on_disk(&path), original);
    press_event(&mut rt, command_event('z', true));
    let redone = with_disk("Redone");
    assert_eq!(label(&rt, "status"), redone.as_str());
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    assert_eq!(on_disk(&path), original);
    press_event(&mut rt, command_event('z', false));
    click(&mut rt, "save");
    assert_eq!(label(&rt, "status"), "Saved");

    assert_eq!(ed(&rt).keymap.layers()[4].display_name(), Some("Red"));
    click(&mut rt, "layer-4");
    assert_eq!(ed(&rt).selected, None);
    focus_board(&mut rt);
    press(&mut rt, Key::Right);
    assert_eq!(label(&rt, "status"), "No binding on this layer");
    assert_eq!(ed(&rt).selected, None);
    assert_eq!(on_disk(&path), original);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_missing_sibling_uses_the_bundled_layout_without_confirming_it() {
    let dir = temp_dir("bundled");
    let stock = dir.join("stock.keymap");
    std::fs::write(&stock, STOCK).expect("stock");
    let mut rt = runtime_for_path(&stock);
    assert_eq!(
        label(&rt, "status"),
        "The bundled Advantage360 layout is in use."
    );
    for index in 0..76 {
        let key = format!("key-{index}");
        assert!(visible(&rt, &key), "{key}");
        assert_eq!(role(&rt, &key), "button", "{key}");
    }
    assert!(visible(&rt, "key-0"));
    assert!(visible(&rt, "key-75"));
    assert!(!visible(&rt, "key-76"));

    click(&mut rt, "close");
    assert!(!ed(&rt).close_prompt);
    assert!(!visible(&rt, "close-prompt"));
    assert_eq!(rt.shell_request, Some(Shell::Close));

    let tiny = dir.join("tiny.keymap");
    std::fs::write(
        &tiny,
        r#"/ {
    keymap {
        compatible = "zmk,keymap";
        default_layer {
            display-name = "Base";
            bindings = < &kp A &kp B >;
        };
    };
};
"#,
    )
    .expect("tiny");
    let rt = runtime_for_path(&tiny);
    assert_eq!(
        label(&rt, "status"),
        "The bundled Advantage360 layout is in use. Base has 2 keys. The layout has 76 keys. The file was not written."
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn guide_shows_four_steps_and_dismiss_leaves_the_keymap() {
    let (dir, path, original) = temp_adv360("guide");
    let mut rt = runtime_for_path(&path);
    assert_open_board(&rt);
    let steps = [
        name(&rt, "guide-step-1"),
        name(&rt, "guide-step-2"),
        name(&rt, "guide-step-3"),
        name(&rt, "guide-step-4"),
    ];
    assert!(!visible(&rt, "guide-step-5"));
    let text = steps
        .iter()
        .flatten()
        .cloned()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        text.len() < 240,
        "the guide is four steps, not a manual: {text}"
    );
    assert!(
        !text.to_lowercase().contains("usb"),
        "the guide does not mention USB: {text}"
    );
    assert_eq!(
        steps,
        [
            Some("Open a keymap.".to_owned()),
            Some("Click a key.".to_owned()),
            Some("Type a plain name such as equals, then press Enter.".to_owned()),
            Some("Save.".to_owned()),
        ]
    );
    assert_eq!(
        label(&rt, "hint"),
        "Type a plain name. Save changes only the selected key."
    );
    click(&mut rt, "guide-dismiss");
    assert!(!visible(&rt, "guide"));
    assert!(!visible(&rt, "guide-step-1"));
    for index in 1..=4 {
        assert!(!visible(&rt, &format!("guide-step-{index}")));
    }
    assert!(visible(&rt, "hint"));
    assert_eq!(label(&rt, "status"), "Open");
    assert_eq!(ed(&rt).history.undo_available(), 0);

    let saved = std::fs::read_to_string(&path).expect("keymap");
    assert_eq!(saved, original, "dismiss does not change keymap bytes");
    let flag = dir.join(".adv360.keymap.keyloom-guide");
    assert!(flag.is_file(), "dismiss writes a flag outside the keymap");
    assert_ne!(flag, path);

    let rt = runtime_for_path(&path);
    assert!(!visible(&rt, "guide"), "the next launch stays quiet");
    for index in 1..=4 {
        assert!(!visible(&rt, &format!("guide-step-{index}")));
    }
    assert!(visible(&rt, "hint"));
    assert_eq!(role(&rt, "status"), "status");
    assert_eq!(label(&rt, "status"), "Open");
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
    let _ = std::fs::remove_dir_all(&dir);
}
