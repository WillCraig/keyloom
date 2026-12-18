//! S6: Modifier toggle row and Tap/Sticky/Hold then tap style buttons.

mod support;

use keyloom_keymap::{KeymapFile, ModifierOutcome, ModifierSet, ModifierStyle, modifier_list};
use support::*;

#[test]
fn modifier_row_renders_all_toggles_and_style_buttons() {
    let (_dir, _path, original, mut rt) = open_temp("modifiers-renders");
    assert!(visible(&rt, "modifier-row"));

    let buttons = ed(&rt).modifier_buttons();
    assert_eq!(buttons.len(), 8);
    assert!(buttons.iter().any(|(id, _, _)| id == "mod-lshft"));
    for (id, label_text, on_label) in &buttons {
        assert_eq!(role(&rt, id), "button", "{id}");
        assert_eq!(label(&rt, id), *label_text, "{id}");
        assert_eq!(on_label, &format!("{label_text} on"));
    }
    let keymap_labels: Vec<String> = modifier_list()
        .iter()
        .map(|modifier| modifier.label.to_owned())
        .collect();
    let row_labels: Vec<String> = buttons.iter().map(|(id, _, _)| label(&rt, id)).collect();
    assert_eq!(row_labels, keymap_labels);

    for (key, text) in [
        ("style-tap", "Tap"),
        ("style-sticky", "Sticky"),
        ("style-hold", "Hold then tap"),
    ] {
        assert_eq!(role(&rt, key), "button", "{key}");
        assert_eq!(label(&rt, key), text, "{key}");
    }

    let before = ed(&rt).keymap.source().to_owned();
    click(&mut rt, "mod-lshft");
    assert_eq!(label(&rt, "mod-lshft"), "Left Shift on");
    assert!(ed(&rt).mods.contains(0));
    click(&mut rt, "mod-lshft");
    assert_eq!(label(&rt, "mod-lshft"), "Left Shift");
    assert!(!ed(&rt).mods.contains(0));
    assert_eq!(ed(&rt).keymap.source(), before);
    assert_eq!(before, original);
    assert_eq!(ed(&rt).history.undo_available(), 0);
}

#[test]
fn style_button_without_selection_reports_and_changes_nothing() {
    let (_dir, _path, original, mut rt) = open_temp("modifiers-no-selection");
    click(&mut rt, "style-tap");
    assert_eq!(label(&rt, "status"), "Select a key first");
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(ed(&rt).history.undo_available(), 0);
    assert_eq!(ed(&rt).selected, None);
}

