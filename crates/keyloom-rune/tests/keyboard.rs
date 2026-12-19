//! S9: board-scoped keyboard shortcuts, focus choreography and field isolation.

mod support;

use rune::{Key, KeyEvent, Mods};
use support::*;

fn key_event(key: Key, mods: Mods) -> KeyEvent {
    KeyEvent { key, mods }
}

fn focus_board(rt: &mut rune::Runtime<keyloom_rune::state::Keyloom>) {
    rt.update(|_, tx| tx.focus("board", false));
    frame(rt);
    assert_eq!(focused_key(rt).as_deref(), Some("board"));
}

#[test]
fn initial_focus_on_editor_open_is_board() {
    let (_dir, _path, _original, rt) = open_temp("keyboard-initial-focus");
    assert_eq!(focused_key(&rt).as_deref(), Some("board"));
    assert_eq!(ed(&rt).selected, None);
}

#[test]
fn keyboard_moves_select_bindings_without_writing_or_focusing_binding() {
    let (_dir, path, original, mut rt) = open_temp("keyboard-moves");
    assert_eq!(focused_key(&rt).as_deref(), Some("board"));
    assert_eq!(ed(&rt).selected, None);

    press(&mut rt, Key::Right);
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(field_value(&rt, "binding"), "&kp EQUAL");
    assert_eq!(focused_key(&rt).as_deref(), Some("board"));
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    press(&mut rt, Key::Right);
    assert_eq!(ed(&rt).selected, Some(1));
    assert_eq!(field_value(&rt, "binding"), "&kp N1");
    assert_eq!(focused_key(&rt).as_deref(), Some("board"));
    assert_eq!(ed(&rt).keymap.binding(0, 1), Some("&kp N1"));
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    press(&mut rt, Key::Left);
    assert_eq!(ed(&rt).selected, Some(0));
    press(&mut rt, Key::Left);
    assert_eq!(ed(&rt).selected, Some(0), "Left clamps at the first key");
    assert_eq!(focused_key(&rt).as_deref(), Some("board"));

    // Moving with a modifier held is not a board shortcut.
    press_event(
        &mut rt,
        key_event(
            Key::Right,
            Mods {
                shift: true,
                ..Mods::default()
            },
        ),
    );
    assert_eq!(ed(&rt).selected, Some(0), "Shift+Right leaves selection");

    rt.update(|s, _| {
        let _ = s.ed_mut().select_layer(4);
    });
    frame(&mut rt);
    assert_eq!(ed(&rt).layer, 4);
    assert_eq!(focused_key(&rt).as_deref(), Some("board"));

    press(&mut rt, Key::Right);
    assert_eq!(ed(&rt).selected, None);
    assert_eq!(label(&rt, "status"), "No binding on this layer");
    assert_eq!(ed(&rt).selected, None);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}

#[test]
fn keyboard_move_commits_pending_binding_first() {
    let (_dir, path, original, mut rt) = open_temp("keyboard-commit-on-move");
    click(&mut rt, "key-0");
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(focused_key(&rt).as_deref(), Some("binding"));
    assert_eq!(field_value(&rt, "binding"), "&kp EQUAL");
    let len = field_value(&rt, "binding").len();
    assert_eq!(
        (ed(&rt).binding.anchor, ed(&rt).binding.focus),
        (0, len),
        "clicking a key selects the whole Binding value"
    );

    type_text(&mut rt, "&kp Q");
    assert_eq!(
        field_value(&rt, "binding"),
        "&kp Q",
        "typing replaced select-all"
    );
    assert_eq!(
        ed(&rt).keymap.binding(0, 0),
        Some("&kp EQUAL"),
        "typing does not commit"
    );

    focus_board(&mut rt);
    assert_eq!(
        ed(&rt).keymap.binding(0, 0),
        Some("&kp EQUAL"),
        "moving focus does not commit"
    );

    press(&mut rt, Key::Right);
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    assert_eq!(ed(&rt).selected, Some(1));
    assert_eq!(field_value(&rt, "binding"), "&kp N1");
    assert_eq!(label(&rt, "status"), with_disk("Edited"));
    assert_eq!(focused_key(&rt).as_deref(), Some("board"));
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}

