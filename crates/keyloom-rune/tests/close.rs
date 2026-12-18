//! S4c: unsaved-bytes close prompt modal (A9/K4/I7).

mod support;

use keyloom_rune::shell::SIZE;
use keyloom_rune::state::Screen;
use rune::{CloseResponse, Key, Shell};
use support::*;

fn make_dirty(rt: &mut rune::Runtime<keyloom_rune::state::Keyloom>) {
    rt.update(|s, _| {
        let _ = s.ed_mut().select_key(0);
        s.ed_mut().apply_binding("&kp Q");
    });
    frame(rt);
    assert!(ed(rt).differs_from_disk());
}

fn open_dirty_prompt(
    name: &str,
) -> (
    TempDir,
    std::path::PathBuf,
    String,
    rune::Runtime<keyloom_rune::state::Keyloom>,
) {
    let (dir, path, original, mut rt) = open_temp(name);
    make_dirty(&mut rt);
    assert_eq!(rt.request_close(), CloseResponse::Defer);
    assert!(!rt.window_closed());
    frame(&mut rt);
    assert!(visible(&rt, "close-prompt"));
    (dir, path, original, rt)
}

#[test]
fn clean_close_closes_immediately_without_prompt() {
    let (_dir, path, original, mut rt) = open_temp("close-clean");
    assert!(!ed(&rt).differs_from_disk());
    assert_eq!(rt.request_close(), CloseResponse::Close);
    assert!(rt.window_closed());
    assert!(!visible(&rt, "close-prompt"));
    assert!(!visible(&rt, "close-scrim"));
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}

#[test]
fn dirty_close_defers_and_shows_prompt_centred_and_inert_background() {
    let (_dir, path, original, mut rt) = open_temp("close-dirty");
    make_dirty(&mut rt);
    assert_eq!(rt.request_close(), CloseResponse::Defer);
    assert!(!rt.window_closed());
    frame(&mut rt);

    assert!(visible(&rt, "close-prompt"));
    assert_eq!(role(&rt, "close-prompt"), "dialog");
    assert_eq!(label(&rt, "close-prompt"), "Discard unsaved keymap bytes?");
    assert_eq!(
        el(&rt, "close-title").text.as_deref(),
        Some("Discard unsaved keymap bytes?")
    );
    assert_eq!(
        el(&rt, "close-body").text.as_deref(),
        Some("The file on disk is unchanged.")
    );
    assert_eq!(role(&rt, "close-keep"), "button");
    assert_eq!(label(&rt, "close-keep"), "Keep open");
    assert_eq!(role(&rt, "close-discard"), "button");
    assert_eq!(label(&rt, "close-discard"), "Discard");
    assert!(
        rect(&rt, "close-discard")[0] < rect(&rt, "close-keep")[0],
        "Discard sits left of Keep open, matching GPUI's prompt order"
    );
    assert_eq!(focused_key(&rt).as_deref(), Some("close-keep"));
    assert!(el(&rt, "board").inert);

    // Scrim covers the window and the dialog sits at the window centre.
    let scrim = rect(&rt, "close-scrim");
    assert_eq!(scrim, [0.0, 0.0, SIZE.0, SIZE.1], "scrim rect");
    let dialog = rect(&rt, "close-prompt");
    assert!((dialog[2] - 360.0).abs() < 0.5, "dialog width {dialog:?}");
    let centre_x = dialog[0] + dialog[2] / 2.0;
    let centre_y = dialog[1] + dialog[3] / 2.0;
    assert!(
        (centre_x - SIZE.0 / 2.0).abs() < 2.0 && (centre_y - SIZE.1 / 2.0).abs() < 2.0,
        "dialog centre ({centre_x}, {centre_y}) not near window centre; rect {dialog:?}"
    );
    let elements = rt.elements();
    let board_at = elements
        .iter()
        .position(|e| e.key.as_deref() == Some("board") && !e.exiting)
        .expect("board");
    let dialog_at = elements
        .iter()
        .position(|e| e.key.as_deref() == Some("close-prompt") && !e.exiting)
        .expect("close-prompt");
    assert!(
        dialog_at > board_at,
        "dialog should be painted after the board"
    );

    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}

#[test]
fn keep_open_dismisses_prompt_and_leaves_window_and_file_alone() {
    let (_dir, path, original, mut rt) = open_dirty_prompt("close-keep");
    click(&mut rt, "close-keep");
    assert!(!ed(&rt).close_prompt);
    assert!(!visible(&rt, "close-prompt"));
    assert!(!visible(&rt, "close-scrim"));
    assert!(!rt.window_closed());
    assert_eq!(rt.shell_request, None);
    assert!(!el(&rt, "board").inert);
    assert!(ed(&rt).differs_from_disk());
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
    assert_eq!(rt.request_close(), CloseResponse::Defer);
}

#[test]
fn escape_dismisses_prompt_and_next_close_asks_again() {
    let (_dir, path, original, mut rt) = open_dirty_prompt("close-escape");
    press(&mut rt, Key::Escape);
    assert!(!ed(&rt).close_prompt);
    assert!(!visible(&rt, "close-prompt"));
    assert!(!rt.window_closed());
    assert_eq!(rt.shell_request, None);
    assert!(!el(&rt, "board").inert);
    assert!(ed(&rt).differs_from_disk());
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
    assert_eq!(rt.request_close(), CloseResponse::Defer);
    frame(&mut rt);
    assert!(visible(&rt, "close-prompt"));
}

#[test]
fn prompt_persists_across_frames_until_answered() {
    let (_dir, path, original, mut rt) = open_dirty_prompt("close-persist");
    for _ in 0..4 {
        frame(&mut rt);
        assert!(visible(&rt, "close-prompt"));
        assert!(ed(&rt).close_prompt);
        assert_eq!(rt.state.screen, Screen::Editor);
        assert!(!rt.window_closed());
    }
    assert_eq!(focused_key(&rt).as_deref(), Some("close-keep"));
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}

#[test]
fn discard_requests_window_close_and_leaves_disk_unchanged() {
    let (_dir, path, original, mut rt) = open_dirty_prompt("close-discard");
    click(&mut rt, "close-discard");
    assert!(!ed(&rt).close_prompt);
    assert!(!visible(&rt, "close-prompt"));
    assert!(!visible(&rt, "close-scrim"));
    assert_eq!(rt.shell_request, Some(Shell::Close));
    assert!(!el(&rt, "board").inert);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}

#[test]
fn click_outside_dismisses_prompt_without_closing_window() {
    let (_dir, path, original, mut rt) = open_dirty_prompt("close-outside");
    assert_eq!(ed(&rt).selected, Some(0));
    rt.pointer_down(5.0, 5.0);
    rt.pointer_up(5.0, 5.0);
    frame(&mut rt);
    assert!(!ed(&rt).close_prompt);
    assert!(!visible(&rt, "close-prompt"));
    assert!(!rt.window_closed());
    assert_eq!(rt.shell_request, None);
    assert!(!el(&rt, "board").inert);
    assert_eq!(ed(&rt).selected, Some(0));
    assert_ne!(ed(&rt).keymap.source(), original);
    assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
}
