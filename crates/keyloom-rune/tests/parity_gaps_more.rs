//! Verification gaps for layer/preview/replace/undo/save/zoom/fields/close
//! and root stack order (F6, G6, H6, I3, I8, F9, A3, ADV3 F3/F4/F5).

mod support;

use keyloom_keymap::{KeymapFile, ModifierSet, replace_preview};
use keyloom_rune::shell::SIZE;
use keyloom_rune::state::{GAP, Keyloom, PAD, UNIT, ZOOM_MAX, ZOOM_MIN, ZOOM_STEP};
use rune::{Runtime, Shell};
use support::*;

fn settle(rt: &mut Runtime<Keyloom>) {
    rt.settle_all();
    frame(rt);
}

fn shift_index(rt: &Runtime<Keyloom>) -> usize {
    ed(rt)
        .modifier_buttons()
        .iter()
        .position(|(id, _, _)| id == "mod-lshft")
        .expect("mod-lshft button")
}

#[test]
fn f6_layer_switch_clears_modifiers_and_preview() {
    let (_dir, path, original, mut rt) = open_temp("gaps-more-f6");
    let shift = shift_index(&rt);

    click(&mut rt, "key-15");
    click(&mut rt, "mod-lshft");
    assert_eq!(label(&rt, "mod-lshft"), "Left Shift on");
    assert!(ed(&rt).mods.contains(shift));

    click(&mut rt, "quick-colemak");
    assert!(ed(&rt).preview.is_some());
    assert!(visible(&rt, "quick-preview"));

    click(&mut rt, "layer-1");
    assert_eq!(ed(&rt).layer, 1);
    assert_eq!(ed(&rt).selected, None);
    assert!(ed(&rt).preview.is_none());
    assert_eq!(ed(&rt).mods, ModifierSet::default());
    assert!(!ed(&rt).mods.contains(shift));
    assert_eq!(label(&rt, "mod-lshft"), "Left Shift");
    assert!(!visible(&rt, "quick-preview"));
    assert_eq!(field_value(&rt, "layer-name"), "Kp");
    assert_eq!(el(&rt, "layer-name").text.as_deref(), Some("Kp"));
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(ed(&rt).history.undo_available(), 0);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}

#[test]
fn g6_h6_stale_quick_preview_apply_reports_error_and_keeps_panel() {
    let (_dir, path, original, mut rt) = open_temp("gaps-more-g6-h6");
    let e = key_index(&rt, "&kp E");

    click(&mut rt, &format!("key-{e}"));
    click(&mut rt, "quick-colemak");
    let preview = ed(&rt).preview.clone().expect("colemak preview");
    assert!(
        preview
            .changes
            .iter()
            .any(|edit| { edit.index == e && edit.from == "&kp E" && edit.to == "&kp F" }),
        "preview should include key {e}: &kp E -> &kp F"
    );

    click(&mut rt, "find-key");
    type_text(&mut rt, "q");
    assert_eq!(label(&rt, "pick-0"), "Q");
    click(&mut rt, "pick-0");
    assert_eq!(ed(&rt).keymap.binding(0, e), Some("&kp Q"));
    assert!(ed(&rt).preview.is_some(), "pick leaves preview pending");
    assert_eq!(ed(&rt).history.undo_available(), 1);
    assert_ne!(ed(&rt).keymap.source(), original);

    let mut oracle = KeymapFile::parse(STOCK).expect("stock parses");
    oracle.replace_binding(0, e, "&kp Q").expect("oracle edit");
    let err = oracle
        .apply_quick(0, &preview)
        .expect_err("stale preview is rejected");
    let expected = format!("{err}. The file on disk is unchanged.");
    assert_eq!(
        expected,
        "the edit did not parse back as the same binding. The file on disk is unchanged."
    );

    click(&mut rt, "preview-apply");
    assert_eq!(ed(&rt).status, expected);
    assert_eq!(label(&rt, "status"), expected);
    assert_eq!(ed(&rt).preview.as_ref(), Some(&preview));
    assert!(visible(&rt, "quick-preview"));
    assert_eq!(ed(&rt).keymap.binding(0, e), Some("&kp Q"));
    assert_eq!(ed(&rt).history.undo_available(), 1);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    click(&mut rt, "undo");
    assert_eq!(ed(&rt).keymap.binding(0, e), Some("&kp E"));
    assert_eq!(ed(&rt).status, "Undone");
    assert_eq!(label(&rt, "status"), "Undone");
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(ed(&rt).history.undo_available(), 0);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}

