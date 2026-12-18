//! Shared single-line TextEdit wrapper, Binding field + note, hint (S5).

use rune::{El, TextEdit, row, text, text_input};

use crate::state::{self, Keyloom};
use crate::theme::{self, Palette, SMALL};

/// One single-line text input styled for the Finder and Binding fields.
/// The caller chains `.on_edit(...)` to wire it to its state lens.
#[must_use]
pub fn input(
    edit: &TextEdit,
    key: &'static str,
    label: &str,
    placeholder: &str,
    width: f32,
    p: &Palette,
) -> El {
    text_input(edit, theme::INPUT)
        .key(key)
        .label(label)
        .single_line()
        .w(width)
        .color(p.ink)
        .placeholder(placeholder, p.ink_muted)
}

/// The hint beside the search field: same text as its spoken label.
#[must_use]
pub fn hint(p: &Palette) -> El {
    text(state::HINT)
        .key("hint")
        .role("text")
        .label(state::HINT)
        .font(SMALL)
        .color(p.ink)
}

/// The Binding label, its single-line field and the live binding note.
/// Editing the field does not commit; commits happen on state actions (D9).
#[must_use]
pub fn binding_row(s: &Keyloom, p: &Palette) -> El {
    // No `select_all_on_focus`: GPUI selects all only when a key is chosen
    // (`state.select_key` sets the selection explicitly), and leaves the caret
    // where it was when a rejected commit refocuses Binding or Tab enters it.
    let field = input(&s.ed().binding, "binding", "Binding", "Binding", 360.0, p)
        .on_edit(|s: &mut Keyloom| &mut s.ed_mut().binding);
    let mut row = row()
        .gap(12.0)
        .items_center()
        .child(text("Binding").font(SMALL).color(p.ink))
        .child(field);
    if let Some((title, detail)) = s.ed().binding_note() {
        row = row
            .child(
                text(title.clone())
                    .key("binding-name")
                    .label(title)
                    .font(SMALL)
                    .color(p.ink),
            )
            .child(
                text(detail.clone())
                    .key("binding-detail")
                    .label(detail)
                    .font(SMALL)
                    .color(p.ink),
            );
    }
    row
}
