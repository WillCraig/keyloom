//! S8: replace actions, stock restore, reload from disk and the preview panel.

mod support;

use keyloom_keymap::{KeymapFile, replace_preview};
use rune::Key;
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

#[test]
fn clean_stock_reports_nothing_to_change() {
    let (_dir, path, original, mut rt) = open_temp("replace-clean-stock");
    assert_eq!(label(&rt, "replace-path"), "Replace from path");
    assert_eq!(label(&rt, "replace-from"), "Replace from…");
    assert_eq!(label(&rt, "replace-stock"), "Restore bundled V3.0 stock");
    assert_eq!(label(&rt, "replace-reload"), "Reload from disk");
    assert_eq!(
        el(&rt, "replace-from").help.as_deref(),
        Some("Preview another keymap file, then replace the open bytes")
    );
    assert_eq!(
        el(&rt, "replace-stock").help.as_deref(),
        Some("Preview the bundled stock keymap file from this repo")
    );
    assert_eq!(
        el(&rt, "replace-reload").help.as_deref(),
        Some("Discard edits back to the bytes last loaded or saved")
    );
    assert!(!visible(&rt, "replace-preview"));

    click(&mut rt, "replace-stock");
    assert_eq!(ed(&rt).status, "Nothing to change");
    assert!(ed(&rt).replacement.is_none());
    assert!(!visible(&rt, "replace-preview"));
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(ed(&rt).history.undo_available(), 0);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}

#[test]
fn stock_diff_previews_cancels_applies_and_undoes_in_two_steps() {
    let (_dir, path, original, mut rt) = open_temp("replace-stock-undo");
    rt.state.ed_mut().select_key(0);
    rt.state.ed_mut().apply_binding("&kp Q");
    frame(&mut rt);
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    assert_eq!(ed(&rt).history.undo_available(), 1);
    let edited = ed(&rt).keymap.source().to_owned();

    click(&mut rt, "replace-stock");
    assert_eq!(
        ed(&rt).status,
        "Replace preview. The file on disk is unchanged."
    );
    let preview = ed(&rt).replacement.clone().expect("pending replace");
    let oracle = replace_preview(&parsed(&edited), &parsed(STOCK));
    assert_eq!(preview.preview, oracle);
    assert_eq!(
        label(&rt, "replace-source"),
        format!(
            "From: the bundled V3.0 stock keymap (fixtures/adv360/stock.keymap \
             in the repo, not the firmware on the keyboard)"
        )
    );
    assert_eq!(
        label(&rt, "replace-dest"),
        format!("Into: {}. Save writes this file.", path.display())
    );
    assert_eq!(
        label(&rt, "replace-change-0-0"),
        "Base key 0: &kp Q -> &kp EQUAL"
    );
    assert_eq!(label(&rt, "replace-count"), count_label(&oracle));
    assert!(visible(&rt, "replace-preview"));
    assert!(visible(&rt, "replace-rows"));
    assert_eq!(label(&rt, "replace-cancel"), "Cancel");
    assert_eq!(label(&rt, "replace-apply"), "Replace open keymap");

    click(&mut rt, "replace-cancel");
    assert_eq!(ed(&rt).status, "Canceled. The file on disk is unchanged.");
    assert!(ed(&rt).replacement.is_none());
    assert!(!visible(&rt, "replace-preview"));
    assert_eq!(ed(&rt).keymap.source(), edited);
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(ed(&rt).history.undo_available(), 1);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    click(&mut rt, "replace-stock");
    assert!(ed(&rt).replacement.is_some());
    click(&mut rt, "replace-apply");
    assert_eq!(ed(&rt).keymap.source(), STOCK);
    assert_eq!(ed(&rt).status, "Replaced");
    assert!(ed(&rt).replacement.is_none());
    assert!(!visible(&rt, "replace-preview"));
    assert_eq!(ed(&rt).selected, None);
    assert_eq!(ed(&rt).layer, 0);
    assert_eq!(ed(&rt).binding.text, "");
    assert_eq!(ed(&rt).layer_name.text, "Base");
    assert_eq!(ed(&rt).history.undo_available(), 2);
    assert_eq!(ed(&rt).disk, original);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    rt.state.ed_mut().undo();
    frame(&mut rt);
    assert_eq!(ed(&rt).keymap.source(), edited);
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    assert_eq!(ed(&rt).history.undo_available(), 1);
    rt.state.ed_mut().undo();
    frame(&mut rt);
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(ed(&rt).history.undo_available(), 0);

    let fixture = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/adv360/stock.keymap"
    );
    assert_eq!(
        std::fs::read_to_string(fixture).expect("fixture stock"),
        STOCK
    );
}