#[test]
fn rejected_move_keeps_selection_and_refocuses_binding() {
    let (_dir, path, original, mut rt) = open_temp("keyboard-reject");
    click(&mut rt, "key-0");
    type_text(&mut rt, "nope;");
    assert_eq!(field_value(&rt, "binding"), "nope;");

    focus_board(&mut rt);
    press(&mut rt, Key::Right);
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(
        label(&rt, "status"),
        "Base key 0: a binding must be a behavior or a macro call, with no < > ; or newline. The file was not written."
    );
    assert_eq!(focused_key(&rt).as_deref(), Some("binding"));
    assert_eq!(field_value(&rt, "binding"), "nope;");
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    // Refocusing after a rejected commit does not select all: GPUI only calls
    // focus, so the caret stays where the user left it (end of "nope;"). The
    // field then consumes arrows: board selection and keymap stay put while
    // Right is a no-op at the end and Left steps back one byte.
    assert_eq!(
        (ed(&rt).binding.anchor, ed(&rt).binding.focus),
        (5, 5),
        "caret stays at the end of nope; after refocus"
    );
    press(&mut rt, Key::Right);
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(field_value(&rt, "binding"), "nope;");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(focused_key(&rt).as_deref(), Some("binding"));
    let after_right = (ed(&rt).binding.anchor, ed(&rt).binding.focus);
    assert_eq!(after_right, (5, 5), "Right is a no-op at the end");
    press(&mut rt, Key::Left);
    let after_left = (ed(&rt).binding.anchor, ed(&rt).binding.focus);
    assert_eq!(after_left, (4, 4), "Left moves the caret one byte back");
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(field_value(&rt, "binding"), "nope;");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}

#[test]
fn fields_keep_focus_caret_and_own_undo_from_board_shortcuts() {
    let (_dir, path, original, mut rt) = open_temp("keyboard-field-isolation");
    click(&mut rt, "key-0");
    assert_eq!(focused_key(&rt).as_deref(), Some("binding"));
    assert_eq!(field_value(&rt, "binding"), "&kp EQUAL");

    // Right/Left act on the field's selection/caret, never the board.
    let len = field_value(&rt, "binding").len();
    assert_eq!((ed(&rt).binding.anchor, ed(&rt).binding.focus), (0, len));
    press(&mut rt, Key::Right);
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(field_value(&rt, "binding"), "&kp EQUAL");
    assert_eq!(focused_key(&rt).as_deref(), Some("binding"));
    assert_eq!(
        (ed(&rt).binding.anchor, ed(&rt).binding.focus),
        (len, len),
        "Right collapses the select-all selection to the end"
    );
    press(&mut rt, Key::Left);
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(ed(&rt).binding.focus, len - 1, "Left steps the caret");
    assert_eq!(focused_key(&rt).as_deref(), Some("binding"));
    press(&mut rt, Key::Right);
    assert_eq!(ed(&rt).binding.focus, len, "Right steps the caret back");
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(field_value(&rt, "binding"), "&kp EQUAL");

    // Find field keeps its caret and its own undo.
    click(&mut rt, "find-key");
    type_text(&mut rt, "q");
    assert_eq!(field_value(&rt, "find-key"), "q");
    assert_eq!(label(&rt, "pick-0"), "Q");
    assert_eq!(focused_key(&rt).as_deref(), Some("find-key"));

    press(&mut rt, Key::Right);
    assert_eq!(field_value(&rt, "find-key"), "q");
    assert_eq!(
        ed(&rt).selected,
        Some(0),
        "Right did not move the board selection"
    );
    assert_eq!(focused_key(&rt).as_deref(), Some("find-key"));
    press(&mut rt, Key::Left);
    assert_eq!(field_value(&rt, "find-key"), "q");
    assert_eq!(ed(&rt).search.focus, 0, "Left steps the Find caret");
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(focused_key(&rt).as_deref(), Some("find-key"));
    press(&mut rt, Key::Right);
    assert_eq!(field_value(&rt, "find-key"), "q");
    assert_eq!(ed(&rt).search.focus, 1, "Right steps the Find caret back");

    let keymap_before = ed(&rt).keymap.source().to_owned();
    let status_before = ed(&rt).status.clone();
    press_event(&mut rt, command_event('z', false));
    assert_eq!(ed(&rt).keymap.source(), keymap_before);
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(ed(&rt).status, status_before, "board undo did not run");
    assert_eq!(focused_key(&rt).as_deref(), Some("find-key"));
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(
        field_value(&rt, "find-key"),
        "",
        "Ctrl-Z undid the field's own typing"
    );

    // Layer name field keeps the board selection and layer put.
    click(&mut rt, "layer-name");
    assert_eq!(focused_key(&rt).as_deref(), Some("layer-name"));
    assert_eq!(field_value(&rt, "layer-name"), "Base");
    press(&mut rt, Key::Right);
    assert_eq!(ed(&rt).layer, 0);
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(field_value(&rt, "layer-name"), "Base");
    assert_eq!(focused_key(&rt).as_deref(), Some("layer-name"));
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}

