//! Replace actions, restore stock, reload from disk and the replace preview panel (S8).

use rune::{El, ScrollSpec, Tx, col, row, text_input};

use crate::state::{Keyloom, REPLACE_ROW_CAP};
use crate::theme::{self, Palette};

pub fn replace_actions(s: &Keyloom, p: &Palette) -> El {
    let field = text_input(&s.ed().replace_path, theme::INPUT)
        .key("replace-path")
        .label("Replace from path")
        .placeholder("Path to a .keymap file", p.ink_muted)
        .single_line()
        .w(360.0)
        .color(p.ink)
        .on_edit(|s: &mut Keyloom| &mut s.ed_mut().replace_path)
        .on_submit(|s: &mut Keyloom, _tx: &mut Tx| {
            s.ed_mut().begin_replace_from_path();
        });
    row()
        .key("replace-actions")
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .items_center()
        .px(16.0)
        .py(8.0)
        .fill(p.bar)
        .child(field)
        .child(
            theme::button("replace-from", "Replace from…", p)
                .help("Preview another keymap file, then replace the open bytes")
                .on_press(|s: &mut Keyloom, _tx: &mut Tx| {
                    s.ed_mut().begin_replace_from_path();
                }),
        )
        .child(
            theme::button("replace-stock", "Restore bundled V3.0 stock", p)
                .help("Preview the bundled stock keymap file from this repo")
                .on_press(|s: &mut Keyloom, _tx: &mut Tx| {
                    s.ed_mut().replace_with_stock();
                }),
        )
        .child(
            theme::button("replace-reload", "Reload from disk", p)
                .help("Discard edits back to the bytes last loaded or saved")
                .on_press(|s: &mut Keyloom, _tx: &mut Tx| {
                    s.ed_mut().reload_from_disk();
                }),
        )
}

pub fn replace_panel(s: &Keyloom, p: &Palette) -> Option<El> {
    let ed = s.ed();
    let pending = ed.replacement.as_ref()?;
    let preview = &pending.preview;
    let dest = ed.path.display();
    let mut rows = col()
        .key("replace-rows")
        .w_full()
        .gap(4.0)
        .max_h(180.0)
        .scroll(ScrollSpec::default())
        .child(theme::row_label(
            "replace-source",
            format!("From: {}", pending.source),
            p,
        ))
        .child(theme::row_label(
            "replace-dest",
            format!("Into: {dest}. Save writes this file."),
            p,
        ));
    for layer in &preview.layers {
        rows = rows.child(theme::row_label(
            format!("replace-layer-{}", layer.index),
            layer.label(),
            p,
        ));
    }
    for change in preview.bindings.iter().take(REPLACE_ROW_CAP) {
        rows = rows.child(theme::row_label(
            format!("replace-change-{}-{}", change.layer, change.index),
            change.label(),
            p,
        ));
    }
    let count = if preview.bindings.len() > REPLACE_ROW_CAP {
        format!(
            "{} binding changes, {} layer changes. Showing the first {REPLACE_ROW_CAP}.",
            preview.bindings.len(),
            preview.layers.len()
        )
    } else {
        format!(
            "{} binding changes, {} layer changes.",
            preview.bindings.len(),
            preview.layers.len()
        )
    };
    let rows = rows.child(theme::row_label("replace-count", count, p));
    let actions = row()
        .gap(8.0)
        .child(
            theme::button("replace-cancel", "Cancel", p)
                .on_press(|s: &mut Keyloom, _tx: &mut Tx| s.ed_mut().cancel_replace()),
        )
        .child(
            theme::button("replace-apply", "Replace open keymap", p)
                .on_press(|s: &mut Keyloom, _tx: &mut Tx| s.ed_mut().apply_replace()),
        );
    Some(
        col()
            .key("replace-preview")
            .w_full()
            .gap(4.0)
            .px(16.0)
            .py(8.0)
            .fill(p.bar)
            .child(actions)
            .child(rows),
    )
}
