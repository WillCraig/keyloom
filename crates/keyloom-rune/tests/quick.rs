//! S7: quick layout actions and the preview panel.

mod support;

use keyloom_keymap::{
    LetterLayout, alt_gui_preview, function_preview, function_row_available, letter_preview,
    transparent_preview,
};
use support::*;

#[test]
fn stock_quick_controls_labels_roles_and_hidden_preview() {
    let (_dir, _path, _original, rt) = open_temp("quick-controls");
    for (key, label_text) in [
        ("quick-qwerty", "QWERTY"),
        ("quick-dvorak", "Dvorak"),
        ("quick-colemak", "Colemak"),
        ("quick-alt-gui", "Alt/Gui"),
        ("quick-fn", "Function row"),
        ("quick-trans", "Transparent"),
    ] {
        assert_eq!(role(&rt, key), "button", "{key}");
        assert_eq!(label(&rt, key), label_text, "{key}");
    }
    assert!(visible(&rt, "quick-actions"));
    assert!(visible(&rt, "quick-fn"));
    assert!(!visible(&rt, "quick-preview"));
    assert!(!visible(&rt, "preview-cancel"));
    assert!(!visible(&rt, "preview-apply"));
}

#[test]
fn colemak_preview_cancels_and_apply_undoes_in_one_step() {
    let (_dir, _path, original, mut rt) = open_temp("quick-colemak");
    assert!(visible(&rt, "quick-fn"));
    click(&mut rt, "quick-colemak");
    assert_eq!(label(&rt, "status"), "Preview");
    assert!(visible(&rt, "quick-preview"));
    assert_eq!(label(&rt, "preview-cancel"), "Cancel");
    assert_eq!(label(&rt, "preview-apply"), "Apply");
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
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(ed(&rt).history.undo_available(), 0);

    click(&mut rt, "preview-cancel");
    assert!(ed(&rt).preview.is_none());
    assert!(!visible(&rt, "quick-preview"));
    assert_eq!(label(&rt, "status"), "Canceled");
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(ed(&rt).history.undo_available(), 0);

    click(&mut rt, "quick-colemak");
    assert!(visible(&rt, "quick-preview"));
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
    assert_eq!(label(&rt, "status"), with_disk("Edited"));
    assert!(ed(&rt).preview.is_none());
    assert!(!visible(&rt, "quick-preview"));

    click(&mut rt, "undo");
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(label(&rt, "status"), "Undone");

    click(&mut rt, "quick-trans");
    click(&mut rt, "preview-apply");
    assert!(
        (0..ed(&rt).keymap.layers()[0].len())
            .all(|index| ed(&rt).keymap.binding(0, index) == Some("&trans"))
    );
    assert_eq!(ed(&rt).keymap.binding(1, 0), Some("&kp EQUAL"));
    assert_eq!(label(&rt, "status"), with_disk("Edited"));
    assert_eq!(ed(&rt).history.undo_available(), 1);
    assert!(!visible(&rt, "quick-preview"));

    click(&mut rt, "undo");
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(label(&rt, "status"), "Undone");
}