#[test]
#[allow(clippy::too_many_lines)]
fn board_undo_and_redo_chords_restore_bytes_without_writing() {
    let (_dir, path, original, mut rt) = open_temp("keyboard-undo-redo");
    // This test drives the non-macOS host shapes ({cmd, ctrl}); pin the platform
    // so it behaves the same on a macOS CI runner (which defaults to Mac).
    rt.set_key_platform(rune::KeyPlatform::Linux);
    click(&mut rt, "key-0");
    type_text(&mut rt, "&kp Q");
    focus_board(&mut rt);
    press(&mut rt, Key::Right);
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    assert_eq!(ed(&rt).selected, Some(1));
    assert_eq!(field_value(&rt, "binding"), "&kp N1");
    assert_eq!(label(&rt, "status"), with_disk("Edited"));
    assert_eq!(focused_key(&rt).as_deref(), Some("board"));
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    // Primary + Z undoes on the board; selection stays on key 1 and the
    // Binding field refreshes to that key's stored binding.
    press_event(&mut rt, linux_command_event('z', false));
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(label(&rt, "status"), "Undone");
    assert_eq!(ed(&rt).selected, Some(1));
    assert_eq!(field_value(&rt, "binding"), "&kp N1");
    assert_eq!(focused_key(&rt).as_deref(), Some("board"));
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    // Alt, logo and plain Z chords are not board history shortcuts.
    let status = label(&rt, "status");
    let redo = ed(&rt).history.redo_available();
    press_event(
        &mut rt,
        key_event(
            Key::Command('z'),
            Mods {
                cmd: true,
                alt: true,
                ..Mods::default()
            },
        ),
    );
    press_event(
        &mut rt,
        key_event(
            Key::Command('z'),
            Mods {
                cmd: true,
                logo: true,
                ..Mods::default()
            },
        ),
    );
    press_event(
        &mut rt,
        key_event(
            Key::Text("z".into()),
            Mods {
                cmd: true,
                alt: true,
                ..Mods::default()
            },
        ),
    );
    press_event(&mut rt, key_event(Key::Text("z".into()), Mods::default()));
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(label(&rt, "status"), status);
    assert_eq!(ed(&rt).selected, Some(1));
    assert_eq!(ed(&rt).history.redo_available(), redo);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    // Primary + Shift + Z redoes.
    press_event(&mut rt, linux_command_event('z', true));
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    assert_eq!(label(&rt, "status"), with_disk("Redone"));
    assert_eq!(ed(&rt).selected, Some(1));
    assert_eq!(field_value(&rt, "binding"), "&kp N1");
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    // Text("z") with the primary modifier also undoes on the board.
    press_event(
        &mut rt,
        key_event(
            Key::Text("z".into()),
            Mods {
                cmd: true,
                ..Mods::default()
            },
        ),
    );
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(label(&rt, "status"), "Undone");
    assert_eq!(ed(&rt).selected, Some(1));

    // Linux host Ctrl shape: Command('z') with cmd and ctrl both set.
    press_event(
        &mut rt,
        key_event(
            Key::Command('z'),
            Mods {
                cmd: true,
                ctrl: true,
                shift: true,
                ..Mods::default()
            },
        ),
    );
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    assert_eq!(label(&rt, "status"), with_disk("Redone"));
    press_event(
        &mut rt,
        key_event(
            Key::Command('z'),
            Mods {
                cmd: true,
                ctrl: true,
                ..Mods::default()
            },
        ),
    );
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(label(&rt, "status"), "Undone");
    assert_eq!(ed(&rt).selected, Some(1));
    assert_eq!(field_value(&rt, "binding"), "&kp N1");
    assert_eq!(focused_key(&rt).as_deref(), Some("board"));
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}

