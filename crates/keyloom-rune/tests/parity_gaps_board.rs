//! Verification gaps for the board, keycaps, keyboard moves, cursor/hover and
//! tooltips (C4, C5, C6, C7, C10, C11, C12, A1, A7, A10, J10).

mod support;

use keyloom_keymap::search_actions;
use keyloom_rune::shell;
use keyloom_rune::state::{GAP, PAD, UNIT, ZOOM_MIN};
use rune::{Cursor, Key};
use support::*;

const UNALIGNED_SMALL: &str = r#"#include <dt-bindings/zmk/keys.h>
/ {
    keymap {
        compatible = "zmk,keymap";
        default_layer {
            display-name = "Base";
            bindings = < &kp A &kp B >;
        };
    };
};
"#;

fn write_keymap_and_info(
    dir: &std::path::Path,
    name: &str,
    source: &str,
    info: &str,
) -> std::path::PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, source).expect("keymap");
    std::fs::write(dir.join("info.json"), info).expect("layout");
    path
}

fn center(rect: [f32; 4]) -> (f32, f32) {
    (rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0)
}

/// Rune animates paint and layout changes made by `on_press` commits by default
/// (see `Tx::instant`), so land the running tracks before reading final values.
fn settle(rt: &mut rune::Runtime<keyloom_rune::state::Keyloom>) {
    rt.settle_all();
    frame(rt);
}

