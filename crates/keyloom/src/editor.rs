use std::path::{Path, PathBuf};

use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Bounds, Context, Entity, FocusHandle, IntoElement, KeyBinding, ParentElement, Point,
    PromptLevel, Render, Role, SharedString, Styled, Subscription, TestSupportExt as _,
    TitlebarOptions, Window, WindowBounds, WindowOptions, div, px, rgb, size,
};
use keyloom_keymap::{
    BlankBinding, EditError, EditHistory, HistoryStep, KeymapFile, Layer, LetterLayout,
    ModifierOutcome, ModifierSet, ModifierStyle, ParseError, PhysicalLayout, QuickPreview,
    ReplacePreview, action_for_binding, alt_gui_preview, describe_binding, function_preview,
    function_row_available, key_label, letter_preview, modifier_list, replace_preview,
    search_actions, transparent_preview,
};

const UNIT: f32 = 50.0;
const GAP: f32 = 5.0;
const PAD: f32 = 24.0;
const CANVAS: u32 = 0x0014_141a;
const BAR: u32 = 0x001c_1b22;
const KEY: u32 = 0x002a_2833;
const KEY_EDGE: u32 = 0x003c_3948;
const KEY_CHOSEN: u32 = 0x003d_3424;
const ACCENT: u32 = 0x00e2_a14a;
const INK: u32 = 0x00f4_f0e6;
const INK_ON_ACCENT: u32 = 0x001a_140c;
const HINT: &str = "Type a plain name. Save changes only the selected key.";
const GUIDE_STEPS: [&str; 4] = [
    "Open a keymap.",
    "Click a key.",
    "Type a plain name such as equals, then press Enter.",
    "Save.",
];
const DISK_UNCHANGED: &str = "The file on disk is unchanged.";
const BUNDLED_STOCK: &str = include_str!("../../../fixtures/adv360/stock.keymap");
const BUNDLED_STOCK_SOURCE: &str = "the bundled V3.0 stock keymap (fixtures/adv360/stock.keymap \
     in the repo, not the firmware on the keyboard)";
/// Binding rows shown before the rest collapse into the change count.
const REPLACE_ROW_CAP: usize = 40;
const BUNDLED_LAYOUT: &str = "The bundled Advantage360 layout is in use.";
const ZOOM_MIN: f32 = 0.5;
const ZOOM_MAX: f32 = 2.5;
const ZOOM_STEP: f32 = 1.25;

/// Left and Right move between keys. Undo and Redo use the platform chords.
/// The context is the board, not an ancestor of Find or Binding, so those
/// fields keep the caret and their own undo.
const BOARD: &str = "Keyloom";

gpui_kit::actions!(
    keyloom,
    [SelectPrevious, SelectNext, UndoHistory, RedoHistory]
);

struct Pick {
    binding: String,
    title: String,
    detail: String,
}

/// A whole-file replacement waiting for Replace or Cancel. `source` names
/// where the candidate came from; the open path never changes.
#[derive(Clone)]
struct PendingReplace {
    preview: ReplacePreview,
    source: String,
}

pub struct Editor {
    path: PathBuf,
    keymap: KeymapFile,
    history: EditHistory,
    layout: PhysicalLayout,
    layer: usize,
    selected: Option<usize>,
    preview: Option<QuickPreview>,
    replacement: Option<PendingReplace>,
    mods: ModifierSet,
    binding: Entity<InputState>,
    layer_name: Entity<InputState>,
    search: Entity<InputState>,
    replace_path: Entity<InputState>,
    shown_query: Option<String>,
    matches: Vec<Pick>,
    status: SharedString,
    show_guide: bool,
    focus: FocusHandle,
    /// Bytes last loaded or last saved. The window can differ from this again.
    disk: String,
    bundled: bool,
    scale: f32,
    _search_sub: Subscription,
    _replace_sub: Subscription,
}

