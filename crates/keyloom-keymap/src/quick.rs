//! Previews of a layout change. Nothing is written until [`KeymapFile::apply_quick`].
//!
//! Letter layouts use the `info.json` legend as the key's QWERTY position.
//! A key moves only when that legend is one letter and the binding is `&kp`
//! of the same letter. Alt/Gui, the function row, and transparent follow
//! the exact bindings named by the caller.

use crate::error::EditError;
use crate::keymap::KeymapFile;
use crate::layout::PhysicalLayout;

/// Which letter layout to preview. The legend is the QWERTY position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LetterLayout {
    Qwerty,
    Dvorak,
    Colemak,
}

/// One binding a preview would write, or a letter key it would leave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuickEdit {
    pub index: usize,
    pub from: String,
    pub to: String,
}

impl QuickEdit {
    #[must_use]
    pub fn label(&self) -> String {
        if self.from == self.to {
            format!("{} unchanged", self.from)
        } else {
            format!("{} -> {}", self.from, self.to)
        }
    }
}

/// The from/to list an action shows before Apply.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QuickPreview {
    pub changes: Vec<QuickEdit>,
    pub unchanged: Vec<QuickEdit>,
}

// Colemak and Dvorak results for QWERTY letters A through Z.
// Punctuation is the US symbol that stock `keys.h` names.
const COLEMAK: [char; 26] = [
    'A', 'B', 'C', 'S', 'F', 'T', 'D', 'H', 'U', 'N', 'E', 'I', 'M', 'K', 'Y', ';', 'Q', 'P', 'R',
    'G', 'L', 'V', 'W', 'X', 'J', 'Z',
];
const DVORAK: [char; 26] = [
    'A', 'X', 'J', 'E', '.', 'U', 'I', 'D', 'C', 'H', 'T', 'N', 'M', 'B', 'R', 'L', '\'', 'P', 'O',
    'Y', 'G', 'K', ',', 'Q', 'F', ';',
];

/// Preview QWERTY, Dvorak, or Colemak on `layer`.
pub fn letter_preview(
    file: &KeymapFile,
    layout: &PhysicalLayout,
    layer: usize,
    letters: LetterLayout,
) -> Result<QuickPreview, EditError> {
    if file.layers().get(layer).is_none() {
        return Err(EditError::OutOfRange);
    }
    let mut preview = QuickPreview::default();
    for (index, key) in layout.keys().iter().enumerate() {
        let Some(letter) = legend_letter(&key.legend) else {
            continue;
        };
        let Some(current) = file.binding(layer, index) else {
            continue;
        };
        let edit = QuickEdit {
            index,
            from: current.to_owned(),
            to: current.to_owned(),
        };
        if current.trim() == format!("&kp {letter}") {
            let to = binding_for(mapped(letters, letter));
            if to != current.trim() {
                preview.changes.push(QuickEdit {
                    index,
                    from: current.to_owned(),
                    to,
                });
                continue;
            }
        }
        preview.unchanged.push(edit);
    }
    Ok(preview)
}

/// Swap exact `&kp LALT` with `&kp LGUI`, and `&kp RALT` with `&kp RGUI`.
pub fn alt_gui_preview(file: &KeymapFile, layer: usize) -> Result<QuickPreview, EditError> {
    let bindings = bindings(file, layer)?;
    let mut preview = QuickPreview::default();
    for (index, current) in bindings {
        let Some(to) = alt_gui_swap(current.trim()) else {
            continue;
        };
        preview.changes.push(QuickEdit {
            index,
            from: current.to_owned(),
            to: to.to_owned(),
        });
    }
    Ok(preview)
}

/// True when the layer node `fn` has each of `&kp F1` through `&kp F12` once.
#[must_use]
pub fn function_row_available(file: &KeymapFile) -> bool {
    fn_keys(file).is_some()
}

