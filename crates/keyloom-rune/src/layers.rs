//! Layer actions: layer-name field, Rename, Fill-from, Clear (S4b).

use keyloom_keymap::{BlankBinding, Layer};
use rune::{El, Tx, row, text_input};

use crate::state::Keyloom;
use crate::theme::{self, Palette};

pub fn layer_actions(s: &Keyloom, p: &Palette) -> El {
    let ed = s.ed();
    let field = text_input(&ed.layer_name, theme::INPUT)
        .key("layer-name")
        .label("Layer name")
        .single_line()
        .w(160.0)
        .color(p.ink)
        .placeholder("Layer name", p.ink_muted)
        .font(theme::INPUT)
        .on_edit(|s: &mut Keyloom| &mut s.ed_mut().layer_name);
    let mut bar = row()
        .key("layer-actions")
        .w_full()
        .gap(8.0)
        .items_center()
        .px(16.0)
        .py(8.0)
        .fill(p.bar)
        .child(field)
        .child(
            theme::button("layer-rename", "Rename", p)
                .on_press(|s: &mut Keyloom, _tx: &mut Tx| s.ed_mut().apply_rename()),
        );
    let layer = ed.layer;
    let empty = ed.keymap.layers().get(layer).is_some_and(Layer::is_empty);
    if empty {
        for (index, item) in ed.keymap.layers().iter().enumerate() {
            if index == layer || item.is_empty() {
                continue;
            }
            let name = item.display_name().unwrap_or(item.name()).to_owned();
            bar = bar.child(
                theme::button(
                    format!("fill-from-{index}"),
                    &format!("Fill from {name}"),
                    p,
                )
                .on_press(move |s: &mut Keyloom, _tx: &mut Tx| {
                    s.ed_mut().apply_fill(index);
                }),
            );
        }
    } else {
        bar = bar
            .child(
                theme::button("clear-trans", "Clear to transparent", p).on_press(
                    |s: &mut Keyloom, _tx: &mut Tx| {
                        s.ed_mut().apply_clear(BlankBinding::Trans);
                    },
                ),
            )
            .child(theme::button("clear-none", "Clear to none", p).on_press(
                |s: &mut Keyloom, _tx: &mut Tx| {
                    s.ed_mut().apply_clear(BlankBinding::None);
                },
            ));
    }
    bar
}
