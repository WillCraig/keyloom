//! Finder row: Find label, search field, hint, pick buttons, modifier row,
//! Binding row (S5).

use rune::{El, Tx, col, row, text};

use crate::state::Keyloom;
use crate::theme::{self, Palette, SMALL};
use crate::{fields, modifiers};

/// Live search, its pick buttons, the modifier row and the Binding field.
/// Results are read from the search text on every render (D2).
#[must_use]
pub fn finder(s: &Keyloom, p: &Palette) -> El {
    let search = fields::input(
        &s.ed().search,
        "find-key",
        "Search keys",
        "backspace, equals, layer",
        280.0,
        p,
    )
    .on_edit(|s: &mut Keyloom| &mut s.ed_mut().search)
    .on_submit(|s: &mut Keyloom, _tx: &mut Tx| {
        s.ed_mut().apply_first();
    });
    let mut picks = row().flex_wrap().gap(8.0);
    let matches = s.ed().search_matches();
    for (index, pick) in matches.iter().enumerate() {
        picks = picks.child(
            theme::button(format!("pick-{index}"), &pick.title, p)
                .help(pick.detail.clone())
                .on_press(move |s: &mut Keyloom, _tx: &mut Tx| s.ed_mut().apply_pick(index)),
        );
    }
    col()
        .key("finder")
        .w_full()
        .gap(8.0)
        .px(16.0)
        .py(12.0)
        .fill(p.bar)
        .child(
            row()
                .gap(12.0)
                .items_center()
                .child(text("Find").font(SMALL).color(p.ink))
                .child(search)
                .child(fields::hint(p)),
        )
        .child(picks)
        .child(modifiers::modifier_row(s, p))
        .child(fields::binding_row(s, p))
}