#[test]
fn qwerty_preview_matches_oracle_and_second_transparent_is_nothing_to_change() {
    let (_dir, _path, original, mut rt) = open_temp("quick-qwerty");
    let oracle =
        letter_preview(&ed(&rt).keymap, &ed(&rt).layout, 0, LetterLayout::Qwerty).expect("oracle");
    click(&mut rt, "quick-qwerty");
    assert_eq!(label(&rt, "status"), "Preview");
    assert!(visible(&rt, "quick-preview"));
    assert_eq!(ed(&rt).preview.as_ref(), Some(&oracle));
    for edit in oracle.changes.iter().take(3) {
        assert_eq!(
            label(&rt, &format!("preview-change-{}", edit.index)),
            edit.label()
        );
    }
    for edit in oracle.unchanged.iter().take(3) {
        assert_eq!(
            label(&rt, &format!("preview-keep-{}", edit.index)),
            edit.label()
        );
    }
    click(&mut rt, "preview-apply");
    assert!(ed(&rt).preview.is_none());
    assert!(!visible(&rt, "quick-preview"));
    if oracle.changes.is_empty() {
        assert_eq!(label(&rt, "status"), "Nothing to change");
        assert_eq!(ed(&rt).history.undo_available(), 0);
        assert_eq!(ed(&rt).keymap.source(), original);
    } else {
        assert_eq!(label(&rt, "status"), with_disk("Edited"));
        for edit in &oracle.changes {
            assert_eq!(
                ed(&rt).keymap.binding(0, edit.index),
                Some(edit.to.as_str())
            );
        }
        assert_eq!(ed(&rt).history.undo_available(), 1);
        click(&mut rt, "undo");
        assert_eq!(ed(&rt).keymap.source(), original);
        assert_eq!(label(&rt, "status"), "Undone");
    }

    let (_dir, _path, _original, mut rt) = open_temp("quick-trans-twice");
    click(&mut rt, "quick-trans");
    click(&mut rt, "preview-apply");
    let after_first = ed(&rt).keymap.source().to_owned();
    assert_eq!(ed(&rt).history.undo_available(), 1);
    assert_eq!(label(&rt, "status"), with_disk("Edited"));

    let oracle = transparent_preview(&ed(&rt).keymap, 0).expect("oracle");
    assert_eq!(oracle.changes.len(), 0);
    click(&mut rt, "quick-trans");
    assert_eq!(label(&rt, "status"), with_disk("Preview"));
    assert_eq!(ed(&rt).preview.as_ref(), Some(&oracle));
    for edit in oracle.unchanged.iter().take(3) {
        assert_eq!(
            label(&rt, &format!("preview-keep-{}", edit.index)),
            edit.label()
        );
    }
    click(&mut rt, "preview-apply");
    assert!(ed(&rt).preview.is_none());
    assert!(!visible(&rt, "quick-preview"));
    assert_eq!(label(&rt, "status"), with_disk("Nothing to change"));
    assert_eq!(ed(&rt).history.undo_available(), 1);
    assert_eq!(ed(&rt).keymap.source(), after_first);
}

#[test]
fn each_action_preview_panel_matches_keyloom_keymap_oracle() {
    for (key, kind) in [
        ("quick-qwerty", "qwerty"),
        ("quick-dvorak", "dvorak"),
        ("quick-colemak", "colemak"),
        ("quick-alt-gui", "alt-gui"),
        ("quick-fn", "fn"),
        ("quick-trans", "trans"),
    ] {
        let (_dir, _path, original, mut rt) = open_temp(&format!("quick-oracle-{kind}"));
        let oracle = match kind {
            "qwerty" => letter_preview(&ed(&rt).keymap, &ed(&rt).layout, 0, LetterLayout::Qwerty)
                .expect("oracle"),
            "dvorak" => letter_preview(&ed(&rt).keymap, &ed(&rt).layout, 0, LetterLayout::Dvorak)
                .expect("oracle"),
            "colemak" => letter_preview(&ed(&rt).keymap, &ed(&rt).layout, 0, LetterLayout::Colemak)
                .expect("oracle"),
            "alt-gui" => alt_gui_preview(&ed(&rt).keymap, 0).expect("oracle"),
            "fn" => function_preview(&ed(&rt).keymap, 0).expect("oracle"),
            "trans" => transparent_preview(&ed(&rt).keymap, 0).expect("oracle"),
            _ => unreachable!(),
        };
        click(&mut rt, key);
        assert_eq!(label(&rt, "status"), "Preview", "{key}");
        assert!(visible(&rt, "quick-preview"), "{key}");
        assert_eq!(ed(&rt).preview.as_ref(), Some(&oracle), "{key}");
        for edit in oracle.changes.iter().take(3) {
            assert_eq!(
                label(&rt, &format!("preview-change-{}", edit.index)),
                edit.label(),
                "{key}"
            );
        }
        for edit in oracle.unchanged.iter().take(3) {
            assert_eq!(
                label(&rt, &format!("preview-keep-{}", edit.index)),
                edit.label(),
                "{key}"
            );
        }
        let change_rows = rt
            .elements()
            .into_iter()
            .filter(|e| {
                !e.exiting
                    && e.key
                        .as_deref()
                        .is_some_and(|k| k.starts_with("preview-change-"))
            })
            .count();
        assert_eq!(change_rows, oracle.changes.len(), "{key}");
        let keep_rows = rt
            .elements()
            .into_iter()
            .filter(|e| {
                !e.exiting
                    && e.key
                        .as_deref()
                        .is_some_and(|k| k.starts_with("preview-keep-"))
            })
            .count();
        assert_eq!(keep_rows, oracle.unchanged.len(), "{key}");
        assert_eq!(ed(&rt).keymap.source(), original, "{key}");

        click(&mut rt, "preview-cancel");
        assert!(ed(&rt).preview.is_none(), "{key}");
        assert!(!visible(&rt, "quick-preview"), "{key}");
        assert_eq!(label(&rt, "status"), "Canceled", "{key}");
        assert_eq!(ed(&rt).keymap.source(), original, "{key}");
        assert_eq!(ed(&rt).history.undo_available(), 0, "{key}");
    }
}

