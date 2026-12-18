//! S4b: layer-name field, Rename, Fill-from and Clear actions.

mod support;

use keyloom_keymap::KeymapFile;
use keyloom_rune::state::Keyloom;
use rune::Runtime;
use support::*;

fn fill_keys(rt: &Runtime<Keyloom>) -> Vec<String> {
    let mut keys: Vec<String> = rt
        .elements()
        .into_iter()
        .filter(|element| !element.exiting)
        .filter_map(|element| element.key)
        .filter(|key| key.starts_with("fill-from-"))
        .collect();
    keys.sort_by_key(|key| {
        key.strip_prefix("fill-from-")
            .and_then(|rest| rest.parse::<usize>().ok())
    });
    keys
}

fn rename_status(rt: &Runtime<Keyloom>, name: &str) -> String {
    let layer = ed(rt).layer;
    let mut keymap = KeymapFile::parse(ed(rt).keymap.source()).expect("current keymap parses");
    let error = keymap
        .rename_layer(layer, name)
        .expect_err("oracle rename is rejected")
        .to_string();
    ed(rt).report(&error)
}

#[test]
fn stock_layer_actions_show_rename_and_clear_buttons() {
    let (_dir, rt) = runtime_for_source("layers-stock", STOCK);
    assert!(visible(&rt, "layer-actions"));
    assert_eq!(field_value(&rt, "layer-name"), "Base");
    assert_eq!(role(&rt, "layer-name"), "textbox");
    assert_eq!(name(&rt, "layer-name").as_deref(), Some("Layer name"));
    assert_eq!(role(&rt, "layer-rename"), "button");
    assert_eq!(label(&rt, "layer-rename"), "Rename");
    assert_eq!(role(&rt, "clear-trans"), "button");
    assert_eq!(label(&rt, "clear-trans"), "Clear to transparent");
    assert_eq!(role(&rt, "clear-none"), "button");
    assert_eq!(label(&rt, "clear-none"), "Clear to none");
    assert!(!visible(&rt, "fill-from-0"));
    assert_eq!(fill_keys(&rt).len(), 0);
}

#[test]
fn empty_layer_shows_fill_buttons_for_other_non_empty_layers() {
    let (_dir, mut rt) = runtime_for_source("layers-empty", STOCK);
    rt.update(|s, _| {
        s.ed_mut().select_layer(4);
    });
    frame(&mut rt);

    assert_eq!(field_value(&rt, "layer-name"), "Red");
    assert!(!visible(&rt, "clear-trans"));
    assert!(!visible(&rt, "clear-none"));
    assert_eq!(label(&rt, "fill-from-0"), "Fill from Base");

    let expected: Vec<(usize, String)> = ed(&rt)
        .keymap
        .layers()
        .iter()
        .enumerate()
        .filter(|(index, item)| *index != 4 && !item.is_empty())
        .map(|(index, item)| {
            let name = item.display_name().unwrap_or(item.name()).to_owned();
            (index, format!("Fill from {name}"))
        })
        .collect();
    assert_eq!(expected.len(), 4);
    assert_eq!(
        fill_keys(&rt),
        expected
            .iter()
            .map(|(index, _)| format!("fill-from-{index}"))
            .collect::<Vec<_>>()
    );
    for (index, item) in ed(&rt).keymap.layers().iter().enumerate() {
        let key = format!("fill-from-{index}");
        if index == 4 || item.is_empty() {
            assert!(!visible(&rt, &key), "{key} should be absent");
        } else {
            let name = item.display_name().unwrap_or(item.name());
            assert_eq!(label(&rt, &key), format!("Fill from {name}"));
        }
    }
    for index in 5..8 {
        assert!(!visible(&rt, &format!("fill-from-{index}")));
    }
}

