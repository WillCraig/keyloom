//! Board-scoped keyboard shortcuts.
//!
//! These live on the focusable board element's `El::on_key`, never on
//! `App::on_key_capture` or `El::on_key_preview`: Rune skips every `El::on_key`
//! while a text field has focus, so Find, Binding, Layer name and Replace path
//! keep their own arrows, caret, selection, clipboard and undo history (D10).

use rune::{Key, KeyEvent, KeyPlatform, Tx};

use crate::focus;
use crate::state::{Keyloom, Screen};

/// Handle a key while the board (and not a text field) has focus.
pub fn board_key(s: &mut Keyloom, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if s.screen != Screen::Editor {
        return false;
    }
    // Undo/redo use the platform primary chord: Ctrl-Z / Ctrl-Shift-Z off macOS,
    // Cmd-Z / Cmd-Shift-Z on macOS. Rune's native hosts report Ctrl as
    // `Key::Command('z')` with `{cmd, ctrl}` off macOS and Cmd with `{cmd, logo}`
    // on macOS, so resolve the chord for the active platform instead of testing
    // raw modifier flags (which would reject every native macOS Cmd-Z).
    if is_history_z(ev, tx.key_platform()) {
        if ev.mods.shift {
            s.ed_mut().redo();
        } else {
            s.ed_mut().undo();
        }
        return true;
    }
    if !ev.mods.is_empty() {
        return false;
    }
    match ev.key {
        Key::Left => {
            let target = s.ed_mut().move_selection(false);
            focus::apply(tx, target);
            true
        }
        Key::Right => {
            let target = s.ed_mut().move_selection(true);
            focus::apply(tx, target);
            true
        }
        _ => false,
    }
}

/// Primary + `Z` (optionally with Shift) for the active platform: Cmd on macOS
/// (`{cmd, logo}` from the host) and Ctrl elsewhere (`{cmd, ctrl}`). Physical
/// Control on macOS and Super/Logo elsewhere are not the primary modifier, and
/// Alt turns the chord into an app shortcut.
fn is_history_z(ev: &KeyEvent, platform: KeyPlatform) -> bool {
    let is_z = match &ev.key {
        Key::Command(c) => c.eq_ignore_ascii_case(&'z'),
        Key::Text(text) => text.eq_ignore_ascii_case("z"),
        _ => false,
    };
    if !is_z || ev.mods.alt {
        return false;
    }
    if platform == KeyPlatform::Mac {
        (ev.mods.cmd || ev.mods.logo) && !ev.mods.ctrl
    } else {
        (ev.mods.cmd || ev.mods.ctrl) && !ev.mods.logo
    }
}
