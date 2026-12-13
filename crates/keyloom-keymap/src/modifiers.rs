//! One binding built from the selected key and a modifier row.
//!
//! Tap nests `keys.h` wrappers inside `&kp`. Sticky and hold-then-tap take
//! one modifier; more than one stays on the tap form. The bytes change only
//! through [`KeymapFile::replace_binding`], so a rejected splice leaves them.

use crate::error::EditError;
use crate::keymap::{KeymapFile, without_comments};

const RAW_FIELD: &str = "The raw field is the editor for that binding.";
const PICK_MODIFIER: &str = "Pick a modifier.";
const STICKY_ONE: &str = "Sticky is one modifier.";
const HOLD_ONE: &str = "Hold-then-tap is one modifier.";

/// A modifier the row can add to the selected key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Modifier {
    pub keycode: &'static str,
    pub wrap: &'static str,
    pub label: &'static str,
}

const MODIFIERS: [Modifier; 8] = [
    Modifier {
        keycode: "LSHFT",
        wrap: "LS",
        label: "Left Shift",
    },
    Modifier {
        keycode: "LCTRL",
        wrap: "LC",
        label: "Left Control",
    },
    Modifier {
        keycode: "LALT",
        wrap: "LA",
        label: "Left Alt",
    },
    Modifier {
        keycode: "LGUI",
        wrap: "LG",
        label: "Left Gui",
    },
    Modifier {
        keycode: "RSHFT",
        wrap: "RS",
        label: "Right Shift",
    },
    Modifier {
        keycode: "RCTRL",
        wrap: "RC",
        label: "Right Control",
    },
    Modifier {
        keycode: "RALT",
        wrap: "RA",
        label: "Right Alt",
    },
    Modifier {
        keycode: "RGUI",
        wrap: "RG",
        label: "Right Gui",
    },
];

/// How the selected modifiers are written into one binding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModifierStyle {
    /// `&kp LS(Q)`, nested when more than one modifier is on.
    Tap,
    /// `&sk LSHFT` when one modifier is on.
    Sticky,
    /// `&mt LSHFT Q` when one modifier is on.
    HoldTap,
}

/// Which of the eight modifiers are on. Index 0 is left Shift.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModifierSet {
    bits: u8,
}

impl ModifierSet {
    #[must_use]
    pub fn only(index: usize) -> Self {
        let mut mods = Self::default();
        mods.toggle(index);
        mods
    }

    #[must_use]
    pub fn with(indexes: &[usize]) -> Self {
        let mut mods = Self::default();
        for index in indexes {
            mods.toggle(*index);
        }
        mods
    }

    pub fn toggle(&mut self, index: usize) {
        if index < MODIFIERS.len() {
            self.bits ^= 1 << index;
        }
    }

    #[must_use]
    pub fn contains(self, index: usize) -> bool {
        index < MODIFIERS.len() && self.bits & (1 << index) != 0
    }

    fn chosen(self) -> Vec<Modifier> {
        MODIFIERS
            .into_iter()
            .enumerate()
            .filter(|(index, _)| self.contains(*index))
            .map(|(_, modifier)| modifier)
            .collect()
    }
}

/// What applying the row did. `Wrote` is the note to show, if the style had to
/// stay on the tap form. `Kept` means the file bytes did not change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModifierOutcome {
    Wrote(Option<&'static str>),
    Kept(&'static str),
}

#[must_use]
pub fn modifier_list() -> &'static [Modifier] {
    &MODIFIERS
}

impl KeymapFile {
    /// Write one modifier binding for `layer`'s key, or leave the bytes.
    ///
    /// A plain `&kp` keycode, including nested `LS`/`LC`/`LA`/`LG`/`RS`/`RC`/
    /// `RA`/`RG` wrappers, supplies the key. Anything else stays, and the
    /// caller shows [`ModifierOutcome::Kept`]. A splice that does not parse
    /// back leaves these bytes in place.
    pub fn apply_modifier(
        &mut self,
        layer: usize,
        index: usize,
        mods: ModifierSet,
        style: ModifierStyle,
    ) -> Result<ModifierOutcome, EditError> {
        let Some(current) = self.binding(layer, index) else {
            return Err(EditError::OutOfRange);
        };
        let Some(keycode) = base_keycode(current) else {
            return Ok(ModifierOutcome::Kept(RAW_FIELD));
        };
        let Some((binding, note)) = plan(&keycode, mods, style) else {
            return Ok(ModifierOutcome::Kept(PICK_MODIFIER));
        };
        self.replace_binding(layer, index, &binding)?;
        Ok(ModifierOutcome::Wrote(note))
    }
}

fn plan(
    keycode: &str,
    mods: ModifierSet,
    style: ModifierStyle,
) -> Option<(String, Option<&'static str>)> {
    let chosen = mods.chosen();
    let first = chosen.first().copied()?;
    let tap = tap_form(keycode, &chosen);
    let one = chosen.len() == 1;
    let note = match style {
        ModifierStyle::Tap => None,
        ModifierStyle::Sticky | ModifierStyle::HoldTap if one => None,
        ModifierStyle::Sticky => Some(STICKY_ONE),
        ModifierStyle::HoldTap => Some(HOLD_ONE),
    };
    let binding = match style {
        ModifierStyle::Sticky if one => format!("&sk {}", first.keycode),
        ModifierStyle::HoldTap if one => format!("&mt {} {keycode}", first.keycode),
        ModifierStyle::Tap | ModifierStyle::Sticky | ModifierStyle::HoldTap => tap,
    };
    Some((binding, note))
}

fn tap_form(keycode: &str, chosen: &[Modifier]) -> String {
    let mut body = keycode.to_owned();
    for modifier in chosen.iter().rev() {
        body = format!("{}({body})", modifier.wrap);
    }
    format!("&kp {body}")
}

fn base_keycode(binding: &str) -> Option<String> {
    let cleaned = without_comments(binding);
    let rest = cleaned.trim().strip_prefix("&kp")?.trim();
    if rest.is_empty() {
        return None;
    }
    unwrap_key(rest)
}

fn unwrap_key(text: &str) -> Option<String> {
    let text = text.trim();
    if plain_token(text) {
        return Some(text.to_owned());
    }
    let (name, _) = text.split_once('(')?;
    if !text.ends_with(')') || !is_wrap(name) {
        return None;
    }
    let inner = &text[name.len() + 1..text.len() - 1];
    unwrap_key(inner)
}

fn plain_token(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn is_wrap(name: &str) -> bool {
    MODIFIERS.iter().any(|modifier| modifier.wrap == name)
}