#[test]
fn c4_unaligned_blank_legend_reads_unbound() {
    let dir = temp_dir("gaps-c4");
    let mut info: serde_json::Value = serde_json::from_str(INFO).expect("info json");
    let keys = info["layouts"]["LAYOUT"]["layout"]
        .as_array_mut()
        .expect("layout array");
    assert_eq!(keys.len(), 76);
    keys[0]["label"] = serde_json::Value::String(String::new());
    let edited_info = serde_json::to_string(&info).expect("serialize info");
    let path = write_keymap_and_info(&dir, "small.keymap", UNALIGNED_SMALL, &edited_info);
    let rt = runtime_for_path(&path);

    assert_eq!(ed(&rt).layout.len(), 76);
    for index in 0..76 {
        let key = format!("key-{index}");
        assert_eq!(role(&rt, &key), "button", "{key}");
    }
    assert!(!visible(&rt, "key-76"));
    assert_eq!(role(&rt, "key-0"), "button");
    assert_eq!(label(&rt, "key-0"), "Base key 0: unbound");
    assert_eq!(label(&rt, "key-1"), "Base key 1: 1");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn c5_keycaps_use_absolute_layout_from_rotated_centers() {
    let (_dir, _path, _original, rt) = open_temp("gaps-c5");
    let inner = rect(&rt, "board-inner");
    let scale = ed(&rt).scale;
    assert!((scale - 1.0).abs() < f32::EPSILON);

    let mut indexes = vec![0_usize, 1, 12, 20, 40, 75];
    let rotated = ed(&rt)
        .layout
        .keys()
        .iter()
        .enumerate()
        .find(|(_, key)| key.rotation_deg != 0.0)
        .map(|(index, _)| index)
        .expect("fixture has a rotated thumb key");
    assert_ne!(ed(&rt).layout.keys()[rotated].rotation_deg, 0.0);
    indexes.push(rotated);

    let unit = scale * UNIT;
    for index in indexes {
        let key = &ed(&rt).layout.keys()[index];
        let (center_x, center_y) = ed(&rt).layout.key_center(index).expect("key center");
        let width = key.w * unit - GAP;
        let height = key.h * unit - GAP;
        let radians = key.rotation_deg.to_radians();
        let (sin, cos) = radians.sin_cos();
        let aabb_width = cos.abs().mul_add(width, sin.abs() * height);
        let aabb_height = sin.abs().mul_add(width, cos.abs() * height);
        let drawn_center_x = inner[0] + PAD + center_x * unit;
        let drawn_center_y = inner[1] + PAD + center_y * unit;
        let expected_left = drawn_center_x - aabb_width / 2.0;
        let expected_top = drawn_center_y - aabb_height / 2.0;
        let actual = rect(&rt, &format!("key-{index}"));
        assert!(
            (actual[0] - expected_left).abs() < 0.6,
            "key-{index} left {} expected {expected_left}",
            actual[0]
        );
        assert!(
            (actual[1] - expected_top).abs() < 0.6,
            "key-{index} top {} expected {expected_top}",
            actual[1]
        );
        assert!(
            (actual[2] - aabb_width).abs() < 0.6,
            "key-{index} width {} expected {aabb_width}",
            actual[2]
        );
        assert!(
            (actual[3] - aabb_height).abs() < 0.6,
            "key-{index} height {} expected {aabb_height}",
            actual[3]
        );
        assert!(
            ((actual[0] + actual[2] / 2.0) - drawn_center_x).abs() < 0.6,
            "key-{index} center x {} expected {drawn_center_x}",
            actual[0] + actual[2] / 2.0
        );
    }
}

#[test]
fn c6_selected_key_paints_chosen_fill_accent_border_ink_radius_and_centering() {
    let (dir, _path, _original, mut rt) = open_temp("gaps-c6");

    let unselected = el(&rt, "key-0");
    assert_eq!(unselected.fill.hex(), "#2a2833ff");
    assert_eq!(
        unselected.effective_fill.expect("key fill").hex(),
        "#2a2833ff"
    );
    assert_eq!(
        unselected.border_color.expect("key border").hex(),
        "#3c3948ff"
    );
    assert!((unselected.radius - 6.0).abs() < f32::EPSILON);

    click(&mut rt, "key-0");
    assert_eq!(ed(&rt).selected, Some(0));
    settle(&mut rt);

    let chosen = el(&rt, "key-0");
    assert_eq!(chosen.fill.hex(), "#3d3424ff");
    assert_eq!(
        chosen.effective_fill.expect("chosen fill").hex(),
        "#3d3424ff"
    );
    assert_eq!(
        chosen.border_color.expect("chosen border").hex(),
        "#e2a14aff"
    );
    assert!((chosen.radius - 6.0).abs() < f32::EPSILON);

    let key0 = el(&rt, "key-0");
    let child = rt
        .elements()
        .into_iter()
        .find(|element| {
            !element.exiting
                && element.path.starts_with(&format!("{}/", key0.path))
                && element.role == "text"
        })
        .expect("key-0 legend text element");
    assert_eq!(child.text.as_deref(), Some("="));
    assert_eq!(
        child.text_color.expect("keycap text color").hex(),
        "#f4f0e6ff"
    );
    let key_mid = center(key0.rect);
    let legend_mid = center(child.rect);
    let delta = (legend_mid.0 - key_mid.0, legend_mid.1 - key_mid.1);
    assert!(
        delta.0.abs() <= 2.0 && delta.1.abs() <= 2.0,
        "key-0 legend center offset ({}, {})",
        delta.0,
        delta.1
    );

    let other = el(&rt, "key-1");
    assert_eq!(other.fill.hex(), "#2a2833ff");
    assert_eq!(other.border_color.expect("key-1 border").hex(), "#3c3948ff");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn c7_click_clears_mods_and_rejected_click_refocuses_binding() {
    let (dir, _path, _original, mut rt) = open_temp("gaps-c7");
    let shift_index = ed(&rt)
        .modifier_buttons()
        .iter()
        .position(|(id, _, _)| id == "mod-lshft")
        .expect("mod-lshft button");

    click(&mut rt, "key-15");
    click(&mut rt, "mod-lshft");
    assert_eq!(label(&rt, "mod-lshft"), "Left Shift on");
    assert!(ed(&rt).mods.contains(shift_index));

    click(&mut rt, "key-6");
    assert_eq!(label(&rt, "mod-lshft"), "Left Shift");
    assert!(!ed(&rt).mods.contains(shift_index));
    assert_eq!(field_value(&rt, "binding"), "&tog 1");

    click(&mut rt, "key-0");
    assert_eq!(field_value(&rt, "binding"), "&kp EQUAL");
    type_text(&mut rt, "nope;");
    assert_eq!(field_value(&rt, "binding"), "nope;");

    click(&mut rt, "key-1");
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(
        label(&rt, "status"),
        "Base key 0: a binding must be a behavior or a macro call, with no < > ; or newline. The file was not written."
    );
    assert_eq!(focused_key(&rt).as_deref(), Some("binding"));
    assert_eq!(field_value(&rt, "binding"), "nope;");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn c10_board_inner_size_follows_zoom() {
    let (dir, _path, _original, mut rt) = open_temp("gaps-c10");
    let extent = ed(&rt).layout.extent();
    let base_inner = rect(&rt, "board-inner");
    assert!((base_inner[2] - (extent.0 * UNIT + PAD * 2.0)).abs() < 0.6);
    assert!((base_inner[3] - (extent.1 * UNIT + PAD * 2.0)).abs() < 0.6);

    click(&mut rt, "zoom-in");
    assert!((ed(&rt).scale - 1.25).abs() < 1e-6);
    settle(&mut rt);
    let zoomed = rect(&rt, "board-inner");
    let expected_w = extent.0 * 1.25 * UNIT + PAD * 2.0;
    let expected_h = extent.1 * 1.25 * UNIT + PAD * 2.0;
    assert!(
        (zoomed[2] - expected_w).abs() < 0.6,
        "inner width {} expected {expected_w}",
        zoomed[2]
    );
    assert!(
        (zoomed[3] - expected_h).abs() < 0.6,
        "inner height {} expected {expected_h}",
        zoomed[3]
    );

    for _ in 0..20 {
        click(&mut rt, "zoom-out");
    }
    assert_eq!(ed(&rt).scale, ZOOM_MIN);
    settle(&mut rt);
    let smallest = rect(&rt, "board-inner");
    let min_w = extent.0 * ZOOM_MIN * UNIT + PAD * 2.0;
    let min_h = extent.1 * ZOOM_MIN * UNIT + PAD * 2.0;
    assert!(
        (smallest[2] - min_w).abs() < 0.6,
        "inner width {} expected {min_w}",
        smallest[2]
    );
    assert!(
        (smallest[3] - min_h).abs() < 0.6,
        "inner height {} expected {min_h}",
        smallest[3]
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn c11_skips_missing_bindings_and_clamps_at_last() {
    let (dir, _path, _original, mut rt) = open_temp("gaps-c11-stock");
    rt.update(|s, _| {
        let _ = s.ed_mut().select_key(75);
    });
    frame(&mut rt);
    assert_eq!(ed(&rt).selected, Some(75));
    rt.update(|_, tx| tx.focus("board", false));
    frame(&mut rt);
    assert_eq!(focused_key(&rt).as_deref(), Some("board"));

    press(&mut rt, Key::Right);
    assert_eq!(ed(&rt).selected, Some(75));
    assert_eq!(focused_key(&rt).as_deref(), Some("board"));
    press(&mut rt, Key::Left);
    assert_eq!(ed(&rt).selected, Some(74));
    assert_eq!(focused_key(&rt).as_deref(), Some("board"));
    let _ = std::fs::remove_dir_all(&dir);

    let dir = temp_dir("gaps-c11-unaligned");
    let path = write_keymap_and_info(&dir, "small.keymap", UNALIGNED_SMALL, INFO);
    let mut rt = runtime_for_path(&path);
    assert_eq!(focused_key(&rt).as_deref(), Some("board"));
    assert_eq!(ed(&rt).selected, None);

    press(&mut rt, Key::Right);
    assert_eq!(ed(&rt).selected, Some(0));
    press(&mut rt, Key::Right);
    assert_eq!(ed(&rt).selected, Some(1));
    press(&mut rt, Key::Right);
    assert_eq!(ed(&rt).selected, Some(1));
    press(&mut rt, Key::Left);
    assert_eq!(ed(&rt).selected, Some(0));
    press(&mut rt, Key::Left);
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(focused_key(&rt).as_deref(), Some("board"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn c12_pointer_cursor_on_keycaps_and_layer_tabs_buttons_no_custom_hover() {
    let (dir, _path, _original, mut rt) = open_temp("gaps-c12");

    let (kx, ky) = center(rect(&rt, "key-0"));
    rt.pointer_move(kx, ky);
    frame(&mut rt);
    assert_eq!(rt.cursor(), Cursor::Pointer);

    let (lx, ly) = center(rect(&rt, "layer-2"));
    rt.pointer_move(lx, ly);
    frame(&mut rt);
    assert_eq!(rt.cursor(), Cursor::Pointer);

    let (sx, sy) = center(rect(&rt, "save"));
    rt.pointer_move(sx, sy);
    frame(&mut rt);
    assert_eq!(rt.cursor(), Cursor::Pointer);

    rt.pointer_move(2.0, 2.0);
    frame(&mut rt);
    assert_eq!(rt.cursor(), Cursor::Default);

    // Keycaps and layer tabs paint no custom hover overlay.
    let (hx, hy) = center(rect(&rt, "key-5"));
    rt.pointer_move(hx, hy);
    frame(&mut rt);
    assert_eq!(rt.cursor(), Cursor::Pointer);
    let hovered_key = el(&rt, "key-5");
    assert_eq!(hovered_key.fill.hex(), "#2a2833ff");
    assert_eq!(
        hovered_key.effective_fill.expect("key fill").hex(),
        "#2a2833ff"
    );

    let (active_x, active_y) = center(rect(&rt, "layer-0"));
    rt.pointer_move(active_x, active_y);
    frame(&mut rt);
    let hovered_active = el(&rt, "layer-0");
    assert_eq!(
        hovered_active
            .effective_fill
            .expect("active tab fill")
            .hex(),
        "#e2a14aff"
    );

    let (inactive_x, inactive_y) = center(rect(&rt, "layer-2"));
    rt.pointer_move(inactive_x, inactive_y);
    frame(&mut rt);
    let hovered_inactive = el(&rt, "layer-2");
    assert_eq!(
        hovered_inactive
            .effective_fill
            .expect("inactive tab fill")
            .hex(),
        "#2a2833ff"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a1_welcome_heading_text_present() {
    let rt = welcome_runtime();
    let heading = rt
        .elements()
        .into_iter()
        .find(|element| {
            !element.exiting
                && element.role == "text"
                && element.text.as_deref() == Some("Open a keymap")
        })
        .expect("welcome heading text element");
    assert_eq!(heading.text.as_deref(), Some("Open a keymap"));
    assert_eq!(heading.role, "text");
}

#[test]
fn a10_spec_has_no_global_key_hook_or_setup() {
    let spec = shell::spec();
    assert!(spec.on_key.is_none());
    assert!(spec.setup.is_none());
    assert!(spec.poll.is_none());
}

#[test]
fn a7_layer_tab_falls_back_to_node_name_without_display_name() {
    let dir = temp_dir("gaps-a7");
    let bindings = vec!["&kp A"; 76].join(" ");
    let source = format!(
        "#include <dt-bindings/zmk/keys.h>\n/ {{\n    keymap {{\n        compatible = \"zmk,keymap\";\n        default_layer {{\n            bindings = < {bindings} >;\n        }};\n    }};\n}};\n"
    );
    let path = write_keymap_and_info(&dir, "unnamed.keymap", &source, INFO);
    let rt = runtime_for_path(&path);

    assert_eq!(label(&rt, "layer-0"), "default_layer");
    assert_eq!(label(&rt, "status"), "Open");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tooltips_are_exact_for_toolbar_finder_and_replace_buttons() {
    let (dir, _path, _original, mut rt) = open_temp("gaps-tooltips");
    assert_eq!(
        el(&rt, "undo").help.as_deref(),
        Some("Restore the previous keymap bytes")
    );
    assert_eq!(
        el(&rt, "redo").help.as_deref(),
        Some("Put the undone keymap bytes back")
    );
    assert_eq!(
        el(&rt, "close").help.as_deref(),
        Some("Close this window. A difference from disk asks first.")
    );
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

    click(&mut rt, "find-key");
    type_text(&mut rt, "q");
    let expected = search_actions("q")[0].detail.clone();
    let pick = el(&rt, "pick-0");
    assert_eq!(pick.help.as_deref(), Some(expected.as_str()));

    let _ = std::fs::remove_dir_all(&dir);
}
