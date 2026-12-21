//! S3: keycap board geometry, labels, click selection, zoom and scrolling.

mod support;

use keyloom_keymap::ModifierStyle;
use keyloom_rune::shell;
use keyloom_rune::state::{EditorState, GAP, PAD, UNIT, ZOOM_MAX, ZOOM_MIN, ZOOM_STEP};
use rune::Env;
use support::*;

#[test]
fn stock_keymap_draws_76_keycaps_as_buttons() {
    let (_dir, rt) = runtime_for_source("board-stock", STOCK);
    for index in 0..76 {
        let key = format!("key-{index}");
        assert_eq!(role(&rt, &key), "button", "{key}");
        assert!(!label(&rt, &key).trim().is_empty(), "{key} has no name");
        let box_rect = rect(&rt, &key);
        assert!(box_rect[2] > 0.0, "{key} width {:?}", box_rect);
        assert!(box_rect[3] > 0.0, "{key} height {:?}", box_rect);
    }
    assert!(!visible(&rt, "key-76"));
    assert_eq!(label(&rt, "key-0"), "Base key 0: Equals");
    assert_eq!(label(&rt, "key-20"), "Base key 20: Do nothing");
    assert!(
        rect(&rt, "key-75")[0] > rect(&rt, "key-0")[0],
        "key-75 sits right of key-0"
    );
}

#[test]
fn key_54_n_has_visible_and_spoken_n_legend() {
    let (_dir, rt) = runtime_for_source("board-key54-n", STOCK);
    assert_eq!(
        ed(&rt).keyword_for(54),
        ("N".to_owned(), "N".to_owned()),
        "V-2: &kp N at key 54 must keep its N legend and plain name"
    );
    assert_eq!(label(&rt, "key-54"), "Base key 54: N");
}

#[test]
fn clicking_keycaps_selects_commits_and_reports_unbound_layer() {
    let (_dir, mut rt) = runtime_for_source("board-click", STOCK);
    let stored = ed(&rt)
        .keymap
        .binding(0, 12)
        .expect("key 12 binding")
        .to_owned();
    click(&mut rt, "key-12");
    assert_eq!(rt.state.ed().selected, Some(12));
    assert_eq!(rt.state.ed().binding.text, stored);
    assert_eq!(rt.state.ed().status, "Open");
    assert_eq!(role(&rt, "key-12"), "button");
    assert_eq!(label(&rt, "key-12"), "Base key 12: 0");

    click(&mut rt, "key-0");
    assert_eq!(rt.state.ed().selected, Some(0));
    assert_eq!(rt.state.ed().binding.text, "&kp EQUAL");
    assert_eq!(rt.state.ed().status, "Open");
    assert_eq!(role(&rt, "key-0"), "button");

    rt.update(|s, _| {
        s.ed_mut().select_layer(4);
    });
    frame(&mut rt);
    click(&mut rt, "key-0");
    assert_eq!(rt.state.ed().selected, None);
    assert_eq!(rt.state.ed().status, "No binding on this layer");
}

#[test]
fn layer_switches_change_keycap_names_and_unbound_keys() {
    let (_dir, mut rt) = runtime_for_source("board-layers", STOCK);
    rt.update(|s, _| {
        s.ed_mut().select_layer(2);
    });
    frame(&mut rt);
    assert_eq!(label(&rt, "key-14"), "Fn key 14: Same as the layer below");

    rt.update(|s, _| {
        s.ed_mut().select_layer(1);
    });
    frame(&mut rt);
    assert_eq!(label(&rt, "key-0"), "Kp key 0: Equals");

    rt.update(|s, _| {
        s.ed_mut().select_layer(4);
    });
    frame(&mut rt);
    assert_eq!(label(&rt, "key-0"), "Red key 0: unbound");
    for index in 0..76 {
        let key = format!("key-{index}");
        assert_eq!(role(&rt, &key), "button", "{key}");
        assert!(
            label(&rt, &key).ends_with(": unbound"),
            "{key} => {:?}",
            label(&rt, &key)
        );
    }

    rt.update(|s, _| {
        s.ed_mut().select_layer(0);
    });
    frame(&mut rt);
    assert_eq!(label(&rt, "key-0"), "Base key 0: Equals");
}

#[test]
fn shift_q_spoken_name_is_preserved_after_modifier_edit() {
    let (_dir, mut rt) = runtime_for_source("board-shift", STOCK);
    let modifier = rt
        .state
        .ed()
        .modifier_buttons()
        .iter()
        .position(|(id, _, _)| id == "mod-lshft")
        .expect("mod-lshft button");
    rt.update(|s, _| {
        let _ = s.ed_mut().select_key(15);
        s.ed_mut().toggle_modifier(modifier);
        s.ed_mut().apply_style(ModifierStyle::Tap);
    });
    frame(&mut rt);
    assert_eq!(label(&rt, "key-15"), "Base key 15: Shift Q");
    assert_eq!(rt.state.ed().keymap.binding(0, 15), Some("&kp LS(Q)"));
}