#[test]
fn replace_from_file_previews_cancels_applies_saves_and_keeps_sources() {
    let (dir, path, original, mut rt) = open_temp("replace-file");
    let source_path = dir.join("mouse.keymap");
    std::fs::write(&source_path, MOUSE).expect("candidate");
    let oracle = replace_preview(&parsed(&original), &parsed(MOUSE));
    let first = oracle.bindings.first().expect("a binding change").clone();
    let expected_count = count_label(&oracle);

    replace_field(&mut rt, "replace-path", &source_path.to_string_lossy());
    press(&mut rt, Key::Enter);
    assert_eq!(ed(&rt).keymap.source(), original, "preview mutates nothing");
    assert_eq!(ed(&rt).history.undo_available(), 0);
    assert_eq!(ed(&rt).status, "Replace preview");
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
    assert_eq!(ed(&rt).status, "Canceled");
    assert!(ed(&rt).replacement.is_none());
    assert!(!visible(&rt, "replace-preview"));
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(ed(&rt).history.undo_available(), 0);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
    assert_eq!(
        std::fs::read_to_string(&source_path).expect("candidate"),
        MOUSE
    );

    click(&mut rt, "replace-from");
    assert!(ed(&rt).replacement.is_some());
    click(&mut rt, "replace-apply");
    assert_eq!(ed(&rt).keymap.source(), MOUSE);
    assert_eq!(ed(&rt).path, path);
    assert_eq!(ed(&rt).disk, original);
    assert_eq!(ed(&rt).status, "Replaced. The file on disk is unchanged.");
    assert_eq!(ed(&rt).selected, None);
    assert_eq!(ed(&rt).layer, 0);
    assert_eq!(ed(&rt).binding.text, "");
    assert_eq!(ed(&rt).layer_name.text, "Base");
    assert_eq!(ed(&rt).history.undo_available(), 1);
    assert!(ed(&rt).replacement.is_none());
    assert!(!visible(&rt, "replace-preview"));
    assert_eq!(
        std::fs::read_to_string(&path).expect("open file"),
        original,
        "apply does not write the open file"
    );
    assert_eq!(
        std::fs::read_to_string(&source_path).expect("candidate"),
        MOUSE,
        "apply does not write the source file"
    );

    rt.state.ed_mut().save();
    frame(&mut rt);
    assert_eq!(ed(&rt).status, "Saved");
    assert_eq!(ed(&rt).disk, MOUSE);
    assert_eq!(std::fs::read_to_string(&path).expect("saved"), MOUSE);
    assert_eq!(
        std::fs::read_to_string(&source_path).expect("candidate"),
        MOUSE
    );
}

#[test]
fn invalid_candidates_leave_the_window_alone() {
    let (dir, path, original, mut rt) = open_temp("replace-invalid");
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

    click(&mut rt, "replace-path");
    press(&mut rt, Key::Enter);
    assert_eq!(ed(&rt).status, "Type a keymap path to replace from.");
    assert!(ed(&rt).replacement.is_none());
    assert!(!visible(&rt, "replace-preview"));

    replace_field(
        &mut rt,
        "replace-path",
        &dir.join("missing.keymap").to_string_lossy(),
    );
    click(&mut rt, "replace-from");
    let missing = ed(&rt).status.clone();
    assert!(missing.starts_with("Replace failed:"), "{missing}");
    assert!(missing.ends_with("The file was not written."), "{missing}");
    assert!(ed(&rt).replacement.is_none());
    assert!(!visible(&rt, "replace-preview"));

    replace_field(&mut rt, "replace-path", &bad_path.to_string_lossy());
    click(&mut rt, "replace-from");
    let bad = ed(&rt).status.clone();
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
        ed(&rt).status,
        "Replace: Base has 2 keys. The layout has 76 keys. The file was not written."
    );
    assert!(ed(&rt).replacement.is_none());
    assert!(!visible(&rt, "replace-preview"));
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(ed(&rt).history.undo_available(), 0);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    replace_field(&mut rt, "replace-path", &same_path.to_string_lossy());
    press(&mut rt, Key::Enter);
    assert_eq!(ed(&rt).status, "Nothing to change");
    assert!(ed(&rt).replacement.is_none());
    assert!(!visible(&rt, "replace-preview"));
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(ed(&rt).history.undo_available(), 0);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}

#[test]
fn reload_from_disk_previews_reverting_and_applies() {
    let (_dir, path, original, mut rt) = open_temp("replace-reload");
    rt.state.ed_mut().select_key(0);
    rt.state.ed_mut().apply_binding("&kp Q");
    frame(&mut rt);
    let edited = ed(&rt).keymap.source().to_owned();
    assert_eq!(ed(&rt).history.undo_available(), 1);

    click(&mut rt, "replace-reload");
    assert_eq!(
        ed(&rt).status,
        "Replace preview. The file on disk is unchanged."
    );
    let oracle = replace_preview(&parsed(&edited), &parsed(&original));
    let source_label = label(&rt, "replace-source");
    assert!(
        source_label.contains("the file on disk ("),
        "{source_label}"
    );
    assert!(
        source_label.contains(&path.display().to_string()),
        "{source_label}"
    );
    assert_eq!(
        label(&rt, "replace-change-0-0"),
        "Base key 0: &kp Q -> &kp EQUAL"
    );
    assert_eq!(label(&rt, "replace-count"), count_label(&oracle));
    assert_eq!(label(&rt, "replace-change-0-0"), oracle.bindings[0].label());

    click(&mut rt, "replace-apply");
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(ed(&rt).status, "Replaced");
    assert_eq!(ed(&rt).disk, original);
    assert_eq!(ed(&rt).selected, None);
    assert_eq!(ed(&rt).layer, 0);
    assert_eq!(ed(&rt).layer_name.text, "Base");
    assert_eq!(ed(&rt).history.undo_available(), 2);
    assert!(!visible(&rt, "replace-preview"));
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}

