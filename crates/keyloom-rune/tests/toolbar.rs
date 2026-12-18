//! S4a: toolbar labels/roles, layer tabs, undo/redo, save, zoom, close and
//! status reporting.

mod support;

use keyloom_rune::state::{ZOOM_MAX, ZOOM_MIN};
use rune::Shell;
use support::*;

#[test]
fn toolbar_shows_labels_roles_file_name_status_and_layer_tabs() {
    let (_dir, _path, _original, rt) = open_temp("toolbar-labels");
    for (key, label_text) in [
        ("undo", "Undo"),
        ("redo", "Redo"),
        ("save", "Save"),
        ("zoom-in", "Zoom in"),
        ("zoom-out", "Zoom out"),
        ("close", "Close"),
    ] {
        assert_eq!(role(&rt, key), "button", "{key}");
        assert_eq!(label(&rt, key), label_text, "{key}");
    }
    assert_eq!(role(&rt, "status"), "status");
    assert_eq!(label(&rt, "status"), "Open");
    assert_eq!(
        el(&rt, "file-name").text.as_deref(),
        Some("adv360.keymap"),
        "file-name text"
    );

    let expected: Vec<String> = ed(&rt)
        .keymap
        .layers()
        .iter()
        .map(|item| {
            item.display_name()
                .unwrap_or_else(|| item.name())
                .to_owned()
        })
        .collect();
    assert_eq!(expected.len(), 8);
    assert_eq!(expected[0], "Base");
    assert_eq!(expected[4], "Red");
    for (index, name) in expected.iter().enumerate() {
        let key = format!("layer-{index}");
        assert_eq!(label(&rt, &key), *name, "{key}");
    }
}

#[test]
fn clicking_layer_tabs_switches_layer_and_clears_selection() {
    let (_dir, _path, _original, mut rt) = open_temp("toolbar-layer-click");
    let names: Vec<String> = ed(&rt)
        .keymap
        .layers()
        .iter()
        .map(|item| {
            item.display_name()
                .unwrap_or_else(|| item.name())
                .to_owned()
        })
        .collect();

    click(&mut rt, "layer-2");
    assert_eq!(rt.state.ed().layer, 2);
    assert_eq!(rt.state.ed().selected, None);
    assert_eq!(rt.state.ed().layer_name.text, names[2]);

    click(&mut rt, "layer-4");
    assert_eq!(rt.state.ed().layer, 4);
    assert_eq!(rt.state.ed().selected, None);
    assert_eq!(rt.state.ed().layer_name.text, names[4]);
}

#[test]
fn clicking_layer_tab_with_rejected_pending_binding_keeps_layer_and_selection() {
    let (_dir, _path, _original, mut rt) = open_temp("toolbar-layer-reject");
    rt.update(|s, _| {
        let _ = s.ed_mut().select_key(0);
        s.ed_mut().binding.replace_text("nope;");
    });
    frame(&mut rt);

    click(&mut rt, "layer-1");
    let state = ed(&rt);
    assert_eq!(state.layer, 0);
    assert_eq!(state.selected, Some(0));
    assert_eq!(state.binding.text, "nope;");
    let status = label(&rt, "status");
    assert!(
        status.starts_with("Base key 0: a binding must be a behavior or a macro call"),
        "status {status:?}"
    );
    assert!(
        status.ends_with("The file was not written."),
        "status {status:?}"
    );
}