impl Editor {
    pub fn open(
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Self, String> {
        let keymap_text = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
        let keymap = KeymapFile::parse(&keymap_text).map_err(|error| error.to_string())?;
        let (layout, bundled) = load_layout(&path)?;
        bind_board_keys(cx);
        let focus = cx.focus_handle().tab_stop(true);
        let disk = keymap.source().to_owned();
        let binding = cx.new(|cx| InputState::new(window, cx).placeholder("Binding"));
        let initial_name = keymap
            .layers()
            .first()
            .and_then(|layer| layer.display_name())
            .unwrap_or("")
            .to_owned();
        let layer_name = cx.new(|cx| InputState::new(window, cx).placeholder("Layer name"));
        layer_name.update(cx, |state, cx| {
            state.set_value(SharedString::from(initial_name), window, cx);
        });
        let search =
            cx.new(|cx| InputState::new(window, cx).placeholder("backspace, equals, layer"));
        let search_sub = cx.subscribe_in(
            &search,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                // Typed text, including a composition, is read in render.
                // `Change` does not fire for marked text.
                InputEvent::Change | InputEvent::Focus | InputEvent::Blur => {}
                InputEvent::PressEnter { .. } => this.apply_first(window, cx),
            },
        );
        let replace_path =
            cx.new(|cx| InputState::new(window, cx).placeholder("Path to a .keymap file"));
        let replace_sub = cx.subscribe_in(
            &replace_path,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    this.begin_replace_from_path(window, cx);
                }
            },
        );
        let show_guide = !guide_is_dismissed(&path);
        let mut editor = Self {
            path,
            keymap,
            history: EditHistory::new(),
            layout,
            layer: 0,
            selected: None,
            preview: None,
            replacement: None,
            mods: ModifierSet::default(),
            binding,
            layer_name,
            search,
            replace_path,
            shown_query: None,
            matches: Vec::new(),
            status: "Open".into(),
            show_guide,
            focus,
            disk,
            bundled,
            scale: 1.0,
            _search_sub: search_sub,
            _replace_sub: replace_sub,
        };
        editor.sync_search(cx);
        editor.focus.focus(window, cx);
        editor.status = editor.opening_status().into();
        let view = cx.entity().downgrade();
        window.on_window_should_close(cx, move |_window, cx| {
            view.update_in(cx, Editor::request_close).unwrap_or(true)
        });
        Ok(editor)
    }

    fn key_place(&self, index: usize) -> String {
        let name = self
            .keymap
            .layers()
            .get(self.layer)
            .map_or("This layer", |layer| {
                layer.display_name().unwrap_or_else(|| layer.name())
            });
        format!("{name} key {index}")
    }

    fn layout_mismatch(&self) -> String {
        layout_mismatch_for(&self.keymap, self.layout.len())
    }

    fn opening_status(&self) -> String {
        let mismatch = if self.keymap.matches_layout_len(self.layout.len()) {
            None
        } else {
            Some(self.layout_mismatch())
        };
        match (self.bundled, mismatch) {
            (false, None) => "Open".to_owned(),
            (false, Some(mismatch)) => mismatch,
            (true, None) => BUNDLED_LAYOUT.to_owned(),
            (true, Some(mismatch)) => format!("{BUNDLED_LAYOUT} {mismatch}"),
        }
    }

    /// When the window bytes differ from the last load or save, say the file
    /// on disk was not written.
    fn report(&self, message: &str) -> SharedString {
        if self.keymap.source() == self.disk {
            message.to_owned().into()
        } else {
            format!("{message}. {DISK_UNCHANGED}").into()
        }
    }

    fn field_text(&self, cx: &App) -> String {
        self.binding.read(cx).value().to_string()
    }

    fn commit_field(&mut self, cx: &App) -> bool {
        let Some(index) = self.selected else {
            return true;
        };
        let text = self.field_text(cx);
        let before = self.keymap.source().to_owned();
        match self.keymap.replace_binding(self.layer, index, &text) {
            Ok(()) => {
                self.history.record(&before, self.keymap.source());
                if self.keymap.source() != before {
                    self.status = self.report("Edited");
                }
                true
            }
            Err(
                error @ (EditError::Rejected(_) | EditError::Unstable | EditError::Unavailable),
            ) => {
                self.status = self.report(&format!(
                    "{}: {error}. The file was not written.",
                    self.key_place(index)
                ));
                false
            }
            Err(EditError::OutOfRange) => true,
        }
    }

    fn select_key(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.choose_key(index, true, window, cx);
    }

    /// A click focuses Binding. A keyboard move commits the same way, then
    /// leaves focus on the board so the next arrow still moves.
    fn choose_key(
        &mut self,
        index: usize,
        focus_field: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.keymap.binding(self.layer, index).is_none() {
            self.status = self.report("No binding on this layer");
            cx.notify();
            return;
        }
        if !self.commit_field(cx) {
            self.binding.update(cx, |state, cx| state.focus(window, cx));
            cx.notify();
            return;
        }
        self.selected = Some(index);
        self.mods = ModifierSet::default();
        let text = self
            .keymap
            .binding(self.layer, index)
            .unwrap_or("")
            .to_owned();
        self.binding.update(cx, |state, cx| {
            state.set_value(SharedString::from(text), window, cx);
            state.select_all(window, cx);
            if focus_field {
                state.focus(window, cx);
            }
        });
        if !focus_field {
            self.focus.focus(window, cx);
        }
        cx.notify();
    }

    fn select_previous(&mut self, _: &SelectPrevious, window: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(false, window, cx);
    }

    fn select_next(&mut self, _: &SelectNext, window: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(true, window, cx);
    }

    fn undo_history(&mut self, _: &UndoHistory, window: &mut Window, cx: &mut Context<Self>) {
        self.undo(window, cx);
    }

    fn redo_history(&mut self, _: &RedoHistory, window: &mut Window, cx: &mut Context<Self>) {
        self.redo(window, cx);
    }

    fn move_selection(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(target) = neighbor(&self.binding_indexes(), self.selected, forward) else {
            self.selected = None;
            self.status = self.report("No binding on this layer");
            cx.notify();
            return;
        };
        self.choose_key(target, false, window, cx);
    }

    fn binding_indexes(&self) -> Vec<usize> {
        (0..self.layout.len())
            .filter(|index| self.keymap.binding(self.layer, *index).is_some())
            .collect()
    }

    fn select_layer(&mut self, layer: usize, window: &mut Window, cx: &mut Context<Self>) {
        if !self.commit_field(cx) {
            cx.notify();
            return;
        }
        self.layer = layer;
        self.selected = None;
        self.preview = None;
        self.mods = ModifierSet::default();
        let name = self
            .keymap
            .layers()
            .get(layer)
            .and_then(|item| item.display_name())
            .unwrap_or("")
            .to_owned();
        self.layer_name.update(cx, |state, cx| {
            state.set_value(SharedString::from(name), window, cx);
        });
        cx.notify();
    }

    fn show_preview(&mut self, preview: QuickPreview, cx: &mut Context<Self>) {
        self.preview = Some(preview);
        self.status = self.report("Preview");
        cx.notify();
    }

    fn preview_letters(&mut self, letters: LetterLayout, cx: &mut Context<Self>) {
        match letter_preview(&self.keymap, &self.layout, self.layer, letters) {
            Ok(preview) => self.show_preview(preview, cx),
            Err(error) => {
                let message = error.to_string();
                self.status = self.report(&message);
                cx.notify();
            }
        }
    }

    fn preview_alt_gui(&mut self, cx: &mut Context<Self>) {
        match alt_gui_preview(&self.keymap, self.layer) {
            Ok(preview) => self.show_preview(preview, cx),
            Err(error) => {
                let message = error.to_string();
                self.status = self.report(&message);
                cx.notify();
            }
        }
    }

    fn preview_function_row(&mut self, cx: &mut Context<Self>) {
        match function_preview(&self.keymap, self.layer) {
            Ok(preview) => self.show_preview(preview, cx),
            Err(error) => {
                let message = error.to_string();
                self.status = self.report(&message);
                cx.notify();
            }
        }
    }

    fn preview_transparent(&mut self, cx: &mut Context<Self>) {
        match transparent_preview(&self.keymap, self.layer) {
            Ok(preview) => self.show_preview(preview, cx),
            Err(error) => {
                let message = error.to_string();
                self.status = self.report(&message);
                cx.notify();
            }
        }
    }

    fn cancel_preview(&mut self, cx: &mut Context<Self>) {
        self.preview = None;
        self.status = self.report("Canceled");
        cx.notify();
    }

    fn apply_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(preview) = self.preview.clone() else {
            return;
        };
        let before = self.keymap.source().to_owned();
        match self.keymap.apply_quick(self.layer, &preview) {
            Ok(()) => {
                self.history.record(&before, self.keymap.source());
                let message = if self.keymap.source() == before {
                    "Nothing to change"
                } else {
                    "Edited"
                };
                self.status = self.report(message);
                self.preview = None;
                self.refresh_binding(window, cx);
            }
            Err(error) => {
                let message = error.to_string();
                self.status = self.report(&message);
            }
        }
        cx.notify();
    }

    /// Read the typed path, parse it, and offer it as a replacement. The
    /// source's own sibling layout is never adopted; the open window's
    /// layout stays the board geometry.
    fn begin_replace_from_path(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let text = self.replace_path.read(cx).value().trim().to_owned();
        if text.is_empty() {
            self.status = self.report("Type a keymap path to replace from.");
            cx.notify();
            return;
        }
        let source = PathBuf::from(&text);
        match parse_keymap_file(&source) {
            Ok(candidate) => {
                let label = source.display().to_string();
                self.offer_replace(&candidate, label, cx);
            }
            Err(error) => {
                self.status = self.report(&format!(
                    "Replace failed: {error}. The file was not written."
                ));
                cx.notify();
            }
        }
    }

    fn replace_with_stock(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        match KeymapFile::parse(BUNDLED_STOCK) {
            Ok(candidate) => {
                self.offer_replace(&candidate, BUNDLED_STOCK_SOURCE.to_owned(), cx);
            }
            Err(error) => {
                self.status = self.report(&format!(
                    "Replace failed: {error}. The file was not written."
                ));
                cx.notify();
            }
        }
    }

    /// Discard the run of edits back to the bytes last loaded or saved,
    /// through the same preview and one history step as any replacement.
    fn reload_from_disk(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        match KeymapFile::parse(&self.disk) {
            Ok(candidate) => {
                let label = format!("the file on disk ({})", self.path.display());
                self.offer_replace(&candidate, label, cx);
            }
            Err(error) => {
                self.status = self.report(&format!(
                    "Replace failed: {error}. The file was not written."
                ));
                cx.notify();
            }
        }
    }

    /// Check a candidate against the open layout, commit any pending
    /// binding edit, then show the diff. Nothing has changed yet at the
    /// check, so a bad candidate leaves the window untouched. A rejected
    /// pending edit stops the replacement the same way it stops a layer
    /// change or a save.
    fn offer_replace(&mut self, candidate: &KeymapFile, source: String, cx: &mut Context<Self>) {
        if !candidate.matches_layout_len(self.layout.len()) {
            let mismatch = layout_mismatch_for(candidate, self.layout.len());
            self.status = self.report(&format!("Replace: {mismatch}"));
            cx.notify();
            return;
        }
        if !self.commit_field(cx) {
            cx.notify();
            return;
        }
        let preview = replace_preview(&self.keymap, candidate);
        if preview.identical {
            self.replacement = None;
            self.status = self.report("Nothing to change");
            cx.notify();
            return;
        }
        self.status = self.report("Replace preview");
        self.replacement = Some(PendingReplace { preview, source });
        cx.notify();
    }

    fn cancel_replace(&mut self, cx: &mut Context<Self>) {
        self.replacement = None;
        self.status = self.report("Canceled");
        cx.notify();
    }

    /// Swap in the candidate bytes as one history step. The open path and
    /// the disk snapshot stay put, so Save writes the replaced bytes to
    /// the open file and the close prompt still compares against disk.
    fn apply_replace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pending) = self.replacement.take() else {
            return;
        };
        let before = self.keymap.source().to_owned();
        match self.keymap.apply_replace(&pending.preview) {
            Ok(()) => {
                self.history.record(&before, self.keymap.source());
                self.status = self.report("Replaced");
                self.reset_after_replace(window, cx);
            }
            Err(error) => {
                self.status = self.report(&error.to_string());
                self.replacement = Some(pending);
            }
        }
        cx.notify();
    }

    /// Layer, selection, quick preview, and fields may all name things the
    /// candidate does not have. Reset them against the new file.
    fn reset_after_replace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clamp_layer();
        self.selected = None;
        self.preview = None;
        self.mods = ModifierSet::default();
        let name = self
            .keymap
            .layers()
            .get(self.layer)
            .and_then(|item| item.display_name())
            .unwrap_or("")
            .to_owned();
        self.layer_name.update(cx, |state, cx| {
            state.set_value(SharedString::from(name), window, cx);
        });
        self.binding.update(cx, |state, cx| {
            state.set_value(SharedString::from(""), window, cx);
        });
    }

    fn clamp_layer(&mut self) {
        if self.keymap.layers().is_empty() {
            self.layer = 0;
        } else {
            self.layer = self.layer.min(self.keymap.layers().len() - 1);
        }
    }

    fn toggle_modifier(&mut self, index: usize, cx: &mut Context<Self>) {
        self.mods.toggle(index);
        cx.notify();
    }

    fn apply_style(&mut self, style: ModifierStyle, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.selected else {
            self.status = self.report("Select a key first");
            cx.notify();
            return;
        };
        if !self.commit_field(cx) {
            cx.notify();
            return;
        }
        let before = self.keymap.source().to_owned();
        match self
            .keymap
            .apply_modifier(self.layer, index, self.mods, style)
        {
            Ok(ModifierOutcome::Wrote(note)) => {
                self.history.record(&before, self.keymap.source());
                self.status = self.report(note.unwrap_or("Edited"));
                self.refresh_binding(window, cx);
            }
            Ok(ModifierOutcome::Kept(status)) => {
                self.status = self.report(status);
            }
            Err(error) => {
                let message = error.to_string();
                self.status = self.report(&message);
            }
        }
        cx.notify();
    }

    fn apply_fill(&mut self, source: usize, window: &mut Window, cx: &mut Context<Self>) {
        if !self.commit_field(cx) {
            cx.notify();
            return;
        }
        let before = self.keymap.source().to_owned();
        match self.keymap.fill_layer(self.layer, source) {
            Ok(notice) => self.finish_layer(&before, notice.warning(), window, cx),
            Err(error) => {
                let message = error.to_string();
                self.status = self.report(&message);
                cx.notify();
            }
        }
    }

    fn apply_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.commit_field(cx) {
            cx.notify();
            return;
        }
        let name = self.layer_name.read(cx).value().to_string();
        let before = self.keymap.source().to_owned();
        match self.keymap.rename_layer(self.layer, &name) {
            Ok(()) => self.finish_layer(&before, None, window, cx),
            Err(error) => {
                let message = error.to_string();
                self.status = self.report(&message);
                cx.notify();
            }
        }
    }

    fn apply_clear(&mut self, blank: BlankBinding, window: &mut Window, cx: &mut Context<Self>) {
        if !self.commit_field(cx) {
            cx.notify();
            return;
        }
        let before = self.keymap.source().to_owned();
        match self.keymap.clear_layer(self.layer, blank) {
            Ok(notice) => self.finish_layer(&before, notice.warning(), window, cx),
            Err(error) => {
                let message = error.to_string();
                self.status = self.report(&message);
                cx.notify();
            }
        }
    }

    fn finish_layer(
        &mut self,
        before: &str,
        warning: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.keymap.source() != before {
            self.history.record(before, self.keymap.source());
            self.status = self.report(warning.unwrap_or("Edited"));
        }
        self.refresh_binding(window, cx);
        cx.notify();
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if !self.commit_field(cx) {
            cx.notify();
            return;
        }
        match self
            .keymap
            .write_if_unchanged(&self.path, self.disk.as_bytes())
        {
            Ok(()) => {
                self.disk = self.keymap.source().to_owned();
                self.status = "Saved".into();
            }
            Err(error) => {
                let place = self
                    .selected
                    .map_or_default(|index| format!("{}: ", self.key_place(index)));
                self.status = self.report(&format!(
                    "{place}Save failed: {error}. The file was not written."
                ));
            }
        }
        cx.notify();
    }

    fn zoom_by(&mut self, factor: f32, cx: &mut Context<Self>) {
        self.scale = (self.scale * factor).clamp(ZOOM_MIN, ZOOM_MAX);
        cx.notify();
    }

    fn differs_from_disk(&self, cx: &App) -> bool {
        if self.keymap.source() != self.disk {
            return true;
        }
        let Some(index) = self.selected else {
            return false;
        };
        let field = self.field_text(cx);
        let field = field.trim();
        self.keymap.binding(self.layer, index) != Some(field)
    }

    /// Close immediately when the window matches disk. Otherwise ask, and
    /// leave the file alone either way.
    fn request_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.differs_from_disk(cx) {
            window.remove_window();
            return true;
        }
        let answer = window.prompt(
            PromptLevel::Warning,
            "Discard unsaved keymap bytes?",
            Some(DISK_UNCHANGED),
            &["Discard", "Keep open"],
            cx,
        );
        cx.spawn_in(window, async move |_this, cx| {
            if answer.await == Ok(0) {
                cx.update(|window, _| window.remove_window()).ok();
            }
        })
        .detach();
        false
    }

    fn sync_search(&mut self, cx: &App) {
        let query = self.search.read(cx).value().to_string();
        if self.shown_query.as_deref() == Some(query.as_str()) {
            return;
        }
        self.matches = search_actions(&query)
            .into_iter()
            .map(|action| Pick {
                binding: action.binding.clone(),
                title: action.title.clone(),
                detail: action.detail.clone(),
            })
            .collect();
        self.shown_query = Some(query);
    }

    fn apply_first(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(binding) = self.matches.first().map(|pick| pick.binding.clone()) else {
            self.status = self.report("No matching key");
            cx.notify();
            return;
        };
        self.apply_binding(&binding, window, cx);
    }

    fn apply_pick(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(binding) = self.matches.get(index).map(|pick| pick.binding.clone()) else {
            return;
        };
        self.apply_binding(&binding, window, cx);
    }

    fn undo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let step = self.history.undo(&mut self.keymap);
        self.finish_history(step, "Undone", "Nothing to undo", "Undo failed", window, cx);
    }

    fn redo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let step = self.history.redo(&mut self.keymap);
        self.finish_history(step, "Redone", "Nothing to redo", "Redo failed", window, cx);
    }

    fn finish_history(
        &mut self,
        step: Result<HistoryStep, ParseError>,
        restored: &str,
        end: &str,
        failed: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let message = match step {
            Ok(HistoryStep::Restored) => {
                // A restored file may have a different layer count than
                // the one the pending replacement was diffed against.
                self.replacement = None;
                self.clamp_layer();
                self.refresh_binding(window, cx);
                restored.to_owned()
            }
            Ok(HistoryStep::End) => end.to_owned(),
            Err(error) => format!("{failed}: {error}"),
        };
        self.status = self.report(&message);
        cx.notify();
    }

    fn refresh_binding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.selected else {
            return;
        };
        let text = self
            .keymap
            .binding(self.layer, index)
            .unwrap_or("")
            .to_owned();
        self.binding.update(cx, |state, cx| {
            state.set_value(SharedString::from(text), window, cx);
        });
    }

    fn apply_binding(&mut self, binding: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_none() {
            self.status = self.report("Select a key first");
            cx.notify();
            return;
        }
        self.binding.update(cx, |state, cx| {
            state.set_value(SharedString::from(binding.to_owned()), window, cx);
        });
        if !self.commit_field(cx) {
            cx.notify();
            return;
        }
        cx.notify();
    }

    fn dismiss_guide(&mut self, cx: &mut Context<Self>) {
        let Some(path) = guide_flag_path(&self.path) else {
            self.status = self.report("Could not save the guide flag");
            cx.notify();
            return;
        };
        match std::fs::write(&path, "dismissed\n") {
            Ok(()) => self.show_guide = false,
            Err(error) => {
                self.status = self.report(&format!("Could not save the guide flag: {error}"));
            }
        }
        cx.notify();
    }

    fn aligned(&self) -> bool {
        self.keymap.matches_layout_len(self.layout.len())
    }

    fn guide_panel(&mut self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if !self.show_guide {
            return None;
        }
        let steps = GUIDE_STEPS.iter().enumerate().map(|(index, step)| {
            div()
                .id(SharedString::from(format!("guide-step-{}", index + 1)))
                .text_sm()
                .aria_label(SharedString::from(*step))
                .child(*step)
                .test_support()
                .into_any_element()
        });
        Some(
            div()
                .id("guide")
                .flex()
                .flex_col()
                .gap_1()
                .px_4()
                .py_2()
                .bg(rgb(BAR))
                .children(steps)
                .child(
                    Button::new("guide-dismiss")
                        .label("Dismiss")
                        .on_click(cx.listener(|this, _, _, cx| this.dismiss_guide(cx))),
                )
                .test_support()
                .into_any_element(),
        )
    }

    fn key_elements(&mut self, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let layer = self.layer;
        let selected = self.selected;
        let aligned = self.aligned();
        let unit = self.scale * UNIT;
        let mut keys = Vec::new();
        for index in 0..self.layout.len() {
            let Some((center_x, center_y)) = self.layout.key_center(index) else {
                continue;
            };
            let key = &self.layout.keys()[index];
            let binding = if aligned {
                self.keymap.binding(layer, index)
            } else {
                None
            };
            let label = if aligned {
                binding.map_or_default(key_label)
            } else {
                key.legend.clone()
            };
            let plain = if aligned {
                match binding {
                    Some(binding) => {
                        let legend = key_label(binding);
                        let raw = binding.trim();
                        action_for_binding(binding)
                            .map(|action| action.title.clone())
                            .filter(|title| !title.trim().is_empty())
                            .or_else(|| (!legend.trim().is_empty()).then(|| legend.clone()))
                            .or_else(|| (!raw.is_empty()).then(|| raw.to_owned()))
                            .unwrap_or_else(|| "unbound".to_owned())
                    }
                    None => "unbound".to_owned(),
                }
            } else if label.trim().is_empty() {
                "unbound".to_owned()
            } else {
                label.clone()
            };
            let accessible_label =
                SharedString::from(format!("{}: {plain}", self.key_place(index)));
            let chosen = selected == Some(index);
            let left = PAD + (center_x - key.w / 2.0) * unit;
            let top = PAD + (center_y - key.h / 2.0) * unit;
            keys.push(
                div()
                    .id(SharedString::from(format!("key-{index}")))
                    .role(Role::Button)
                    .aria_label(accessible_label)
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .w(px(key.w * unit - GAP))
                    .h(px(key.h * unit - GAP))
                    .rounded_md()
                    .bg(rgb(if chosen { KEY_CHOSEN } else { KEY }))
                    .border_1()
                    .border_color(rgb(if chosen { ACCENT } else { KEY_EDGE }))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .text_color(rgb(INK))
                    .cursor_pointer()
                    .child(label)
                    .test_support()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.select_key(index, window, cx);
                    }))
                    .into_any_element(),
            );
        }
        keys
    }

    fn finder(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let picks = self.pick_buttons(cx);
        let modifiers = self.modifier_row(cx);
        div()
            .flex()
            .flex_col()
            .gap_2()
            .px_4()
            .py_3()
            .bg(rgb(BAR))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(div().text_sm().flex_shrink_0().child("Find"))
                    .child(
                        Input::new(&self.search)
                            .id("find-key")
                            .w(px(280.))
                            .aria_label("Search keys"),
                    )
                    .child(
                        div()
                            .id("hint")
                            .text_sm()
                            .aria_label(HINT)
                            .child(HINT)
                            .test_support(),
                    ),
            )
            .child(div().flex().flex_row().flex_wrap().gap_2().children(picks))
            .child(modifiers)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(div().text_sm().child("Binding"))
                    .child(
                        Input::new(&self.binding)
                            .id("binding")
                            .w(px(360.))
                            .aria_label("Binding"),
                    )
                    .children(self.binding_note(cx)),
            )
            .into_any_element()
    }

    fn binding_note(&self, cx: &App) -> Vec<gpui_kit::AnyElement> {
        let Some(action) = describe_binding(&self.field_text(cx)) else {
            return Vec::new();
        };
        let title = action.title.clone();
        let detail = action.detail.clone();
        vec![
            div()
                .id("binding-name")
                .text_sm()
                .flex_shrink_0()
                .aria_label(title.clone())
                .child(title)
                .test_support()
                .into_any_element(),
            div()
                .id("binding-detail")
                .text_sm()
                .aria_label(detail.clone())
                .child(detail)
                .test_support()
                .into_any_element(),
        ]
    }

    fn pick_buttons(&mut self, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let mut buttons = Vec::new();
        for (index, pick) in self.matches.iter().enumerate() {
            let title = pick.title.clone();
            let detail = pick.detail.clone();
            buttons.push(
                Button::new(SharedString::from(format!("pick-{index}")))
                    .label(title)
                    .tooltip(detail)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.apply_pick(index, window, cx);
                    }))
                    .into_any_element(),
            );
        }
        buttons
    }

    fn modifier_row(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let mut buttons = Vec::new();
        for (index, modifier) in modifier_list().iter().enumerate() {
            let label = if self.mods.contains(index) {
                format!("{} on", modifier.label)
            } else {
                modifier.label.to_owned()
            };
            let id = SharedString::from(format!("mod-{}", modifier.keycode.to_ascii_lowercase()));
            buttons.push(
                Button::new(id)
                    .label(label)
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_modifier(index, cx)))
                    .into_any_element(),
            );
        }
        buttons.push(
            Button::new("style-tap")
                .label("Tap")
                .on_click(cx.listener(|this, _, window, cx| {
                    this.apply_style(ModifierStyle::Tap, window, cx);
                }))
                .into_any_element(),
        );
        buttons.push(
            Button::new("style-sticky")
                .label("Sticky")
                .on_click(cx.listener(|this, _, window, cx| {
                    this.apply_style(ModifierStyle::Sticky, window, cx);
                }))
                .into_any_element(),
        );
        buttons.push(
            Button::new("style-hold")
                .label("Hold then tap")
                .on_click(cx.listener(|this, _, window, cx| {
                    this.apply_style(ModifierStyle::HoldTap, window, cx);
                }))
                .into_any_element(),
        );
        div()
            .id("modifier-row")
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap_2()
            .children(buttons)
            .test_support()
            .into_any_element()
    }

    fn layer_elements(&mut self, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let layer = self.layer;
        let mut layers = Vec::new();
        for (index, item) in self.keymap.layers().iter().enumerate() {
            let name = item.display_name().unwrap_or(item.name()).to_owned();
            let active = index == layer;
            layers.push(
                div()
                    .id(SharedString::from(format!("layer-{index}")))
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .bg(rgb(if active { ACCENT } else { KEY }))
                    .text_color(rgb(if active { INK_ON_ACCENT } else { INK }))
                    .text_sm()
                    .cursor_pointer()
                    .aria_label(SharedString::from(name.clone()))
                    .child(name)
                    .test_support()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.select_layer(index, window, cx);
                    }))
                    .into_any_element(),
            );
        }
        layers
    }

    fn quick_actions(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let mut buttons = vec![
            Button::new("quick-qwerty")
                .label("QWERTY")
                .on_click(
                    cx.listener(|this, _, _, cx| this.preview_letters(LetterLayout::Qwerty, cx)),
                )
                .into_any_element(),
            Button::new("quick-dvorak")
                .label("Dvorak")
                .on_click(
                    cx.listener(|this, _, _, cx| this.preview_letters(LetterLayout::Dvorak, cx)),
                )
                .into_any_element(),
            Button::new("quick-colemak")
                .label("Colemak")
                .on_click(
                    cx.listener(|this, _, _, cx| this.preview_letters(LetterLayout::Colemak, cx)),
                )
                .into_any_element(),
            Button::new("quick-alt-gui")
                .label("Alt/Gui")
                .on_click(cx.listener(|this, _, _, cx| this.preview_alt_gui(cx)))
                .into_any_element(),
        ];
        if function_row_available(&self.keymap) {
            buttons.push(
                Button::new("quick-fn")
                    .label("Function row")
                    .on_click(cx.listener(|this, _, _, cx| this.preview_function_row(cx)))
                    .into_any_element(),
            );
        }
        buttons.push(
            Button::new("quick-trans")
                .label("Transparent")
                .on_click(cx.listener(|this, _, _, cx| this.preview_transparent(cx)))
                .into_any_element(),
        );
        div()
            .id("quick-actions")
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap_2()
            .px_4()
            .py_2()
            .bg(rgb(BAR))
            .children(buttons)
            .test_support()
            .into_any_element()
    }

    fn preview_panel(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let Some(preview) = self.preview.clone() else {
            return div().into_any_element();
        };
        let mut rows = Vec::new();
        for edit in &preview.changes {
            rows.push(preview_row(
                format!("preview-change-{}", edit.index),
                edit.label(),
            ));
        }
        for edit in &preview.unchanged {
            rows.push(preview_row(
                format!("preview-keep-{}", edit.index),
                edit.label(),
            ));
        }
        div()
            .id("quick-preview")
            .flex()
            .flex_col()
            .gap_1()
            .px_4()
            .py_2()
            .bg(rgb(BAR))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        Button::new("preview-cancel")
                            .label("Cancel")
                            .on_click(cx.listener(|this, _, _, cx| this.cancel_preview(cx))),
                    )
                    .child(Button::new("preview-apply").label("Apply").on_click(
                        cx.listener(|this, _, window, cx| this.apply_preview(window, cx)),
                    )),
            )
            .children(rows)
            .test_support()
            .into_any_element()
    }

    fn replace_actions(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        div()
            .id("replace-actions")
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap_2()
            .px_4()
            .py_2()
            .bg(rgb(BAR))
            .child(
                Input::new(&self.replace_path)
                    .id("replace-path")
                    .w(px(360.))
                    .aria_label("Replace from path"),
            )
            .child(
                Button::new("replace-from")
                    .label("Replace from…")
                    .tooltip("Preview another keymap file, then replace the open bytes")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.begin_replace_from_path(window, cx);
                    })),
            )
            .child(
                Button::new("replace-stock")
                    .label("Restore bundled V3.0 stock")
                    .tooltip("Preview the bundled stock keymap file from this repo")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.replace_with_stock(window, cx);
                    })),
            )
            .child(
                Button::new("replace-reload")
                    .label("Reload from disk")
                    .tooltip("Discard edits back to the bytes last loaded or saved")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.reload_from_disk(window, cx);
                    })),
            )
            .test_support()
            .into_any_element()
    }

    fn replace_panel(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let Some(pending) = self.replacement.clone() else {
            return div().into_any_element();
        };
        let preview = &pending.preview;
        let dest = self.path.display().to_string();
        let mut rows = vec![
            preview_row(
                "replace-source".to_owned(),
                format!("From: {}", pending.source),
            ),
            preview_row(
                "replace-dest".to_owned(),
                format!("Into: {dest}. Save writes this file."),
            ),
        ];
        for layer in &preview.layers {
            rows.push(preview_row(
                format!("replace-layer-{}", layer.index),
                layer.label(),
            ));
        }
        for change in preview.bindings.iter().take(REPLACE_ROW_CAP) {
            rows.push(preview_row(
                format!("replace-change-{}-{}", change.layer, change.index),
                change.label(),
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
        rows.push(preview_row("replace-count".to_owned(), count));
        div()
            .id("replace-preview")
            .flex()
            .flex_col()
            .gap_1()
            .px_4()
            .py_2()
            .bg(rgb(BAR))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        Button::new("replace-cancel")
                            .label("Cancel")
                            .on_click(cx.listener(|this, _, _, cx| this.cancel_replace(cx))),
                    )
                    .child(
                        Button::new("replace-apply")
                            .label("Replace open keymap")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.apply_replace(window, cx);
                            })),
                    ),
            )
            .child(
                div()
                    .id("replace-rows")
                    .flex()
                    .flex_col()
                    .gap_1()
                    .max_h(px(180.))
                    .overflow_y_scroll()
                    .children(rows)
                    .test_support(),
            )
            .test_support()
            .into_any_element()
    }

    fn layer_actions(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let layer = self.layer;
        let empty = self.keymap.layers().get(layer).is_some_and(Layer::is_empty);
        let mut actions = Vec::new();
        if empty {
            for (index, item) in self.keymap.layers().iter().enumerate() {
                if index == layer || item.is_empty() {
                    continue;
                }
                let name = item.display_name().unwrap_or(item.name()).to_owned();
                actions.push(
                    Button::new(SharedString::from(format!("fill-from-{index}")))
                        .label(format!("Fill from {name}"))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.apply_fill(index, window, cx);
                        }))
                        .into_any_element(),
                );
            }
        } else {
            actions.push(
                Button::new("clear-trans")
                    .label("Clear to transparent")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.apply_clear(BlankBinding::Trans, window, cx);
                    }))
                    .into_any_element(),
            );
            actions.push(
                Button::new("clear-none")
                    .label("Clear to none")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.apply_clear(BlankBinding::None, window, cx);
                    }))
                    .into_any_element(),
            );
        }
        div()
            .id("layer-actions")
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .px_4()
            .py_2()
            .bg(rgb(BAR))
            .child(
                Input::new(&self.layer_name)
                    .id("layer-name")
                    .w(px(160.))
                    .aria_label("Layer name"),
            )
            .child(
                Button::new("layer-rename")
                    .label("Rename")
                    .on_click(cx.listener(|this, _, window, cx| this.apply_rename(window, cx))),
            )
            .children(actions)
            .test_support()
            .into_any_element()
    }

    fn toolbar(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let layers = self.layer_elements(cx);
        let path_label = self
            .path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("keymap")
            .to_owned();
        let status = self.status.clone();
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .px_4()
            .py_3()
            .bg(rgb(BAR))
            .child(div().text_sm().flex_shrink_0().child(path_label))
            .children(layers)
            .child(
                Button::new("undo")
                    .label("Undo")
                    .tooltip("Restore the previous keymap bytes")
                    .on_click(cx.listener(|this, _, window, cx| this.undo(window, cx))),
            )
            .child(
                Button::new("redo")
                    .label("Redo")
                    .tooltip("Put the undone keymap bytes back")
                    .on_click(cx.listener(|this, _, window, cx| this.redo(window, cx))),
            )
            .child(
                Button::new("save")
                    .label("Save")
                    .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
            )
            .child(
                Button::new("zoom-out")
                    .label("Zoom out")
                    .on_click(cx.listener(|this, _, _, cx| this.zoom_by(1.0 / ZOOM_STEP, cx))),
            )
            .child(
                Button::new("zoom-in")
                    .label("Zoom in")
                    .on_click(cx.listener(|this, _, _, cx| this.zoom_by(ZOOM_STEP, cx))),
            )
            .child(
                Button::new("close")
                    .label("Close")
                    .tooltip("Close this window. A difference from disk asks first.")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.request_close(window, cx);
                    })),
            )
            .child(
                div()
                    .id("status")
                    .role(Role::Status)
                    .text_sm()
                    .ml_2()
                    .aria_label(status.clone())
                    .child(status)
                    .test_support(),
            )
            .into_any_element()
    }
}