#[test]
fn h6_replace_apply_clears_quick_preview_mods_and_clamps() {
    let (_dir, path, original, mut rt) = open_temp("gaps-more-h6");
    let shift = shift_index(&rt);

    click(&mut rt, "key-0");
    type_text(&mut rt, "&kp Q");
    click(&mut rt, "key-1");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    assert_eq!(ed(&rt).history.undo_available(), 1);

    click(&mut rt, "quick-colemak");
    assert!(ed(&rt).preview.is_some());
    assert!(visible(&rt, "quick-preview"));

    click(&mut rt, "mod-lshft");
    assert_eq!(label(&rt, "mod-lshft"), "Left Shift on");
    assert!(ed(&rt).mods.contains(shift));

    click(&mut rt, "replace-stock");
    assert!(ed(&rt).replacement.is_some());
    assert!(visible(&rt, "replace-preview"));

    click(&mut rt, "replace-apply");
    assert_eq!(ed(&rt).keymap.source(), STOCK);
    assert_eq!(ed(&rt).keymap.source(), ed(&rt).disk);
    assert!(ed(&rt).preview.is_none());
    assert!(ed(&rt).replacement.is_none());
    assert_eq!(ed(&rt).selected, None);
    assert_eq!(ed(&rt).mods, ModifierSet::default());
    assert!(!ed(&rt).mods.contains(shift));
    assert_eq!(label(&rt, "mod-lshft"), "Left Shift");
    assert_eq!(ed(&rt).layer, 0);
    assert_eq!(field_value(&rt, "layer-name"), "Base");
    assert_eq!(field_value(&rt, "binding"), "");
    assert!(!visible(&rt, "quick-preview"));
    assert!(!visible(&rt, "replace-preview"));
    assert_eq!(ed(&rt).status, "Replaced");
    assert_eq!(label(&rt, "status"), "Replaced");
    assert_eq!(ed(&rt).history.undo_available(), 2);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}

#[test]
#[allow(clippy::too_many_lines)]
fn i3_undo_drops_pending_replacement_and_clamps_layer_on_redo() {
    // (a) Undo restores bytes and drops a pending replacement preview.
    let (_dir, path, original, mut rt) = open_temp("gaps-more-i3-a");
    click(&mut rt, "key-0");
    type_text(&mut rt, "&kp Q");
    click(&mut rt, "key-1");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    assert_eq!(ed(&rt).selected, Some(1));
    assert_eq!(ed(&rt).history.undo_available(), 1);

    click(&mut rt, "replace-stock");
    assert!(ed(&rt).replacement.is_some());
    assert!(visible(&rt, "replace-preview"));

    click(&mut rt, "undo");
    assert!(ed(&rt).replacement.is_none());
    assert!(!visible(&rt, "replace-preview"));
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(ed(&rt).selected, Some(1));
    assert_eq!(field_value(&rt, "binding"), "&kp N1");
    assert_eq!(ed(&rt).status, "Undone");
    assert_eq!(label(&rt, "status"), "Undone");
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    // (b) Undo restores an 8-layer file keeping layer 7; redo restores the
    // 1-layer candidate and clamps the layer to 0.
    let (_dir, path, original, mut rt) = open_temp("gaps-more-i3-b");
    let bindings = vec!["&kp A"; 76].join(" ");
    let candidate_text = format!(
        "/ {{\n    keymap {{\n        compatible = \"zmk,keymap\";\n        default_layer {{\n            bindings = < {bindings} >;\n        }};\n    }};\n}};\n"
    );
    let candidate = KeymapFile::parse(&candidate_text).expect("candidate parses");
    rt.update(|s, _| {
        let state = s.ed_mut();
        let before = state.keymap.source().to_owned();
        let preview = replace_preview(&state.keymap, &candidate);
        state
            .keymap
            .apply_replace(&preview)
            .expect("replace applies");
        let after = state.keymap.source().to_owned();
        state.history.record(&before, &after);
        state.layer = 7;
        state.selected = None;
    });
    frame(&mut rt);
    assert_eq!(ed(&rt).keymap.layers().len(), 1);
    assert_eq!(ed(&rt).layer, 7);
    assert_eq!(ed(&rt).history.undo_available(), 1);
    assert_eq!(ed(&rt).selected, None);

    click(&mut rt, "undo");
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(ed(&rt).keymap.layers().len(), 8);
    assert_eq!(ed(&rt).layer, 7);
    assert_eq!(ed(&rt).status, "Undone");

    click(&mut rt, "redo");
    assert_eq!(ed(&rt).keymap.source(), candidate_text);
    assert_eq!(ed(&rt).keymap.layers().len(), 1);
    assert_eq!(ed(&rt).layer, 0);
    let expected = with_disk("Redone");
    assert_eq!(ed(&rt).status, expected);
    assert_eq!(label(&rt, "status"), expected);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}

