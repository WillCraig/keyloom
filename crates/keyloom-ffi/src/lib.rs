//! UniFFI bridge exposing [`keyloom_keymap`] to Swift for iPadOS and macOS.
//!
//! `keyloom-keymap` keeps `unsafe_code = "forbid"`; this thin wrapper isolates
//! UniFFI's generated FFI scaffolding and provides thread-safe session handles
//! (`KeymapSession` and `PhysicalLayoutHandle`) plus catalog/label helpers.

use std::sync::{Mutex, MutexGuard, PoisonError};

use keyloom_keymap::{
    BlankBinding, DirectiveKind, EditError, EditHistory, HistoryStep, KeymapFile, LetterLayout,
    ModifierOutcome, ModifierSet, ModifierStyle, ParseError, PhysicalLayout, QuickEdit,
    QuickPreview, action_for_binding as core_action_for_binding, alt_gui_preview, function_preview,
    function_row_available, key_label as core_key_label, letter_preview,
    modifier_list as core_modifier_list, search_actions as core_search_actions,
    transparent_preview,
};
use thiserror::Error;

uniffi::setup_scaffolding!();

const BUNDLED_ADV360_INFO_JSON: &str = include_str!("../../../fixtures/adv360/info.json");
const BUNDLED_ADV360_STOCK_KEYMAP: &str = include_str!("../../../fixtures/adv360/stock.keymap");
const BUNDLED_ADV360_MOUSE_KEYMAP: &str = include_str!("../../../fixtures/adv360/mouse.keymap");

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum EditErrorKind {
    OutOfRange,
    Rejected,
    Unstable,
    Unavailable,
}

#[derive(Debug, Error, Clone, PartialEq, Eq, uniffi::Error)]
pub enum KeyloomError {
    #[error("{message}")]
    Parse { message: String },
    #[error("{message}")]
    Edit {
        kind: EditErrorKind,
        message: String,
    },
    #[error("{message}")]
    Layout { message: String },
}

impl From<ParseError> for KeyloomError {
    fn from(error: ParseError) -> Self {
        Self::Parse {
            message: error.to_string(),
        }
    }
}