fn preview_row(id: String, label: String) -> gpui_kit::AnyElement {
    div()
        .id(SharedString::from(id))
        .text_sm()
        .aria_label(SharedString::from(label.clone()))
        .child(label)
        .test_support()
        .into_any_element()
}

impl Render for Editor {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_search(cx);
        let (board_w, board_h) = self.layout.extent();
        let keys = self.key_elements(cx);
        let guide = self.guide_panel(cx);
        let layer_actions = self.layer_actions(cx);
        let quick = self.quick_actions(cx);
        let replace_actions = self.replace_actions(cx);
        let preview = self.preview_panel(cx);
        let replacement = self.replace_panel(cx);
        let toolbar = self.toolbar(cx);
        let unit = self.scale * UNIT;

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(CANVAS))
            .text_color(rgb(INK))
            .children(guide)
            .child(toolbar)
            .child(layer_actions)
            .child(quick)
            .child(replace_actions)
            .child(preview)
            .child(replacement)
            .child(
                div()
                    .id("board")
                    .flex_1()
                    .overflow_y_scroll()
                    .key_context(BOARD)
                    .on_action(cx.listener(Self::select_previous))
                    .on_action(cx.listener(Self::select_next))
                    .on_action(cx.listener(Self::undo_history))
                    .on_action(cx.listener(Self::redo_history))
                    .test_support()
                    .track_focus(&self.focus)
                    .child(
                        div()
                            .relative()
                            .w(px(board_w * unit + PAD * 2.0))
                            .h(px(board_h * unit + PAD * 2.0))
                            .children(keys),
                    ),
            )
            .child(self.finder(cx))
    }
}

