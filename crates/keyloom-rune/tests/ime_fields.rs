//! IME composition, placeholders/widths and five-field edit behavior
//! (PARITY J1/J11/D1/D2/D7/J5 negative).

mod support;

use keyloom_keymap::{describe_binding, search_actions};
use keyloom_rune::state::{EditorState, Keyloom};
use rune::rune_json::Value;
use rune::{Ime, Key, Runtime, TextEdit};
use support::*;

/// Find a keyed node anywhere in the accessibility JSON tree.
fn a11y_find<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    if node.get("key").and_then(Value::as_str) == Some(key) {
        return Some(node);
    }
    node.get("children")
        .and_then(Value::as_array)
        .and_then(|children| children.iter().find_map(|child| a11y_find(child, key)))
}

fn pick_labels(rt: &Runtime<Keyloom>) -> Vec<String> {
    let mut picks: Vec<(usize, String)> = rt
        .elements()
        .into_iter()
        .filter(|element| !element.exiting)
        .filter_map(|element| {
            let key = element.key?;
            let index = key.strip_prefix("pick-")?.parse::<usize>().ok()?;
            Some((index, element.accessible_name.or(element.label)?))
        })
        .collect();
    picks.sort_by_key(|(index, _)| *index);
    picks.into_iter().map(|(_, title)| title).collect()
}

fn oracle_labels(query: &str) -> Vec<String> {
    search_actions(query)
        .into_iter()
        .map(|action| action.title.clone())
        .collect()
}

fn field_edit<'a>(rt: &'a Runtime<Keyloom>, key: &str) -> &'a TextEdit {
    match key {
        "keymap-path" => &rt.state.welcome.path,
        "find-key" => &rt.state.ed().search,
        "binding" => &rt.state.ed().binding,
        "layer-name" => &rt.state.ed().layer_name,
        "replace-path" => &rt.state.ed().replace_path,
        other => panic!("unknown field {other}"),
    }
}

fn check_field(
    rt: &Runtime<Keyloom>,
    key: &str,
    placeholder: &str,
    expected_name: &str,
    expected_width: f32,
) {
    assert_eq!(role(rt, key), "textbox", "{key} element role");
    assert_eq!(name(rt, key).as_deref(), Some(expected_name), "{key} name");
    let width = rect(rt, key)[2];
    assert!(
        (width - expected_width).abs() <= 1.0,
        "{key} width {width} not within 1.0 of {expected_width}"
    );

    let tree = rt.accessibility_json();
    let node = a11y_find(&tree, key).unwrap_or_else(|| panic!("{key} in a11y tree"));
    assert_eq!(node["role"], "text-input", "{key} a11y role");
    assert_eq!(node["name"], expected_name, "{key} a11y name");
    assert_eq!(node["placeholder"], placeholder, "{key} a11y placeholder");
    assert_eq!(
        node["value"],
        field_value(rt, key),
        "{key} a11y value matches state"
    );
}