#[test]
#[allow(clippy::too_many_lines, clippy::permissions_set_readonly_false)]
fn i8_save_failure_dirty_suffix_and_no_selection_prefix() {
    // (a) A stale save with a committed edit reports the dirty suffix.
    let (_dir, path, original, mut rt) = open_temp("gaps-more-i8-a");
    let external = original.replacen("&kp EQUAL", "&kp ZZZZZ", 1);
    assert_ne!(external, original);
    std::fs::write(&path, &external).expect("external write");

    click(&mut rt, "key-0");
    type_text(&mut rt, "&kp Q");
    click(&mut rt, "save");
    let status = label(&rt, "status");
    assert!(status.starts_with("Base key 0: Save failed:"), "{status}");
    assert!(status.contains("changed on disk"), "{status}");
    // The save template adds ". The file was not written." and report adds
    // ". The file on disk is unchanged.", so the error's own period yields
    // "written.. The file" (same double period as GPUI's report).
    assert!(
        status.ends_with("The file was not written.. The file on disk is unchanged."),
        "{status}"
    );
    assert_eq!(
        status,
        "Base key 0: Save failed: the file changed on disk since it was loaded. The file was not written.. The file on disk is unchanged."
    );
    assert_eq!(ed(&rt).status, status);
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), external);

    // (b) Read-only save with no selection omits the key prefix and the
    // dirty suffix (source == disk).
    let (_dir, path, original, mut rt) = open_temp("gaps-more-i8-b");
    let mut perms = std::fs::metadata(&path).expect("metadata").permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&path, perms).expect("readonly");
    assert_eq!(ed(&rt).selected, None);
    assert_eq!(ed(&rt).keymap.source(), ed(&rt).disk);

    click(&mut rt, "save");
    let status = label(&rt, "status");
    assert!(status.starts_with("Save failed:"), "{status}");
    assert!(!status.contains("Base key 0:"), "{status}");
    assert!(status.ends_with("The file was not written."), "{status}");
    assert!(
        !status.contains("The file on disk is unchanged."),
        "{status}"
    );
    assert_eq!(ed(&rt).status, status);
    assert_eq!(ed(&rt).keymap.source(), original);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    let mut perms = std::fs::metadata(&path).expect("metadata").permissions();
    perms.set_readonly(false);
    std::fs::set_permissions(&path, perms).expect("writable");
}

