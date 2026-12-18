//! The welcome screen shown for bare `keyloom` (A1, A2, K2, K3).

use rune::{El, Tx, col, text, text_input};

use crate::focus;
use crate::state::{Keyloom, Screen};
use crate::theme::{self, Palette, SMALL};

/// Heading, path field, Open button and status.
pub fn welcome_view(s: &Keyloom, p: &Palette) -> El {
    let field = text_input(&s.welcome.path, theme::INPUT)
        .key(focus::WELCOME_PATH)
        .label("Keymap path")
        .single_line()
        .w(520.0)
        .color(p.ink)
        .placeholder("Path to a .keymap file", p.ink_muted)
        .on_edit(|s: &mut Keyloom| &mut s.welcome.path)
        .on_submit(|s: &mut Keyloom, tx: &mut Tx| {
            let target = s.welcome_open_typed();
            focus::apply(tx, target);
        });
    let open = theme::button("open-keymap", "Open", p).on_press(|s: &mut Keyloom, tx: &mut Tx| {
        let target = s.welcome_open_typed();
        focus::apply(tx, target);
    });
    col()
        .key("welcome")
        .w_full()
        .h_full()
        .gap(12.0)
        .padding(16.0)
        .fill(p.canvas)
        .child(text("Open a keymap").font(SMALL).color(p.ink))
        .child(field)
        .child(open)
        .child(theme::status("status", &s.welcome.status, p))
}

/// True when the welcome screen is the visible one.
#[must_use]
pub fn is_visible(s: &Keyloom) -> bool {
    s.screen == Screen::Welcome || s.editor.is_none()
}
