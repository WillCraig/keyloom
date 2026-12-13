//! Previews of replacing the whole open file with another keymap.
//!
//! The preview names every binding and layer-name change before anything
//! changes. Applying swaps the candidate bytes in as one splice, so the
//! caller can record it as a single undo step. A preview built from bytes
//! the file no longer holds applies nothing.

use crate::error::EditError;
use crate::keymap::KeymapFile;

/// One binding that differs between the open file and the candidate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BindingChange {
    /// Index of the layer in the candidate (shared layers keep their index).
    pub layer: usize,
    /// Display name of the candidate layer, or its node name.
    pub layer_name: String,
    /// Index of the key within the layer.
    pub index: usize,
    /// Binding in the open file. Empty when the key is new.
    pub from: String,
    /// Binding in the candidate. Empty when the key is gone.
    pub to: String,
}

impl BindingChange {
    #[must_use]
    pub fn label(&self) -> String {
        format!(
            "{} key {}: {} -> {}",
            self.layer_name,
            self.index,
            or_none(&self.from),
            or_none(&self.to)
        )
    }
}

/// How one layer entry differs between the open file and the candidate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerChangeKind {
    Added,
    Removed,
    Renamed,
}

/// One added, removed, or renamed layer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayerChange {
    pub index: usize,
    pub kind: LayerChangeKind,
    /// Name in the open file. Empty for an added layer.
    pub from: String,
    /// Name in the candidate. Empty for a removed layer.
    pub to: String,
}

impl LayerChange {
    #[must_use]
    pub fn label(&self) -> String {
        match self.kind {
            LayerChangeKind::Added => format!("Layer {} added: {}", self.index, self.to),
            LayerChangeKind::Removed => format!("Layer {} removed: {}", self.index, self.from),
            LayerChangeKind::Renamed => {
                format!("Layer {} renamed: {} -> {}", self.index, self.from, self.to)
            }
        }
    }
}

/// The from/to list a whole-file replace shows before it applies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplacePreview {
    pub candidate: KeymapFile,
    pub bindings: Vec<BindingChange>,
    pub layers: Vec<LayerChange>,
    /// True when the candidate bytes are the open bytes.
    pub identical: bool,
    before: String,
}

impl ReplacePreview {
    #[must_use]
    pub fn change_count(&self) -> usize {
        self.bindings.len() + self.layers.len()
    }
}

/// Compare `candidate` against `current`, layer by layer, key by key.
/// Layers pair by position. A layer only in the candidate is added, one
/// only in `current` is removed, and a pair with different names is
/// renamed. Binding changes are listed only for layers present in both.
#[must_use]
pub fn replace_preview(current: &KeymapFile, candidate: &KeymapFile) -> ReplacePreview {
    let shared = current.layers().len().min(candidate.layers().len());
    let mut bindings = Vec::new();
    let mut layers = Vec::new();
    for index in 0..shared {
        let (before, after) = (&current.layers()[index], &candidate.layers()[index]);
        let from_name = layer_label(before);
        let to_name = layer_label(after);
        if from_name != to_name {
            layers.push(LayerChange {
                index,
                kind: LayerChangeKind::Renamed,
                from: from_name,
                to: to_name.clone(),
            });
        }
        let count = before.len().max(after.len());
        for key in 0..count {
            let from = current.binding(index, key).unwrap_or("");
            let to = candidate.binding(index, key).unwrap_or("");
            if from != to {
                bindings.push(BindingChange {
                    layer: index,
                    layer_name: to_name.clone(),
                    index: key,
                    from: from.to_owned(),
                    to: to.to_owned(),
                });
            }
        }
    }
    for index in shared..candidate.layers().len() {
        layers.push(LayerChange {
            index,
            kind: LayerChangeKind::Added,
            from: String::new(),
            to: layer_label(&candidate.layers()[index]),
        });
    }
    for index in shared..current.layers().len() {
        layers.push(LayerChange {
            index,
            kind: LayerChangeKind::Removed,
            from: layer_label(&current.layers()[index]),
            to: String::new(),
        });
    }
    ReplacePreview {
        identical: current.source() == candidate.source(),
        candidate: candidate.clone(),
        bindings,
        layers,
        before: current.source().to_owned(),
    }
}

impl KeymapFile {
    /// Put the candidate bytes in place of these bytes, as one splice.
    /// The preview must come from the bytes still in the file; a stale
    /// preview, or one whose candidate no longer parses, changes nothing.
    pub fn apply_replace(&mut self, preview: &ReplacePreview) -> Result<(), EditError> {
        if self.source() != preview.before {
            return Err(EditError::Unstable);
        }
        let parsed = Self::parse(preview.candidate.source()).map_err(|_| EditError::Unstable)?;
        *self = parsed;
        Ok(())
    }
}

fn layer_label(layer: &crate::keymap::Layer) -> String {
    layer
        .display_name()
        .unwrap_or_else(|| layer.name())
        .to_owned()
}

fn or_none(text: &str) -> &str {
    if text.is_empty() { "(none)" } else { text }
}

