//! Modifier toggle row and Tap/Sticky/Hold style buttons (S6).

use keyloom_keymap::ModifierStyle;
use rune::{El, Tx, row};

use crate::state::Keyloom;
use crate::theme::{self, Palette};

#[must_use]
pub fn modifier_row(s: &Keyloom, p: &Palette) -> El {
    let mut buttons = row()
        .key("modifier-row")
        .flex_wrap()
        .items_center()
        .gap(8.0);
    for (index, (id, label, on_label)) in s.ed().modifier_buttons().iter().enumerate() {
        let shown = if s.ed().mods.contains(index) {
            on_label
        } else {
            label
        };
        buttons = buttons.child(
            theme::button(id.clone(), shown, p)
                .on_press(move |s: &mut Keyloom, _tx: &mut Tx| s.ed_mut().toggle_modifier(index)),
        );
    }
    buttons
        .child(
            theme::button("style-tap", "Tap", p).on_press(|s: &mut Keyloom, _tx: &mut Tx| {
                s.ed_mut().apply_style(ModifierStyle::Tap);
            }),
        )
        .child(theme::button("style-sticky", "Sticky", p).on_press(
            |s: &mut Keyloom, _tx: &mut Tx| {
                s.ed_mut().apply_style(ModifierStyle::Sticky);
            },
        ))
        .child(theme::button("style-hold", "Hold then tap", p).on_press(
            |s: &mut Keyloom, _tx: &mut Tx| {
                s.ed_mut().apply_style(ModifierStyle::HoldTap);
            },
        ))
}