#[test]
fn modifier_row_writes_one_binding_and_undoes_it() {
    let (_dir, path, original, mut rt) = open_temp("modifiers-flow");

    click(&mut rt, "key-15");
    assert_eq!(field_value(&rt, "binding"), "&kp Q");
    assert_eq!(focused_key(&rt).as_deref(), Some("binding"));
    click(&mut rt, "mod-lshft");
    assert_eq!(label(&rt, "mod-lshft"), "Left Shift on");
    assert_eq!(ed(&rt).keymap.binding(0, 15), Some("&kp Q"));
    click(&mut rt, "style-tap");
    assert_eq!(field_value(&rt, "binding"), "&kp LS(Q)");
    assert_eq!(label(&rt, "binding-name"), "Left shift+Q");
    assert_eq!(label(&rt, "status"), with_disk("Edited"));
    assert_eq!(focused_key(&rt).as_deref(), Some("binding"));
    click(&mut rt, "save");
    assert_eq!(label(&rt, "status"), "Saved");
    let saved = std::fs::read_to_string(&path).expect("saved");
    let (start, end_before, end_after) = changed_ends(&original, &saved);
    assert!(saved[..start].contains("#include <dt-bindings/zmk/keys.h>"));
    assert_eq!(&original[start..end_before], "Q");
    assert_eq!(&saved[start..end_after], "LS(Q)");
    click(&mut rt, "undo");
    assert_eq!(field_value(&rt, "binding"), "&kp Q");
    click(&mut rt, "save");
    assert_eq!(std::fs::read_to_string(&path).expect("restored"), original);

    click(&mut rt, "mod-lctrl");
    click(&mut rt, "style-sticky");
    assert_eq!(field_value(&rt, "binding"), "&kp LS(LC(Q))");
    assert_eq!(label(&rt, "status"), with_disk("Sticky is one modifier."));
    click(&mut rt, "undo");
    click(&mut rt, "style-hold");
    assert_eq!(field_value(&rt, "binding"), "&kp LS(LC(Q))");
    assert_eq!(
        label(&rt, "status"),
        with_disk("Hold-then-tap is one modifier.")
    );
    click(&mut rt, "undo");
    click(&mut rt, "mod-lctrl");
    click(&mut rt, "style-sticky");
    assert_eq!(field_value(&rt, "binding"), "&sk LSHFT");
    assert_eq!(label(&rt, "binding-name"), "Sticky left shift");
    click(&mut rt, "undo");
    click(&mut rt, "style-hold");
    assert_eq!(field_value(&rt, "binding"), "&mt LSHFT Q");
    assert_eq!(label(&rt, "binding-name"), "Hold left shift, tap Q");
    click(&mut rt, "undo");

    click(&mut rt, "style-tap");
    assert_eq!(field_value(&rt, "binding"), "&kp LS(Q)");
    click(&mut rt, "mod-lshft");
    click(&mut rt, "mod-lctrl");
    assert_eq!(ed(&rt).keymap.binding(0, 15), Some("&kp LS(Q)"));
    click(&mut rt, "style-tap");
    assert_eq!(field_value(&rt, "binding"), "&kp LC(Q)");
}

#[test]
fn raw_binding_kept_outcome_reports_and_leaves_bytes_alone() {
    let (_dir, _path, _original, mut rt) = open_temp("modifiers-raw");
    // Make the window differ from disk first, as in the GPUI flow.
    click(&mut rt, "key-15");
    click(&mut rt, "mod-lshft");
    click(&mut rt, "style-tap");
    assert_eq!(label(&rt, "status"), with_disk("Edited"));

    click(&mut rt, "key-6");
    assert_eq!(field_value(&rt, "binding"), "&tog 1");
    click(&mut rt, "mod-lshft");
    assert_eq!(ed(&rt).keymap.binding(0, 6), Some("&tog 1"));
    click(&mut rt, "style-tap");
    assert_eq!(
        label(&rt, "status"),
        with_disk("The raw field is the editor for that binding.")
    );
    assert_eq!(ed(&rt).keymap.binding(0, 6), Some("&tog 1"));
    assert_eq!(field_value(&rt, "binding"), "&tog 1");
    assert!(ed(&rt).keymap.source().contains("homerow_mods"));
}

#[test]
fn pending_binding_field_is_committed_before_style() {
    let (_dir, _path, original, mut rt) = open_temp("modifiers-commit-field");
    click(&mut rt, "key-15");
    replace_field(&mut rt, "binding", "&kp W");
    assert_eq!(field_value(&rt, "binding"), "&kp W");
    click(&mut rt, "style-tap");

    let mut oracle = KeymapFile::parse(&original).expect("stock parses");
    oracle
        .replace_binding(0, 15, "&kp W")
        .expect("oracle splice");
    let outcome = oracle
        .apply_modifier(0, 15, ModifierSet::default(), ModifierStyle::Tap)
        .expect("oracle modifier");
    assert_eq!(outcome, ModifierOutcome::Kept("Pick a modifier."));

    let stored = ed(&rt).keymap.binding(0, 15);
    assert_eq!(stored, Some("&kp W"));
    assert_eq!(stored, oracle.binding(0, 15));
    assert_eq!(field_value(&rt, "binding"), "&kp W");
    assert_eq!(label(&rt, "status"), with_disk("Pick a modifier."));
}