#[test]
fn function_row_is_hidden_without_fn_bindings() {
    let dir = temp_dir("quick-no-fn");
    let path = dir.join("plain.keymap");
    std::fs::write(
        &path,
        "\n/ {\n    keymap {\n        compatible = \"zmk,keymap\";\n        default_layer {\n            bindings = < &kp Q >;\n        };\n    };\n};\n",
    )
    .expect("keymap");
    let rt = runtime_for_path(&path);
    let oracle = function_row_available(&ed(&rt).keymap);
    assert!(!oracle);
    assert!(!ed(&rt).function_row_available());
    assert!(!visible(&rt, "quick-fn"));
    assert!(visible(&rt, "quick-colemak"));
    assert!(visible(&rt, "quick-qwerty"));
    assert!(visible(&rt, "quick-dvorak"));
    assert!(visible(&rt, "quick-alt-gui"));
    assert!(visible(&rt, "quick-trans"));
}

#[test]
fn selecting_another_layer_clears_the_quick_preview() {
    let (_dir, _path, original, mut rt) = open_temp("quick-layer-clears");
    click(&mut rt, "quick-colemak");
    assert!(ed(&rt).preview.is_some());
    assert!(visible(&rt, "quick-preview"));
    click(&mut rt, "layer-1");
    assert_eq!(ed(&rt).layer, 1);
    assert!(ed(&rt).preview.is_none());
    assert!(!visible(&rt, "quick-preview"));
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(ed(&rt).history.undo_available(), 0);
}

#[test]
fn preview_apply_does_not_commit_a_rejected_field_and_refreshes_binding() {
    let (_dir, _path, original, mut rt) = open_temp("quick-rejected-field");
    click(&mut rt, "key-0");
    assert_eq!(ed(&rt).selected, Some(0));
    replace_field(&mut rt, "binding", "nope;");
    assert_eq!(field_value(&rt, "binding"), "nope;");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));

    let oracle =
        letter_preview(&ed(&rt).keymap, &ed(&rt).layout, 0, LetterLayout::Colemak).expect("oracle");
    click(&mut rt, "quick-colemak");
    assert_eq!(label(&rt, "status"), "Preview");
    assert!(visible(&rt, "quick-preview"));
    assert_eq!(ed(&rt).keymap.source(), original, "preview opens only");
    assert_eq!(field_value(&rt, "binding"), "nope;");
    assert_eq!(ed(&rt).selected, Some(0));

    click(&mut rt, "preview-apply");
    let source = ed(&rt).keymap.source().to_owned();
    assert_ne!(source, original, "apply writes the colemak preview");
    for edit in &oracle.changes {
        assert_eq!(
            ed(&rt).keymap.binding(0, edit.index),
            Some(edit.to.as_str())
        );
    }
    let stored = ed(&rt).keymap.binding(0, 0).expect("key 0").to_owned();
    assert_eq!(stored, "&kp EQUAL");
    assert_eq!(field_value(&rt, "binding"), stored);
    assert_eq!(ed(&rt).status, with_disk("Edited"));
    assert!(ed(&rt).preview.is_none());
    assert!(!visible(&rt, "quick-preview"));
    assert_eq!(ed(&rt).history.undo_available(), 1);
    assert_eq!(
        std::fs::read_to_string(ed(&rt).path.clone()).expect("disk"),
        original
    );
}