#[test]
fn unaligned_small_keymap_draws_layout_legends() {
    let source = r#"#include <dt-bindings/zmk/keys.h>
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
    let dir = temp_dir("board-unaligned");
    let path = dir.join("small.keymap");
    std::fs::write(&path, source).expect("keymap");
    std::fs::write(dir.join("info.json"), INFO).expect("layout");
    let mut rt = runtime_for_path(&path);

    for index in 0..76 {
        let key = format!("key-{index}");
        assert_eq!(role(&rt, &key), "button", "{key}");
    }
    assert_eq!(label(&rt, "key-0"), "Base key 0: =");
    assert_eq!(label(&rt, "key-1"), "Base key 1: 1");
    assert_ne!(label(&rt, "key-0"), "Base key 0: A");
    assert!(!label(&rt, "key-0").contains("&kp"));

    click(&mut rt, "key-0");
    assert_eq!(rt.state.ed().selected, Some(0));
    assert_eq!(rt.state.ed().binding.text, "&kp A");
    assert_eq!(label(&rt, "key-0"), "Base key 0: =");

    click(&mut rt, "key-2");
    assert_eq!(rt.state.ed().status, "No binding on this layer");
}

#[test]
fn zoom_scales_keycaps_and_clamps() {
    let (_dir, mut rt) = runtime_for_source("board-zoom", STOCK);
    let base = rect(&rt, "key-0");
    let key_w = ed(&rt).layout.keys()[0].w;

    rt.update(|s, _| s.ed_mut().zoom_by(ZOOM_STEP));
    frame(&mut rt);
    let zoomed = rect(&rt, "key-0");
    assert!(zoomed[2] > base[2]);
    assert!(zoomed[3] > base[3]);
    assert!((((zoomed[2] + GAP) / (base[2] + GAP)) - ZOOM_STEP).abs() < 0.01);
    let key_h = ed(&rt).layout.keys()[0].h;
    assert!((zoomed[2] - (key_w * ZOOM_STEP * UNIT - GAP)).abs() < 0.01);
    assert!((zoomed[3] - (key_h * ZOOM_STEP * UNIT - GAP)).abs() < 0.01);
    assert!(rect(&rt, "key-75")[0] > rect(&rt, "key-0")[0]);

    for _ in 0..10 {
        rt.update(|s, _| s.ed_mut().zoom_by(ZOOM_STEP));
    }
    frame(&mut rt);
    assert_eq!(rt.state.ed().scale, ZOOM_MAX);
    let max_rect = rect(&rt, "key-0");
    let expected_max = key_w * ZOOM_MAX * UNIT - GAP;
    assert!((max_rect[2] - expected_max).abs() < 0.01);
    rt.update(|s, _| s.ed_mut().zoom_by(ZOOM_STEP));
    frame(&mut rt);
    assert_eq!(rt.state.ed().scale, ZOOM_MAX);
    assert_eq!(rect(&rt, "key-0"), max_rect);

    for _ in 0..20 {
        rt.update(|s, _| s.ed_mut().zoom_by(1.0 / ZOOM_STEP));
    }
    frame(&mut rt);
    assert_eq!(rt.state.ed().scale, ZOOM_MIN);
    let min_rect = rect(&rt, "key-0");
    assert!(min_rect[2] < max_rect[2]);
    rt.update(|s, _| s.ed_mut().zoom_by(1.0 / ZOOM_STEP));
    frame(&mut rt);
    assert_eq!(rt.state.ed().scale, ZOOM_MIN);
    assert_eq!(rect(&rt, "key-0"), min_rect);
    assert!(rect(&rt, "key-75")[0] > rect(&rt, "key-0")[0]);
}

