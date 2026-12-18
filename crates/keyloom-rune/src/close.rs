//! Unsaved-bytes close prompt modal (S4c).

use rune::{Cursor, El, Tx, col, el, row, text};

use crate::focus;
use crate::state::{DISK_UNCHANGED, Keyloom};
use crate::theme::{self, Palette, SMALL, TITLE};

/// The modal shown when closing would drop bytes that differ from disk.
/// Absent unless the editor's close prompt is open.
pub fn close_prompt(s: &Keyloom, p: &Palette) -> Option<El> {
    if !s.editor.as_deref()?.close_prompt {
        return None;
    }
    let keep = el()
        .key(focus::CLOSE_KEEP)
        .role("button")
        .label("Keep open")
        .focusable(true)
        .autofocus()
        .px(10.0)
        .py(5.0)
        .radius(theme::RADIUS)
        .fill(p.key)
        .border(1.0, p.key_edge)
        .cursor(Cursor::Pointer)
        .child(text("Keep open").font(SMALL).color(p.ink))
        .on_press(|s: &mut Keyloom, _tx: &mut Tx| {
            if let Some(ed) = s.editor.as_mut() {
                ed.keep_open();
            }
        });
    let discard = el()
        .key(focus::CLOSE_DISCARD)
        .role("button")
        .label("Discard")
        .focusable(true)
        .px(10.0)
        .py(5.0)
        .radius(theme::RADIUS)
        .fill(p.key)
        .border(1.0, p.key_edge)
        .cursor(Cursor::Pointer)
        .child(text("Discard").font(SMALL).color(p.ink))
        .on_press(|s: &mut Keyloom, tx: &mut Tx| {
            if let Some(ed) = s.editor.as_mut() {
                ed.close_prompt = false;
            }
            tx.close_window();
        });
    let dialog = col()
        .key("close-prompt")
        .role("dialog")
        .label("Discard unsaved keymap bytes?")
        .modal(true, |s: &mut Keyloom| {
            if let Some(ed) = s.editor.as_mut() {
                ed.keep_open();
            }
        })
        .w(360.0)
        .padding(18.0)
        .gap(12.0)
        .radius(8.0)
        .fill(p.bar)
        .border(1.0, p.key_edge)
        .child(
            text("Discard unsaved keymap bytes?")
                .key("close-title")
                .label("Discard unsaved keymap bytes?")
                .font(TITLE)
                .color(p.ink),
        )
        .child(
            text(DISK_UNCHANGED)
                .key("close-body")
                .label(DISK_UNCHANGED)
                .font(SMALL)
                .color(p.ink_muted),
        )
        // Same button order as GPUI's native prompt (["Discard", "Keep open"]),
        // with the safe answer focused first so Enter keeps the window open.
        .child(row().gap(8.0).child(discard).child(keep));
    Some(
        el().key("close-scrim")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(p.scrim)
            .center()
            .child(dialog),
    )
}
