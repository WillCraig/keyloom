//! S11c: next six GPUI editor tests ported to the Rune headless harness.
//! Each test keeps its GPUI name and assertions; status strings follow
//! `EditorState::report` (dirty suffix only while source != disk).

mod support;

use keyloom_rune::state::Keyloom;
use rune::{Key, Runtime, Shell};
use support::*;

/// GPUI's `replace_binding`: backspace the current field value, then type.
fn replace_binding(rt: &mut Runtime<Keyloom>, text: &str) {
    let length = field_value(rt, "binding").chars().count();
    backspaces(rt, length);
    type_text(rt, text);
}

/// The zoom-range assertions from GPUI's `assert_zoom_range`.
fn assert_zoom_range(rt: &mut Runtime<Keyloom>) {
    let before = rect(rt, "key-0");
    click(rt, "zoom-in");
    let after = rect(rt, "key-0");
    assert!(after[2] > before[2]);
    assert!(after[3] > before[3]);
    let mut widest = after[2];
    for _ in 0..6 {
        click(rt, "zoom-in");
        let width = rect(rt, "key-0")[2];
        assert!(width >= widest);
        widest = width;
    }
    click(rt, "zoom-in");
    assert_eq!(rect(rt, "key-0")[2], widest);
    click(rt, "zoom-out");
    assert!(rect(rt, "key-0")[2] < widest);
    let mut narrowest = rect(rt, "key-0")[2];
    for _ in 0..10 {
        click(rt, "zoom-out");
        let width = rect(rt, "key-0")[2];
        assert!(width <= narrowest);
        narrowest = width;
    }
    click(rt, "zoom-out");
    assert_eq!(rect(rt, "key-0")[2], narrowest);
    assert!(narrowest < widest);
    assert!(rect(rt, "key-75")[0] > rect(rt, "key-0")[0]);
}

