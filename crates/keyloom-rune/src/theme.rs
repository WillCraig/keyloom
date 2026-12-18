//! Keyloom's dark palette, text styles and small shared widgets.

use rune::{Color, Cursor, El, TextStyle, el, text, tok::type_};

#[derive(Clone, Copy)]
pub struct Palette {
    pub canvas: Color,
    pub bar: Color,
    pub key: Color,
    pub key_edge: Color,
    pub key_chosen: Color,
    pub accent: Color,
    pub ink: Color,
    pub ink_on_accent: Color,
    pub ink_muted: Color,
    pub hover: Color,
    pub scrim: Color,
}

/// Same colours as `CANVAS`, `BAR`, `KEY`, `KEY_EDGE`, `KEY_CHOSEN`,
/// `ACCENT`, `INK` and `INK_ON_ACCENT` in `crates/keyloom/src/editor.rs`.
#[must_use]
pub fn palette() -> Palette {
    Palette {
        canvas: Color::srgb(0x0014_141a),
        bar: Color::srgb(0x001c_1b22),
        key: Color::srgb(0x002a_2833),
        key_edge: Color::srgb(0x003c_3948),
        key_chosen: Color::srgb(0x003d_3424),
        accent: Color::srgb(0x00e2_a14a),
        ink: Color::srgb(0x00f4_f0e6),
        ink_on_accent: Color::srgb(0x001a_140c),
        ink_muted: Color::srgb(0x00b8_b2_a6),
        hover: Color::srgb(0x0034_3140),
        scrim: Color::BLACK.alpha(0.45),
    }
}

/// `text_sm` in the GPUI view is 14px.
pub const SMALL: TextStyle = TextStyle::new(14.0, 400.0);
/// Keycap legends come from `text_xs` (12px).
pub const KEYCAP: TextStyle = TextStyle::new(12.0, 400.0);
/// Title/section text in the GPUI view.
pub const TITLE: TextStyle = TextStyle::new(14.0, 600.0);
/// Monospace status/rows where useful (Rune's `MONO_CAPTION` is sans unless `.mono()`).
pub const MONO: TextStyle = type_::MONO_CAPTION.mono();
pub const INPUT: TextStyle = TextStyle::new(14.0, 400.0);

pub const PX_SM: f32 = 12.0;
pub const PX_MD: f32 = 16.0;
pub const PY_SM: f32 = 8.0;
pub const PY_MD: f32 = 12.0;
pub const RADIUS: f32 = 6.0;

/// A Keyloom button: keyed, role button, accessible + visible label, tab stop,
/// dark key fill with a pointer cursor. The caller chains `.on_press(...)`.
#[must_use]
pub fn button(key: impl Into<String>, label: &str, p: &Palette) -> El {
    el().key(key.into())
        .role("button")
        .label(label.to_owned())
        .focusable(true)
        .keyboard_focus_only()
        .preserve_focus_on_press(true)
        .px(10.0)
        .py(5.0)
        .radius(RADIUS)
        .fill(p.key)
        .border(1.0, p.key_edge)
        .hover(p.hover)
        .cursor(Cursor::Pointer)
        .child(text(label.to_owned()).font(SMALL).color(p.ink))
}

/// A single-line body label in the window ink colour.
#[must_use]
pub fn label(content: impl Into<String>, p: &Palette) -> El {
    text(content.into()).font(SMALL).color(p.ink)
}

/// The status line: `role=status` with its accessible name equal to the text.
#[must_use]
pub fn status(key: &'static str, message: &str, p: &Palette) -> El {
    text(message.to_owned())
        .key(key)
        .role("status")
        .label(message.to_owned())
        .font(SMALL)
        .color(p.ink)
}

/// A flat labelled row in the BAR colour used by the finder and replace panels.
#[must_use]
pub fn bar_col(p: &Palette) -> El {
    rune::col().w_full().fill(p.bar)
}

/// A small keyed row whose text is also its accessible label (preview rows).
#[must_use]
pub fn row_label(key: impl Into<String>, content: impl Into<String>, p: &Palette) -> El {
    let content = content.into();
    text(content.clone())
        .key(key.into())
        .label(content)
        .font(SMALL)
        .color(p.ink)
}