#[test]
fn field_undo_is_separate_and_binding_keeps_focus_through_buttons() {
    let (_dir, path, original, mut rt) = open_temp("keyboard-field-undo");
    click(&mut rt, "key-0");
    type_text(&mut rt, "&kp Q");
    assert_eq!(field_value(&rt, "binding"), "&kp Q");
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(focused_key(&rt).as_deref(), Some("binding"));

    // The Undo toolbar button keeps Binding focused, and the board history is
    // still empty because typing has not been committed.
    click(&mut rt, "undo");
    assert_eq!(label(&rt, "status"), "Nothing to undo");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(field_value(&rt, "binding"), "&kp Q");
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(focused_key(&rt).as_deref(), Some("binding"));

    // Ctrl-Z in the focused field undoes the field's own typing, not the board.
    press_event(&mut rt, command_event('z', false));
    assert_eq!(field_value(&rt, "binding"), "&kp EQUAL");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(focused_key(&rt).as_deref(), Some("binding"));

    // Redo the field's typing so the next key click commits "&kp Q".
    press_event(&mut rt, command_event('z', true));
    assert_eq!(field_value(&rt, "binding"), "&kp Q");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));

    click(&mut rt, "key-1");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    assert_eq!(ed(&rt).selected, Some(1));
    assert_eq!(field_value(&rt, "binding"), "&kp N1");
    assert_eq!(focused_key(&rt).as_deref(), Some("binding"));
    assert_eq!(label(&rt, "status"), with_disk("Edited"));

    click(&mut rt, "undo");
    assert_eq!(label(&rt, "status"), "Undone");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(ed(&rt).selected, Some(1));
    assert_eq!(field_value(&rt, "binding"), "&kp N1");
    assert_eq!(focused_key(&rt).as_deref(), Some("binding"));
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}

#[test]
fn click_selects_all_and_keyboard_move_leaves_focus_on_board() {
    let (_dir, _path, _original, mut rt) = open_temp("keyboard-click-select-all");
    click(&mut rt, "key-15");
    assert_eq!(focused_key(&rt).as_deref(), Some("binding"));
    assert_eq!(field_value(&rt, "binding"), "&kp Q");
    let len = field_value(&rt, "binding").len();
    assert_eq!(
        (ed(&rt).binding.anchor, ed(&rt).binding.focus),
        (0, len),
        "click selects all of Binding"
    );
    assert_eq!(ed(&rt).binding.range(), (0, len));

    type_text(&mut rt, "&kp W");
    assert_eq!(field_value(&rt, "binding"), "&kp W");
    assert_eq!(ed(&rt).keymap.binding(0, 15), Some("&kp Q"));

    focus_board(&mut rt);
    press(&mut rt, Key::Right);
    assert_eq!(ed(&rt).keymap.binding(0, 15), Some("&kp W"));
    assert_eq!(ed(&rt).selected, Some(16));
    assert_eq!(focused_key(&rt).as_deref(), Some("board"));
}