#[test]
#[allow(clippy::too_many_lines)]
fn candidate_sibling_layout_is_ignored_and_never_adopted() {
    let dir = temp_dir("gaps-more-sibling");
    let path = dir.join("adv360.keymap");
    std::fs::write(&path, STOCK).expect("keymap");
    std::fs::write(dir.join("info.json"), INFO).expect("layout");
    let mut rt = runtime_for_path(&path);
    assert_eq!(ed(&rt).layout.len(), 76);

    // Candidate A: valid 76-key one-layer keymap beside an invalid info.json.
    // The candidate's sibling layout is never read; the open layout stays.
    let cand_a = dir.join("cand-a");
    std::fs::create_dir_all(&cand_a).expect("cand a");
    let bindings = vec!["&kp A"; 76].join(" ");
    let only_text = format!(
        "/ {{\n    keymap {{\n        compatible = \"zmk,keymap\";\n        only_layer {{\n            display-name = \"Only\";\n            bindings = < {bindings} >;\n        }};\n    }};\n}};\n"
    );
    let only_path = cand_a.join("only.keymap");
    std::fs::write(&only_path, &only_text).expect("only keymap");
    std::fs::write(cand_a.join("info.json"), "{}").expect("invalid sibling layout");

    replace_field(&mut rt, "replace-path", &only_path.to_string_lossy());
    click(&mut rt, "replace-from");
    assert_eq!(ed(&rt).status, "Replace preview");
    assert!(ed(&rt).replacement.is_some());
    assert!(visible(&rt, "replace-preview"));
    assert_eq!(ed(&rt).layout.len(), 76);

    click(&mut rt, "replace-apply");
    assert_eq!(ed(&rt).keymap.source(), only_text);
    assert_eq!(ed(&rt).keymap.layers().len(), 1);
    assert_eq!(ed(&rt).layout.len(), 76);
    assert!(visible(&rt, "key-0"));
    assert!(visible(&rt, "key-75"));
    assert_eq!(role(&rt, "key-75"), "button");
    assert_eq!(label(&rt, "key-75"), "Only key 75: A");
    let keycaps = rt
        .elements()
        .into_iter()
        .filter(|element| {
            !element.exiting
                && element.key.as_deref().is_some_and(|key| {
                    key.strip_prefix("key-")
                        .and_then(|index| index.parse::<usize>().ok())
                        .is_some()
                })
        })
        .count();
    assert_eq!(keycaps, 76);

    // Undo back to the stock bytes so source == disk again; the mismatch
    // status below then has no dirty suffix.
    click(&mut rt, "undo");
    assert_eq!(ed(&rt).keymap.source(), STOCK);
    assert_eq!(ed(&rt).layout.len(), 76);

    // Candidate B: 2-key keymap beside a valid 76-key info.json. The open
    // window layout (76) still rejects the candidate; its sibling is ignored.
    let cand_b = dir.join("cand-b");
    std::fs::create_dir_all(&cand_b).expect("cand b");
    let short_text = "/ {\n    keymap {\n        compatible = \"zmk,keymap\";\n        base {\n            display-name = \"Base\";\n            bindings = < &kp A &kp B >;\n        };\n    };\n};\n";
    let short_path = cand_b.join("short.keymap");
    std::fs::write(&short_path, short_text).expect("short keymap");
    std::fs::write(cand_b.join("info.json"), INFO).expect("76-key sibling layout");

    assert_eq!(focused_key(&rt).as_deref(), Some("replace-path"));
    replace_field(&mut rt, "replace-path", &short_path.to_string_lossy());
    click(&mut rt, "replace-from");
    assert_eq!(
        ed(&rt).status,
        "Replace: Base has 2 keys. The layout has 76 keys. The file was not written."
    );
    assert_eq!(label(&rt, "status"), ed(&rt).status);
    assert!(ed(&rt).replacement.is_none());
    assert!(!visible(&rt, "replace-preview"));
    assert_eq!(ed(&rt).layout.len(), 76);
    assert_eq!(ed(&rt).history.undo_available(), 0);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), STOCK);
}