#[test]
fn opens_a_path_zooms_and_keeps_unsaved_bytes() {
    let (dir, path, original) = temp_adv360("ask");
    let mut rt = welcome_runtime();
    assert!(!visible(&rt, "key-0"));
    assert_eq!(label(&rt, "status"), "Open a keymap.");

    click(&mut rt, "keymap-path");
    press(&mut rt, Key::Enter);
    assert_eq!(label(&rt, "status"), "Type a keymap path.");
    type_text(&mut rt, "missing.keymap");
    click(&mut rt, "open-keymap");
    assert!(!visible(&rt, "key-0"));
    let failed = label(&rt, "status");
    assert_ne!(failed, "Open a keymap.");

    backspaces(&mut rt, "missing.keymap".chars().count());
    let typed = path.to_str().expect("utf8").to_owned();
    type_text(&mut rt, &typed);
    press(&mut rt, Key::Enter);

    assert!(visible(&rt, "key-0"));
    assert!(visible(&rt, "key-75"));
    assert_eq!(label(&rt, "status"), "Open");
    assert!(rect(&rt, "key-75")[0] > rect(&rt, "key-0")[0]);

    assert_zoom_range(&mut rt);
    // At 1240x760 the stock board fits without overflow, so this wheel is a
    // no-op here; board scroll overflow is proven in tests/board.rs.
    let board = rect(&rt, "board");
    let cx = board[0] + board[2] / 2.0;
    let cy = board[1] + board[3] / 2.0;
    rt.wheel(cx, cy, -120.0);
    for _ in 0..10 {
        frame(&mut rt);
    }
    assert!(visible(&rt, "key-0"));
    assert!(visible(&rt, "key-75"));

    click(&mut rt, "key-0");
    replace_binding(&mut rt, "&kp Q");
    click(&mut rt, "save");
    assert_eq!(label(&rt, "status"), "Saved");
    let saved = std::fs::read_to_string(&path).expect("saved keymap");
    assert_ne!(saved, original);
    click(&mut rt, "undo");
    let undone = with_disk("Undone");
    assert_eq!(label(&rt, "status"), undone.as_str());
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), saved);

    click(&mut rt, "close");
    assert!(ed(&rt).close_prompt);
    assert!(visible(&rt, "close-prompt"));
    assert_eq!(label(&rt, "close-title"), "Discard unsaved keymap bytes?");
    assert_eq!(label(&rt, "close-body"), "The file on disk is unchanged.");
    assert_eq!(label(&rt, "close-keep"), "Keep open");
    assert_eq!(label(&rt, "close-discard"), "Discard");
    let still_saved = std::fs::read_to_string(&path).expect("still saved");
    click(&mut rt, "close-keep");
    assert!(!ed(&rt).close_prompt);
    assert!(!visible(&rt, "close-prompt"));
    assert!(visible(&rt, "key-0"));
    assert_eq!(
        std::fs::read_to_string(&path).expect("unchanged"),
        still_saved
    );

    click(&mut rt, "save");
    assert_eq!(label(&rt, "status"), "Saved");
    assert_eq!(std::fs::read_to_string(&path).expect("restored"), original);
    assert_ne!(original, saved);

    click(&mut rt, "key-0");
    replace_binding(&mut rt, "&kp Q");
    click(&mut rt, "close");
    assert!(ed(&rt).close_prompt);
    assert!(visible(&rt, "close-prompt"));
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
fn a_length_mismatch_names_each_wrong_layer() {
    let dir = temp_dir("mismatch");
    let path = dir.join("short.keymap");
    let original = r#"
/ {
    keymap {
        compatible = "zmk,keymap";
        default_layer {
            display-name = "Base";
            bindings = < &kp A &kp B >;
        };
        fn_layer {
            display-name = "Fn";
            bindings = < &kp C >;
        };
        extra1 {
            display-name = "Red";
            status = "reserved";
        };
    };
};
"#;
    std::fs::write(&path, original).expect("keymap");
    std::fs::write(dir.join("info.json"), INFO).expect("layout");
    let rt = runtime_for_path(&path);
    assert_eq!(
        label(&rt, "status"),
        "Base has 2 keys, Fn has 1 key. The layout has 76 keys. The file was not written."
    );
    assert!(!label(&rt, "status").contains("Red"));
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mouse_button_has_a_plain_name_and_battery_search_splices_one_span() {
    let dir = temp_dir("mouse-names");
    let path = dir.join("adv360.keymap");
    let original = MOUSE;
    std::fs::write(&path, original).expect("keymap");
    std::fs::write(dir.join("info.json"), INFO).expect("layout");
    let parsed = keyloom_keymap::KeymapFile::parse(original).expect("mouse keymap");
    let mut found = None;
    for layer in 0..parsed.layers().len() {
        for index in 0..parsed.layers()[layer].len() {
            if parsed.binding(layer, index) == Some("&mkp MB4") {
                found = Some((layer, index));
            }
        }
    }
    let (layer, index) = found.expect("mouse button 4");

    let mut rt = runtime_for_path(&path);
    click(&mut rt, &format!("layer-{layer}"));
    click(&mut rt, &format!("key-{index}"));
    frame(&mut rt);
    assert_eq!(ed(&rt).keymap.binding(layer, index), Some("&mkp MB4"));
    assert_eq!(field_value(&rt, "binding"), "&mkp MB4");
    assert_eq!(label(&rt, "binding-name"), "Mouse button 4");
    assert_eq!(label(&rt, "binding-detail"), "The fourth mouse button.");
    click(&mut rt, "find-key");
    type_text(&mut rt, "battery");
    frame(&mut rt);
    assert_eq!(label(&rt, "pick-0"), "Battery");
    click(&mut rt, "pick-0");
    frame(&mut rt);
    assert_eq!(ed(&rt).keymap.binding(layer, index), Some("&stp STP_BAT"));
    assert_eq!(field_value(&rt, "binding"), "&stp STP_BAT");
    assert_eq!(label(&rt, "binding-name"), "Battery");
    click(&mut rt, "save");
    assert_eq!(label(&rt, "status"), "Saved");

    let saved = std::fs::read_to_string(&path).expect("saved keymap");
    let from = "&mkp MB4";
    let to = "&stp STP_BAT";
    assert_eq!(original.matches(from).count(), 1);
    let start = original.find(from).expect("mb4 span");
    assert_eq!(&saved[..start], &original[..start]);
    assert_eq!(&saved[start..start + to.len()], to);
    assert_eq!(&saved[start + to.len()..], &original[start + from.len()..]);
    assert!(saved.contains("homerow_mods"));
    assert!(saved.contains("#include \"macros.dtsi\""));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn colemak_preview_cancels_and_apply_undoes_in_one_step() {
    let (dir, _path, original, mut rt) = open_temp("quick");
    assert!(visible(&rt, "quick-fn"));
    click(&mut rt, "quick-colemak");
    assert_eq!(label(&rt, "status"), "Preview");
    let e = key_index(&rt, "&kp E");
    let q = key_index(&rt, "&kp Q");
    assert_eq!(label(&rt, &format!("preview-change-{e}")), "&kp E -> &kp F");
    assert_eq!(label(&rt, &format!("preview-keep-{q}")), "&kp Q unchanged");
    let preview = ed(&rt).preview.clone().expect("preview");
    assert_eq!(preview.changes.len(), 16);
    assert_eq!(preview.unchanged.len(), 10);
    assert!(
        preview
            .changes
            .iter()
            .any(|edit| edit.label() == "&kp P -> &kp SEMI")
    );
    assert!(preview.unchanged.iter().any(|edit| edit.from == "&kp A"));
    click(&mut rt, "preview-cancel");
    assert!(ed(&rt).preview.is_none());
    assert_eq!(ed(&rt).keymap.source(), original);

    click(&mut rt, "quick-colemak");
    click(&mut rt, "preview-apply");
    assert_eq!(ed(&rt).keymap.binding(0, e), Some("&kp F"));
    assert!(
        ed(&rt)
            .keymap
            .source()
            .contains("#include <behaviors.dtsi>")
    );
    assert!(ed(&rt).keymap.source().contains("homerow_mods"));
    assert_eq!(ed(&rt).history.undo_available(), 1);
    click(&mut rt, "undo");
    assert_eq!(ed(&rt).keymap.source(), original);

    click(&mut rt, "quick-trans");
    click(&mut rt, "preview-apply");
    assert!(
        (0..ed(&rt).keymap.layers()[0].len())
            .all(|index| ed(&rt).keymap.binding(0, index) == Some("&trans"))
    );
    assert_eq!(ed(&rt).keymap.binding(1, 0), Some("&kp EQUAL"));
    click(&mut rt, "undo");
    assert_eq!(ed(&rt).keymap.source(), original);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn function_row_is_hidden_without_fn_bindings() {
    let dir = temp_dir("nofn");
    let path = dir.join("plain.keymap");
    std::fs::write(
        &path,
        "\n/ {\n    keymap {\n        compatible = \"zmk,keymap\";\n        default_layer {\n            bindings = < &kp Q >;\n        };\n    };\n};\n",
    )
    .expect("keymap");
    let rt = runtime_for_path(&path);
    assert!(!visible(&rt, "quick-fn"));
    assert!(visible(&rt, "quick-colemak"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn changed_ends_ignores_a_shared_prefix_and_suffix() {
    let (start, end_before, end_after) = changed_ends("aa OLD zz", "aa NEW zz");
    assert_eq!(start, 3);
    assert_eq!(&"aa OLD zz"[start..end_before], "OLD");
    assert_eq!(&"aa NEW zz"[start..end_after], "NEW");
}
