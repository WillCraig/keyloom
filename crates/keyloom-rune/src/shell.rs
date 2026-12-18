//! Window shell: `AppSpec` wiring, scenes, close hook and entry points (S2).

use std::path::PathBuf;

use keyloom_keymap::LetterLayout;
use rune::{App, AppSpec, CloseResponse, Cx, El, Tx, col};

use crate::state::{BUNDLED_STOCK, EditorState, Keyloom, Screen, ZOOM_STEP, prepare_open};
use crate::theme;
use crate::{board, close, finder, focus, guide, layers, quick, replace, toolbar, welcome};

/// Windowed size of Keyloom's single window (A4).
pub const SIZE: (f32, f32) = (1240.0, 760.0);

/// Named states for `--snap`, `--tree` and `--scene`.
pub const SCENES: &[(&str, fn(&mut Keyloom))] = &[
    ("welcome", scene_welcome),
    ("board", scene_board),
    ("finder", scene_finder),
    ("modifiers", scene_modifiers),
    ("quick", scene_quick),
    ("replace", scene_replace),
    ("guide", scene_guide),
    ("close-prompt", scene_close_prompt),
];

/// The AppSpec shared by the real window and headless tests.
#[must_use]
pub fn spec() -> AppSpec<Keyloom> {
    AppSpec {
        scenes: SCENES,
        ..AppSpec::new("keyloom", SIZE, Keyloom::welcome, view)
    }
}

/// Close interception: clean closes at once, dirty shows the prompt (A9).
pub fn on_close_request(s: &mut Keyloom, _tx: &mut Tx) -> CloseResponse {
    if let Some(ed) = s.editor.as_mut() {
        if ed.request_close() {
            CloseResponse::Close
        } else {
            CloseResponse::Defer
        }
    } else {
        CloseResponse::Close
    }
}

/// The bare `keyloom` window: Welcome open, then the editor once a path opens.
#[must_use]
pub fn app() -> App<Keyloom> {
    App::new(spec()).on_close_request(on_close_request)
}

/// An app whose initial state is an already-open editor; the board gets focus
/// once the first frame lays out.
#[must_use]
pub fn app_with_editor(editor: EditorState) -> App<Keyloom> {
    spec()
        .with_init(move || {
            rune::scene_focus(focus::BOARD, false);
            Keyloom::editor_state(editor)
        })
        .on_close_request(on_close_request)
}

/// Open `path` (checking the keymap and layout first) and run the window.
pub fn run(path: PathBuf) -> Result<(), String> {
    prepare_open(&path)?;
    let editor = EditorState::open(path)?;
    app_with_editor(editor).run();
    Ok(())
}

/// Run the window on the welcome screen.
pub fn run_ask() -> Result<(), String> {
    app().run();
    Ok(())
}

/// The whole window view.
pub fn view(s: &Keyloom, cx: &mut Cx<Keyloom>) -> El {
    let p = theme::palette();
    cx.foreground(p.ink);
    if welcome::is_visible(s) {
        return welcome::welcome_view(s, &p);
    }
    let mut root = col().key("root").w_full().h_full().fill(p.canvas);
    if let Some(panel) = guide::guide_panel(s, &p) {
        root = root.child(panel);
    }
    root = root
        .child(toolbar::toolbar(s, &p))
        .child(layers::layer_actions(s, &p))
        .child(quick::quick_actions(s, &p))
        .child(replace::replace_actions(s, &p));
    if let Some(panel) = quick::preview_panel(s, &p) {
        root = root.child(panel);
    }
    if let Some(panel) = replace::replace_panel(s, &p) {
        root = root.child(panel);
    }
    root = root.child(board::board(s, &p)).child(finder::finder(s, &p));
    if let Some(modal) = close::close_prompt(s, &p) {
        root = root.child(modal);
    }
    root
}

// --- Scene helpers -------------------------------------------------------

/// A deterministic editor over the bundled Adv360 stock keymap, with the
/// "Open" status a real sibling-layout file would show, and no guide.
fn scene_editor() -> EditorState {
    let mut editor =
        EditorState::from_source(PathBuf::from("fixtures/adv360/stock.keymap"), BUNDLED_STOCK);
    editor.bundled = false;
    editor.show_guide = false;
    editor.status = editor.opening_status();
    editor
}

fn scene_welcome(s: &mut Keyloom) {
    *s = Keyloom::welcome();
}

fn scene_board(s: &mut Keyloom) {
    *s = Keyloom::editor_state(scene_editor());
    rune::scene_focus(focus::BOARD, false);
}

fn scene_finder(s: &mut Keyloom) {
    let mut editor = scene_editor();
    let _ = editor.select_key(0);
    editor.search.replace_text("q");
    *s = Keyloom::editor_state(editor);
    rune::scene_focus(focus::FIND, false);
}

fn scene_modifiers(s: &mut Keyloom) {
    let mut editor = scene_editor();
    let _ = editor.select_key(15);
    if let Some(index) = editor
        .modifier_buttons()
        .iter()
        .position(|(id, _, _)| id == "mod-lshft")
    {
        editor.toggle_modifier(index);
    }
    *s = Keyloom::editor_state(editor);
    rune::scene_focus(focus::BOARD, false);
}

fn scene_quick(s: &mut Keyloom) {
    let mut editor = scene_editor();
    editor.preview_letters(LetterLayout::Colemak);
    *s = Keyloom::editor_state(editor);
    rune::scene_focus(focus::BOARD, false);
}

fn scene_replace(s: &mut Keyloom) {
    let mut editor = scene_editor();
    let _ = editor.select_key(0);
    editor.apply_binding("&kp Q");
    editor.reload_from_disk();
    *s = Keyloom::editor_state(editor);
    rune::scene_focus(focus::BOARD, false);
}

fn scene_guide(s: &mut Keyloom) {
    let mut editor = scene_editor();
    editor.show_guide = true;
    *s = Keyloom::editor_state(editor);
    rune::scene_focus(focus::BOARD, false);
}

fn scene_close_prompt(s: &mut Keyloom) {
    let mut editor = scene_editor();
    let _ = editor.select_key(0);
    editor.apply_binding("&kp Q");
    editor.close_prompt = true;
    *s = Keyloom::editor_state(editor);
    rune::scene_focus(focus::CLOSE_KEEP, false);
}

/// Zoom step used by the toolbar; kept here for tests to compute bounds.
pub const ZOOM_FACTOR: f32 = ZOOM_STEP;

/// Window screen predicate used by tests.
#[must_use]
pub fn on_editor(s: &Keyloom) -> bool {
    s.screen == Screen::Editor && s.editor.is_some()
}
