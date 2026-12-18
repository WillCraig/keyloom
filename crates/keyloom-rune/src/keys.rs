//! Board-scoped keyboard shortcuts.
//!
//! These live on the focusable board element's `El::on_key`, never on
//! `App::on_key_capture` or `El::on_key_preview`: Rune skips every `El::on_key`
//! while a text field has focus, so Find, Binding, Layer name and Replace path
//! keep their own arrows, caret, selection, clipboard and undo history (D10).

use rune::{Key, KeyEvent, Tx};

use crate::state::{Keyloom, Screen};

/// Handle a key while the board (and not a text field) has focus.
pub fn board_key(s: &mut Keyloom, ev: &KeyEvent, _tx: &mut Tx) -> bool {
    if s.screen != Screen::Editor {
        return false;
    }
    // Undo/redo use the platform primary chord: Ctrl-Z / Ctrl-Shift-Z off macOS,
    // Cmd-Z / Cmd-Shift-Z on macOS. Rune reports Ctrl as `Key::Command('z')`
    // with `mods.cmd` (and `mods.ctrl`) set off macOS.
    if is_history_z(ev) && !ev.mods.alt && !ev.mods.logo {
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
            let _ = s.ed_mut().move_selection(false);
            true
        }
        Key::Right => {
            let _ = s.ed_mut().move_selection(true);
            true
        }
        _ => false,
    }
}

fn is_history_z(ev: &KeyEvent) -> bool {
    if ev.is_command('z') {
        return true;
    }
    // Be tolerant of a native Text("z") with the primary modifier held.
    matches!(&ev.key, Key::Text(t) if t.eq_ignore_ascii_case("z")) && (ev.mods.cmd || ev.mods.ctrl)
}
