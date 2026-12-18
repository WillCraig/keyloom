//! S5: Finder search, pick buttons and the Binding field + note.

mod support;

use keyloom_keymap::{describe_binding, search_actions};
use keyloom_rune::focus;
use keyloom_rune::state::{HINT, Keyloom};
use rune::{Key, Runtime};
use support::*;

/// The pick buttons' accessible names in key order (`pick-0`, `pick-1`, ...).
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

/// The catalog's expected pick titles for a query.
fn oracle_labels(query: &str) -> Vec<String> {
    search_actions(query)
        .into_iter()
        .map(|action| action.title.clone())
        .collect()
}

/// Whether a plain text element carries `content` (visible or accessible).
fn has_text(rt: &Runtime<Keyloom>, content: &str) -> bool {
    rt.elements().into_iter().any(|element| {
        !element.exiting
            && element.role == "text"
            && (element.accessible_name.as_deref() == Some(content)
                || element.text.as_deref() == Some(content)
                || element.label.as_deref() == Some(content))
    })
}

#[test]
fn finder_renders_search_binding_hint_and_no_note() {
    let (_dir, _path, _original, rt) = open_temp("finder-renders");
    assert!(visible(&rt, "finder"));
    assert!(has_text(&rt, "Find"));
    assert!(has_text(&rt, "Binding"));

    assert_eq!(role(&rt, "find-key"), "textbox");
    assert_eq!(name(&rt, "find-key").as_deref(), Some("Search keys"));
    assert_eq!(role(&rt, "binding"), "textbox");
    assert_eq!(name(&rt, "binding").as_deref(), Some("Binding"));

    assert!(visible(&rt, "hint"));
    assert_eq!(label(&rt, "hint"), HINT);
    assert_eq!(role(&rt, "hint"), "text");

    assert!(!visible(&rt, "binding-name"));
    assert!(!visible(&rt, "binding-detail"));
    assert_eq!(field_value(&rt, "find-key"), "");
    assert_eq!(field_value(&rt, "binding"), "");
}

#[test]
fn search_updates_picks_live_and_empty_query_shows_featured() {
    let (_dir, _path, _original, mut rt) = open_temp("finder-search");
    click(&mut rt, "find-key");
    assert_eq!(focused_key(&rt).as_deref(), Some("find-key"));

    type_text(&mut rt, "q");
    assert_eq!(field_value(&rt, "find-key"), "q");
    assert_eq!(focused_key(&rt).as_deref(), Some("find-key"));
    assert_eq!(search_actions("q")[0].title, "Q");
    assert_eq!(label(&rt, "pick-0"), "Q");
    assert_eq!(pick_labels(&rt), oracle_labels("q"));

    type_text(&mut rt, "u");
    assert_eq!(field_value(&rt, "find-key"), "qu");
    assert_eq!(pick_labels(&rt), oracle_labels("qu"));

    // Clearing the search shows the catalog's featured picks (<= 8), not none.
    backspaces(&mut rt, 2);
    assert_eq!(field_value(&rt, "find-key"), "");
    let featured = oracle_labels("");
    assert_eq!(featured.len(), search_actions("").len());
    assert_ne!(featured.len(), 0);
    assert!(featured.len() <= 8);
    assert_eq!(pick_labels(&rt), featured);
    assert!(visible(&rt, "pick-0"));

    type_text(&mut rt, "battery");
    assert_eq!(field_value(&rt, "find-key"), "battery");
    assert_eq!(search_actions("battery")[0].title, "Battery");
    assert_eq!(label(&rt, "pick-0"), "Battery");
    assert_eq!(pick_labels(&rt), oracle_labels("battery"));

    backspaces(&mut rt, 7);
    assert_eq!(field_value(&rt, "find-key"), "");
    assert_eq!(pick_labels(&rt), oracle_labels(""));
}

#[test]
fn search_enter_applies_top_match_and_no_match_reports() {
    let (_dir, _path, _original, mut rt) = open_temp("finder-enter");
    rt.update(|s, _tx| {
        let _ = s.ed_mut().select_key(0);
    });
    rt.frame(0.0);
    assert_eq!(field_value(&rt, "binding"), "&kp EQUAL");
    let equals = describe_binding("&kp EQUAL").expect("equals is described");
    assert_eq!(label(&rt, "binding-name"), equals.title);
    assert_eq!(label(&rt, "binding-detail"), equals.detail);
    assert_eq!(rt.state.ed().selected, Some(0));

    click(&mut rt, "find-key");
    type_text(&mut rt, "q");
    assert_eq!(label(&rt, "pick-0"), "Q");
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.ed().keymap.binding(0, 0), Some("&kp Q"));
    assert_eq!(field_value(&rt, "binding"), "&kp Q");
    assert_eq!(ed(&rt).status, with_disk("Edited"));
    let q = describe_binding("&kp Q").expect("Q is described");
    assert_eq!(label(&rt, "binding-name"), "Q");
    assert_eq!(label(&rt, "binding-detail"), q.detail);

    // Enter with no matches leaves the keymap alone and reports the miss.
    assert_eq!(focused_key(&rt).as_deref(), Some("find-key"));
    backspaces(&mut rt, 1);
    assert_eq!(field_value(&rt, "find-key"), "");
    type_text(&mut rt, "zzzz");
    assert_eq!(pick_labels(&rt).len(), 0);
    press(&mut rt, Key::Enter);
    assert_eq!(ed(&rt).status, with_disk("No matching key"));
    assert_eq!(rt.state.ed().keymap.binding(0, 0), Some("&kp Q"));
}