#[test]
fn rotated_thumb_keycaps_turn_and_keep_legends_upright() {
    let (_dir, _path, _original, mut rt) = open_temp("board-rotated");
    let rotated: Vec<usize> = ed(&rt)
        .layout
        .keys()
        .iter()
        .enumerate()
        .filter_map(|(index, key)| (key.rotation_deg != 0.0).then_some(index))
        .collect();
    assert_eq!(rotated.len(), 12, "Adv360 has twelve rotated thumb keys");
    for index in rotated {
        let key = &ed(&rt).layout.keys()[index];
        let radians = key.rotation_deg.to_radians();
        let pose = rt
            .presented_pose(&format!("key-{index}"))
            .expect("keycap pose");
        assert!(
            (pose.rotation() - radians).abs() < 1e-4,
            "key-{index} rotation {} expected {radians}",
            pose.rotation()
        );
        let legend = rt
            .presented_pose(&format!("key-{index}-legend"))
            .expect("legend pose");
        assert!(
            (legend.rotation() + radians).abs() < 1e-4,
            "key-{index} legend rotation {} expected {}",
            legend.rotation(),
            -radians
        );
    }
    assert_eq!(el(&rt, "key-0-legend").text.as_deref(), Some("="));
    assert_eq!(
        rt.presented_pose("key-0-legend")
            .expect("legend pose")
            .rotation(),
        0.0
    );

    // A point inside the rotated Bksp shape but outside its upright box hits
    // Bksp; the upright box corner outside the rotated shape does not.
    let bksp = ed(&rt)
        .layout
        .keys()
        .iter()
        .position(|key| key.legend == "Bksp")
        .expect("Bksp key");
    let (key_w, key_h, rotation_deg) = {
        let key = &ed(&rt).layout.keys()[bksp];
        (key.w, key.h, key.rotation_deg)
    };
    let radians = rotation_deg.to_radians();
    let (sin, cos) = radians.sin_cos();
    let box_rect = rect(&rt, &format!("key-{bksp}"));
    let center_x = box_rect[0] + box_rect[2] / 2.0;
    let center_y = box_rect[1] + box_rect[3] / 2.0;
    let rotated_point = |local_x: f32, local_y: f32| {
        let (x, y) = (local_x * UNIT, local_y * UNIT);
        (center_x + cos * x - sin * y, center_y + sin * x + cos * y)
    };

    let (miss_x, miss_y) = (box_rect[0] + box_rect[2] - 2.0, box_rect[1] + 2.0);
    rt.pointer_move(miss_x, miss_y);
    rt.pointer_down(miss_x, miss_y);
    rt.pointer_up(miss_x, miss_y);
    rt.frame(0.0);
    assert_ne!(
        ed(&rt).selected,
        Some(bksp),
        "upright corner must miss rotated Bksp"
    );

    let (hit_x, hit_y) = rotated_point(key_w / 2.0 - 0.08, -key_h / 2.0 + 0.15);
    rt.pointer_move(hit_x, hit_y);
    rt.pointer_down(hit_x, hit_y);
    rt.pointer_up(hit_x, hit_y);
    rt.frame(0.0);
    assert_eq!(ed(&rt).selected, Some(bksp), "rotated corner must hit Bksp");
    assert_eq!(ed(&rt).binding.text, "&kp BSPC");
}

#[test]
fn board_is_the_initial_focus_target() {
    let (_dir, path, _original) = temp_adv360("board-focus");
    let rt = runtime_for_path(&path);
    assert_eq!(focused_key(&rt).as_deref(), Some("board"));
}

#[test]
fn board_scrolls_when_content_overflows() {
    // At the default 1240x760 window, the stock board content is ~386 pt tall and
    // fits in the board viewport once every panel is rendered. Use a shorter
    // window so the board viewport is positive but shorter than its content.
    let dir = temp_dir("board-scroll");
    let path = dir.join("adv360.keymap");
    std::fs::write(&path, STOCK).expect("keymap");
    std::fs::write(dir.join("info.json"), INFO).expect("layout");
    let editor = EditorState::open(path).expect("open keymap");
    let mut rt =
        shell::app_with_editor(editor).headless_runtime((1240.0, 560.0), Env::new(true, 1.0));
    rt.frame(0.0);

    let expected_inner = ed(&rt).layout.extent().1 * UNIT + PAD * 2.0;
    let inner = rect(&rt, "board-inner");
    assert!(
        (inner[3] - expected_inner).abs() < 0.5,
        "inner {:?}, expected height {expected_inner}",
        inner
    );
    let board = rect(&rt, "board");
    assert!(board[2] > 0.0 && board[3] > 0.0, "board {:?}", board);
    assert!(
        board[3] < inner[3],
        "board viewport {:?} should be shorter than inner {:?}",
        board,
        inner
    );

    let before_y = rect(&rt, "key-0")[1];
    let cx = board[0] + board[2] / 2.0;
    let cy = board[1] + board[3] / 2.0;
    rt.wheel(cx, cy, -120.0);
    for _ in 0..40 {
        rt.frame(1.0 / 60.0);
    }
    let after_y = rect(&rt, "key-0")[1];
    assert!(
        after_y < before_y,
        "key-0 y should move up after wheel: before {before_y}, after {after_y}, board {board:?}, inner {inner:?}, offset {:?}",
        rt.scroll_offset_f64("board")
    );
}
