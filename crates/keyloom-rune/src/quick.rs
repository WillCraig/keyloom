//! Quick layout actions and the preview panel (S7).

use keyloom_keymap::LetterLayout;
use rune::{El, ScrollSpec, Tx, col, row};

use crate::state::Keyloom;
use crate::theme::{self, Palette};

pub fn quick_actions(s: &Keyloom, p: &Palette) -> El {
    let mut bar = row()
        .key("quick-actions")
        .w_full()
        .flex_wrap()
        .items_center()
        .gap(8.0)
        .px(16.0)
        .py(8.0)
        .fill(p.bar)
        .child(theme::button("quick-qwerty", "QWERTY", p).on_press(
            |s: &mut Keyloom, _tx: &mut Tx| {
                s.ed_mut().preview_letters(LetterLayout::Qwerty);
            },
        ))
        .child(theme::button("quick-dvorak", "Dvorak", p).on_press(
            |s: &mut Keyloom, _tx: &mut Tx| {
                s.ed_mut().preview_letters(LetterLayout::Dvorak);
            },
        ))
        .child(theme::button("quick-colemak", "Colemak", p).on_press(
            |s: &mut Keyloom, _tx: &mut Tx| {
                s.ed_mut().preview_letters(LetterLayout::Colemak);
            },
        ))
        .child(theme::button("quick-alt-gui", "Alt/Gui", p).on_press(
            |s: &mut Keyloom, _tx: &mut Tx| {
                s.ed_mut().preview_alt_gui();
            },
        ));
    if s.ed().function_row_available() {
        bar = bar.child(theme::button("quick-fn", "Function row", p).on_press(
            |s: &mut Keyloom, _tx: &mut Tx| {
                s.ed_mut().preview_function_row();
            },
        ));
    }
    bar.child(theme::button("quick-trans", "Transparent", p).on_press(
        |s: &mut Keyloom, _tx: &mut Tx| {
            s.ed_mut().preview_transparent();
        },
    ))
}

pub fn preview_panel(s: &Keyloom, p: &Palette) -> Option<El> {
    let preview = s.ed().preview.as_ref()?;
    let actions = row()
        .key("preview-actions")
        .gap(8.0)
        .child(theme::button("preview-cancel", "Cancel", p).on_press(
            |s: &mut Keyloom, _tx: &mut Tx| {
                s.ed_mut().cancel_preview();
            },
        ))
        .child(theme::button("preview-apply", "Apply", p).on_press(
            |s: &mut Keyloom, _tx: &mut Tx| {
                s.ed_mut().apply_preview();
            },
        ));
    // Keep the preview list bounded like the replace panel so the board and
    // finder stay on screen (and the board keeps focus) when a whole-layout
    // preview has dozens of rows.
    let mut list = col()
        .key("preview-rows")
        .w_full()
        .gap(4.0)
        .max_h(180.0)
        .scroll(ScrollSpec::default());
    for edit in &preview.changes {
        list = list.child(theme::row_label(
            format!("preview-change-{}", edit.index),
            edit.label(),
            p,
        ));
    }
    for edit in &preview.unchanged {
        list = list.child(theme::row_label(
            format!("preview-keep-{}", edit.index),
            edit.label(),
            p,
        ));
    }
    Some(
        col()
            .key("quick-preview")
            .w_full()
            .gap(4.0)
            .px(16.0)
            .py(8.0)
            .fill(p.bar)
            .child(actions)
            .child(list),
    )
}