#[cfg(test)]
mod tests {
    use crate::error::EditError;
    use crate::keymap::KeymapFile;
    use crate::replace::{LayerChangeKind, replace_preview};

    const CURRENT: &str = r#"
/ {
    keymap {
        compatible = "zmk,keymap";
        default_layer {
            display-name = "Base";
            bindings = < &kp A &kp B >;
        };
        fn_layer {
            display-name = "Fn";
            bindings = < &kp C >;
        };
    };
};
"#;

    const CANDIDATE: &str = r#"/* candidate comment */
 / {
    keymap {
        compatible = "zmk,keymap";
        default_layer {
            display-name = "Home";
            bindings = < &kp A &kp Z &kp Y >;
        };
        fn_layer {
            display-name = "Fn";
            bindings = < &kp C >;
        };
        extra {
            display-name = "Nav";
            bindings = < &kp N >;
        };
    };
};
"#;

    #[test]
    fn preview_names_binding_rename_and_added_layer_changes() {
        let current = KeymapFile::parse(CURRENT).unwrap();
        let candidate = KeymapFile::parse(CANDIDATE).unwrap();
        let preview = replace_preview(&current, &candidate);
        assert!(!preview.identical);
        assert_eq!(preview.change_count(), 4);
        assert_eq!(
            preview
                .layers
                .iter()
                .map(super::LayerChange::label)
                .collect::<Vec<_>>(),
            ["Layer 0 renamed: Base -> Home", "Layer 2 added: Nav"]
        );
        assert_eq!(preview.layers[1].kind, LayerChangeKind::Added);
        assert_eq!(
            preview
                .bindings
                .iter()
                .map(super::BindingChange::label)
                .collect::<Vec<_>>(),
            ["Home key 1: &kp B -> &kp Z", "Home key 2: (none) -> &kp Y"]
        );
        assert_eq!(preview.bindings[0].layer, 0);
        assert_eq!(preview.bindings[0].index, 1);
    }

    #[test]
    fn preview_names_a_removed_layer() {
        let current = KeymapFile::parse(CANDIDATE).unwrap();
        let candidate = KeymapFile::parse(CURRENT).unwrap();
        let preview = replace_preview(&current, &candidate);
        assert_eq!(
            preview
                .layers
                .iter()
                .map(super::LayerChange::label)
                .collect::<Vec<_>>(),
            ["Layer 0 renamed: Home -> Base", "Layer 2 removed: Nav"]
        );
        assert!(
            preview
                .bindings
                .iter()
                .any(|change| change.label() == "Base key 2: &kp Y -> (none)")
        );
    }

    #[test]
    fn layers_without_display_names_use_their_node_names() {
        let current = KeymapFile::parse(
            "/ {\n    keymap {\n        default_layer {\n            bindings = < &kp A >;\n        };\n    };\n};\n",
        )
        .unwrap();
        let candidate = KeymapFile::parse(
            "/ {\n    keymap {\n        default_layer {\n            bindings = < &kp B >;\n        };\n        extra {\n            bindings = < &kp C >;\n        };\n    };\n};\n",
        )
        .unwrap();
        let preview = replace_preview(&current, &candidate);
        assert_eq!(
            preview.bindings[0].label(),
            "default_layer key 0: &kp A -> &kp B"
        );
        assert_eq!(preview.layers[0].label(), "Layer 1 added: extra");
    }

    #[test]
    fn identical_bytes_preview_as_no_change() {
        let current = KeymapFile::parse(CURRENT).unwrap();
        let preview = replace_preview(&current, &current.clone());
        assert!(preview.identical);
        assert_eq!(preview.change_count(), 0);
    }

    #[test]
    fn comment_only_bytes_are_not_identical_but_change_no_bindings() {
        let current = KeymapFile::parse(CURRENT).unwrap();
        let commented = format!("/* rewritten */\n{CURRENT}");
        let candidate = KeymapFile::parse(&commented).unwrap();
        let preview = replace_preview(&current, &candidate);
        assert!(!preview.identical);
        assert_eq!(preview.change_count(), 0);
        let mut file = current.clone();
        file.apply_replace(&preview).unwrap();
        assert_eq!(file.source(), commented);
    }

    #[test]
    fn apply_replace_swaps_the_whole_file() {
        let mut file = KeymapFile::parse(CURRENT).unwrap();
        let candidate = KeymapFile::parse(CANDIDATE).unwrap();
        let preview = replace_preview(&file, &candidate);
        file.apply_replace(&preview).unwrap();
        assert_eq!(file.source(), CANDIDATE);
        assert_eq!(file.layers().len(), 3);
        assert_eq!(file.binding(2, 0), Some("&kp N"));
    }

    #[test]
    fn a_stale_preview_applies_nothing() {
        let mut file = KeymapFile::parse(CURRENT).unwrap();
        let candidate = KeymapFile::parse(CANDIDATE).unwrap();
        let preview = replace_preview(&file, &candidate);
        file.replace_binding(0, 0, "&kp Q").unwrap();
        let before = file.source().to_owned();
        assert_eq!(file.apply_replace(&preview), Err(EditError::Unstable));
        assert_eq!(file.source(), before);
    }
}
