//! The physical keycap board (S3): absolute keycap boxes over a scrollable
//! inner canvas, sized from the layout extent and zoom scale.

use rune::{Cursor, El, ScrollSpec, Tx, el, text};

use crate::focus;
use crate::state::{GAP, Keyloom, PAD, UNIT};
use crate::theme::{self, Palette};

pub fn board(s: &Keyloom, p: &Palette) -> El {
    let ed = s.ed();
    let unit = ed.scale * UNIT;
    let (board_w, board_h) = ed.layout.extent();
    let mut inner = el()
        .key("board-inner")
        .size(board_w * unit + PAD * 2.0, board_h * unit + PAD * 2.0)
        .shrink_by(0.0);
    for index in 0..ed.layout.len() {
        let Some((center_x, center_y)) = ed.layout.key_center(index) else {
            continue;
        };
        let key = &ed.layout.keys()[index];
        let (label, plain) = ed.keyword_for(index);
        let accessible = format!("{}: {plain}", ed.key_place(index));
        let chosen = ed.selected == Some(index);
        let width = key.w * unit - GAP;
        let height = key.h * unit - GAP;
        let left = PAD + center_x * unit - width / 2.0;
        let top = PAD + center_y * unit - height / 2.0;
        let key_rotation = key.rotation_deg.to_radians();
        let legend_rotation = -key_rotation;
        inner = inner.child(
            el().key(format!("key-{index}"))
                .role("button")
                .label(accessible)
                .cursor(Cursor::Pointer)
                .preserve_focus_on_press(true)
                .absolute(left, top)
                .size(width, height)
                .radius(theme::RADIUS)
                .rotate(key_rotation)
                .fill(if chosen { p.key_chosen } else { p.key })
                .border(1.0, if chosen { p.accent } else { p.key_edge })
                .center()
                .on_press(move |s: &mut Keyloom, tx: &mut Tx| {
                    let target = s.ed_mut().select_key(index);
                    focus::apply(tx, target);
                })
                .child(
                    text(label)
                        .key(format!("key-{index}-legend"))
                        .font(theme::KEYCAP)
                        .color(p.ink)
                        .rotate(legend_rotation),
                ),
        );
    }
    el().key("board")
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .focusable(true)
        .on_key(crate::keys::board_key)
        .child(inner)
}