#[test]
fn undo_and_redo_buttons_report_and_restore_bytes() {
    let (_dir, _path, _original, mut rt) = open_temp("toolbar-undo-redo");
    click(&mut rt, "undo");
    assert_eq!(label(&rt, "status"), "Nothing to undo");
    click(&mut rt, "redo");
    assert_eq!(label(&rt, "status"), "Nothing to redo");

    rt.update(|s, _| {
        let _ = s.ed_mut().select_key(0);
        s.ed_mut().apply_binding("&kp Q");
    });
    frame(&mut rt);
    assert_eq!(rt.state.ed().keymap.binding(0, 0), Some("&kp Q"));
    assert_eq!(rt.state.ed().binding.text, "&kp Q");

    click(&mut rt, "undo");
    // Undo restores the bytes last loaded, so the window matches disk again.
    assert_eq!(label(&rt, "status"), "Undone");
    assert_eq!(rt.state.ed().keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(rt.state.ed().binding.text, "&kp EQUAL");

    click(&mut rt, "redo");
    assert_eq!(label(&rt, "status"), with_disk("Redone"));
    assert_eq!(rt.state.ed().keymap.binding(0, 0), Some("&kp Q"));
    assert_eq!(rt.state.ed().binding.text, "&kp Q");
}

#[test]
fn save_button_writes_and_undo_after_save_leaves_disk_alone() {
    let (_dir, path, original, mut rt) = open_temp("toolbar-save");
    rt.update(|s, _| {
        let _ = s.ed_mut().select_key(0);
        s.ed_mut().apply_binding("&kp Q");
    });
    frame(&mut rt);

    click(&mut rt, "save");
    assert_eq!(label(&rt, "status"), "Saved");
    let saved = std::fs::read_to_string(&path).expect("saved keymap");
    assert_binding_splice(&original, &saved, "EQUAL", "Q");
    assert_eq!(ed(&rt).disk, ed(&rt).keymap.source());

    click(&mut rt, "undo");
    assert_eq!(label(&rt, "status"), with_disk("Undone"));
    assert_eq!(rt.state.ed().keymap.binding(0, 0), Some("&kp EQUAL"));
    let still_saved = std::fs::read_to_string(&path).expect("saved keymap");
    assert_eq!(still_saved, saved);
    assert_ne!(still_saved, original);

    click(&mut rt, "save");
    assert_eq!(label(&rt, "status"), "Saved");
    let back = std::fs::read_to_string(&path).expect("saved keymap");
    assert_eq!(back, original);
}

#[test]
fn zoom_buttons_scale_keycaps_and_clamp() {
    let (_dir, _path, _original, mut rt) = open_temp("toolbar-zoom");
    let base = rect(&rt, "key-0");

    click(&mut rt, "zoom-in");
    let zoomed = rect(&rt, "key-0");
    assert!(zoomed[2] > base[2], "width {:?} vs {:?}", zoomed, base);
    assert!(zoomed[3] > base[3], "height {:?} vs {:?}", zoomed, base);

    let mut previous = zoomed;
    for _ in 0..6 {
        click(&mut rt, "zoom-in");
        let current = rect(&rt, "key-0");
        assert!(current[2] >= previous[2], "width grew backwards");
        assert!(current[3] >= previous[3], "height grew backwards");
        previous = current;
    }
    assert_eq!(rt.state.ed().scale, ZOOM_MAX);
    click(&mut rt, "zoom-in");
    assert_eq!(rt.state.ed().scale, ZOOM_MAX);
    assert_eq!(rect(&rt, "key-0"), previous);
    let widest = previous;

    click(&mut rt, "zoom-out");
    let narrower = rect(&rt, "key-0");
    assert!(narrower[2] < widest[2], "zoom out should narrow");
    assert!(narrower[3] < widest[3], "zoom out should shorten");

    let mut previous = narrower;
    for _ in 0..10 {
        click(&mut rt, "zoom-out");
        let current = rect(&rt, "key-0");
        assert!(current[2] <= previous[2], "width shrank backwards");
        assert!(current[3] <= previous[3], "height shrank backwards");
        previous = current;
    }
    assert_eq!(rt.state.ed().scale, ZOOM_MIN);
    click(&mut rt, "zoom-out");
    assert_eq!(rt.state.ed().scale, ZOOM_MIN);
    assert_eq!(rect(&rt, "key-0"), previous);
    let narrowest = previous;

    assert!(narrowest[2] < widest[2]);
    assert!(narrowest[3] < widest[3]);
    assert!(
        rect(&rt, "key-75")[0] > rect(&rt, "key-0")[0],
        "key-75 sits right of key-0"
    );
    assert!((ZOOM_MIN..=ZOOM_MAX).contains(&rt.state.ed().scale));
}

#[test]
fn close_button_closes_clean_window_without_touching_file() {
    let (_dir, path, original, mut rt) = open_temp("toolbar-close-clean");
    let before = std::fs::read_to_string(&path).expect("keymap");
    click(&mut rt, "close");
    assert!(!rt.state.ed().close_prompt);
    assert!(!rt.window_closed());
    assert_eq!(rt.shell_request, Some(Shell::Close));
    let after = std::fs::read_to_string(&path).expect("keymap");
    assert_eq!(after, original);
    assert_eq!(after, before);
}

#[test]
fn close_button_on_dirty_window_opens_prompt_and_leaves_file_alone() {
    let (_dir, path, original, mut rt) = open_temp("toolbar-close-dirty");
    rt.update(|s, _| {
        let _ = s.ed_mut().select_key(0);
        s.ed_mut().apply_binding("&kp Q");
    });
    frame(&mut rt);
    click(&mut rt, "close");
    assert!(rt.state.ed().close_prompt);
    assert_eq!(rt.shell_request, None);
    assert!(!rt.window_closed());
    let after = std::fs::read_to_string(&path).expect("keymap");
    assert_eq!(after, original);
}

#[test]
fn status_shows_dirty_suffix_until_saved() {
    let (_dir, _path, _original, mut rt) = open_temp("toolbar-status-dirty");
    rt.update(|s, _| {
        let _ = s.ed_mut().select_key(0);
        s.ed_mut().apply_binding("&kp Q");
    });
    frame(&mut rt);
    let dirty = label(&rt, "status");
    assert!(
        dirty.contains(". The file on disk is unchanged."),
        "status {dirty:?}"
    );
    click(&mut rt, "save");
    assert_eq!(label(&rt, "status"), "Saved");
}