#[test]
fn pick_and_undo_buttons_keep_binding_focused() {
    let (_dir, _path, _original, mut rt) = open_temp("keyboard-pick-focus");
    click(&mut rt, "key-0");
    assert_eq!(focused_key(&rt).as_deref(), Some("binding"));

    click(&mut rt, "find-key");
    type_text(&mut rt, "q");
    assert_eq!(label(&rt, "pick-0"), "Q");

    click(&mut rt, "key-0");
    assert_eq!(focused_key(&rt).as_deref(), Some("binding"));
    assert_eq!(field_value(&rt, "binding"), "&kp EQUAL");
    assert_eq!(field_value(&rt, "find-key"), "q");
    assert_eq!(label(&rt, "pick-0"), "Q");

    click(&mut rt, "pick-0");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Q"));
    assert_eq!(field_value(&rt, "binding"), "&kp Q");
    assert_eq!(focused_key(&rt).as_deref(), Some("binding"));

    click(&mut rt, "undo");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(field_value(&rt, "binding"), "&kp EQUAL");
    assert_eq!(focused_key(&rt).as_deref(), Some("binding"));
}

#[test]
fn tab_reaches_controls_and_skips_keycaps_and_layer_tabs() {
    let (_dir, _path, _original, mut rt) = open_temp("keyboard-tab-order");
    assert_eq!(focused_key(&rt).as_deref(), Some("board"));

    let mut visited: Vec<String> = vec!["board".to_owned()];
    let mut within_40: Vec<String> = vec!["board".to_owned()];
    for step in 0..120 {
        press(&mut rt, Key::Tab);
        let key = focused_key(&rt).expect("Tab keeps focus on a keyed element");
        if step < 40 {
            within_40.push(key.clone());
        }
        visited.push(key);
    }

    for key in &visited {
        if let Some(rest) = key.strip_prefix("key-") {
            assert!(
                rest.parse::<usize>().is_err(),
                "keycap {key} must not be a Tab stop"
            );
        }
        if let Some(rest) = key.strip_prefix("layer-") {
            assert!(
                rest.parse::<usize>().is_err(),
                "layer tab {key} must not be a Tab stop"
            );
        }
    }

    for required in [
        "board",
        "find-key",
        "binding",
        "layer-name",
        "replace-path",
        "save",
        "undo",
        "redo",
        "zoom-in",
        "zoom-out",
        "close",
    ] {
        assert!(
            visited.iter().any(|key| key == required),
            "Tab never reached {required}; visited {visited:?}"
        );
    }
    for early in ["board", "find-key", "binding"] {
        assert!(
            within_40.iter().any(|key| key == early),
            "{early} not reached within 40 tabs: {within_40:?}"
        );
    }
    assert!(
        visited.iter().any(|key| key == "guide-dismiss"),
        "fresh temp stock shows the guide and its Dismiss is reachable"
    );
}