fn guide_flag_path(keymap: &Path) -> Option<PathBuf> {
    let name = keymap.file_name()?.to_string_lossy();
    let mut flag = keymap.to_path_buf();
    flag.set_file_name(format!(".{name}.keyloom-guide"));
    Some(flag)
}

fn guide_is_dismissed(keymap: &Path) -> bool {
    guide_flag_path(keymap).is_some_and(|path| path.is_file())
}

fn layout_mismatch_for(keymap: &KeymapFile, expected: usize) -> String {
    let mut wrong = Vec::new();
    for layer in keymap.layers() {
        if layer.is_reserved() && layer.is_empty() {
            continue;
        }
        let name = layer.display_name().unwrap_or_else(|| layer.name());
        if layer.is_empty() {
            wrong.push(format!("{name} has no bindings"));
        } else if layer.len() != expected {
            wrong.push(format!(
                "{name} has {} {}",
                layer.len(),
                keys_word(layer.len())
            ));
        }
    }
    format!(
        "{}. The layout has {expected} {}. The file was not written.",
        wrong.join(", "),
        keys_word(expected)
    )
}

fn keys_word(count: usize) -> &'static str {
    if count == 1 { "key" } else { "keys" }
}

fn history_chords() -> (&'static str, &'static str) {
    if cfg!(target_os = "macos") {
        ("cmd-z", "cmd-shift-z")
    } else {
        ("ctrl-z", "ctrl-shift-z")
    }
}

fn bind_board_keys(cx: &mut App) {
    let (undo, redo) = history_chords();
    cx.bind_keys([
        KeyBinding::new("left", SelectPrevious, Some(BOARD)),
        KeyBinding::new("right", SelectNext, Some(BOARD)),
        KeyBinding::new(undo, UndoHistory, Some(BOARD)),
        KeyBinding::new(redo, RedoHistory, Some(BOARD)),
    ]);
}

/// The next key that has a binding. Stays put at either end. `None` when this
/// layer has nothing to select.
fn neighbor(indexes: &[usize], selected: Option<usize>, forward: bool) -> Option<usize> {
    if indexes.is_empty() {
        return None;
    }
    let Some(position) =
        selected.and_then(|current| indexes.iter().position(|index| *index == current))
    else {
        return Some(if forward {
            indexes[0]
        } else {
            indexes[indexes.len() - 1]
        });
    };
    let target = if forward {
        indexes
            .get(position + 1)
            .copied()
            .unwrap_or(indexes[position])
    } else if position == 0 {
        indexes[0]
    } else {
        indexes[position - 1]
    };
    Some(target)
}

fn load_layout(keymap_path: &Path) -> Result<(PhysicalLayout, bool), String> {
    if let Some(parent) = keymap_path.parent() {
        let sibling = parent.join("info.json");
        if sibling.is_file() {
            let text = std::fs::read_to_string(&sibling).map_err(|error| error.to_string())?;
            return PhysicalLayout::parse(&text)
                .map(|layout| (layout, false))
                .map_err(|error| error.to_string());
        }
    }
    PhysicalLayout::parse(include_str!("../../../fixtures/adv360/info.json"))
        .map(|layout| (layout, true))
        .map_err(|error| error.to_string())
}

/// Read and parse a keymap file. This does not load the layout beside
/// `path`; a replacement candidate must not change the board geometry.
fn parse_keymap_file(path: &Path) -> Result<KeymapFile, String> {
    let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
    KeymapFile::parse(&text).map_err(|error| error.to_string())
}

fn prepare_open(path: &Path) -> Result<(), String> {
    parse_keymap_file(path)?;
    load_layout(path)?;
    Ok(())
}

fn desktop_options() -> WindowOptions {
    let bounds = Bounds {
        origin: Point::default(),
        size: size(px(1240.), px(760.)),
    };
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("keyloom".into()),
            appears_transparent: false,
            traffic_light_position: None,
        }),
        ..Default::default()
    }
}

struct Welcome {
    path: Entity<InputState>,
    editor: Option<Entity<Editor>>,
    status: SharedString,
    _path_sub: Subscription,
}

impl Welcome {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let path = cx.new(|cx| InputState::new(window, cx).placeholder("Path to a .keymap file"));
        path.update(cx, |state, cx| state.focus(window, cx));
        let path_sub = cx.subscribe_in(&path, window, |this, _, event: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { .. } = event {
                this.open_typed(window, cx);
            }
        });
        Self {
            path,
            editor: None,
            status: "Open a keymap.".into(),
            _path_sub: path_sub,
        }
    }

    fn open_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.path.read(cx).value().trim().to_owned();
        if text.is_empty() {
            self.status = "Type a keymap path.".into();
            cx.notify();
            return;
        }
        let path = PathBuf::from(&text);
        if let Err(error) = prepare_open(&path) {
            self.status = error.into();
            cx.notify();
            return;
        }
        let editor =
            cx.new(|cx| Editor::open(path, window, cx).unwrap_or_else(|error| panic!("{error}")));
        self.editor = Some(editor);
        cx.notify();
    }
}

impl Render for Welcome {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(editor) = self.editor.clone() {
            return div().size_full().child(editor).into_any_element();
        }
        let status = self.status.clone();
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .bg(rgb(CANVAS))
            .text_color(rgb(INK))
            .child(div().text_sm().child("Open a keymap"))
            .child(
                Input::new(&self.path)
                    .id("keymap-path")
                    .w(px(520.))
                    .aria_label("Keymap path"),
            )
            .child(
                Button::new("open-keymap")
                    .label("Open")
                    .on_click(cx.listener(|this, _, window, cx| this.open_typed(window, cx))),
            )
            .child(
                div()
                    .id("status")
                    .role(Role::Status)
                    .text_sm()
                    .aria_label(status.clone())
                    .child(status)
                    .test_support(),
            )
            .into_any_element()
    }
}

pub fn run(path: PathBuf) -> Result<(), String> {
    prepare_open(&path)?;
    let app = gpui_kit::application().with_assets(gpui_kit::assets::Assets);
    app.run(move |cx| {
        gpui_kit::init(cx);
        let open_path = path.clone();
        gpui_kit::open_window(desktop_options(), cx, move |window, cx| {
            cx.new(|cx| {
                Editor::open(open_path.clone(), window, cx)
                    .unwrap_or_else(|error| panic!("{error}"))
            })
        })
        .expect("open window");
    });
    Ok(())
}

pub fn run_ask() -> Result<(), String> {
    let app = gpui_kit::application().with_assets(gpui_kit::assets::Assets);
    app.run(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(desktop_options(), cx, |window, cx| {
            cx.new(|cx| Welcome::new(window, cx))
        })
        .expect("open window");
    });
    Ok(())
}

