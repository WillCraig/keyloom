//! The first-run guide panel (B1-B3).

use rune::{El, Tx, col, text};

use crate::state::{GUIDE_STEPS, Keyloom};
use crate::theme::{self, Palette, SMALL};

/// Four short steps and a Dismiss button. Absent once dismissed.
pub fn guide_panel(s: &Keyloom, p: &Palette) -> Option<El> {
    let ed = s.editor.as_deref()?;
    if !ed.show_guide {
        return None;
    }
    let mut panel = col()
        .key("guide")
        .w_full()
        .gap(4.0)
        .px(16.0)
        .py(8.0)
        .fill(p.bar);
    for (index, step) in GUIDE_STEPS.iter().enumerate() {
        panel = panel.child(
            text(*step)
                .key(format!("guide-step-{}", index + 1))
                .label(*step)
                .font(SMALL)
                .color(p.ink),
        );
    }
    Some(
        panel.child(
            theme::button("guide-dismiss", "Dismiss", p)
                .on_press(|s: &mut Keyloom, _tx: &mut Tx| s.ed_mut().dismiss_guide()),
        ),
    )
}