#[test]
fn fill_from_base_fills_empty_reserved_layer_and_undoes() {
    let (_dir, path, original, mut rt) = open_temp("layers-fill");
    rt.update(|s, _| {
        s.ed_mut().select_layer(4);
    });
    frame(&mut rt);
    assert!(ed(&rt).keymap.layers()[4].is_reserved());
    assert!(ed(&rt).keymap.layers()[4].is_empty());

    click(&mut rt, "fill-from-0");
    assert!(!ed(&rt).keymap.layers()[4].is_reserved());
    assert_eq!(ed(&rt).keymap.binding(4, 0), Some("&kp EQUAL"));
    assert_eq!(ed(&rt).keymap.binding(4, 75), ed(&rt).keymap.binding(0, 75));
    assert_eq!(
        ed(&rt).status,
        with_disk("This layer cannot be reached from the base layer, and there is no path back.")
    );
    assert_eq!(ed(&rt).history.undo_available(), 1);
    assert!(visible(&rt, "clear-trans"));
    assert!(visible(&rt, "clear-none"));
    assert!(!visible(&rt, "fill-from-0"));
    assert!(!visible(&rt, "fill-from-1"));
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    rt.update(|s, _| s.ed_mut().undo());
    frame(&mut rt);
    assert_eq!(ed(&rt).keymap.source(), original);
    assert!(ed(&rt).keymap.layers()[4].is_reserved());
    assert!(ed(&rt).keymap.layers()[4].is_empty());
    assert_eq!(ed(&rt).history.undo_available(), 0);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}

#[test]
fn rename_updates_display_name_undoes_redoes_and_saves() {
    let (_dir, path, original, mut rt) = open_temp("layers-rename");
    rt.update(|s, _| {
        s.ed_mut().select_layer(4);
    });
    frame(&mut rt);
    click(&mut rt, "layer-name");
    replace_field(&mut rt, "layer-name", "Nav");
    assert_eq!(field_value(&rt, "layer-name"), "Nav");

    click(&mut rt, "layer-rename");
    assert_eq!(ed(&rt).keymap.layers()[4].display_name(), Some("Nav"));
    assert_eq!(ed(&rt).status, with_disk("Edited"));
    assert_eq!(ed(&rt).history.undo_available(), 1);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    rt.update(|s, _| s.ed_mut().undo());
    frame(&mut rt);
    assert_eq!(ed(&rt).keymap.layers()[4].display_name(), Some("Red"));
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(ed(&rt).history.undo_available(), 0);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    rt.update(|s, _| s.ed_mut().redo());
    frame(&mut rt);
    assert_eq!(ed(&rt).keymap.layers()[4].display_name(), Some("Nav"));
    assert_ne!(ed(&rt).keymap.source(), original);
    assert_eq!(ed(&rt).history.undo_available(), 1);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    rt.update(|s, _| s.ed_mut().save());
    frame(&mut rt);
    assert_eq!(ed(&rt).status, "Saved");
    let saved = std::fs::read_to_string(&path).expect("saved keymap");
    assert_eq!(saved, ed(&rt).keymap.source());
    assert!(saved.contains("\"Nav\""));
    assert!(saved.contains("#include <behaviors.dtsi>"));
    assert!(saved.contains("#include \"macros.dtsi\""));
    assert!(saved.contains("homerow_mods"));
    assert_eq!(ed(&rt).disk, saved);
}

#[test]
fn invalid_rename_is_rejected_without_changing_bytes_or_history() {
    let (_dir, path, original, mut rt) = open_temp("layers-rename-invalid");
    rt.update(|s, _| {
        s.ed_mut().select_layer(4);
    });
    frame(&mut rt);
    click(&mut rt, "layer-name");

    replace_field(&mut rt, "layer-name", "");
    assert_eq!(field_value(&rt, "layer-name"), "");
    click(&mut rt, "layer-rename");
    assert_eq!(ed(&rt).status, rename_status(&rt, ""));
    assert_eq!(ed(&rt).keymap.layers()[4].display_name(), Some("Red"));
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(ed(&rt).history.undo_available(), 0);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    for bad in ["Bad;Name", "Bad\"Name"] {
        replace_field(&mut rt, "layer-name", bad);
        assert_eq!(field_value(&rt, "layer-name"), bad);
        click(&mut rt, "layer-rename");
        assert_eq!(ed(&rt).status, rename_status(&rt, bad));
        assert_eq!(ed(&rt).keymap.layers()[4].display_name(), Some("Red"));
        assert_eq!(ed(&rt).keymap.source(), original);
        assert_eq!(ed(&rt).history.undo_available(), 0);
        assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
    }
}

