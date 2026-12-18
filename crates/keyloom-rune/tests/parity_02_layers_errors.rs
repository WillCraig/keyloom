//! S11b: next six GPUI editor flow tests ported to the Rune headless harness.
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

#[test]
fn keycaps_name_the_layer_key_and_binding() {
    let (dir, path, original, mut rt) = open_temp("key-names");
    assert_eq!(label(&rt, "key-0"), "Base key 0: Equals");
    assert_eq!(role(&rt, "key-20"), "button");

    click(&mut rt, "layer-2");
    assert_eq!(ed(&rt).layer, 2);
    assert_eq!(role(&rt, "key-14"), "button");
    assert_eq!(label(&rt, "key-14"), "Fn key 14: Same as the layer below");

    click(&mut rt, "layer-1");
    assert_eq!(label(&rt, "key-0"), "Kp key 0: Equals");

    click(&mut rt, "layer-4");
    assert_eq!(label(&rt, "key-0"), "Red key 0: unbound");
    for index in 0..76 {
        let key = format!("key-{index}");
        assert_eq!(role(&rt, &key), "button", "{key}");
        let text = label(&rt, &key);
        assert!(text.ends_with(": unbound"), "{key} label: {text:?}");
    }

    click(&mut rt, "layer-0");
    click(&mut rt, "key-15");
    click(&mut rt, "mod-lshft");
    click(&mut rt, "style-tap");
    assert_eq!(ed(&rt).keymap.binding(0, 15), Some("&kp LS(Q)"));
    assert_eq!(role(&rt, "key-15"), "button");
    assert_eq!(label(&rt, "key-15"), "Base key 15: Shift Q");

    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn modifier_row_writes_one_binding_and_undoes_it() {
    let (dir, path, original, mut rt) = open_temp("modifiers-parity");
    click(&mut rt, "key-15");
    assert_eq!(field_value(&rt, "binding"), "&kp Q");
    click(&mut rt, "mod-lshft");
    assert_eq!(label(&rt, "mod-lshft"), "Left Shift on");
    assert_eq!(ed(&rt).keymap.binding(0, 15), Some("&kp Q"));
    click(&mut rt, "style-tap");
    assert_eq!(field_value(&rt, "binding"), "&kp LS(Q)");
    assert_eq!(label(&rt, "binding-name"), "Left shift+Q");
    assert_eq!(label(&rt, "status"), with_disk("Edited"));
    click(&mut rt, "save");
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
    assert!(ed(&rt).keymap.source().contains("homerow_mods"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fill_rename_and_clear_undo_one_layer_at_a_time() {
    let (dir, path, original, mut rt) = open_temp("layers-parity");
    assert_eq!(label(&rt, "clear-trans"), "Clear to transparent");
    assert_eq!(label(&rt, "clear-none"), "Clear to none");
    assert!(!visible(&rt, "fill-from-0"));
    click(&mut rt, "layer-4");
    assert!(!visible(&rt, "clear-trans"));
    assert_eq!(label(&rt, "fill-from-0"), "Fill from Base");
    assert_eq!(field_value(&rt, "layer-name"), "Red");
    click(&mut rt, "fill-from-0");
    let unreachable =
        with_disk("This layer cannot be reached from the base layer, and there is no path back.");
    assert_eq!(label(&rt, "status"), unreachable.as_str());
    assert!(!ed(&rt).keymap.layers()[4].is_reserved());
    click(&mut rt, "save");
    let filled = std::fs::read_to_string(&path).expect("filled");
    assert_ne!(filled, original);
    assert!(filled.contains("#include <behaviors.dtsi>"));
    assert!(filled.contains("#include \"macros.dtsi\""));
    assert!(filled.contains("homerow_mods"));
    click(&mut rt, "key-0");
    assert_eq!(field_value(&rt, "binding"), "&kp EQUAL");
    click(&mut rt, "layer-name");
    let length = field_value(&rt, "layer-name").chars().count();
    for _ in 0..length {
        press(&mut rt, Key::Backspace);
    }
    type_text(&mut rt, "Nav");
    click(&mut rt, "layer-rename");
    let edited = with_disk("Edited");
    assert_eq!(label(&rt, "status"), edited.as_str());
    assert_eq!(label(&rt, "layer-4"), "Nav");
    click(&mut rt, "save");
    let renamed = std::fs::read_to_string(&path).expect("renamed");
    assert!(renamed.contains("homerow_mods"));
    assert!(renamed.contains("\"Nav\""));
    click(&mut rt, "clear-trans");
    assert_eq!(field_value(&rt, "binding"), "&trans");
    click(&mut rt, "save");
    let cleared = std::fs::read_to_string(&path).expect("cleared");
    assert!(cleared.contains("#include \"version.dtsi\""));
    assert_eq!(ed(&rt).keymap.binding(4, 0), Some("&trans"));
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    click(&mut rt, "undo");
    let undone = with_disk("Undone");
    assert_eq!(label(&rt, "status"), undone.as_str());
    assert_eq!(field_value(&rt, "binding"), "&kp EQUAL");
    assert_eq!(label(&rt, "layer-4"), "Nav");
    click(&mut rt, "undo");
    assert_eq!(label(&rt, "layer-4"), "Red");
    assert_eq!(ed(&rt).keymap.binding(4, 0), Some("&kp EQUAL"));
    click(&mut rt, "undo");
    click(&mut rt, "key-0");
    let empty = with_disk("No binding on this layer");
    assert_eq!(label(&rt, "status"), empty.as_str());
    assert!(ed(&rt).keymap.layers()[4].is_reserved());
    click(&mut rt, "save");
    assert_eq!(std::fs::read_to_string(&path).expect("restored"), original);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_rejected_binding_names_the_key_and_leaves_the_file() {
    let (dir, path, original, mut rt) = open_temp("reject-parity");
    click(&mut rt, "key-0");
    replace_binding(&mut rt, "nope;");
    click(&mut rt, "save");
    assert_eq!(
        label(&rt, "status"),
        "Base key 0: a binding must be a behavior or a macro call, with no < > ; or newline. The file was not written."
    );
    click(&mut rt, "key-1");
    assert_eq!(ed(&rt).layer, 0);
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(field_value(&rt, "binding"), "nope;");
    click(&mut rt, "layer-1");
    assert_eq!(ed(&rt).layer, 0);
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    replace_binding(&mut rt, "&kp A &kp B");
    click(&mut rt, "key-1");
    assert_eq!(
        label(&rt, "status"),
        "Base key 0: &kp wants 1 argument, got 3. The file was not written."
    );
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    replace_binding(&mut rt, "&kp Q");
    click(&mut rt, "save");
    assert_eq!(label(&rt, "status"), "Saved");

    let saved = std::fs::read_to_string(&path).expect("saved keymap");
    assert_binding_splice(&original, &saved, "EQUAL", "Q");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[allow(clippy::permissions_set_readonly_false)]
fn a_failed_save_names_the_key_and_leaves_the_file() {
    let (dir, path, original, mut rt) = open_temp("save-fail-parity");
    let mut mode = std::fs::metadata(&path).expect("meta").permissions();
    mode.set_readonly(true);
    std::fs::set_permissions(&path, mode).expect("readonly");
    click(&mut rt, "key-0");
    click(&mut rt, "save");
    let status = label(&rt, "status");
    assert!(status.starts_with("Base key 0: Save failed:"), "{status}");
    assert!(status.ends_with("The file was not written."), "{status}");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    let mut mode = std::fs::metadata(&path).expect("meta").permissions();
    mode.set_readonly(false);
    let _ = std::fs::set_permissions(&path, mode);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_stale_save_is_refused_and_external_bytes_stay() {
    let (dir, path, original, mut rt) = open_temp("save-stale-parity");
    // An external edit lands while the window is open.
    let external = original.replacen("&kp EQUAL", "&kp ZZZZZ", 1);
    assert_ne!(external, original);
    std::fs::write(&path, &external).expect("external edit");
    click(&mut rt, "key-0");
    replace_binding(&mut rt, "&kp Q");
    click(&mut rt, "save");
    let status = label(&rt, "status");
    assert!(status.starts_with("Base key 0: Save failed:"), "{status}");
    assert!(status.contains("changed on disk"), "{status}");
    assert!(status.contains("The file was not written."), "{status}");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    // The baseline was not rolled forward, so saving again refuses.
    click(&mut rt, "save");
    let status = label(&rt, "status");
    assert!(status.contains("changed on disk"), "{status}");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), external);
    let _ = std::fs::remove_dir_all(&dir);
}