#[test]
fn five_text_inputs_placeholders_widths_and_roles() {
    let rt = welcome_runtime();
    check_field(
        &rt,
        "keymap-path",
        "Path to a .keymap file",
        "Keymap path",
        520.0,
    );
    drop(rt);

    let (dir, _path, _original, rt) = open_temp("ime-fields-five");
    check_field(
        &rt,
        "find-key",
        "backspace, equals, layer",
        "Search keys",
        280.0,
    );
    check_field(&rt, "binding", "Binding", "Binding", 360.0);
    check_field(&rt, "layer-name", "Layer name", "Layer name", 160.0);
    check_field(
        &rt,
        "replace-path",
        "Path to a .keymap file",
        "Replace from path",
        360.0,
    );
    drop(rt);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ime_preedit_search_updates_picks_live_then_commits() {
    let (dir, _path, _original, mut rt) = open_temp("ime-fields-search");
    click(&mut rt, "find-key");
    assert_eq!(focused_key(&rt).as_deref(), Some("find-key"));

    rt.ime(Ime::Preedit("equals".into(), Some((6, 6)), Vec::new()));
    frame(&mut rt);
    assert!(ed(&rt).search.is_composing());
    assert_eq!(ed(&rt).search.text, "", "preedit is not committed");
    assert_eq!(
        ed(&rt).search.preedit(),
        Some(("equals", Some((6, 6)))),
        "preedit is exposed separately"
    );
    assert_eq!(ed(&rt).search.display().0, "equals");
    assert_eq!(label(&rt, "pick-0"), search_actions("equals")[0].title);
    assert_eq!(pick_labels(&rt), oracle_labels("equals"));

    rt.ime(Ime::Preedit("battery".into(), Some((7, 7)), Vec::new()));
    frame(&mut rt);
    assert_eq!(ed(&rt).search.text, "");
    assert_eq!(ed(&rt).search.display().0, "battery");
    assert_eq!(label(&rt, "pick-0"), search_actions("battery")[0].title);
    assert_eq!(pick_labels(&rt), oracle_labels("battery"));

    rt.ime(Ime::Commit("battery".into()));
    frame(&mut rt);
    assert_eq!(ed(&rt).search.text, "battery");
    assert!(!ed(&rt).search.is_composing());
    assert!(ed(&rt).search.preedit().is_none());
    assert_eq!(label(&rt, "pick-0"), search_actions("battery")[0].title);
    assert_eq!(pick_labels(&rt), oracle_labels("battery"));

    // Preedit inserts at the collapsed caret after "battery": live query is
    // "batteryzzzz", which has no matches (as does "zzzz").
    rt.ime(Ime::Preedit("zzzz".into(), Some((4, 4)), Vec::new()));
    frame(&mut rt);
    assert!(ed(&rt).search.is_composing());
    assert_eq!(ed(&rt).search.text, "battery", "committed text unchanged");
    assert_eq!(ed(&rt).search.display().0, "batteryzzzz");
    assert_eq!(search_actions("zzzz").len(), 0);
    assert_eq!(search_actions("batteryzzzz").len(), 0);
    assert_eq!(pick_labels(&rt).len(), 0);
    assert!(!visible(&rt, "pick-0"));

    // Rune-specific mechanic (IME-compare §2.5, rune-runtime input/keys.rs):
    // Escape mid-composition belongs to the input method and is swallowed by
    // the field/runtime; it does not cancel or blur on its own.
    press(&mut rt, Key::Escape);
    assert_eq!(focused_key(&rt).as_deref(), Some("find-key"));
    assert!(ed(&rt).search.is_composing());
    assert_eq!(ed(&rt).search.text, "battery");
    assert_eq!(pick_labels(&rt).len(), 0);

    // The platform IME's cancel on Escape is an empty preedit.
    rt.ime(Ime::Preedit(String::new(), None, Vec::new()));
    frame(&mut rt);
    assert!(!ed(&rt).search.is_composing());
    assert!(ed(&rt).search.preedit().is_none());
    assert_eq!(ed(&rt).search.text, "battery");
    assert_eq!(pick_labels(&rt), oracle_labels("battery"));
    assert_eq!(focused_key(&rt).as_deref(), Some("find-key"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ime_preedit_binding_note_and_commit() {
    let (dir, path, original, mut rt) = open_temp("ime-fields-binding");
    click(&mut rt, "key-0");
    assert_eq!(focused_key(&rt).as_deref(), Some("binding"));
    assert_eq!(ed(&rt).binding.text, "&kp EQUAL");
    assert_eq!((ed(&rt).binding.anchor, ed(&rt).binding.focus), (0, 9));

    let ls_q = describe_binding("&kp LS(Q)").expect("LS(Q) is described");
    assert_eq!(ls_q.title, "Left shift+Q");

    rt.ime(Ime::Preedit("&kp LS(Q)".into(), Some((9, 9)), Vec::new()));
    frame(&mut rt);
    assert_eq!(ed(&rt).binding.text, "&kp EQUAL", "nothing committed");
    assert!(ed(&rt).binding.is_composing());
    assert_eq!(
        ed(&rt).binding.preedit().map(|(text, _)| text),
        Some("&kp LS(Q)")
    );
    assert_eq!(label(&rt, "binding-name"), "Left shift+Q");
    assert_eq!(label(&rt, "binding-detail"), ls_q.detail);
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));

    rt.ime(Ime::Commit("&kp LS(Q)".into()));
    frame(&mut rt);
    assert_eq!(ed(&rt).binding.text, "&kp LS(Q)");
    assert!(!ed(&rt).binding.is_composing());
    assert!(ed(&rt).binding.preedit().is_none());
    assert_eq!(label(&rt, "binding-name"), "Left shift+Q");
    assert_eq!(label(&rt, "binding-detail"), ls_q.detail);
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));

    click(&mut rt, "key-1");
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp LS(Q)"));
    assert_eq!(ed(&rt).keymap.binding(0, 1), Some("&kp N1"));
    assert_eq!(ed(&rt).selected, Some(1));
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ime_preedit_replaces_selection() {
    let (dir, _path, _original, mut rt) = open_temp("ime-fields-selection");
    click(&mut rt, "find-key");
    type_text(&mut rt, "abc");
    assert_eq!(ed(&rt).search.text, "abc");
    press_event(&mut rt, command_event('a', false));
    assert_eq!(ed(&rt).search.range(), (0, 3));

    rt.ime(Ime::Preedit("q".into(), Some((1, 1)), Vec::new()));
    frame(&mut rt);
    assert_eq!(ed(&rt).search.text, "abc", "text is still committed abc");
    assert!(ed(&rt).search.is_composing());
    assert_eq!(
        ed(&rt).search.display().0,
        "q",
        "display splices over selection"
    );
    assert_eq!(label(&rt, "pick-0"), "Q");
    assert_eq!(pick_labels(&rt), oracle_labels("q"));

    rt.ime(Ime::Commit("q".into()));
    frame(&mut rt);
    assert_eq!(ed(&rt).search.text, "q");
    assert!(!ed(&rt).search.is_composing());
    assert_eq!(label(&rt, "pick-0"), "Q");

    type_text(&mut rt, "u");
    assert_eq!(ed(&rt).search.text, "qu");
    assert_eq!(pick_labels(&rt), oracle_labels("qu"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ime_preedit_welcome_path_enter_waits_for_commit() {
    let mut rt = welcome_runtime();
    click(&mut rt, "keymap-path");
    assert_eq!(focused_key(&rt).as_deref(), Some("keymap-path"));

    rt.ime(Ime::Preedit(
        "missing.keymap".into(),
        Some((14, 14)),
        Vec::new(),
    ));
    frame(&mut rt);
    assert_eq!(
        EditorState::live_text(&rt.state.welcome.path),
        "missing.keymap"
    );
    assert_eq!(rt.state.welcome.path.text, "", "preedit not committed");
    assert!(rt.state.welcome.path.is_composing());

    // Return mid-composition belongs to the input method: no submit.
    press(&mut rt, Key::Enter);
    assert_eq!(label(&rt, "status"), "Open a keymap.");
    assert_eq!(focused_key(&rt).as_deref(), Some("keymap-path"));
    assert!(rt.state.welcome.path.is_composing());
    assert_eq!(rt.state.welcome.path.text, "");

    rt.ime(Ime::Commit("missing.keymap".into()));
    frame(&mut rt);
    assert_eq!(rt.state.welcome.path.text, "missing.keymap");
    assert!(!rt.state.welcome.path.is_composing());
    assert_eq!(
        EditorState::live_text(&rt.state.welcome.path),
        "missing.keymap"
    );

    press(&mut rt, Key::Enter);
    let status = rt.state.welcome.status.clone();
    assert_eq!(label(&rt, "status"), status);
    assert_ne!(status, "Open a keymap.");
    assert_ne!(status, "Type a keymap path.");
    assert_ne!(status.len(), 0);
}

#[allow(clippy::too_many_lines)]
fn exercise_field(rt: &mut Runtime<Keyloom>, key: &str, typed: &str, all_keys: &[&str]) {
    click(rt, key);
    assert_eq!(focused_key(rt).as_deref(), Some(key));

    let before = field_value(rt, key);
    let selected_before = rt.state.editor.as_ref().map(|state| state.selected);
    let source_before = rt
        .state
        .editor
        .as_ref()
        .map(|state| state.keymap.source().to_owned());

    type_text(rt, typed);
    let typed_value = field_value(rt, key);
    assert_ne!(typed_value, before, "{key} typing changed the field");
    assert!(typed_value.contains(typed), "{key} holds typed text");

    // Undo changes the text; enough undos return to the pre-typing text.
    let mut undo_steps = 0;
    press_event(rt, command_event('z', false));
    undo_steps += 1;
    assert_ne!(
        field_value(rt, key),
        typed_value,
        "{key} undo changed the field"
    );
    while field_value(rt, key) != before && undo_steps < 16 {
        press_event(rt, command_event('z', false));
        undo_steps += 1;
    }
    assert_eq!(
        field_value(rt, key),
        before,
        "{key} undo restores pre-typing text"
    );
    assert_eq!(focused_key(rt).as_deref(), Some(key));
    assert_eq!(
        rt.state.editor.as_ref().map(|state| state.selected),
        selected_before,
        "{key} undo left board selection alone"
    );

    // Redo returns the field to the typed text.
    let mut redo_steps = 0;
    loop {
        press_event(rt, command_event('z', true));
        redo_steps += 1;
        assert!(
            redo_steps <= undo_steps,
            "{key} redo exhausted after {redo_steps}"
        );
        if field_value(rt, key) == typed_value {
            break;
        }
    }
    assert_eq!(
        field_value(rt, key),
        typed_value,
        "{key} redo restores typing"
    );

    // Select all, then caret movement changes anchor/focus and not the board.
    press_event(rt, command_event('a', false));
    let len = field_edit(rt, key).text.len();
    assert_eq!(field_edit(rt, key).range(), (0, len), "{key} select-all");
    press(rt, Key::Left);
    let after_left = (field_edit(rt, key).anchor, field_edit(rt, key).focus);
    assert_ne!(after_left, (0, len), "{key} Left moved the caret/selection");
    assert_eq!(
        rt.state.editor.as_ref().map(|state| state.selected),
        selected_before,
        "{key} Left left board selection alone"
    );
    assert_eq!(focused_key(rt).as_deref(), Some(key));
    press(rt, Key::Right);
    let after_right = (field_edit(rt, key).anchor, field_edit(rt, key).focus);
    assert_ne!(after_right, after_left, "{key} Right moved the caret");
    assert_eq!(
        rt.state.editor.as_ref().map(|state| state.selected),
        selected_before,
        "{key} Right left board selection alone"
    );
    assert_eq!(focused_key(rt).as_deref(), Some(key));
    assert_eq!(
        field_value(rt, key),
        typed_value,
        "{key} arrows did not edit"
    );

    // Paste edits only the focused field.
    let others_before: Vec<(String, String)> = all_keys
        .iter()
        .filter(|other| **other != key)
        .map(|other| ((*other).to_owned(), field_value(rt, other)))
        .collect();
    let text_before_paste = field_value(rt, key);
    rt.paste("xyz");
    frame(rt);
    let pasted = field_value(rt, key);
    assert_ne!(pasted, text_before_paste, "{key} paste changed the field");
    assert!(
        pasted.contains("xyz"),
        "{key} paste inserted xyz: {pasted:?}"
    );
    for (other, value) in &others_before {
        assert_eq!(
            &field_value(rt, other),
            value,
            "{key} paste changed {other}"
        );
    }
    assert_eq!(
        rt.state
            .editor
            .as_ref()
            .map(|state| state.keymap.source().to_owned()),
        source_before,
        "{key} paste did not touch the keymap"
    );

    // Copy carries the selected field text to the clipboard request.
    press_event(rt, command_event('a', false));
    let copied_text = field_value(rt, key);
    assert_ne!(copied_text.len(), 0);
    press_event(rt, command_event('c', false));
    let write = rt
        .take_copy_request()
        .unwrap_or_else(|| panic!("{key} copy requested a clipboard write"));
    assert_eq!(write.content().text(), copied_text, "{key} copy text");
    assert_eq!(
        field_value(rt, key),
        copied_text,
        "{key} copy keeps field text"
    );

    // Cut copies the selected text and empties the field.
    press_event(rt, command_event('a', false));
    let cut_text = field_value(rt, key);
    assert_ne!(cut_text.len(), 0);
    press_event(rt, command_event('x', false));
    let write = rt
        .take_copy_request()
        .unwrap_or_else(|| panic!("{key} cut requested a clipboard write"));
    assert_eq!(write.content().text(), cut_text, "{key} cut text");
    assert_eq!(field_value(rt, key), "", "{key} cut empties the field");
    assert_eq!(field_edit(rt, key).range(), (0, 0));
    for (other, value) in &others_before {
        assert_eq!(&field_value(rt, other), value, "{key} cut changed {other}");
    }
    assert_eq!(
        rt.state
            .editor
            .as_ref()
            .map(|state| state.keymap.source().to_owned()),
        source_before,
        "{key} cut did not touch the keymap"
    );
    assert_eq!(focused_key(rt).as_deref(), Some(key));
}

#[test]
#[allow(clippy::too_many_lines)]
fn five_fields_edit_caret_own_undo_and_clipboard() {
    // Welcome path field.
    let mut welcome = welcome_runtime();
    exercise_field(&mut welcome, "keymap-path", "abc", &["keymap-path"]);
    assert_eq!(welcome.state.screen, keyloom_rune::state::Screen::Welcome);

    // Editor fields, with key 0 selected so board selection can be watched.
    let (dir, path, original, mut rt) = open_temp("ime-fields-edit");
    rt.update(|s, _| {
        let _ = s.ed_mut().select_key(0);
    });
    frame(&mut rt);
    assert_eq!(ed(&rt).selected, Some(0));
    let source_before = ed(&rt).keymap.source().to_owned();
    let all_keys = ["find-key", "binding", "layer-name", "replace-path"];
    for key in all_keys {
        exercise_field(&mut rt, key, "abc", &all_keys);
        assert_eq!(
            ed(&rt).keymap.source(),
            source_before,
            "{key} edit left the keymap bytes alone"
        );
        assert_eq!(ed(&rt).selected, Some(0));
        assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
    }
    drop(rt);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn enter_in_binding_and_layer_name_edits_the_line_only() {
    let (dir, path, original, mut rt) = open_temp("ime-fields-enter");
    click(&mut rt, "key-0");
    assert_eq!(focused_key(&rt).as_deref(), Some("binding"));
    assert_eq!(ed(&rt).binding.text, "&kp EQUAL");
    let source_before = ed(&rt).keymap.source().to_owned();
    assert_eq!(ed(&rt).status, "Open");

    // Enter in Binding (single-line, no submit handler) does not add a newline,
    // submit, move focus, or commit.
    press(&mut rt, Key::Enter);
    assert_eq!(ed(&rt).binding.text, "&kp EQUAL");
    assert_eq!(ed(&rt).keymap.source(), source_before);
    assert_eq!(ed(&rt).keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(ed(&rt).status, "Open");
    assert_eq!(focused_key(&rt).as_deref(), Some("binding"));
    assert_eq!(ed(&rt).selected, Some(0));
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

    // Layer name: record the actual caret insertion, then Enter only edits the
    // line; it does not rename the layer.
    let layer_tabs_before: Vec<(String, String)> = (0..ed(&rt).keymap.layers().len())
        .map(|index| {
            let key = format!("layer-{index}");
            (key.clone(), label(&rt, &key))
        })
        .collect();
    let layer_names_before: Vec<Option<String>> = ed(&rt)
        .keymap
        .layers()
        .iter()
        .map(|layer| layer.display_name().map(str::to_owned))
        .collect();

    click(&mut rt, "layer-name");
    assert_eq!(focused_key(&rt).as_deref(), Some("layer-name"));
    let base = field_value(&rt, "layer-name");
    assert_eq!(base, "Base");
    let caret = ed(&rt).layer_name.focus;
    type_text(&mut rt, "X");
    let typed = field_value(&rt, "layer-name");
    let expected = format!("{}X{}", &base[..caret], &base[caret..]);
    assert_eq!(typed, expected, "X inserted at the clicked caret {caret}");
    assert_eq!(typed.len(), base.len() + 1);

    press(&mut rt, Key::Enter);
    assert_eq!(
        field_value(&rt, "layer-name"),
        typed,
        "field keeps typed text"
    );
    assert_eq!(focused_key(&rt).as_deref(), Some("layer-name"));
    assert_eq!(ed(&rt).layer, 0);
    assert_eq!(
        ed(&rt).keymap.layers()[0].display_name(),
        Some("Base"),
        "Enter did not rename layer 0"
    );
    let layer_names_after: Vec<Option<String>> = ed(&rt)
        .keymap
        .layers()
        .iter()
        .map(|layer| layer.display_name().map(str::to_owned))
        .collect();
    assert_eq!(layer_names_after, layer_names_before);
    for (key, old_label) in &layer_tabs_before {
        assert_eq!(&label(&rt, key), old_label, "layer tab {key} unchanged");
    }
    assert_eq!(ed(&rt).keymap.source(), source_before);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
    drop(rt);
    let _ = std::fs::remove_dir_all(&dir);
}