#[test]
fn replace_commits_a_dirty_field_first_and_cancel_keeps_it() {
    let (_dir, path, original, mut rt) = open_temp("replace-dirty");
    rt.state.ed_mut().select_key(2);
    frame(&mut rt);
    let stored = ed(&rt).keymap.binding(0, 2).expect("key 2").to_owned();
    rt.state.ed_mut().binding.replace_text("&kp Q");
    frame(&mut rt);
    assert_eq!(field_value(&rt, "binding"), "&kp Q");
    assert_ne!(ed(&rt).keymap.binding(0, 2), Some("&kp Q"));

    click(&mut rt, "replace-stock");
    assert_eq!(
        ed(&rt).keymap.binding(0, 2),
        Some("&kp Q"),
        "replace commits the pending field first"
    );
    assert_eq!(ed(&rt).history.undo_available(), 1);
    assert_eq!(ed(&rt).selected, Some(2));
    assert_eq!(ed(&rt).layer, 0);
    assert!(ed(&rt).replacement.is_some());
    assert!(visible(&rt, "replace-preview"));
    assert_eq!(
        label(&rt, "replace-change-0-2"),
        format!("Base key 2: &kp Q -> {stored}")
    );
    assert_eq!(
        ed(&rt).status,
        "Replace preview. The file on disk is unchanged."
    );
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    click(&mut rt, "replace-cancel");
    assert!(ed(&rt).replacement.is_none());
    assert_eq!(ed(&rt).keymap.binding(0, 2), Some("&kp Q"));
    assert_eq!(ed(&rt).history.undo_available(), 1);
    assert_eq!(ed(&rt).status, "Canceled. The file on disk is unchanged.");
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}

#[test]
fn forty_row_cap_bounded_scroll_and_single_layer_clamp() {
    let (dir, path, original, mut rt) = open_temp("replace-cap");
    let key_count = ed(&rt).layout.len();
    assert_eq!(key_count, 76);
    let bindings = (0..key_count)
        .map(|_| "&kp A")
        .collect::<Vec<_>>()
        .join(" ");
    let candidate_text = format!(
        "/ {{\n    keymap {{\n        compatible = \"zmk,keymap\";\n        only_layer {{\n            display-name = \"Only\";\n            bindings = < {bindings} >;\n        }};\n    }};\n}};\n"
    );
    let candidate_path = dir.join("only.keymap");
    std::fs::write(&candidate_path, &candidate_text).expect("candidate");
    let oracle = replace_preview(&parsed(&original), &parsed(&candidate_text));
    assert!(oracle.bindings.len() > 40);
    assert!(oracle.layers.len() >= 2);

    rt.state.ed_mut().select_layer(1);
    frame(&mut rt);
    assert_eq!(ed(&rt).layer, 1);

    replace_field(&mut rt, "replace-path", &candidate_path.to_string_lossy());
    press(&mut rt, Key::Enter);
    assert_eq!(ed(&rt).status, "Replace preview");
    assert_eq!(
        label(&rt, "replace-count"),
        format!(
            "{} binding changes, {} layer changes. Showing the first 40.",
            oracle.bindings.len(),
            oracle.layers.len()
        )
    );
    for layer in &oracle.layers {
        assert_eq!(
            label(&rt, &format!("replace-layer-{}", layer.index)),
            layer.label()
        );
    }
    for change in oracle.bindings.iter().take(40) {
        assert_eq!(
            label(
                &rt,
                &format!("replace-change-{}-{}", change.layer, change.index)
            ),
            change.label()
        );
    }
    let change_rows = rt
        .elements()
        .into_iter()
        .filter(|e| {
            !e.exiting
                && e.key
                    .as_deref()
                    .is_some_and(|k| k.starts_with("replace-change-"))
        })
        .count();
    assert_eq!(change_rows, 40);
    let rows_el = el(&rt, "replace-rows");
    assert_eq!(rows_el.scroll_axes, [false, true]);
    assert!(rows_el.clips);
    let rows = rows_el.rect;
    assert!(
        rows[3] > 0.0 && rows[3] <= 181.0,
        "replace-rows height should be bounded and visible: {rows:?}"
    );

    click(&mut rt, "replace-apply");
    assert_eq!(ed(&rt).keymap.source(), candidate_text);
    assert_eq!(ed(&rt).keymap.layers().len(), 1);
    assert_eq!(ed(&rt).layer, 0, "layer clamps into the new file");
    assert_eq!(ed(&rt).selected, None);
    assert_eq!(ed(&rt).binding.text, "");
    assert_eq!(ed(&rt).layer_name.text, "Only");
    assert_eq!(ed(&rt).history.undo_available(), 1);
    assert_eq!(ed(&rt).status, "Replaced. The file on disk is unchanged.");
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}