impl From<EditError> for KeyloomError {
    fn from(error: EditError) -> Self {
        let kind = match error {
            EditError::OutOfRange => EditErrorKind::OutOfRange,
            EditError::Rejected => EditErrorKind::Rejected,
            EditError::Unstable => EditErrorKind::Unstable,
            EditError::Unavailable => EditErrorKind::Unavailable,
        };
        Self::Edit {
            kind,
            message: error.to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiDirectiveKind {
    Include,
    Define,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FfiDirective {
    pub kind: FfiDirectiveKind,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FfiLayerInfo {
    pub index: u32,
    pub name: String,
    pub display_name: Option<String>,
    pub is_reserved: bool,
    pub binding_count: u32,
    pub is_empty: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiBlankBinding {
    Trans,
    None,
}

impl From<FfiBlankBinding> for BlankBinding {
    fn from(value: FfiBlankBinding) -> Self {
        match value {
            FfiBlankBinding::Trans => Self::Trans,
            FfiBlankBinding::None => Self::None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FfiLayerNotice {
    pub reachable_from_base: bool,
    pub returns_to_base: bool,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FfiPhysicalKey {
    pub index: u32,
    pub legend: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub rotation_deg: f32,
    pub origin_x: f32,
    pub origin_y: f32,
    pub center_x: f32,
    pub center_y: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct FfiLayoutExtent {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FfiKeyAction {
    pub binding: String,
    pub title: String,
    pub detail: String,
    pub legend: String,
    pub group: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FfiModifier {
    pub index: u32,
    pub keycode: String,
    pub wrap: String,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiModifierStyle {
    Tap,
    Sticky,
    HoldTap,
}

impl From<FfiModifierStyle> for ModifierStyle {
    fn from(value: FfiModifierStyle) -> Self {
        match value {
            FfiModifierStyle::Tap => Self::Tap,
            FfiModifierStyle::Sticky => Self::Sticky,
            FfiModifierStyle::HoldTap => Self::HoldTap,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum FfiModifierOutcome {
    Wrote { note: Option<String> },
    Kept { reason: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiLetterLayout {
    Qwerty,
    Dvorak,
    Colemak,
}

impl From<FfiLetterLayout> for LetterLayout {
    fn from(value: FfiLetterLayout) -> Self {
        match value {
            FfiLetterLayout::Qwerty => Self::Qwerty,
            FfiLetterLayout::Dvorak => Self::Dvorak,
            FfiLetterLayout::Colemak => Self::Colemak,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FfiQuickEdit {
    pub index: u32,
    pub from: String,
    pub to: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FfiQuickPreview {
    pub changes: Vec<FfiQuickEdit>,
    pub unchanged: Vec<FfiQuickEdit>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiHistoryStep {
    Restored,
    End,
}

fn to_u32(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn to_usize(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

fn convert_preview(preview: &QuickPreview) -> FfiQuickPreview {
    let map_edit = |edit: &QuickEdit| FfiQuickEdit {
        index: to_u32(edit.index),
        from: edit.from.clone(),
        to: edit.to.clone(),
        label: edit.label(),
    };
    FfiQuickPreview {
        changes: preview.changes.iter().map(map_edit).collect(),
        unchanged: preview.unchanged.iter().map(map_edit).collect(),
    }
}

fn restore_preview(preview: &FfiQuickPreview) -> QuickPreview {
    let map_edit = |edit: &FfiQuickEdit| QuickEdit {
        index: to_usize(edit.index),
        from: edit.from.clone(),
        to: edit.to.clone(),
    };
    QuickPreview {
        changes: preview.changes.iter().map(map_edit).collect(),
        unchanged: preview.unchanged.iter().map(map_edit).collect(),
    }
}

fn convert_action(action: &keyloom_keymap::KeyAction) -> FfiKeyAction {
    FfiKeyAction {
        binding: action.binding.clone(),
        title: action.title.clone(),
        detail: action.detail.clone(),
        legend: action.legend.clone(),
        group: action.group.to_owned(),
    }
}

/// Physical keyboard geometry loaded from a QMK `info.json` layout.
#[derive(Debug, uniffi::Object)]
pub struct PhysicalLayoutHandle {
    layout: PhysicalLayout,
}

#[uniffi::export]
impl PhysicalLayoutHandle {
    #[uniffi::constructor]
    pub fn parse(json: &str) -> Result<Self, KeyloomError> {
        let layout = PhysicalLayout::parse(json).map_err(|error| KeyloomError::Layout {
            message: error.to_string(),
        })?;
        Ok(Self { layout })
    }

    #[uniffi::constructor]
    pub fn bundled_adv360() -> Result<Self, KeyloomError> {
        Self::parse(BUNDLED_ADV360_INFO_JSON)
    }

    pub fn keys(&self) -> Vec<FfiPhysicalKey> {
        self.layout
            .keys()
            .iter()
            .enumerate()
            .map(|(index, key)| {
                let (center_x, center_y) = self
                    .layout
                    .key_center(index)
                    .unwrap_or((key.x + key.w / 2.0, key.y + key.h / 2.0));
                FfiPhysicalKey {
                    index: to_u32(index),
                    legend: key.legend.clone(),
                    x: key.x,
                    y: key.y,
                    w: key.w,
                    h: key.h,
                    rotation_deg: key.rotation_deg,
                    origin_x: key.origin_x,
                    origin_y: key.origin_y,
                    center_x,
                    center_y,
                }
            })
            .collect()
    }

    pub fn key_count(&self) -> u32 {
        to_u32(self.layout.len())
    }

    pub fn extent(&self) -> FfiLayoutExtent {
        let (width, height) = self.layout.extent();
        FfiLayoutExtent { width, height }
    }

    pub fn hit_test(&self, x: f32, y: f32) -> Option<u32> {
        self.layout.hit_test(x, y).map(to_u32)
    }
}

struct SessionState {
    keymap: KeymapFile,
    history: EditHistory,
    disk_source: String,
}

/// Stateful, byte-preserving editing session backed by [`KeymapFile`] and [`EditHistory`].
#[derive(uniffi::Object)]
pub struct KeymapSession {
    state: Mutex<SessionState>,
}

impl KeymapSession {
    fn lock_state(&self) -> MutexGuard<'_, SessionState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[uniffi::export]
impl KeymapSession {
    #[uniffi::constructor]
    pub fn parse(source: &str) -> Result<Self, KeyloomError> {
        let keymap = KeymapFile::parse(source)?;
        let disk_source = keymap.source().to_owned();
        Ok(Self {
            state: Mutex::new(SessionState {
                keymap,
                history: EditHistory::new(),
                disk_source,
            }),
        })
    }

    #[uniffi::constructor]
    pub fn parse_bytes(bytes: &[u8]) -> Result<Self, KeyloomError> {
        let keymap = KeymapFile::parse_bytes(bytes)?;
        let disk_source = keymap.source().to_owned();
        Ok(Self {
            state: Mutex::new(SessionState {
                keymap,
                history: EditHistory::new(),
                disk_source,
            }),
        })
    }

    pub fn source(&self) -> String {
        self.lock_state().keymap.source().to_owned()
    }

    pub fn source_bytes(&self) -> Vec<u8> {
        self.lock_state().keymap.source().as_bytes().to_vec()
    }

    pub fn mark_saved(&self) {
        let mut state = self.lock_state();
        let current = state.keymap.source().to_owned();
        state.disk_source = current;
    }

    pub fn has_unsaved_changes(&self) -> bool {
        let state = self.lock_state();
        state.keymap.source() != state.disk_source
    }

    pub fn layers(&self) -> Vec<FfiLayerInfo> {
        let state = self.lock_state();
        state
            .keymap
            .layers()
            .iter()
            .enumerate()
            .map(|(index, layer)| FfiLayerInfo {
                index: to_u32(index),
                name: layer.name().to_owned(),
                display_name: layer.display_name().map(str::to_owned),
                is_reserved: layer.is_reserved(),
                binding_count: to_u32(layer.len()),
                is_empty: layer.is_empty(),
            })
            .collect()
    }

    pub fn directives(&self) -> Vec<FfiDirective> {
        let state = self.lock_state();
        state
            .keymap
            .directives()
            .iter()
            .map(|directive| FfiDirective {
                kind: match directive.kind() {
                    DirectiveKind::Include => FfiDirectiveKind::Include,
                    DirectiveKind::Define => FfiDirectiveKind::Define,
                },
                text: directive.text().to_owned(),
            })
            .collect()
    }

    pub fn binding(&self, layer: u32, index: u32) -> Option<String> {
        let state = self.lock_state();
        state
            .keymap
            .binding(to_usize(layer), to_usize(index))
            .map(str::to_owned)
    }

    pub fn layer_bindings(&self, layer: u32) -> Vec<String> {
        let state = self.lock_state();
        let layer_idx = to_usize(layer);
        let Some(info) = state.keymap.layers().get(layer_idx) else {
            return Vec::new();
        };
        (0..info.len())
            .map(|index| {
                state
                    .keymap
                    .binding(layer_idx, index)
                    .unwrap_or("")
                    .to_owned()
            })
            .collect()
    }

    pub fn matches_layout_len(&self, layout_len: u32) -> bool {
        self.lock_state()
            .keymap
            .matches_layout_len(to_usize(layout_len))
    }

    pub fn replace_binding(
        &self,
        layer: u32,
        index: u32,
        new_text: &str,
    ) -> Result<bool, KeyloomError> {
        let mut state = self.lock_state();
        let before = state.keymap.source().to_owned();
        state
            .keymap
            .replace_binding(to_usize(layer), to_usize(index), new_text)?;
        let changed = state.keymap.source() != before;
        let after = state.keymap.source().to_owned();
        state.history.record(&before, &after);
        Ok(changed)
    }

    pub fn apply_modifier(
        &self,
        layer: u32,
        index: u32,
        modifier_indices: Vec<u32>,
        style: FfiModifierStyle,
    ) -> Result<FfiModifierOutcome, KeyloomError> {
        let mut state = self.lock_state();
        let indexes: Vec<usize> = modifier_indices.into_iter().map(to_usize).collect();
        let mods = ModifierSet::with(&indexes);
        let before = state.keymap.source().to_owned();
        let outcome =
            state
                .keymap
                .apply_modifier(to_usize(layer), to_usize(index), mods, style.into())?;
        match outcome {
            ModifierOutcome::Wrote(note) => {
                let after = state.keymap.source().to_owned();
                state.history.record(&before, &after);
                Ok(FfiModifierOutcome::Wrote {
                    note: note.map(str::to_owned),
                })
            }
            ModifierOutcome::Kept(reason) => Ok(FfiModifierOutcome::Kept {
                reason: reason.to_owned(),
            }),
        }
    }

    pub fn fill_layer(&self, target: u32, source: u32) -> Result<FfiLayerNotice, KeyloomError> {
        let mut state = self.lock_state();
        let before = state.keymap.source().to_owned();
        let notice = state
            .keymap
            .fill_layer(to_usize(target), to_usize(source))?;
        let after = state.keymap.source().to_owned();
        state.history.record(&before, &after);
        Ok(FfiLayerNotice {
            reachable_from_base: notice.reachable_from_base,
            returns_to_base: notice.returns_to_base,
            warning: notice.warning().map(str::to_owned),
        })
    }

    pub fn rename_layer(&self, layer: u32, display_name: &str) -> Result<(), KeyloomError> {
        let mut state = self.lock_state();
        let before = state.keymap.source().to_owned();
        state.keymap.rename_layer(to_usize(layer), display_name)?;
        let after = state.keymap.source().to_owned();
        state.history.record(&before, &after);
        Ok(())
    }

    pub fn clear_layer(
        &self,
        layer: u32,
        blank: FfiBlankBinding,
    ) -> Result<FfiLayerNotice, KeyloomError> {
        let mut state = self.lock_state();
        let before = state.keymap.source().to_owned();
        let notice = state.keymap.clear_layer(to_usize(layer), blank.into())?;
        let after = state.keymap.source().to_owned();
        state.history.record(&before, &after);
        Ok(FfiLayerNotice {
            reachable_from_base: notice.reachable_from_base,
            returns_to_base: notice.returns_to_base,
            warning: notice.warning().map(str::to_owned),
        })
    }

    pub fn preview_letters(
        &self,
        layout: &PhysicalLayoutHandle,
        layer: u32,
        letters: FfiLetterLayout,
    ) -> Result<FfiQuickPreview, KeyloomError> {
        let state = self.lock_state();
        let preview = letter_preview(
            &state.keymap,
            &layout.layout,
            to_usize(layer),
            letters.into(),
        )?;
        Ok(convert_preview(&preview))
    }

    pub fn preview_alt_gui(&self, layer: u32) -> Result<FfiQuickPreview, KeyloomError> {
        let state = self.lock_state();
        let preview = alt_gui_preview(&state.keymap, to_usize(layer))?;
        Ok(convert_preview(&preview))
    }

    pub fn function_row_available(&self) -> bool {
        function_row_available(&self.lock_state().keymap)
    }

    pub fn preview_function_row(&self, layer: u32) -> Result<FfiQuickPreview, KeyloomError> {
        let state = self.lock_state();
        let preview = function_preview(&state.keymap, to_usize(layer))?;
        Ok(convert_preview(&preview))
    }

    pub fn preview_transparent(&self, layer: u32) -> Result<FfiQuickPreview, KeyloomError> {
        let state = self.lock_state();
        let preview = transparent_preview(&state.keymap, to_usize(layer))?;
        Ok(convert_preview(&preview))
    }

    pub fn apply_quick(&self, layer: u32, preview: &FfiQuickPreview) -> Result<bool, KeyloomError> {
        let mut state = self.lock_state();
        let before = state.keymap.source().to_owned();
        let core_preview = restore_preview(preview);
        state.keymap.apply_quick(to_usize(layer), &core_preview)?;
        let changed = state.keymap.source() != before;
        let after = state.keymap.source().to_owned();
        state.history.record(&before, &after);
        Ok(changed)
    }

    pub fn undo(&self) -> Result<FfiHistoryStep, KeyloomError> {
        let mut state = self.lock_state();
        let SessionState {
            keymap, history, ..
        } = &mut *state;
        let step = history.undo(keymap)?;
        Ok(match step {
            HistoryStep::Restored => FfiHistoryStep::Restored,
            HistoryStep::End => FfiHistoryStep::End,
        })
    }

    pub fn redo(&self) -> Result<FfiHistoryStep, KeyloomError> {
        let mut state = self.lock_state();
        let SessionState {
            keymap, history, ..
        } = &mut *state;
        let step = history.redo(keymap)?;
        Ok(match step {
            HistoryStep::Restored => FfiHistoryStep::Restored,
            HistoryStep::End => FfiHistoryStep::End,
        })
    }

    pub fn undo_available(&self) -> u32 {
        to_u32(self.lock_state().history.undo_available())
    }

    pub fn redo_available(&self) -> u32 {
        to_u32(self.lock_state().history.redo_available())
    }
}

#[uniffi::export]
pub fn key_label(binding: &str) -> String {
    core_key_label(binding)
}

#[uniffi::export]
pub fn search_actions(query: &str) -> Vec<FfiKeyAction> {
    core_search_actions(query)
        .into_iter()
        .map(convert_action)
        .collect()
}

#[uniffi::export]
pub fn action_for_binding(binding: &str) -> Option<FfiKeyAction> {
    core_action_for_binding(binding).map(convert_action)
}

#[uniffi::export]
pub fn modifier_list() -> Vec<FfiModifier> {
    core_modifier_list()
        .iter()
        .enumerate()
        .map(|(index, modifier)| FfiModifier {
            index: to_u32(index),
            keycode: modifier.keycode.to_owned(),
            wrap: modifier.wrap.to_owned(),
            label: modifier.label.to_owned(),
        })
        .collect()
}

#[uniffi::export]
pub fn bundled_stock_keymap() -> String {
    BUNDLED_ADV360_STOCK_KEYMAP.to_owned()
}

#[uniffi::export]
pub fn bundled_mouse_keymap() -> String {
    BUNDLED_ADV360_MOUSE_KEYMAP.to_owned()
}
