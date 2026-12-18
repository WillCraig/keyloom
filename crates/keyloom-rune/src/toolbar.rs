//! Toolbar and layer tabs (S4a): file name, layer tabs, undo/redo/save, zoom,
//! close button and the status line.

use rune::{Cursor, El, Tx, el, row, text};

use crate::focus;
use crate::state::{Keyloom, ZOOM_STEP};
use crate::theme::{self, Palette, SMALL};

pub fn toolbar(s: &Keyloom, p: &Palette) -> El {
    let ed = s.ed();
    let file_name = ed
        .path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("keymap")
        .to_owned();
    let mut bar = row()
        .key("toolbar")
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .items_center()
        .px(16.0)
        .py(12.0)
        .fill(p.bar)
        .child(text(file_name).key("file-name").font(SMALL).color(p.ink));
    for (index, item) in ed.keymap.layers().iter().enumerate() {
        let name = item.display_name().unwrap_or(item.name()).to_owned();
        let active = index == ed.layer;
        bar = bar.child(
            el().key(format!("layer-{index}"))
                .label(name.clone())
                .px(8.0)
                .py(4.0)
                .radius(6.0)
                .fill(if active { p.accent } else { p.key })
                .cursor(Cursor::Pointer)
                .preserve_focus_on_press(true)
                .on_press(move |s: &mut Keyloom, tx: &mut Tx| {
                    let target = s.ed_mut().select_layer(index);
                    focus::apply(tx, target);
                })
                .child(
                    text(name)
                        .font(SMALL)
                        .color(if active { p.ink_on_accent } else { p.ink }),
                ),
        );
    }
    bar.child(
        theme::button("undo", "Undo", p)
            .help("Restore the previous keymap bytes")
            .on_press(|s: &mut Keyloom, _tx: &mut Tx| s.ed_mut().undo()),
    )
    .child(
        theme::button("redo", "Redo", p)
            .help("Put the undone keymap bytes back")
            .on_press(|s: &mut Keyloom, _tx: &mut Tx| s.ed_mut().redo()),
    )
    .child(
        theme::button("save", "Save", p)
            .on_press(|s: &mut Keyloom, _tx: &mut Tx| s.ed_mut().save()),
    )
    .child(
        theme::button("zoom-out", "Zoom out", p)
            .on_press(|s: &mut Keyloom, _tx: &mut Tx| s.ed_mut().zoom_by(1.0 / ZOOM_STEP)),
    )
    .child(
        theme::button("zoom-in", "Zoom in", p)
            .on_press(|s: &mut Keyloom, _tx: &mut Tx| s.ed_mut().zoom_by(ZOOM_STEP)),
    )
    .child(
        theme::button("close", "Close", p)
            .help("Close this window. A difference from disk asks first.")
            .on_press(|s: &mut Keyloom, tx: &mut Tx| {
                if let Some(ed) = s.editor.as_mut() {
                    if ed.request_close() {
                        tx.close_window();
                    }
                }
            }),
    )
    .child(
        theme::status("status", &ed.status, p)
            .ml(8.0)
            .grow(1.0)
            .wrap(),
    )
}