#[test]
fn click_pick_splices_binding_and_needs_a_selected_key() {
    let (_dir, _path, _original, mut rt) = open_temp("finder-pick");
    rt.update(|s, _tx| {
        let _ = s.ed_mut().select_key(0);
    });
    rt.frame(0.0);
    click(&mut rt, "find-key");
    type_text(&mut rt, "battery");
    assert_eq!(label(&rt, "pick-0"), "Battery");
    click(&mut rt, "pick-0");

    let battery = describe_binding("&stp STP_BAT").expect("STP_BAT is described");
    assert_eq!(rt.state.ed().keymap.binding(0, 0), Some("&stp STP_BAT"));
    assert_eq!(field_value(&rt, "binding"), "&stp STP_BAT");
    assert_eq!(label(&rt, "binding-name"), "Battery");
    assert_eq!(label(&rt, "binding-name"), battery.title);
    assert_eq!(label(&rt, "binding-detail"), battery.detail);
    assert_eq!(ed(&rt).status, with_disk("Edited"));

    // With no key selected, a pick reports instead of changing the keymap.
    let (_dir, _path, _original, mut rt) = open_temp("finder-pick-nokey");
    click(&mut rt, "find-key");
    type_text(&mut rt, "q");
    assert_eq!(label(&rt, "pick-0"), "Q");
    click(&mut rt, "pick-0");
    assert_eq!(ed(&rt).status, "Select a key first");
    assert_eq!(rt.state.ed().keymap.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(field_value(&rt, "binding"), "");
    assert!(!visible(&rt, "binding-name"));
    assert!(!visible(&rt, "binding-detail"));
}

#[test]
fn binding_note_tracks_the_field_without_committing() {
    let (_dir, _path, _original, mut rt) = open_temp("finder-note");
    rt.update(|s, _tx| {
        let _ = s.ed_mut().select_key(15);
    });
    rt.frame(0.0);
    assert_eq!(field_value(&rt, "binding"), "&kp Q");
    let q = describe_binding("&kp Q").expect("Q is described");
    assert_eq!(label(&rt, "binding-name"), "Q");
    assert_eq!(label(&rt, "binding-name"), q.title);
    assert_eq!(label(&rt, "binding-detail"), q.detail);

    click(&mut rt, "binding");
    replace_field(&mut rt, "binding", "&kp LS(Q)");
    let ls_q = describe_binding("&kp LS(Q)").expect("LS(Q) is described");
    assert_eq!(field_value(&rt, "binding"), "&kp LS(Q)");
    assert_eq!(label(&rt, "binding-name"), "Left shift+Q");
    assert_eq!(label(&rt, "binding-name"), ls_q.title);
    assert_eq!(label(&rt, "binding-detail"), ls_q.detail);
    assert_eq!(rt.state.ed().keymap.binding(0, 15), Some("&kp Q"));

    replace_field(&mut rt, "binding", "nonsense");
    assert_eq!(field_value(&rt, "binding"), "nonsense");
    assert!(describe_binding("nonsense").is_none());
    assert!(!visible(&rt, "binding-name"));
    assert!(!visible(&rt, "binding-detail"));
    assert_eq!(rt.state.ed().keymap.binding(0, 15), Some("&kp Q"));
    assert_eq!(rt.state.ed().selected, Some(15));
}

#[test]
fn programmatic_binding_focus_selects_all_for_the_next_typing() {
    let (_dir, _path, _original, mut rt) = open_temp("finder-select-all");
    rt.update(|s, tx| {
        let target = s.ed_mut().select_key(0);
        focus::apply(tx, target);
    });
    rt.frame(0.0);
    assert_eq!(focused_key(&rt).as_deref(), Some("binding"));
    assert_eq!(field_value(&rt, "binding"), "&kp EQUAL");

    // Typing replaces the selected old binding, with no backspaces.
    type_text(&mut rt, "&kp Q");
    assert_eq!(field_value(&rt, "binding"), "&kp Q");
    assert_eq!(rt.state.ed().keymap.binding(0, 0), Some("&kp EQUAL"));
}