/// Copy `&kp F1` through `&kp F12` from the `fn` node onto the same indexes.
/// `&tog` and `&mo` on the current layer stay.
pub fn function_preview(file: &KeymapFile, layer: usize) -> Result<QuickPreview, EditError> {
    if file.layers().get(layer).is_none() {
        return Err(EditError::OutOfRange);
    }
    let Some(keys) = fn_keys(file) else {
        return Ok(QuickPreview::default());
    };
    let mut preview = QuickPreview::default();
    for (index, text) in keys {
        let Some(current) = file.binding(layer, index) else {
            continue;
        };
        if is_layer_switch(current) {
            preview.unchanged.push(QuickEdit {
                index,
                from: current.to_owned(),
                to: current.to_owned(),
            });
            continue;
        }
        if current.trim() == text {
            continue;
        }
        preview.changes.push(QuickEdit {
            index,
            from: current.to_owned(),
            to: text,
        });
    }
    Ok(preview)
}

/// Set every binding on `layer` to `&trans`.
pub fn transparent_preview(file: &KeymapFile, layer: usize) -> Result<QuickPreview, EditError> {
    let bindings = bindings(file, layer)?;
    let mut preview = QuickPreview::default();
    for (index, current) in bindings {
        let edit = QuickEdit {
            index,
            from: current.to_owned(),
            to: "&trans".to_owned(),
        };
        if current.trim() == "&trans" {
            preview.unchanged.push(QuickEdit {
                to: current.to_owned(),
                ..edit
            });
        } else {
            preview.changes.push(edit);
        }
    }
    Ok(preview)
}

impl KeymapFile {
    /// Write `preview.changes` as one splice. A failure leaves these bytes.
    pub fn apply_quick(&mut self, layer: usize, preview: &QuickPreview) -> Result<(), EditError> {
        for edit in &preview.changes {
            if self.binding(layer, edit.index) != Some(edit.from.as_str()) {
                return Err(EditError::Unstable);
            }
        }
        let edits = preview
            .changes
            .iter()
            .filter(|edit| edit.from != edit.to)
            .map(|edit| (edit.index, edit.to.as_str()))
            .collect::<Vec<_>>();
        self.replace_bindings(layer, &edits)
    }
}

fn bindings(file: &KeymapFile, layer: usize) -> Result<Vec<(usize, &str)>, EditError> {
    let count = file.layers().get(layer).ok_or(EditError::OutOfRange)?.len();
    Ok((0..count)
        .filter_map(|index| file.binding(layer, index).map(|text| (index, text)))
        .collect())
}

fn legend_letter(legend: &str) -> Option<char> {
    let mut chars = legend.trim().chars();
    let letter = chars.next()?;
    if chars.next().is_some() || !letter.is_ascii_alphabetic() {
        return None;
    }
    Some(letter.to_ascii_uppercase())
}

fn mapped(layout: LetterLayout, letter: char) -> char {
    let index = usize::from(letter as u8 - b'A');
    match layout {
        LetterLayout::Qwerty => letter,
        LetterLayout::Colemak => COLEMAK.get(index).copied().unwrap_or(letter),
        LetterLayout::Dvorak => DVORAK.get(index).copied().unwrap_or(letter),
    }
}

fn binding_for(symbol: char) -> String {
    match symbol {
        ';' => "&kp SEMI".to_owned(),
        ',' => "&kp COMMA".to_owned(),
        '.' => "&kp DOT".to_owned(),
        '\'' => "&kp SQT".to_owned(),
        '/' => "&kp FSLH".to_owned(),
        _ => format!("&kp {symbol}"),
    }
}

fn alt_gui_swap(binding: &str) -> Option<&'static str> {
    match binding {
        "&kp LALT" => Some("&kp LGUI"),
        "&kp LGUI" => Some("&kp LALT"),
        "&kp RALT" => Some("&kp RGUI"),
        "&kp RGUI" => Some("&kp RALT"),
        _ => None,
    }
}

fn is_layer_switch(binding: &str) -> bool {
    matches!(binding.split_whitespace().next(), Some("&tog" | "&mo"))
}

fn fn_keys(file: &KeymapFile) -> Option<Vec<(usize, String)>> {
    let layer = file.layers().iter().position(|item| item.name() == "fn")?;
    let mut found = Vec::with_capacity(12);
    for number in 1..=12 {
        let text = format!("&kp F{number}");
        let mut matches = (0..file.layers()[layer].len()).filter(|index| {
            file.binding(layer, *index)
                .is_some_and(|binding| binding.trim() == text)
        });
        let index = matches.next()?;
        if matches.next().is_some() {
            return None;
        }
        found.push((index, text));
    }
    Some(found)
}
