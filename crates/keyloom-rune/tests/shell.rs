//! S2: welcome screen, status, and the window spec.

mod support;

use keyloom_rune::shell;
use keyloom_rune::state::Screen;
use rune::Key;
use support::*;

#[test]
fn welcome_shows_heading_path_field_open_button_and_status() {
    let rt = welcome_runtime();
    assert_eq!(rt.state.screen, Screen::Welcome);
    assert_eq!(focused_key(&rt).as_deref(), Some("keymap-path"));
    assert_eq!(label(&rt, "keymap-path"), "Keymap path");
    assert_eq!(field_value(&rt, "keymap-path"), "");
    assert_eq!(label(&rt, "open-keymap"), "Open");
    assert_eq!(role(&rt, "status"), "status");
    assert_eq!(label(&rt, "status"), "Open a keymap.");
    assert!(!visible(&rt, "key-0"));
}

#[test]
fn welcome_empty_enter_and_bad_path_report_in_status() {
    let mut rt = welcome_runtime();
    press(&mut rt, Key::Enter);
    assert_eq!(label(&rt, "status"), "Type a keymap path.");
    assert!(!visible(&rt, "key-0"));

    type_text(&mut rt, "missing.keymap");
    assert_eq!(field_value(&rt, "keymap-path"), "missing.keymap");
    click(&mut rt, "open-keymap");
    let failed = label(&rt, "status");
    assert_ne!(failed, "Open a keymap.");
    assert_ne!(failed, "Type a keymap path.");
    assert!(!failed.is_empty());
    assert!(!visible(&rt, "key-0"));
    assert_eq!(rt.state.screen, Screen::Welcome);
}

#[test]
fn welcome_trimmed_whitespace_still_counts_as_empty() {
    let mut rt = welcome_runtime();
    type_text(&mut rt, "   ");
    press(&mut rt, Key::Enter);
    assert_eq!(label(&rt, "status"), "Type a keymap path.");
}

#[test]
fn window_spec_is_named_keyloom_at_1240_by_760() {
    let spec = shell::spec();
    assert_eq!(spec.title, "keyloom");
    assert_eq!(spec.size, (1240.0, 760.0));
    let scenes: Vec<&str> = shell::SCENES.iter().map(|(name, _)| *name).collect();
    for expected in [
        "welcome",
        "board",
        "finder",
        "modifiers",
        "quick",
        "replace",
        "guide",
        "close-prompt",
    ] {
        assert!(scenes.contains(&expected), "missing scene {expected}");
    }
}