#[cfg(all(test, feature = "test-support"))]
mod tests {
    use super::Editor;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{
        AppContext as _, Bounds, Point, Role, TestAppContext, WindowBounds, WindowOptions, px, size,
    };
    use std::path::Path;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[gpui_kit::test]
    fn selecting_a_key_and_saving_changes_only_that_binding(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let dir = std::env::temp_dir().join(format!(
            "keyloom-e2e-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("adv360.keymap");
        let original = include_str!("../../../fixtures/adv360/stock.keymap");
        std::fs::write(&path, original).expect("keymap");
        std::fs::write(
            dir.join("info.json"),
            include_str!("../../../fixtures/adv360/info.json"),
        )
        .expect("layout");

        let (handle, editor) = open_editor(cx, &path);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("key-0", cx);
            assert_eq!(
                editor.read(cx).keymap.binding(0, 0),
                Some("&kp EQUAL"),
                "stored binding"
            );
            assert_eq!(editor.read(cx).field_text(cx), "&kp EQUAL");
            assert_eq!(window.find("binding").value(), Some("&kp EQUAL"));
            let length = window
                .find("binding")
                .value()
                .map_or(0, |value| value.chars().count());
            for _ in 0..length {
                window.press("backspace", cx);
            }
            window.input("&kp Q", cx);
            assert_eq!(window.find("binding").value(), Some("&kp Q"));
            window.click("save", cx);
            assert_eq!(window.find("status").label(), Some("Saved"));
        })
        .expect("window");

        let saved = std::fs::read_to_string(&path).expect("saved keymap");
        let (start, end_before, end_after) = changed_ends(original, &saved);
        assert!(original[..start].ends_with("&kp "));
        assert_eq!(&original[start..end_before], "EQUAL");
        assert_eq!(&saved[start..end_after], "Q");
        assert_eq!(saved.len(), original.len() - "EQUAL".len() + 1);
        assert!(saved.contains("#include <behaviors.dtsi>"));
        assert!(saved.contains("#include \"macros.dtsi\""));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn temp_adv360(name: &str) -> (std::path::PathBuf, std::path::PathBuf, String) {
        let dir = std::env::temp_dir().join(format!(
            "keyloom-{name}-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("adv360.keymap");
        let original = include_str!("../../../fixtures/adv360/stock.keymap").to_owned();
        std::fs::write(&path, &original).expect("keymap");
        std::fs::write(
            dir.join("info.json"),
            include_str!("../../../fixtures/adv360/info.json"),
        )
        .expect("layout");
        (dir, path, original)
    }

    fn type_replace_path(window: &mut gpui_kit::Window, text: &str, cx: &mut gpui_kit::App) {
        // Clicking a non-empty input does not leave the caret where the
        // backspaces expect. Once typed, the field keeps focus (the
        // welcome test relies on the same), so later calls just clear it.
        let length = window
            .find("replace-path")
            .value()
            .map_or(0, |value| value.chars().count());
        if length == 0 {
            window.click("replace-path", cx);
        }
        for _ in 0..length {
            window.press("backspace", cx);
        }
        window.input(text, cx);
    }

    fn replace_binding(window: &mut gpui_kit::Window, text: &str, cx: &mut gpui_kit::App) {
        let length = window
            .find("binding")
            .value()
            .map_or(0, |value| value.chars().count());
        for _ in 0..length {
            window.press("backspace", cx);
        }
        window.input(text, cx);
    }

    fn open_editor(
        cx: &mut TestAppContext,
        path: &Path,
    ) -> (gpui_kit::AnyWindowHandle, gpui_kit::Entity<Editor>) {
        let path = path.to_path_buf();
        cx.update(|cx| {
            let bounds = Bounds {
                origin: Point::default(),
                size: size(px(1280.), px(800.)),
            };
            let (window, editor) = gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                cx,
                |window, cx| cx.new(|cx| Editor::open(path, window, cx).expect("open keymap")),
            )
            .expect("open test window");
            (window, editor)
        })
    }

    fn changed_ends(before: &str, after: &str) -> (usize, usize, usize) {
        let mut start = 0;
        for (left, right) in before.bytes().zip(after.bytes()) {
            if left != right {
                break;
            }
            start += 1;
        }
        let mut end_before = before.len();
        let mut end_after = after.len();
        while end_before > start
            && end_after > start
            && before.as_bytes()[end_before - 1] == after.as_bytes()[end_after - 1]
        {
            end_before -= 1;
            end_after -= 1;
        }
        (start, end_before, end_after)
    }

    #[gpui_kit::test]
    fn searching_for_a_key_and_saving_changes_only_that_binding(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let dir = std::env::temp_dir().join(format!(
            "keyloom-e2e-search-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("adv360.keymap");
        let original = include_str!("../../../fixtures/adv360/stock.keymap");
        std::fs::write(&path, original).expect("keymap");
        std::fs::write(
            dir.join("info.json"),
            include_str!("../../../fixtures/adv360/info.json"),
        )
        .expect("layout");

        let (handle, editor) = open_editor(cx, &path);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("key-0", cx);
            window.click("find-key", cx);
            window.input("q", cx);
            assert_eq!(window.find("pick-0").label(), Some("Q"));
            window.click("pick-0", cx);
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp Q"));
            window.click("save", cx);
            assert_eq!(window.find("status").label(), Some("Saved"));
        })
        .expect("window");

        let saved = std::fs::read_to_string(&path).expect("saved keymap");
        let (start, end_before, end_after) = changed_ends(original, &saved);
        assert!(original[..start].ends_with("&kp "));
        assert_eq!(&original[start..end_before], "EQUAL");
        assert_eq!(&saved[start..end_after], "Q");
        assert!(saved.contains("#include <behaviors.dtsi>"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gpui_kit::test]
    fn undo_after_save_writes_the_earlier_bytes(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (dir, path, original) = temp_adv360("undo-save");
        let (handle, editor) = open_editor(cx, &path);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("undo").label(), Some("Undo"));
            assert_eq!(window.find("redo").label(), Some("Redo"));
            window.click("key-0", cx);
            window.click("find-key", cx);
            window.input("q", cx);
            assert_eq!(window.find("pick-0").label(), Some("Q"));
            window.click("pick-0", cx);
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp Q"));
            window.click("save", cx);
            assert_eq!(window.find("status").label(), Some("Saved"));
            let edited = std::fs::read_to_string(&path).expect("edited keymap");
            assert_ne!(edited, original);
            window.click("undo", cx);
            let undone = with_disk("Undone");
            assert_eq!(window.find("status").label(), Some(undone.as_str()));
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp EQUAL"));
            assert_eq!(window.find("binding").value(), Some("&kp EQUAL"));
            assert_eq!(
                std::fs::read_to_string(&path).expect("keymap"),
                edited,
                "undo leaves the saved file alone"
            );
            window.click("save", cx);
            assert_eq!(window.find("status").label(), Some("Saved"));
        })
        .expect("window");
        assert_eq!(
            std::fs::read_to_string(&path).expect("saved keymap"),
            original
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gpui_kit::test]
    fn redo_reapplies_an_edit_until_a_new_one(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (dir, path, original) = temp_adv360("redo");
        let (handle, editor) = open_editor(cx, &path);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("key-0", cx);
            replace_binding(window, "&kp Q", cx);
            window.click("key-1", cx);
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp Q"));
            assert_eq!(window.find("binding").value(), Some("&kp N1"));
            window.click("undo", cx);
            assert_eq!(window.find("status").label(), Some("Undone"));
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp EQUAL"));
            assert_eq!(window.find("binding").value(), Some("&kp N1"));
            window.click("redo", cx);
            let redone = with_disk("Redone");
            assert_eq!(window.find("status").label(), Some(redone.as_str()));
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp Q"));
            window.click("undo", cx);
            window.click("key-1", cx);
            replace_binding(window, "&kp W", cx);
            window.click("key-2", cx);
            assert_eq!(editor.read(cx).keymap.binding(0, 1), Some("&kp W"));
            window.click("redo", cx);
            let stuck = with_disk("Nothing to redo");
            assert_eq!(window.find("status").label(), Some(stuck.as_str()));
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp EQUAL"));
            assert_eq!(editor.read(cx).keymap.binding(0, 1), Some("&kp W"));
            assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
        })
        .expect("window");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gpui_kit::test]
    fn undo_keeps_uncommitted_text_until_a_binding_is_stored(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (dir, path, original) = temp_adv360("undo-field");
        let (handle, editor) = open_editor(cx, &path);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("undo", cx);
            assert_eq!(window.find("status").label(), Some("Nothing to undo"));
            window.click("redo", cx);
            assert_eq!(window.find("status").label(), Some("Nothing to redo"));
            window.click("key-0", cx);
            replace_binding(window, "&kp Q", cx);
            window.click("undo", cx);
            assert_eq!(window.find("status").label(), Some("Nothing to undo"));
            assert_eq!(window.find("binding").value(), Some("&kp Q"));
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp EQUAL"));
            window.click("layer-1", cx);
            assert_eq!(editor.read(cx).layer, 1);
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp Q"));
            window.click("undo", cx);
            assert_eq!(window.find("status").label(), Some("Undone"));
            assert_eq!(editor.read(cx).layer, 1);
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp EQUAL"));
            assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
            window.click("redo", cx);
            let redone = with_disk("Redone");
            assert_eq!(window.find("status").label(), Some(redone.as_str()));
            assert_eq!(editor.read(cx).layer, 1);
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp Q"));
            window.click("layer-0", cx);
            window.click("key-0", cx);
            assert_eq!(window.find("binding").value(), Some("&kp Q"));
            replace_binding(window, "&kp W", cx);
            window.click("undo", cx);
            assert_eq!(window.find("status").label(), Some("Undone"));
            assert_eq!(editor.read(cx).layer, 0);
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp EQUAL"));
            assert_eq!(window.find("binding").value(), Some("&kp EQUAL"));
            assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
        })
        .expect("window");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gpui_kit::test]
    fn search_enter_undo_redo_and_save_round_trip_the_bytes(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (dir, path, original) = temp_adv360("enter");
        let (handle, editor) = open_editor(cx, &path);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_open_board(window);
            window.click("key-0", cx);
            assert_eq!(window.find("binding").value(), Some("&kp EQUAL"));
            assert_eq!(editor.read(cx).selected, Some(0));
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp EQUAL"));

            window.click("find-key", cx);
            window.input("q", cx);
            assert_eq!(window.find("find-key").value(), Some("q"));
            assert_eq!(window.find("find-key").focused(), Some(true));
            let pick = window.find("pick-0");
            assert!(pick.visible());
            assert_eq!(pick.label(), Some("Q"));
            window.press("enter", cx);
        })
        .expect("type the search");
        // `PressEnter` is delivered after the window update that dispatched it.
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp Q"));
            assert_eq!(window.find("binding").value(), Some("&kp Q"));
            let edited = with_disk("Edited");
            assert_eq!(window.find("status").label(), Some(edited.as_str()));
            assert!(window.find("key-0").visible());
            window.click("save", cx);
            assert_eq!(window.find("status").label(), Some("Saved"));
            let saved = std::fs::read_to_string(&path).expect("saved keymap");
            assert_binding_splice(&original, &saved, "EQUAL", "Q");

            window.click("undo", cx);
            let undone = with_disk("Undone");
            assert_eq!(window.find("status").label(), Some(undone.as_str()));
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp EQUAL"));
            assert_eq!(window.find("binding").value(), Some("&kp EQUAL"));
            assert_eq!(std::fs::read_to_string(&path).expect("keymap"), saved);

            window.click("redo", cx);
            assert_eq!(window.find("status").label(), Some("Redone"));
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp Q"));
            assert_eq!(window.find("binding").value(), Some("&kp Q"));
            assert_eq!(window.find("redo").label(), Some("Redo"));

            window.click("undo", cx);
            let undone_again = with_disk("Undone");
            assert_eq!(window.find("status").label(), Some(undone_again.as_str()));
            window.click("save", cx);
            assert_eq!(window.find("status").label(), Some("Saved"));
        })
        .expect("window");
        assert_eq!(
            std::fs::read_to_string(&path).expect("restored keymap"),
            original
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn assert_open_board(window: &gpui_kit::Window) {
        let status = window.find("status");
        assert_eq!(status.role(), Some(Role::Status));
        assert_eq!(status.label(), Some("Open"));
        assert!(status.visible());
        let key = window.find("key-0");
        assert!(key.visible());
        assert!(key.bounds().size.width > px(0.));
        assert!(window.find("key-75").bounds().size.width > px(0.));
        assert!(window.try_find("key-76").is_none());
        for index in 0..76 {
            let key = window.find(format!("key-{index}"));
            assert_eq!(key.role(), Some(Role::Button), "key-{index}");
            assert!(
                key.label().is_some_and(|label| !label.trim().is_empty()),
                "key-{index} label: {:?}",
                key.label()
            );
        }
        assert_eq!(window.find("key-0").label(), Some("Base key 0: Equals"));
        assert_eq!(
            window.find("key-20").label(),
            Some("Base key 20: Do nothing")
        );
        assert_eq!(window.find("undo").label(), Some("Undo"));
        assert_eq!(window.find("redo").label(), Some("Redo"));
        assert_eq!(window.find("save").label(), Some("Save"));
        assert_eq!(window.find("zoom-in").label(), Some("Zoom in"));
        assert_eq!(window.find("zoom-out").label(), Some("Zoom out"));
        assert_eq!(window.find("close").label(), Some("Close"));
        assert!(window.find("layer-0").visible());
        assert_eq!(window.find("replace-from").label(), Some("Replace from…"));
        assert_eq!(
            window.find("replace-stock").label(),
            Some("Restore bundled V3.0 stock")
        );
        assert_eq!(
            window.find("replace-reload").label(),
            Some("Reload from disk")
        );
        assert!(window.find("find-key").visible());
        assert!(window.find("hint").visible());
        assert!(window.find("binding").visible());
    }

    #[gpui_kit::test]
    fn keycaps_name_the_layer_key_and_binding(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (dir, path, original) = temp_adv360("key-names");
        let (handle, editor) = open_editor(cx, &path);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("key-0").label(), Some("Base key 0: Equals"));
            assert_eq!(window.find("key-20").role(), Some(Role::Button));

            window.click("layer-2", cx);
            window.render_frame(cx);
            assert_eq!(editor.read(cx).layer, 2);
            assert_eq!(window.find("key-14").role(), Some(Role::Button));
            assert_eq!(
                window.find("key-14").label(),
                Some("Fn key 14: Same as the layer below")
            );

            window.click("layer-1", cx);
            window.render_frame(cx);
            assert_eq!(window.find("key-0").label(), Some("Kp key 0: Equals"));

            window.click("layer-4", cx);
            window.render_frame(cx);
            assert_eq!(window.find("key-0").label(), Some("Red key 0: unbound"));
            for index in 0..76 {
                let key = window.find(format!("key-{index}"));
                assert_eq!(key.role(), Some(Role::Button), "key-{index}");
                assert!(
                    key.label()
                        .is_some_and(|label| label.ends_with(": unbound")),
                    "key-{index} label: {:?}",
                    key.label()
                );
            }

            window.click("layer-0", cx);
            window.render_frame(cx);
            window.click("key-15", cx);
            window.click("mod-lshft", cx);
            window.click("style-tap", cx);
            window.render_frame(cx);
            assert_eq!(editor.read(cx).keymap.binding(0, 15), Some("&kp LS(Q)"));
            assert_eq!(window.find("key-15").role(), Some(Role::Button));
            assert_eq!(window.find("key-15").label(), Some("Base key 15: Shift Q"));
        })
        .expect("window");
        assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn assert_zoom_range(window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) {
        let before = window.find("key-0").bounds().size;
        window.click("zoom-in", cx);
        let after = window.find("key-0").bounds().size;
        assert!(after.width > before.width);
        assert!(after.height > before.height);
        let mut widest = after.width;
        for _ in 0..6 {
            window.click("zoom-in", cx);
            let width = window.find("key-0").bounds().size.width;
            assert!(width >= widest);
            widest = width;
        }
        window.click("zoom-in", cx);
        assert_eq!(window.find("key-0").bounds().size.width, widest);
        window.click("zoom-out", cx);
        assert!(window.find("key-0").bounds().size.width < widest);
        let mut narrowest = window.find("key-0").bounds().size.width;
        for _ in 0..10 {
            window.click("zoom-out", cx);
            let width = window.find("key-0").bounds().size.width;
            assert!(width <= narrowest);
            narrowest = width;
        }
        window.click("zoom-out", cx);
        assert_eq!(window.find("key-0").bounds().size.width, narrowest);
        assert!(narrowest < widest);
        assert!(window.find("key-75").bounds().origin.x > window.find("key-0").bounds().origin.x);
    }

    fn with_disk(message: &str) -> String {
        format!("{message}. The file on disk is unchanged.")
    }

    fn assert_binding_splice(original: &str, saved: &str, from: &str, to: &str) {
        let (start, end_before, end_after) = changed_ends(original, saved);
        assert!(original[..start].ends_with("&kp "));
        assert_eq!(&original[start..end_before], from);
        assert_eq!(&saved[start..end_after], to);
        assert!(saved.contains("#include <behaviors.dtsi>"));
        assert!(saved.contains("#include \"macros.dtsi\""));
    }

    #[gpui_kit::test]
    fn modifier_row_writes_one_binding_and_undoes_it(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (dir, path, original) = temp_adv360("modifiers");
        let (handle, editor) = open_editor(cx, &path);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("key-15", cx);
            assert_eq!(window.find("binding").value(), Some("&kp Q"));
            window.click("mod-lshft", cx);
            assert_eq!(window.find("mod-lshft").label(), Some("Left Shift on"));
            assert_eq!(editor.read(cx).keymap.binding(0, 15), Some("&kp Q"));
            window.click("style-tap", cx);
            assert_eq!(window.find("binding").value(), Some("&kp LS(Q)"));
            assert_eq!(window.find("binding-name").label(), Some("Left shift+Q"));
            let edited = with_disk("Edited");
            assert_eq!(window.find("status").label(), Some(edited.as_str()));
            window.click("save", cx);
            let saved = std::fs::read_to_string(&path).expect("saved");
            let (start, end_before, end_after) = changed_ends(&original, &saved);
            assert!(saved[..start].contains("#include <dt-bindings/zmk/keys.h>"));
            assert_eq!(&original[start..end_before], "Q");
            assert_eq!(&saved[start..end_after], "LS(Q)");
            window.click("undo", cx);
            assert_eq!(window.find("binding").value(), Some("&kp Q"));
            window.click("save", cx);
            assert_eq!(std::fs::read_to_string(&path).expect("restored"), original);

            window.click("mod-lctrl", cx);
            window.click("style-sticky", cx);
            assert_eq!(window.find("binding").value(), Some("&kp LS(LC(Q))"));
            let sticky = with_disk("Sticky is one modifier.");
            assert_eq!(window.find("status").label(), Some(sticky.as_str()));
            window.click("undo", cx);
            window.click("style-hold", cx);
            assert_eq!(window.find("binding").value(), Some("&kp LS(LC(Q))"));
            let hold = with_disk("Hold-then-tap is one modifier.");
            assert_eq!(window.find("status").label(), Some(hold.as_str()));
            window.click("undo", cx);
            window.click("mod-lctrl", cx);
            window.click("style-sticky", cx);
            assert_eq!(window.find("binding").value(), Some("&sk LSHFT"));
            assert_eq!(
                window.find("binding-name").label(),
                Some("Sticky left shift")
            );
            window.click("undo", cx);
            window.click("style-hold", cx);
            assert_eq!(window.find("binding").value(), Some("&mt LSHFT Q"));
            assert_eq!(
                window.find("binding-name").label(),
                Some("Hold left shift, tap Q")
            );
            window.click("undo", cx);

            window.click("style-tap", cx);
            assert_eq!(window.find("binding").value(), Some("&kp LS(Q)"));
            window.click("mod-lshft", cx);
            window.click("mod-lctrl", cx);
            assert_eq!(editor.read(cx).keymap.binding(0, 15), Some("&kp LS(Q)"));
            window.click("style-tap", cx);
            assert_eq!(window.find("binding").value(), Some("&kp LC(Q)"));

            window.click("key-6", cx);
            assert_eq!(window.find("binding").value(), Some("&tog 1"));
            window.click("mod-lshft", cx);
            assert_eq!(editor.read(cx).keymap.binding(0, 6), Some("&tog 1"));
            window.click("style-tap", cx);
            let raw = with_disk("The raw field is the editor for that binding.");
            assert_eq!(window.find("status").label(), Some(raw.as_str()));
            assert_eq!(editor.read(cx).keymap.binding(0, 6), Some("&tog 1"));
            assert!(editor.read(cx).keymap.source().contains("homerow_mods"));
        })
        .expect("window");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gpui_kit::test]
    fn fill_rename_and_clear_undo_one_layer_at_a_time(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (dir, path, original) = temp_adv360("layers");
        let (handle, editor) = open_editor(cx, &path);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(
                window.find("clear-trans").label(),
                Some("Clear to transparent")
            );
            assert_eq!(window.find("clear-none").label(), Some("Clear to none"));
            assert!(window.try_find("fill-from-0").is_none());
            window.click("layer-4", cx);
            assert!(window.try_find("clear-trans").is_none());
            assert_eq!(window.find("fill-from-0").label(), Some("Fill from Base"));
            assert_eq!(window.find("layer-name").value(), Some("Red"));
            window.click("fill-from-0", cx);
            let unreachable = with_disk(
                "This layer cannot be reached from the base layer, and there is no path back.",
            );
            assert_eq!(window.find("status").label(), Some(unreachable.as_str()));
            assert!(!editor.read(cx).keymap.layers()[4].is_reserved());
            window.click("save", cx);
            let filled = std::fs::read_to_string(&path).expect("filled");
            assert_ne!(filled, original);
            assert!(filled.contains("#include <behaviors.dtsi>"));
            assert!(filled.contains("#include \"macros.dtsi\""));
            assert!(filled.contains("homerow_mods"));
            window.click("key-0", cx);
            assert_eq!(window.find("binding").value(), Some("&kp EQUAL"));
            window.click("layer-name", cx);
            let length = window
                .find("layer-name")
                .value()
                .map_or(0, |value| value.chars().count());
            for _ in 0..length {
                window.press("backspace", cx);
            }
            window.input("Nav", cx);
            window.click("layer-rename", cx);
            let edited = with_disk("Edited");
            assert_eq!(window.find("status").label(), Some(edited.as_str()));
            assert_eq!(window.find("layer-4").label(), Some("Nav"));
            window.click("save", cx);
            let renamed = std::fs::read_to_string(&path).expect("renamed");
            assert!(renamed.contains("homerow_mods"));
            assert!(renamed.contains("\"Nav\""));
            window.click("clear-trans", cx);
            assert_eq!(window.find("binding").value(), Some("&trans"));
            window.click("save", cx);
            let cleared = std::fs::read_to_string(&path).expect("cleared");
            assert!(cleared.contains("#include \"version.dtsi\""));
            assert_eq!(editor.read(cx).keymap.binding(4, 0), Some("&trans"));
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp EQUAL"));
            window.click("undo", cx);
            let undone = with_disk("Undone");
            assert_eq!(window.find("status").label(), Some(undone.as_str()));
            assert_eq!(window.find("binding").value(), Some("&kp EQUAL"));
            assert_eq!(window.find("layer-4").label(), Some("Nav"));
            window.click("undo", cx);
            assert_eq!(window.find("layer-4").label(), Some("Red"));
            assert_eq!(editor.read(cx).keymap.binding(4, 0), Some("&kp EQUAL"));
            window.click("undo", cx);
            window.click("key-0", cx);
            let empty = with_disk("No binding on this layer");
            assert_eq!(window.find("status").label(), Some(empty.as_str()));
            assert!(editor.read(cx).keymap.layers()[4].is_reserved());
            window.click("save", cx);
        })
        .expect("window");
        assert_eq!(std::fs::read_to_string(&path).expect("restored"), original);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gpui_kit::test]
    fn a_rejected_binding_names_the_key_and_leaves_the_file(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (dir, path, original) = temp_adv360("reject");
        let (handle, editor) = open_editor(cx, &path);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("key-0", cx);
            replace_binding(window, "nope;", cx);
            window.click("save", cx);
            assert_eq!(
                window.find("status").label(),
                Some(
                    "Base key 0: a binding must be a behavior or a macro call, with no < > ; or newline. The file was not written."
                )
            );
            window.click("key-1", cx);
            assert_eq!(editor.read(cx).layer, 0);
            assert_eq!(editor.read(cx).selected, Some(0));
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp EQUAL"));
            assert_eq!(window.find("binding").value(), Some("nope;"));
            window.click("layer-1", cx);
            assert_eq!(editor.read(cx).layer, 0);
            assert_eq!(editor.read(cx).selected, Some(0));
            assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

            replace_binding(window, "&kp A &kp B", cx);
            window.click("key-1", cx);
            assert_eq!(
                window.find("status").label(),
                Some(
                    "Base key 0: &kp wants 1 argument, got 3. The file was not written."
                )
            );
            assert_eq!(editor.read(cx).selected, Some(0));
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp EQUAL"));
            assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

            replace_binding(window, "&kp Q", cx);
            window.click("save", cx);
            assert_eq!(window.find("status").label(), Some("Saved"));
        })
        .expect("window");
        let saved = std::fs::read_to_string(&path).expect("saved keymap");
        assert_binding_splice(&original, &saved, "EQUAL", "Q");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gpui_kit::test]
    fn a_failed_save_names_the_key_and_leaves_the_file(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (dir, path, original) = temp_adv360("save-fail");
        let (handle, editor) = open_editor(cx, &path);
        let mut mode = std::fs::metadata(&path).expect("meta").permissions();
        mode.set_readonly(true);
        std::fs::set_permissions(&path, mode).expect("readonly");
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("key-0", cx);
            window.click("save", cx);
            let status = window.find("status").label().unwrap_or_default().to_owned();
            assert!(status.starts_with("Base key 0: Save failed:"), "{status}");
            assert!(status.ends_with("The file was not written."), "{status}");
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp EQUAL"));
            assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
        })
        .expect("window");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gpui_kit::test]
    fn a_stale_save_is_refused_and_external_bytes_stay(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (dir, path, original) = temp_adv360("save-stale");
        let (handle, editor) = open_editor(cx, &path);
        // An external edit lands while the window is open.
        let external = original.replacen("&kp EQUAL", "&kp ZZZZZ", 1);
        assert_ne!(external, original);
        std::fs::write(&path, &external).expect("external edit");
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("key-0", cx);
            replace_binding(window, "&kp Q", cx);
            window.click("save", cx);
            let status = window.find("status").label().unwrap_or_default().to_owned();
            assert!(status.starts_with("Base key 0: Save failed:"), "{status}");
            assert!(status.contains("changed on disk"), "{status}");
            assert!(status.contains("The file was not written."), "{status}");
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp Q"));
            // The baseline was not rolled forward, so saving again refuses.
            window.click("save", cx);
            let status = window.find("status").label().unwrap_or_default().to_owned();
            assert!(status.contains("changed on disk"), "{status}");
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp Q"));
        })
        .expect("window");
        assert_eq!(std::fs::read_to_string(&path).expect("keymap"), external);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn open_welcome(
        cx: &mut TestAppContext,
    ) -> (gpui_kit::AnyWindowHandle, gpui_kit::Entity<super::Welcome>) {
        cx.update(|cx| {
            let bounds = Bounds {
                origin: Point::default(),
                size: size(px(1280.), px(800.)),
            };
            let (window, welcome) = gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                cx,
                |window, cx| cx.new(|cx| super::Welcome::new(window, cx)),
            )
            .expect("open test window");
            (window, welcome)
        })
    }

    #[gpui_kit::test]
    fn opens_a_path_zooms_and_keeps_unsaved_bytes(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (dir, path, original) = temp_adv360("ask");
        let (handle, _welcome) = open_welcome(cx);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("key-0").is_none());
            assert_eq!(window.find("status").label(), Some("Open a keymap."));
            window.click("keymap-path", cx);
            window.press("enter", cx);
        })
        .expect("empty enter");
        cx.run_until_parked();
        let typed = path.to_str().expect("utf8").to_owned();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("status").label(), Some("Type a keymap path."));
            window.input("missing.keymap", cx);
            window.click("open-keymap", cx);
            assert!(window.try_find("key-0").is_none());
            let failed = window.find("status").label().unwrap_or("").to_owned();
            assert_ne!(failed, "Open a keymap.");
            for _ in 0.."missing.keymap".chars().count() {
                window.press("backspace", cx);
            }
            window.input(&typed, cx);
            window.press("enter", cx);
        })
        .expect("type a path");
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.find("key-0").visible());
            assert!(window.find("key-75").visible());
            assert_eq!(window.find("status").label(), Some("Open"));
            assert!(
                window.find("key-75").bounds().origin.x > window.find("key-0").bounds().origin.x
            );

            assert_zoom_range(window, cx);
            window.scroll(
                "board",
                gpui_kit::ScrollDelta::Lines(gpui_kit::point(0., -4.)),
                cx,
            );
            assert!(window.find("key-0").visible());
            assert!(window.find("key-75").visible());

            window.click("key-0", cx);
            replace_binding(window, "&kp Q", cx);
            window.click("save", cx);
            assert_eq!(window.find("status").label(), Some("Saved"));
            let saved = std::fs::read_to_string(&path).expect("saved keymap");
            assert_ne!(saved, original);
            window.click("undo", cx);
            let undone = with_disk("Undone");
            assert_eq!(window.find("status").label(), Some(undone.as_str()));
            assert_eq!(std::fs::read_to_string(&path).expect("keymap"), saved);
            window.click("close", cx);
        })
        .expect("ask");

        assert_eq!(
            cx.pending_prompt(),
            Some((
                "Discard unsaved keymap bytes?".to_owned(),
                "The file on disk is unchanged.".to_owned()
            ))
        );
        let saved = std::fs::read_to_string(&path).expect("still saved");
        cx.simulate_prompt_answer("Keep open");
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.find("key-0").visible());
            window.click("save", cx);
            assert_eq!(window.find("status").label(), Some("Saved"));
        })
        .expect("save the undone bytes");
        assert_eq!(std::fs::read_to_string(&path).expect("restored"), original);
        assert_ne!(original, saved);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("key-0", cx);
            replace_binding(window, "&kp Q", cx);
            window.click("close", cx);
        })
        .expect("dirty again");
        assert!(cx.has_pending_prompt());
        cx.simulate_prompt_answer("Discard");
        cx.run_until_parked();
        assert_eq!(
            std::fs::read_to_string(&path).expect("discard leaves disk"),
            original
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gpui_kit::test]
    fn a_length_mismatch_names_each_wrong_layer(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let dir = std::env::temp_dir().join(format!(
            "keyloom-mismatch-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("short.keymap");
        let original = r#"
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
        extra1 {
            display-name = "Red";
            status = "reserved";
        };
    };
};
"#;
        std::fs::write(&path, original).expect("keymap");
        std::fs::write(
            dir.join("info.json"),
            include_str!("../../../fixtures/adv360/info.json"),
        )
        .expect("layout");
        let (handle, _editor) = open_editor(cx, &path);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(
                window.find("status").label(),
                Some(
                    "Base has 2 keys, Fn has 1 key. The layout has 76 keys. The file was not written."
                )
            );
            assert!(!window
                .find("status")
                .label()
                .unwrap_or_default()
                .contains("Red"));
        })
        .expect("window");
        assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gpui_kit::test]
    fn mouse_button_has_a_plain_name_and_battery_search_splices_one_span(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let dir = std::env::temp_dir().join(format!(
            "keyloom-mouse-names-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("adv360.keymap");
        let original = include_str!("../../../fixtures/adv360/mouse.keymap");
        std::fs::write(&path, original).expect("keymap");
        std::fs::write(
            dir.join("info.json"),
            include_str!("../../../fixtures/adv360/info.json"),
        )
        .expect("layout");
        let parsed = keyloom_keymap::KeymapFile::parse(original).expect("mouse keymap");
        let mut found = None;
        for layer in 0..parsed.layers().len() {
            for index in 0..parsed.layers()[layer].len() {
                if parsed.binding(layer, index) == Some("&mkp MB4") {
                    found = Some((layer, index));
                }
            }
        }
        let (layer, index) = found.expect("mouse button 4");

        let (handle, editor) = open_editor(cx, &path);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click(format!("layer-{layer}"), cx);
            window.click(format!("key-{index}"), cx);
            window.render_frame(cx);
            assert_eq!(
                editor.read(cx).keymap.binding(layer, index),
                Some("&mkp MB4")
            );
            assert_eq!(window.find("binding").value(), Some("&mkp MB4"));
            assert_eq!(window.find("binding-name").label(), Some("Mouse button 4"));
            assert_eq!(
                window.find("binding-detail").label(),
                Some("The fourth mouse button.")
            );
            window.click("find-key", cx);
            window.input("battery", cx);
            window.render_frame(cx);
            assert_eq!(window.find("pick-0").label(), Some("Battery"));
            window.click("pick-0", cx);
            window.render_frame(cx);
            assert_eq!(
                editor.read(cx).keymap.binding(layer, index),
                Some("&stp STP_BAT")
            );
            assert_eq!(window.find("binding").value(), Some("&stp STP_BAT"));
            assert_eq!(window.find("binding-name").label(), Some("Battery"));
            window.click("save", cx);
            assert_eq!(window.find("status").label(), Some("Saved"));
        })
        .expect("window");

        let saved = std::fs::read_to_string(&path).expect("saved keymap");
        let from = "&mkp MB4";
        let to = "&stp STP_BAT";
        assert_eq!(original.matches(from).count(), 1);
        let start = original.find(from).expect("mb4 span");
        assert_eq!(&saved[..start], &original[..start]);
        assert_eq!(&saved[start..start + to.len()], to);
        assert_eq!(&saved[start + to.len()..], &original[start + from.len()..]);
        assert!(saved.contains("homerow_mods"));
        assert!(saved.contains("#include \"macros.dtsi\""));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gpui_kit::test]
    fn colemak_preview_cancels_and_apply_undoes_in_one_step(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (dir, path, original) = temp_adv360("quick");
        let (handle, editor) = open_editor(cx, &path);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("quick-fn").is_some());
            window.click("quick-colemak", cx);
            assert_eq!(window.find("status").label(), Some("Preview"));
            let e = key_index(&editor, cx, "&kp E");
            let q = key_index(&editor, cx, "&kp Q");
            assert_eq!(
                row_label(window, &format!("preview-change-{e}")),
                "&kp E -> &kp F"
            );
            assert_eq!(
                row_label(window, &format!("preview-keep-{q}")),
                "&kp Q unchanged"
            );
            let preview = editor.read(cx).preview.clone().expect("preview");
            assert_eq!(preview.changes.len(), 16);
            assert_eq!(preview.unchanged.len(), 10);
            assert!(
                preview
                    .changes
                    .iter()
                    .any(|edit| edit.label() == "&kp P -> &kp SEMI")
            );
            assert!(preview.unchanged.iter().any(|edit| edit.from == "&kp A"));
            window.click("preview-cancel", cx);
            assert!(editor.read(cx).preview.is_none());
            assert_eq!(editor.read(cx).keymap.source(), original);
            window.click("quick-colemak", cx);
            window.click("preview-apply", cx);
            assert_eq!(editor.read(cx).keymap.binding(0, e), Some("&kp F"));
            assert!(
                editor
                    .read(cx)
                    .keymap
                    .source()
                    .contains("#include <behaviors.dtsi>")
            );
            assert!(editor.read(cx).keymap.source().contains("homerow_mods"));
            assert_eq!(editor.read(cx).history.undo_available(), 1);
            window.click("undo", cx);
            assert_eq!(editor.read(cx).keymap.source(), original);
            window.click("quick-trans", cx);
            window.click("preview-apply", cx);
            assert!(
                (0..editor.read(cx).keymap.layers()[0].len()).all(|index| editor
                    .read(cx)
                    .keymap
                    .binding(0, index)
                    == Some("&trans"))
            );
            assert_eq!(editor.read(cx).keymap.binding(1, 0), Some("&kp EQUAL"));
            window.click("undo", cx);
            assert_eq!(editor.read(cx).keymap.source(), original);
        })
        .expect("window");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gpui_kit::test]
    fn replace_from_file_previews_cancels_applies_and_undoes_in_one_step(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (dir, path, original) = temp_adv360("replace-file");
        let candidate_text = include_str!("../../../fixtures/adv360/mouse.keymap");
        let source_path = dir.join("mouse.keymap");
        std::fs::write(&source_path, candidate_text).expect("candidate");
        let expected = keyloom_keymap::replace_preview(
            &keyloom_keymap::KeymapFile::parse(&original).expect("open keymap"),
            &keyloom_keymap::KeymapFile::parse(candidate_text).expect("candidate"),
        );
        let first = expected.bindings.first().expect("a binding change").clone();
        let count_label = format!(
            "{} binding changes, {} layer changes.",
            expected.bindings.len(),
            expected.layers.len()
        );

        let (handle, editor) = open_editor(cx, &path);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("key-0", cx);
            assert_eq!(editor.read(cx).selected, Some(0));
            type_replace_path(window, &source_path.to_string_lossy(), cx);
            window.click("replace-from", cx);

            assert_eq!(
                editor.read(cx).keymap.source(),
                original,
                "preview mutates nothing"
            );
            assert_eq!(editor.read(cx).history.undo_available(), 0);
            assert_eq!(window.find("status").label(), Some("Replace preview"));
            let source_label = row_label(window, "replace-source");
            assert!(
                source_label.contains(&source_path.display().to_string()),
                "{source_label}"
            );
            let dest_label = row_label(window, "replace-dest");
            assert!(
                dest_label.contains(&path.display().to_string()),
                "{dest_label}"
            );
            assert_eq!(row_label(window, "replace-count"), count_label);
            assert_eq!(
                row_label(
                    window,
                    &format!("replace-change-{}-{}", first.layer, first.index)
                ),
                first.label()
            );

            window.click("replace-cancel", cx);
            assert!(editor.read(cx).replacement.is_none());
            assert_eq!(editor.read(cx).keymap.source(), original);
            assert_eq!(editor.read(cx).selected, Some(0));
            assert_eq!(editor.read(cx).layer, 0);
            assert_eq!(editor.read(cx).history.undo_available(), 0);
            assert_eq!(editor.read(cx).history.redo_available(), 0);
            assert!(!editor.read(cx).differs_from_disk(cx));
            assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
            assert_eq!(
                std::fs::read_to_string(&source_path).expect("candidate"),
                candidate_text
            );

            window.click("replace-from", cx);
            window.click("replace-apply", cx);
            assert_eq!(editor.read(cx).keymap.source(), candidate_text);
            assert_eq!(editor.read(cx).history.undo_available(), 1);
            assert_eq!(editor.read(cx).selected, None);
            assert_eq!(editor.read(cx).layer, 0);
            assert!(editor.read(cx).preview.is_none());
            assert_eq!(editor.read(cx).field_text(cx), "");
            assert_eq!(window.find("layer-name").value(), Some("Base"));
            let replaced = with_disk("Replaced");
            assert_eq!(window.find("status").label(), Some(replaced.as_str()));
            assert!(editor.read(cx).replacement.is_none());
            assert_eq!(
                std::fs::read_to_string(&path).expect("keymap"),
                original,
                "apply does not write the open file"
            );
            assert_eq!(
                std::fs::read_to_string(&source_path).expect("candidate"),
                candidate_text,
                "apply does not write the source file"
            );

            window.click("undo", cx);
            assert_eq!(editor.read(cx).keymap.source(), original);
            window.click("redo", cx);
            assert_eq!(editor.read(cx).keymap.source(), candidate_text);

            window.click("save", cx);
            assert_eq!(window.find("status").label(), Some("Saved"));
        })
        .expect("window");
        assert_eq!(
            std::fs::read_to_string(&path).expect("saved"),
            candidate_text
        );
        assert_eq!(
            std::fs::read_to_string(&source_path).expect("candidate"),
            candidate_text
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gpui_kit::test]
    fn replace_stock_and_invalid_candidates_leave_the_window_alone(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (dir, path, original) = temp_adv360("replace-invalid");
        let same_path = dir.join("same.keymap");
        std::fs::write(&same_path, &original).expect("identical candidate");
        let bad_path = dir.join("bad.keymap");
        std::fs::write(&bad_path, "this is not a keymap\n").expect("bad candidate");
        let short_path = dir.join("short.keymap");
        std::fs::write(
            &short_path,
            "/ {\n    keymap {\n        compatible = \"zmk,keymap\";\n        default_layer {\n            display-name = \"Base\";\n            bindings = < &kp A &kp B >;\n        };\n    };\n};\n",
        )
        .expect("short candidate");

        let (handle, editor) = open_editor(cx, &path);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);

            type_replace_path(window, &same_path.to_string_lossy(), cx);
            window.click("replace-from", cx);
            assert_eq!(window.find("status").label(), Some("Nothing to change"));
            assert!(editor.read(cx).replacement.is_none());
            assert!(window.try_find("replace-preview").is_none());

            type_replace_path(window, &dir.join("missing.keymap").to_string_lossy(), cx);
            window.click("replace-from", cx);
            let missing = window.find("status").label().unwrap_or_default().to_owned();
            assert!(missing.starts_with("Replace failed:"), "{missing}");
            assert!(missing.ends_with("The file was not written."), "{missing}");

            type_replace_path(window, &bad_path.to_string_lossy(), cx);
            window.click("replace-from", cx);
            let bad = window.find("status").label().unwrap_or_default().to_owned();
            assert!(bad.starts_with("Replace failed:"), "{bad}");
            assert!(bad.ends_with("The file was not written."), "{bad}");

            let short_text = short_path.to_string_lossy().into_owned();
            type_replace_path(window, &short_text, cx);
            assert_eq!(
                window.find("replace-path").value(),
                Some(short_text.as_str())
            );
            assert!(short_path.is_file());
            window.click("replace-from", cx);
            assert_eq!(
                window.find("status").label(),
                Some(
                    "Replace: Base has 2 keys. The layout has 76 keys. \
                     The file was not written."
                )
            );
            assert!(editor.read(cx).replacement.is_none());
            assert!(window.try_find("replace-preview").is_none());
            assert_eq!(editor.read(cx).keymap.source(), original);
            assert_eq!(editor.read(cx).history.undo_available(), 0);
            assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

            window.click("key-0", cx);
            replace_binding(window, "&kp Q", cx);
            window.click("key-1", cx);
            assert_eq!(editor.read(cx).history.undo_available(), 1);
            window.click("replace-stock", cx);
            let stock_source = row_label(window, "replace-source");
            assert!(
                stock_source.contains("bundled V3.0 stock keymap"),
                "{stock_source}"
            );
            assert!(
                stock_source.contains("stock.keymap in the repo"),
                "{stock_source}"
            );
            assert!(
                stock_source.contains("not the firmware on the keyboard"),
                "{stock_source}"
            );
            assert_eq!(
                row_label(window, "replace-change-0-0"),
                "Base key 0: &kp Q -> &kp EQUAL"
            );
            window.click("replace-apply", cx);
            assert_eq!(editor.read(cx).keymap.source(), original);
            assert_eq!(editor.read(cx).history.undo_available(), 2);
            window.click("undo", cx);
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp Q"));
            window.click("undo", cx);
            assert_eq!(editor.read(cx).keymap.source(), original);
            assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
        })
        .expect("window");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gpui_kit::test]
    fn replace_commits_a_dirty_field_and_clamps_to_fewer_layers(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (dir, path, original) = temp_adv360("replace-dirty");
        let bindings = (0..76).map(|_| "&kp A").collect::<Vec<_>>().join(" ");
        let candidate_text = format!(
            "/ {{\n    keymap {{\n        compatible = \"zmk,keymap\";\n        only_layer {{\n            display-name = \"Only\";\n            bindings = < {bindings} >;\n        }};\n    }};\n}};\n"
        );
        let candidate_path = dir.join("only.keymap");
        std::fs::write(&candidate_path, &candidate_text).expect("candidate");

        let (handle, editor) = open_editor(cx, &path);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("layer-2", cx);
            window.click("key-0", cx);
            replace_binding(window, "&kp Q", cx);
            assert_eq!(window.find("binding").value(), Some("&kp Q"));
            assert_ne!(editor.read(cx).keymap.binding(2, 0), Some("&kp Q"));

            type_replace_path(window, &candidate_path.to_string_lossy(), cx);
            window.click("replace-from", cx);
            assert_eq!(
                editor.read(cx).keymap.binding(2, 0),
                Some("&kp Q"),
                "replace commits the pending field first"
            );
            assert_eq!(editor.read(cx).history.undo_available(), 1);
            assert_eq!(editor.read(cx).layer, 2);
            assert_eq!(editor.read(cx).selected, Some(0));
            assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);

            window.click("replace-cancel", cx);
            assert!(editor.read(cx).replacement.is_none());
            assert_eq!(editor.read(cx).keymap.binding(2, 0), Some("&kp Q"));
            assert_eq!(editor.read(cx).history.undo_available(), 1);

            window.click("replace-from", cx);
            window.click("replace-apply", cx);
            assert_eq!(editor.read(cx).keymap.source(), candidate_text);
            assert_eq!(editor.read(cx).keymap.layers().len(), 1);
            assert_eq!(editor.read(cx).layer, 0, "layer clamps into the new file");
            assert_eq!(editor.read(cx).selected, None);
            assert_eq!(editor.read(cx).field_text(cx), "");
            assert_eq!(window.find("layer-name").value(), Some("Only"));
            assert_eq!(editor.read(cx).history.undo_available(), 2);

            window.click("undo", cx);
            assert_eq!(editor.read(cx).keymap.layers().len(), 8);
            assert_eq!(editor.read(cx).keymap.binding(2, 0), Some("&kp Q"));
            window.click("undo", cx);
            assert_eq!(editor.read(cx).keymap.source(), original);
            window.click("redo", cx);
            window.click("redo", cx);
            assert_eq!(editor.read(cx).keymap.source(), candidate_text);

            window.click("close", cx);
        })
        .expect("window");

        assert_eq!(
            cx.pending_prompt(),
            Some((
                "Discard unsaved keymap bytes?".to_owned(),
                "The file on disk is unchanged.".to_owned()
            ))
        );
        cx.simulate_prompt_answer("Discard");
        cx.run_until_parked();
        assert_eq!(
            std::fs::read_to_string(&path).expect("discard leaves disk"),
            original
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gpui_kit::test]
    fn function_row_is_hidden_without_fn_bindings(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let dir = std::env::temp_dir().join(format!(
            "keyloom-nofn-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("plain.keymap");
        std::fs::write(
            &path,
            "\n/ {\n    keymap {\n        compatible = \"zmk,keymap\";\n        default_layer {\n            bindings = < &kp Q >;\n        };\n    };\n};\n",
        )
        .expect("keymap");
        let (handle, _) = open_editor(cx, &path);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("quick-fn").is_none());
            assert!(window.try_find("quick-colemak").is_some());
        })
        .expect("window");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn key_index(editor: &gpui_kit::Entity<Editor>, cx: &gpui_kit::App, binding: &str) -> usize {
        let keymap = &editor.read(cx).keymap;
        (0..keymap.layers()[0].len())
            .find(|index| keymap.binding(0, *index) == Some(binding))
            .unwrap_or_else(|| panic!("missing {binding}"))
    }

    fn row_label(window: &gpui_kit::Window, id: &str) -> String {
        window
            .find(gpui_kit::SharedString::from(id.to_owned()))
            .label()
            .unwrap_or_else(|| panic!("missing {id}"))
            .to_owned()
    }

    #[gpui_kit::test]
    fn keyboard_moves_undo_and_redo_without_writing(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (dir, path, original) = temp_adv360("keys");
        let (handle, editor) = open_editor(cx, &path);
        let (undo, redo) = super::history_chords();
        let on_disk = |path: &Path| std::fs::read_to_string(path).expect("keymap");

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("board").focused(), Some(true));
            assert_eq!(editor.read(cx).selected, None);

            window.press("right", cx);
            assert_eq!(editor.read(cx).selected, Some(0));
            assert_eq!(window.find("binding").value(), Some("&kp EQUAL"));
            assert_eq!(window.find("binding").focused(), Some(false));
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp EQUAL"));

            window.press("right", cx);
            assert_eq!(editor.read(cx).selected, Some(1));
            assert_eq!(window.find("binding").value(), Some("&kp N1"));
            assert_eq!(on_disk(&path), original, "moving does not write");

            window.press("left", cx);
            assert_eq!(editor.read(cx).selected, Some(0));
            window.press("left", cx);
            assert_eq!(editor.read(cx).selected, Some(0));

            window.click("binding", cx);
            replace_binding(window, "nope;", cx);
            let board = editor.read(cx).focus.clone();
            board.focus(window, cx);
            window.press("right", cx);
            assert_eq!(editor.read(cx).selected, Some(0));
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp EQUAL"));
            assert_eq!(
                window.find("status").label(),
                Some(
                    "Base key 0: a binding must be a behavior or a macro call, with no < > ; or newline. The file was not written."
                )
            );
            assert_eq!(on_disk(&path), original);

            window.click("binding", cx);
            replace_binding(window, "&kp Q", cx);
            assert_eq!(window.find("binding").value(), Some("&kp Q"));
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp EQUAL"));
            window.press("right", cx);
            assert_eq!(editor.read(cx).selected, Some(0));
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp EQUAL"));
            assert_eq!(window.find("binding").value(), Some("&kp Q"));
            assert_eq!(window.find("binding").focused(), Some(true));

            editor.read(cx).focus.clone().focus(window, cx);
            window.press("right", cx);
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp Q"));
            assert_eq!(editor.read(cx).selected, Some(1));
            let edited = with_disk("Edited");
            assert_eq!(window.find("status").label(), Some(edited.as_str()));
            assert_eq!(on_disk(&path), original);

            window.click("find-key", cx);
            window.input("q", cx);
            assert_eq!(window.find("find-key").value(), Some("q"));
            assert_eq!(window.find("find-key").focused(), Some(true));
            assert_eq!(window.find("pick-0").label(), Some("Q"));
            window.press("right", cx);
            assert_eq!(window.find("find-key").value(), Some("q"));
            assert_eq!(editor.read(cx).selected, Some(1));
            window.press(undo, cx);
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp Q"));
            assert_eq!(editor.read(cx).selected, Some(1));
            assert_eq!(window.find("find-key").focused(), Some(true));
            assert_eq!(on_disk(&path), original);

            editor.read(cx).focus.clone().focus(window, cx);
            window.press(undo, cx);
            assert_eq!(window.find("status").label(), Some("Undone"));
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp EQUAL"));
            assert_eq!(on_disk(&path), original);
            window.press(redo, cx);
            let redone = with_disk("Redone");
            assert_eq!(window.find("status").label(), Some(redone.as_str()));
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp Q"));
            assert_eq!(on_disk(&path), original);
            window.press(undo, cx);
            window.click("save", cx);
            assert_eq!(window.find("status").label(), Some("Saved"));

            assert_eq!(
                editor.read(cx).keymap.layers()[4].display_name(),
                Some("Red")
            );
            window.click("layer-4", cx);
            assert_eq!(editor.read(cx).selected, None);
            editor.read(cx).focus.clone().focus(window, cx);
            window.press("right", cx);
            assert_eq!(
                window.find("status").label(),
                Some("No binding on this layer")
            );
            assert_eq!(editor.read(cx).selected, None);
            assert_eq!(on_disk(&path), original);
        })
        .expect("window");

        assert_eq!(on_disk(&path), original);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gpui_kit::test]
    fn a_missing_sibling_uses_the_bundled_layout_without_confirming_it(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let dir = std::env::temp_dir().join(format!(
            "keyloom-bundled-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let stock = dir.join("stock.keymap");
        std::fs::write(
            &stock,
            include_str!("../../../fixtures/adv360/stock.keymap"),
        )
        .expect("stock");
        let (handle, _editor) = open_editor(cx, &stock);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(
                window.find("status").label(),
                Some("The bundled Advantage360 layout is in use.")
            );
            assert!(window.find("key-0").visible());
            assert!(window.find("key-75").visible());
            assert!(window.try_find("key-76").is_none());
        })
        .expect("bundled");
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("close", cx);
        })
        .expect("clean close");
        assert!(!cx.has_pending_prompt());

        let tiny = dir.join("tiny.keymap");
        std::fs::write(
            &tiny,
            r#"/ {
    keymap {
        compatible = "zmk,keymap";
        default_layer {
            display-name = "Base";
            bindings = < &kp A &kp B >;
        };
    };
};
"#,
        )
        .expect("tiny");
        let (tiny_window, _) = open_editor(cx, &tiny);
        cx.update_window(tiny_window, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(
                window.find("status").label(),
                Some(
                    "The bundled Advantage360 layout is in use. Base has 2 keys. The layout has 76 keys. The file was not written."
                )
            );
        })
        .expect("mismatched");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn changed_ends_ignores_a_shared_prefix_and_suffix() {
        let (start, end_before, end_after) = changed_ends("aa OLD zz", "aa NEW zz");
        assert_eq!(start, 3);
        assert_eq!(&"aa OLD zz"[start..end_before], "OLD");
        assert_eq!(&"aa NEW zz"[start..end_after], "NEW");
    }

    #[gpui_kit::test]
    fn guide_shows_four_steps_and_dismiss_leaves_the_keymap(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (dir, path, original) = temp_adv360("guide");
        let (handle, _editor) = open_editor(cx, &path);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_open_board(window);
            let steps = [
                window.find("guide-step-1").label().map(str::to_owned),
                window.find("guide-step-2").label().map(str::to_owned),
                window.find("guide-step-3").label().map(str::to_owned),
                window.find("guide-step-4").label().map(str::to_owned),
            ];
            assert!(window.try_find("guide-step-5").is_none());
            let text = steps
                .iter()
                .flatten()
                .cloned()
                .collect::<Vec<_>>()
                .join(" ");
            assert!(
                text.len() < 240,
                "the guide is four steps, not a manual: {text}"
            );
            assert!(
                !text.to_lowercase().contains("usb"),
                "the guide does not mention USB: {text}"
            );
            assert_eq!(
                steps,
                [
                    Some("Open a keymap.".to_owned()),
                    Some("Click a key.".to_owned()),
                    Some("Type a plain name such as equals, then press Enter.".to_owned()),
                    Some("Save.".to_owned()),
                ]
            );
            assert_eq!(
                window.find("hint").label(),
                Some("Type a plain name. Save changes only the selected key.")
            );
            window.click("guide-dismiss", cx);
            assert!(window.try_find("guide").is_none());
            assert!(window.try_find("guide-step-1").is_none());
            assert!(window.find("hint").visible());
        })
        .expect("window");

        let saved = std::fs::read_to_string(&path).expect("keymap");
        assert_eq!(saved, original, "dismiss does not change keymap bytes");
        let flag = dir.join(".adv360.keymap.keyloom-guide");
        assert!(flag.is_file(), "dismiss writes a flag outside the keymap");
        assert_ne!(flag, path);

        let (handle, _editor) = open_editor(cx, &path);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(
                window.try_find("guide").is_none(),
                "the next launch stays quiet"
            );
            assert!(window.find("hint").visible());
            assert_eq!(window.find("status").label(), Some("Open"));
        })
        .expect("second window");
        assert_eq!(std::fs::read_to_string(&path).expect("keymap"), original);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