#[test]
fn board_has_no_app_clipboard_commands_and_paste_edits_only_the_field() {
    let (_dir, _path, _original, mut rt) = open_temp("keyboard-clipboard");
    assert_eq!(focused_key(&rt).as_deref(), Some("board"));
    assert_eq!(field_value(&rt, "binding"), "");

    // Copy/cut chords on the board make no copy request.
    press_event(&mut rt, command_event('c', false));
    assert!(
        rt.take_copy_request().is_none(),
        "board copy chord must not request a clipboard write"
    );
    press_event(&mut rt, command_event('x', false));
    assert!(
        rt.take_copy_request().is_none(),
        "board cut chord must not request a clipboard write"
    );

    // Paste on the board, even with a key selected, changes nothing.
    rt.update(|s, _| {
        let _ = s.ed_mut().select_key(0);
    });
    frame(&mut rt);
    focus_board(&mut rt);
    assert_eq!(field_value(&rt, "binding"), "&kp EQUAL");
    rt.paste("&kp Z");
    frame(&mut rt);
    assert_eq!(field_value(&rt, "binding"), "&kp EQUAL");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));

    // With Binding focused and select-all, paste replaces the selection in the
    // field only; the keymap changes when the field is committed.
    click(&mut rt, "key-0");
    assert_eq!(focused_key(&rt).as_deref(), Some("binding"));
    let len = field_value(&rt, "binding").len();
    assert_eq!((ed(&rt).binding.anchor, ed(&rt).binding.focus), (0, len));
    rt.paste("&kp Z");
    frame(&mut rt);
    assert_eq!(field_value(&rt, "binding"), "&kp Z");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));

    focus_board(&mut rt);
    press(&mut rt, Key::Right);
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp Z"));
    assert_eq!(ed(&rt).selected, Some(1));
}

#[test]
fn blur_stops_board_shortcuts() {
    let (_dir, _path, _original, mut rt) = open_temp("keyboard-blur");
    press(&mut rt, Key::Right);
    assert_eq!(ed(&rt).selected, Some(0));
    let status = label(&rt, "status");

    rt.update(|_, tx| tx.blur());
    frame(&mut rt);
    assert_eq!(focused_key(&rt), None);
    press(&mut rt, Key::Right);
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(label(&rt, "status"), status);

    press_event(&mut rt, command_event('z', false));
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(label(&rt, "status"), status);
}

#[test]
fn macos_cmd_logo_chords_undo_and_redo_but_mac_ctrl_z_does_not() {
    let (dir, path, original, mut rt) = open_temp("kbd-mac");
    rt.set_key_platform(rune::KeyPlatform::Mac);
    rt.update(|s, _| {
        let _ = s.ed_mut().select_key(0);
        s.ed_mut().apply_binding("&kp Q");
    });
    frame(&mut rt);
    assert_eq!(rt.state.ed().keymap.binding(0, 0), Some("&kp Q"));
    // Simulated macOS platform + native macOS host shape {cmd, logo}: undo works.
    press_event(&mut rt, mac_command_event('z', false));
    assert_eq!(rt.state.ed().keymap.binding(0, 0), Some("&kp EQUAL"));
    // The undo returns the bytes to the loaded bytes == disk, so no suffix.
    assert_eq!(rt.state.ed().status, "Undone");
    press_event(&mut rt, mac_command_event('z', true));
    assert_eq!(rt.state.ed().keymap.binding(0, 0), Some("&kp Q"));
    assert_eq!(rt.state.ed().status, with_disk("Redone"));
    // Physical Control-Z is not Cmd-Z on macOS: rejected, nothing changes.
    press_event(
        &mut rt,
        rune::KeyEvent {
            key: rune::Key::Command('z'),
            mods: rune::Mods {
                ctrl: true,
                ..rune::Mods::default()
            },
        },
    );
    assert_eq!(rt.state.ed().keymap.binding(0, 0), Some("&kp Q"));
    assert_eq!(rt.state.ed().status, with_disk("Redone"));
    // Back on Linux, a {cmd, ctrl, logo} chord is an app chord, not undo.
    rt.set_key_platform(rune::KeyPlatform::Linux);
    rt.update(|_, tx| {
        tx.focus("board", false);
    });
    frame(&mut rt);
    press_event(
        &mut rt,
        rune::KeyEvent {
            key: rune::Key::Command('z'),
            mods: rune::Mods {
                cmd: true,
                ctrl: true,
                logo: true,
                ..rune::Mods::default()
            },
        },
    );
    assert_eq!(rt.state.ed().keymap.binding(0, 0), Some("&kp Q"));
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
    let _ = std::fs::remove_dir_all(&dir);
}