#[test]
#[allow(clippy::too_many_lines)]
fn zoom_hit_testing_follows_drawn_rect() {
    let (_dir, _path, _original, mut rt) = open_temp("gaps-more-zoom");

    for _ in 0..3 {
        click(&mut rt, "zoom-in");
    }
    assert!((ed(&rt).scale - ZOOM_STEP.powi(3)).abs() < 1e-6);
    settle(&mut rt);

    click(&mut rt, "zoom-in");
    assert!((ed(&rt).scale - ZOOM_STEP.powi(4)).abs() < 1e-5);
    settle(&mut rt);

    click(&mut rt, "zoom-in");
    assert_eq!(ed(&rt).scale, ZOOM_MAX);
    settle(&mut rt);

    // One more click clamps at ZOOM_MAX.
    click(&mut rt, "zoom-in");
    assert_eq!(ed(&rt).scale, ZOOM_MAX);
    settle(&mut rt);

    let board = rect(&rt, "board");
    assert!(board[2] > 0.0 && board[3] > 0.0, "board rect {board:?}");
    let mut target = None;
    let mut seen = Vec::new();
    for index in 0..ed(&rt).layout.len() {
        let key = format!("key-{index}");
        let Some(element) = try_el(&rt, &key) else {
            continue;
        };
        let r = element.rect;
        let right = r[0] + r[2];
        let bottom = r[1] + r[3];
        let inside_board = r[0] >= board[0] - 0.5
            && r[1] >= board[1] - 0.5
            && right <= board[0] + board[2] + 0.5
            && bottom <= board[1] + board[3] + 0.5;
        let inside_window = r[0] >= 0.0 && r[1] >= 0.0 && right <= SIZE.0 && bottom <= SIZE.1;
        if inside_board && inside_window {
            target = Some(index);
            break;
        }
        if seen.len() < 3 {
            seen.push((index, r));
        }
    }
    let index = target.unwrap_or_else(|| {
        panic!("no fully visible key at zoom max; board {board:?}, sample {seen:?}")
    });
    click(&mut rt, &format!("key-{index}"));
    assert_eq!(ed(&rt).selected, Some(index));
    assert_eq!(ed(&rt).scale, ZOOM_MAX);

    for _ in 0..20 {
        click(&mut rt, "zoom-out");
    }
    assert_eq!(ed(&rt).scale, ZOOM_MIN);
    settle(&mut rt);

    let r75 = rect(&rt, "key-75");
    assert!(
        r75[0] >= 0.0 && r75[1] >= 0.0 && r75[0] + r75[2] <= SIZE.0 && r75[1] + r75[3] <= SIZE.1,
        "key-75 should be fully visible at zoom min: {r75:?}"
    );
    click(&mut rt, "key-75");
    assert_eq!(ed(&rt).selected, Some(75));
    assert_eq!(ed(&rt).scale, ZOOM_MIN);

    let inner = rect(&rt, "board-inner");
    let unit = ed(&rt).scale * UNIT;
    let key = &ed(&rt).layout.keys()[75];
    let (center_x, center_y) = ed(&rt).layout.key_center(75).expect("key center");
    let expected_width = key.w * unit - GAP;
    let expected_height = key.h * unit - GAP;
    let expected_left = inner[0] + PAD + center_x * unit - expected_width / 2.0;
    let expected_top = inner[1] + PAD + center_y * unit - expected_height / 2.0;
    let actual = rect(&rt, "key-75");
    assert!(
        (actual[0] - expected_left).abs() < 0.6,
        "key-75 left {} expected {expected_left}",
        actual[0]
    );
    assert!(
        (actual[1] - expected_top).abs() < 0.6,
        "key-75 top {} expected {expected_top}",
        actual[1]
    );
    assert!(
        (actual[2] - expected_width).abs() < 0.6,
        "key-75 width {} expected {expected_width}",
        actual[2]
    );
    assert!(
        (actual[3] - expected_height).abs() < 0.6,
        "key-75 height {} expected {expected_height}",
        actual[3]
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn field_rendered_text_matches_state() {
    let (_dir, _path, _original, mut rt) = open_temp("gaps-more-fields");

    click(&mut rt, "key-0");
    assert_eq!(el(&rt, "binding").text.as_deref(), Some("&kp EQUAL"));
    type_text(&mut rt, "&kp Q");
    assert_eq!(el(&rt, "binding").text.as_deref(), Some("&kp Q"));
    assert_eq!(field_value(&rt, "binding"), "&kp Q");

    click(&mut rt, "find-key");
    type_text(&mut rt, "q");
    assert_eq!(el(&rt, "find-key").text.as_deref(), Some("q"));

    click(&mut rt, "layer-name");
    assert_eq!(el(&rt, "layer-name").text.as_deref(), Some("Base"));

    click(&mut rt, "replace-path");
    type_text(&mut rt, "abc");
    assert_eq!(el(&rt, "replace-path").text.as_deref(), Some("abc"));

    let mut welcome = welcome_runtime();
    assert_eq!(focused_key(&welcome).as_deref(), Some("keymap-path"));
    type_text(&mut welcome, "abc");
    assert_eq!(el(&welcome, "keymap-path").text.as_deref(), Some("abc"));

    // Clicking key-1 commits the pending &kp Q to key 0 and selects key 1;
    // undo restores key 0 and refreshes the rendered Binding field for the
    // selected key.
    click(&mut rt, "key-1");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    assert_eq!(ed(&rt).selected, Some(1));
    click(&mut rt, "undo");
    let selected = ed(&rt).selected.expect("key 1 stays selected");
    let stored = ed(&rt)
        .keymap
        .binding(ed(&rt).layer, selected)
        .expect("selected key has a binding")
        .to_owned();
    assert_eq!(stored, "&kp N1");
    assert_eq!(ed(&rt).binding.text, stored);
    assert_eq!(el(&rt, "binding").text.as_deref(), Some(stored.as_str()));
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
}

#[test]
fn f9_clean_close_when_uncommitted_field_equals_stored_binding() {
    // (a) Surrounding whitespace only: differs_from_disk trims, so clean.
    let (_dir, path, original, mut rt) = open_temp("gaps-more-f9-spaces");
    click(&mut rt, "key-0");
    assert_eq!(el(&rt, "binding").text.as_deref(), Some("&kp EQUAL"));
    type_text(&mut rt, "  &kp EQUAL  ");
    assert_eq!(field_value(&rt, "binding"), "  &kp EQUAL  ");
    assert!(!ed(&rt).differs_from_disk());

    click(&mut rt, "close");
    assert!(!ed(&rt).close_prompt);
    assert!(!visible(&rt, "close-prompt"));
    assert_eq!(rt.shell_request, Some(Shell::Close));
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    // (b) Field typed to exactly the stored binding: clean close too.
    let (_dir, path, original, mut rt) = open_temp("gaps-more-f9-same");
    click(&mut rt, "key-0");
    type_text(&mut rt, "&kp EQUAL");
    assert_eq!(field_value(&rt, "binding"), "&kp EQUAL");
    assert!(!ed(&rt).differs_from_disk());

    click(&mut rt, "close");
    assert!(!ed(&rt).close_prompt);
    assert!(!visible(&rt, "close-prompt"));
    assert_eq!(rt.shell_request, Some(Shell::Close));
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}

#[test]
#[allow(clippy::too_many_lines)]
fn a3_root_stack_order() {
    let (_dir, path, original, mut rt) = open_temp("gaps-more-a3");
    assert!(ed(&rt).show_guide);
    assert!(visible(&rt, "guide"));
    assert_eq!(SIZE, (1240.0, 760.0));
    settle(&mut rt);

    let guide = rect(&rt, "guide");
    let toolbar = rect(&rt, "toolbar");
    let layer_actions = rect(&rt, "layer-actions");
    let quick_actions = rect(&rt, "quick-actions");
    let replace_actions = rect(&rt, "replace-actions");
    let board = rect(&rt, "board");
    let finder = rect(&rt, "finder");
    assert!(
        guide[1] <= toolbar[1],
        "guide {guide:?} toolbar {toolbar:?}"
    );
    assert!(
        toolbar[1] < layer_actions[1],
        "toolbar {toolbar:?} layer-actions {layer_actions:?}"
    );
    assert!(
        layer_actions[1] < quick_actions[1],
        "layer-actions {layer_actions:?} quick-actions {quick_actions:?}"
    );
    assert!(
        quick_actions[1] < replace_actions[1],
        "quick-actions {quick_actions:?} replace-actions {replace_actions:?}"
    );
    assert!(
        replace_actions[1] < board[1],
        "replace-actions {replace_actions:?} board {board:?}"
    );
    assert!(board[1] < finder[1], "board {board:?} finder {finder:?}");

    click(&mut rt, "quick-colemak");
    assert!(visible(&rt, "quick-preview"));
    settle(&mut rt);
    let quick_preview = rect(&rt, "quick-preview");
    let replace_actions = rect(&rt, "replace-actions");
    let board = rect(&rt, "board");
    let finder = rect(&rt, "finder");
    assert!(
        quick_preview[1] >= replace_actions[1] + replace_actions[3] - 0.5,
        "quick-preview {quick_preview:?} replace-actions {replace_actions:?}"
    );
    let quick_bottom = quick_preview[1] + quick_preview[3];
    assert!(
        quick_bottom <= board[1] + 0.5,
        "quick-preview bottom {quick_bottom} board {board:?}"
    );
    assert!(
        quick_preview[1] < board[1] && board[1] < finder[1],
        "quick-preview {quick_preview:?} board {board:?} finder {finder:?}"
    );

    click(&mut rt, "preview-cancel");
    assert!(!visible(&rt, "quick-preview"));

    // Dirty the keymap so Restore bundled stock offers a replacement preview.
    click(&mut rt, "key-0");
    type_text(&mut rt, "&kp Q");
    click(&mut rt, "key-1");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    assert!(ed(&rt).differs_from_disk());
    click(&mut rt, "replace-stock");
    assert!(visible(&rt, "replace-preview"));
    settle(&mut rt);
    let replace_preview = rect(&rt, "replace-preview");
    let board = rect(&rt, "board");
    assert!(
        replace_preview[1] < board[1],
        "replace-preview {replace_preview:?} board {board:?}"
    );

    // Closing while dirty opens the modal: its scrim covers the whole window
    // and the dialog sits inside the window bounds.
    click(&mut rt, "close");
    assert!(ed(&rt).close_prompt);
    assert!(visible(&rt, "close-prompt"));
    let scrim = rect(&rt, "close-scrim");
    assert_eq!(scrim, [0.0, 0.0, SIZE.0, SIZE.1], "close-scrim rect");
    let dialog = rect(&rt, "close-prompt");
    assert!(
        dialog[0] >= 0.0
            && dialog[1] >= 0.0
            && dialog[0] + dialog[2] <= SIZE.0
            && dialog[1] + dialog[3] <= SIZE.1,
        "close-prompt {dialog:?} inside window"
    );
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}