#[test]
fn clear_to_transparent_and_none_update_selected_field_and_undo() {
    let (_dir, path, original, mut rt) = open_temp("layers-clear");
    rt.update(|s, _| {
        let _ = s.ed_mut().select_key(0);
    });
    frame(&mut rt);
    assert_eq!(ed(&rt).selected, Some(0));

    click(&mut rt, "clear-trans");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&trans"));
    assert_eq!(ed(&rt).keymap.binding(0, 75), Some("&trans"));
    assert_eq!(ed(&rt).keymap.binding(1, 0), Some("&kp EQUAL"));
    assert_eq!(ed(&rt).binding.text, "&trans");
    assert_eq!(ed(&rt).status, with_disk("Edited"));
    assert_eq!(ed(&rt).history.undo_available(), 1);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    rt.update(|s, _| s.ed_mut().undo());
    frame(&mut rt);
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(ed(&rt).history.undo_available(), 0);

    click(&mut rt, "clear-none");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&none"));
    assert_eq!(ed(&rt).keymap.binding(0, 75), Some("&none"));
    assert_eq!(ed(&rt).keymap.binding(1, 0), Some("&kp EQUAL"));
    assert_eq!(ed(&rt).binding.text, "&none");
    assert_eq!(ed(&rt).status, with_disk("Edited"));
    assert_eq!(ed(&rt).history.undo_available(), 1);

    rt.update(|s, _| s.ed_mut().undo());
    frame(&mut rt);
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(ed(&rt).history.undo_available(), 0);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}

#[test]
fn pending_binding_is_committed_before_a_layer_action() {
    let (_dir, path, original, mut rt) = open_temp("layers-pending");
    rt.update(|s, _| {
        let _ = s.ed_mut().select_key(0);
    });
    frame(&mut rt);
    rt.update(|s, _| s.ed_mut().binding.replace_text("&kp Q"));
    frame(&mut rt);
    assert_eq!(field_value(&rt, "binding"), "&kp Q");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));

    click(&mut rt, "clear-trans");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&trans"));
    assert_eq!(ed(&rt).binding.text, "&trans");
    assert_eq!(ed(&rt).history.undo_available(), 2);
    assert_eq!(ed(&rt).status, with_disk("Edited"));
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    rt.update(|s, _| s.ed_mut().undo());
    frame(&mut rt);
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    assert_eq!(ed(&rt).binding.text, "&kp Q");
    assert_eq!(ed(&rt).history.undo_available(), 1);
    assert_ne!(ed(&rt).keymap.source(), original);

    rt.update(|s, _| s.ed_mut().undo());
    frame(&mut rt);
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(ed(&rt).history.undo_available(), 0);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}

#[test]
fn rejected_pending_binding_blocks_layer_actions() {
    let (_dir, path, original, mut rt) = open_temp("layers-pending-reject");
    rt.update(|s, _| {
        let _ = s.ed_mut().select_key(0);
        s.ed_mut().binding.replace_text("nope;");
        s.ed_mut().layer_name.replace_text("Nav");
    });
    frame(&mut rt);
    let expected = "Base key 0: a binding must be a behavior or a macro call, with no < > ; or newline. The file was not written.";

    click(&mut rt, "layer-rename");
    assert_eq!(ed(&rt).status, expected);
    assert_eq!(ed(&rt).keymap.layers()[0].display_name(), Some("Base"));
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(ed(&rt).history.undo_available(), 0);
    assert_eq!(field_value(&rt, "binding"), "nope;");

    click(&mut rt, "clear-trans");
    assert_eq!(ed(&rt).status, expected);
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(ed(&rt).history.undo_available(), 0);
    assert_eq!(field_value(&rt, "binding"), "nope;");
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}
