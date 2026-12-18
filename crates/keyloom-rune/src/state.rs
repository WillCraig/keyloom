//! Framework-free editor state for the Rune Keyloom window.
//!
//! This is a faithful port of the state machine in `crates/keyloom/src/editor.rs`
//! (the GPUI implementation, which stays untouched until cutover). Every method
//! here mirrors one GPUI handler: same order of checks, same status sentences,
//! same history steps, same disk-safety rules. The view layer only renders this
//! state and turns the returned focus targets into `Tx::focus` calls.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use keyloom_keymap::{
    BlankBinding, EditError, EditHistory, HistoryStep, KeymapFile, LetterLayout, ModifierOutcome,
    ModifierSet, ModifierStyle, ParseError, PhysicalLayout, QuickPreview, ReplacePreview,
    action_for_binding, alt_gui_preview, describe_binding, function_preview,
    function_row_available, key_label, letter_preview, modifier_list, replace_preview,
    search_actions, transparent_preview,
};
use rune::TextEdit;

pub const UNIT: f32 = 50.0;
pub const GAP: f32 = 5.0;
pub const PAD: f32 = 24.0;
pub const HINT: &str = "Type a plain name. Save changes only the selected key.";
pub const GUIDE_STEPS: [&str; 4] = [
    "Open a keymap.",
    "Click a key.",
    "Type a plain name such as equals, then press Enter.",
    "Save.",
];
pub const DISK_UNCHANGED: &str = "The file on disk is unchanged.";
pub const BUNDLED_STOCK: &str = include_str!("../../../fixtures/adv360/stock.keymap");
pub const BUNDLED_STOCK_SOURCE: &str = "the bundled V3.0 stock keymap (fixtures/adv360/stock.keymap \
     in the repo, not the firmware on the keyboard)";
pub const BUNDLED_LAYOUT: &str = "The bundled Advantage360 layout is in use.";
pub const BUNDLED_INFO: &str = include_str!("../../../fixtures/adv360/info.json");
/// Binding rows shown before the rest collapse into the change count.
pub const REPLACE_ROW_CAP: usize = 40;
pub const ZOOM_MIN: f32 = 0.5;
pub const ZOOM_MAX: f32 = 2.5;
pub const ZOOM_STEP: f32 = 1.25;

/// The welcome screen's own state.
#[derive(Default)]
pub struct WelcomeState {
    pub path: TextEdit,
    pub status: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Welcome,
    Editor,
}

/// A search hit the pick buttons can insert.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    pub binding: String,
    pub title: String,
    pub detail: String,
}

/// A whole-file replacement waiting for Replace or Cancel. `source` names
/// where the candidate came from; the open path never changes.
#[derive(Clone)]
pub struct PendingReplace {
    pub preview: ReplacePreview,
    pub source: String,
}

/// Keyloom's window state: either the welcome screen or one open editor.
pub struct Keyloom {
    pub screen: Screen,
    pub welcome: WelcomeState,
    pub editor: Option<Box<EditorState>>,
}

impl Keyloom {
    #[must_use]
    pub fn welcome() -> Self {
        let mut path = TextEdit::new("");
        path.focused = true;
        Self {
            screen: Screen::Welcome,
            welcome: WelcomeState {
                path,
                status: "Open a keymap.".to_owned(),
            },
            editor: None,
        }
    }

    #[must_use]
    pub fn editor_state(editor: EditorState) -> Self {
        Self {
            screen: Screen::Editor,
            welcome: WelcomeState {
                status: "Open a keymap.".to_owned(),
                ..WelcomeState::default()
            },
            editor: Some(Box::new(editor)),
        }
    }

    /// The open editor. Panics only if the view is built wrong (editor widgets
    /// rendered while the welcome screen is active).
    #[must_use]
    pub fn ed(&self) -> &EditorState {
        self.editor
            .as_deref()
            .expect("editor screen has editor state")
    }

    pub fn ed_mut(&mut self) -> &mut EditorState {
        self.editor
            .as_mut()
            .expect("editor screen has editor state")
    }

    /// Welcome's "Open" button and Enter in the path field.
    ///
    /// Returns the element key that should receive focus after the state
    /// change (`board` when a keymap opened).
    pub fn welcome_open_typed(&mut self) -> Option<&'static str> {
        let text = EditorState::live_text(&self.welcome.path).trim().to_owned();
        if text.is_empty() {
            "Type a keymap path.".clone_into(&mut self.welcome.status);
            return None;
        }
        let path = PathBuf::from(&text);
        if let Err(error) = prepare_open(&path) {
            self.welcome.status = error;
            return None;
        }
        match EditorState::open(path) {
            Ok(editor) => {
                self.welcome.path.focused = false;
                self.editor = Some(Box::new(editor));
                self.screen = Screen::Editor;
                Some("board")
            }
            Err(error) => {
                self.welcome.status = error;
                None
            }
        }
    }
}

pub struct EditorState {
    pub path: PathBuf,
    pub keymap: KeymapFile,
    pub history: EditHistory,
    pub layout: PhysicalLayout,
    pub layer: usize,
    pub selected: Option<usize>,
    pub preview: Option<QuickPreview>,
    pub replacement: Option<PendingReplace>,
    pub mods: ModifierSet,
    pub binding: TextEdit,
    pub layer_name: TextEdit,
    pub search: TextEdit,
    pub replace_path: TextEdit,
    pub status: String,
    pub show_guide: bool,
    pub close_prompt: bool,
    /// Search cache: the query whose matches are in `matches`, refreshed once
    /// per changed query (mirrors GPUI's `shown_query`/`matches` snapshot read
    /// during render and on submit/pick). The query is the live field text
    /// with any IME preedit spliced in (`live_text`).
    shown_query: RefCell<Option<String>>,
    matches: RefCell<Vec<Pick>>,
    /// Bytes last loaded or last saved. The window can differ from this again.
    pub disk: String,
    pub bundled: bool,
    pub scale: f32,
}

impl EditorState {
    /// Open a keymap path. Same steps, order and errors as GPUI `Editor::open`.
    pub fn open(path: PathBuf) -> Result<Self, String> {
        let keymap_text = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
        let keymap = KeymapFile::parse(&keymap_text).map_err(|error| error.to_string())?;
        let (layout, bundled) = load_layout(&path)?;
        let disk = keymap.source().to_owned();
        let initial_name = keymap
            .layers()
            .first()
            .and_then(|layer| layer.display_name())
            .unwrap_or("")
            .to_owned();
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
            binding: TextEdit::new(""),
            layer_name: TextEdit::new(initial_name),
            search: TextEdit::new(""),
            replace_path: TextEdit::new(""),
            status: String::new(),
            show_guide,
            close_prompt: false,
            shown_query: RefCell::new(None),
            matches: RefCell::new(Vec::new()),
            disk,
            bundled,
            scale: 1.0,
        };
        editor.status = editor.opening_status();
        // Prime the search snapshot at open, like GPUI's `sync_search`.
        let _ = editor.search_matches();
        Ok(editor)
    }

    /// In-memory editor built from bundled bytes, for headless scenes and tests
    /// that never touch a real user file. `path` is only a display name.
    #[must_use]
    pub fn from_source(path: PathBuf, source: &str) -> Self {
        let keymap = KeymapFile::parse(source).expect("bundled keymap parses");
        let layout = PhysicalLayout::parse(BUNDLED_INFO).expect("bundled layout parses");
        let disk = keymap.source().to_owned();
        let initial_name = keymap
            .layers()
            .first()
            .and_then(|layer| layer.display_name())
            .unwrap_or("")
            .to_owned();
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
            binding: TextEdit::new(""),
            layer_name: TextEdit::new(initial_name),
            search: TextEdit::new(""),
            replace_path: TextEdit::new(""),
            status: String::new(),
            show_guide: true,
            close_prompt: false,
            shown_query: RefCell::new(None),
            matches: RefCell::new(Vec::new()),
            disk,
            bundled: true,
            scale: 1.0,
        };
        editor.status = editor.opening_status();
        let _ = editor.search_matches();
        editor
    }

    #[must_use]
    pub fn key_place(&self, index: usize) -> String {
        let name = self
            .keymap
            .layers()
            .get(self.layer)
            .map_or("This layer", |layer| {
                layer.display_name().unwrap_or_else(|| layer.name())
            });
        format!("{name} key {index}")
    }

    #[must_use]
    pub fn layout_mismatch(&self) -> String {
        layout_mismatch_for(&self.keymap, self.layout.len())
    }

    #[must_use]
    pub fn opening_status(&self) -> String {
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
    #[must_use]
    pub fn report(&self, message: &str) -> String {
        if self.keymap.source() == self.disk {
            message.to_owned()
        } else {
            format!("{message}. {DISK_UNCHANGED}")
        }
    }

    /// What a text field currently shows: committed text with any active IME
    /// preedit spliced in at its selection, exactly as Rune lays it out and as
    /// GPUI's `InputState::value()` reports marked text. Live search and the
    /// binding note read this so composition updates them before commit.
    #[must_use]
    pub fn live_text(edit: &TextEdit) -> String {
        edit.display().0
    }

    #[must_use]
    pub fn field_text(&self) -> String {
        Self::live_text(&self.binding)
    }

    /// Splice the Binding field into the selected key, if any. Records one
    /// history step when the bytes change; a rejected edit names the key and
    /// leaves the file alone. Returns whether the field was accepted.
    pub fn commit_field(&mut self) -> bool {
        let Some(index) = self.selected else {
            return true;
        };
        let text = self.field_text();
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

    fn select_all_binding(&mut self) {
        let len = self.binding.text.len();
        self.binding.set_selection(0, len);
    }

    /// A click on a keycap. Returns the element key to focus.
    pub fn select_key(&mut self, index: usize) -> Option<&'static str> {
        self.choose_key(index, true)
    }

    /// Shared by click (`focus_field = true`) and keyboard moves. A click
    /// focuses Binding; a keyboard move leaves focus on the board so the next
    /// arrow still moves. A rejected or unavailable key returns the focus
    /// target to use.
    pub fn choose_key(&mut self, index: usize, focus_field: bool) -> Option<&'static str> {
        if self.keymap.binding(self.layer, index).is_none() {
            self.status = self.report("No binding on this layer");
            return None;
        }
        if !self.commit_field() {
            return Some("binding");
        }
        self.selected = Some(index);
        self.mods = ModifierSet::default();
        let text = self
            .keymap
            .binding(self.layer, index)
            .unwrap_or("")
            .to_owned();
        self.binding.replace_text(text);
        self.select_all_binding();
        if focus_field {
            Some("binding")
        } else {
            Some("board")
        }
    }

    /// Left/Right on the board: the next key that has a binding. Stays put at
    /// either end. `None` when this layer has nothing to select.
    pub fn move_selection(&mut self, forward: bool) -> Option<&'static str> {
        let indexes = self.binding_indexes();
        let Some(target) = neighbor(&indexes, self.selected, forward) else {
            self.selected = None;
            self.status = self.report("No binding on this layer");
            return None;
        };
        self.choose_key(target, false)
    }

    #[must_use]
    pub fn binding_indexes(&self) -> Vec<usize> {
        (0..self.layout.len())
            .filter(|index| self.keymap.binding(self.layer, *index).is_some())
            .collect()
    }

    /// A click on a layer tab. Commits the Binding field first; a rejected
    /// edit keeps the current layer. Returns a focus target when focus must
    /// move back to the Binding field (none today; kept for symmetry).
    pub fn select_layer(&mut self, layer: usize) -> Option<&'static str> {
        if !self.commit_field() {
            return None;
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
        self.layer_name.replace_text(name);
        None
    }

    fn show_preview(&mut self, preview: QuickPreview) {
        self.preview = Some(preview);
        self.status = self.report("Preview");
    }

    pub fn preview_letters(&mut self, letters: LetterLayout) {
        match letter_preview(&self.keymap, &self.layout, self.layer, letters) {
            Ok(preview) => self.show_preview(preview),
            Err(error) => self.status = self.report(&error.to_string()),
        }
    }

    pub fn preview_alt_gui(&mut self) {
        match alt_gui_preview(&self.keymap, self.layer) {
            Ok(preview) => self.show_preview(preview),
            Err(error) => self.status = self.report(&error.to_string()),
        }
    }

    pub fn preview_function_row(&mut self) {
        match function_preview(&self.keymap, self.layer) {
            Ok(preview) => self.show_preview(preview),
            Err(error) => self.status = self.report(&error.to_string()),
        }
    }

    pub fn preview_transparent(&mut self) {
        match transparent_preview(&self.keymap, self.layer) {
            Ok(preview) => self.show_preview(preview),
            Err(error) => self.status = self.report(&error.to_string()),
        }
    }

    pub fn cancel_preview(&mut self) {
        self.preview = None;
        self.status = self.report("Canceled");
    }

    pub fn apply_preview(&mut self) {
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
                self.refresh_binding();
            }
            Err(error) => {
                self.status = self.report(&error.to_string());
            }
        }
    }

    /// Read the typed path, parse it, and offer it as a replacement. The
    /// source's own sibling layout is never adopted; the open window's
    /// layout stays the board geometry.
    pub fn begin_replace_from_path(&mut self) {
        let text = Self::live_text(&self.replace_path).trim().to_owned();
        if text.is_empty() {
            self.status = self.report("Type a keymap path to replace from.");
            return;
        }
        let source = PathBuf::from(&text);
        match parse_keymap_file(&source) {
            Ok(candidate) => {
                let label = source.display().to_string();
                self.offer_replace(&candidate, label);
            }
            Err(error) => {
                self.status = self.report(&format!(
                    "Replace failed: {error}. The file was not written."
                ));
            }
        }
    }

    pub fn replace_with_stock(&mut self) {
        match KeymapFile::parse(BUNDLED_STOCK) {
            Ok(candidate) => {
                self.offer_replace(&candidate, BUNDLED_STOCK_SOURCE.to_owned());
            }
            Err(error) => {
                self.status = self.report(&format!(
                    "Replace failed: {error}. The file was not written."
                ));
            }
        }
    }

    /// Discard the run of edits back to the bytes last loaded or saved,
    /// through the same preview and one history step as any replacement.
    pub fn reload_from_disk(&mut self) {
        match KeymapFile::parse(&self.disk) {
            Ok(candidate) => {
                let label = format!("the file on disk ({})", self.path.display());
                self.offer_replace(&candidate, label);
            }
            Err(error) => {
                self.status = self.report(&format!(
                    "Replace failed: {error}. The file was not written."
                ));
            }
        }
    }

    /// Check a candidate against the open layout, commit any pending binding
    /// edit, then show the diff. Nothing has changed yet at the check.
    pub fn offer_replace(&mut self, candidate: &KeymapFile, source: String) {
        if !candidate.matches_layout_len(self.layout.len()) {
            let mismatch = layout_mismatch_for(candidate, self.layout.len());
            self.status = self.report(&format!("Replace: {mismatch}"));
            return;
        }
        if !self.commit_field() {
            return;
        }
        let preview = replace_preview(&self.keymap, candidate);
        if preview.identical {
            self.replacement = None;
            self.status = self.report("Nothing to change");
            return;
        }
        self.status = self.report("Replace preview");
        self.replacement = Some(PendingReplace { preview, source });
    }

    pub fn cancel_replace(&mut self) {
        self.replacement = None;
        self.status = self.report("Canceled");
    }

    /// Swap in the candidate bytes as one history step. The open path and the
    /// disk snapshot stay put, so Save writes the replaced bytes to the open
    /// file and the close prompt still compares against disk.
    pub fn apply_replace(&mut self) {
        let Some(pending) = self.replacement.take() else {
            return;
        };
        let before = self.keymap.source().to_owned();
        match self.keymap.apply_replace(&pending.preview) {
            Ok(()) => {
                self.history.record(&before, self.keymap.source());
                self.status = self.report("Replaced");
                self.reset_after_replace();
            }
            Err(error) => {
                self.status = self.report(&error.to_string());
                self.replacement = Some(pending);
            }
        }
    }

    /// Layer, selection, quick preview, and fields may all name things the
    /// candidate does not have. Reset them against the new file.
    fn reset_after_replace(&mut self) {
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
        self.layer_name.replace_text(name);
        self.binding.replace_text("");
    }

    pub fn clamp_layer(&mut self) {
        if self.keymap.layers().is_empty() {
            self.layer = 0;
        } else {
            self.layer = self.layer.min(self.keymap.layers().len() - 1);
        }
    }

    pub fn toggle_modifier(&mut self, index: usize) {
        self.mods.toggle(index);
    }

    pub fn apply_style(&mut self, style: ModifierStyle) {
        let Some(index) = self.selected else {
            self.status = self.report("Select a key first");
            return;
        };
        if !self.commit_field() {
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
                self.refresh_binding();
            }
            Ok(ModifierOutcome::Kept(status)) => {
                self.status = self.report(status);
            }
            Err(error) => {
                self.status = self.report(&error.to_string());
            }
        }
    }

    pub fn apply_fill(&mut self, source: usize) {
        if !self.commit_field() {
            return;
        }
        let before = self.keymap.source().to_owned();
        match self.keymap.fill_layer(self.layer, source) {
            Ok(notice) => self.finish_layer(&before, notice.warning()),
            Err(error) => {
                self.status = self.report(&error.to_string());
            }
        }
    }

    pub fn apply_rename(&mut self) {
        if !self.commit_field() {
            return;
        }
        let name = Self::live_text(&self.layer_name);
        let before = self.keymap.source().to_owned();
        match self.keymap.rename_layer(self.layer, &name) {
            Ok(()) => self.finish_layer(&before, None),
            Err(error) => {
                self.status = self.report(&error.to_string());
            }
        }
    }

    pub fn apply_clear(&mut self, blank: BlankBinding) {
        if !self.commit_field() {
            return;
        }
        let before = self.keymap.source().to_owned();
        match self.keymap.clear_layer(self.layer, blank) {
            Ok(notice) => self.finish_layer(&before, notice.warning()),
            Err(error) => {
                self.status = self.report(&error.to_string());
            }
        }
    }

    fn finish_layer(&mut self, before: &str, warning: Option<&str>) {
        if self.keymap.source() != before {
            self.history.record(before, self.keymap.source());
            self.status = self.report(warning.unwrap_or("Edited"));
        }
        self.refresh_binding();
    }

    pub fn save(&mut self) {
        if !self.commit_field() {
            return;
        }
        match self
            .keymap
            .write_if_unchanged(&self.path, self.disk.as_bytes())
        {
            Ok(()) => {
                self.disk = self.keymap.source().to_owned();
                "Saved".clone_into(&mut self.status);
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
    }

    pub fn zoom_by(&mut self, factor: f32) {
        self.scale = (self.scale * factor).clamp(ZOOM_MIN, ZOOM_MAX);
    }

    #[must_use]
    pub fn differs_from_disk(&self) -> bool {
        if self.keymap.source() != self.disk {
            return true;
        }
        let Some(index) = self.selected else {
            return false;
        };
        let field = self.field_text();
        let field = field.trim();
        self.keymap.binding(self.layer, index) != Some(field)
    }

    /// A close request (Close button or OS window close). Returns `true` when
    /// the window may close at once; `false` when the unsaved-bytes prompt
    /// was opened instead. The file is left alone either way.
    pub fn request_close(&mut self) -> bool {
        if !self.differs_from_disk() {
            return true;
        }
        self.close_prompt = true;
        false
    }

    pub fn keep_open(&mut self) {
        self.close_prompt = false;
    }

    /// The search hits for the live field text (committed text plus any IME
    /// preedit), cached per query like GPUI's `shown_query`/`matches`.
    #[must_use]
    pub fn search_matches(&self) -> Vec<Pick> {
        let query = Self::live_text(&self.search);
        if self.shown_query.borrow().as_deref() == Some(query.as_str()) {
            return self.matches.borrow().clone();
        }
        let matches: Vec<Pick> = search_actions(&query)
            .into_iter()
            .map(|action| Pick {
                binding: action.binding.clone(),
                title: action.title.clone(),
                detail: action.detail.clone(),
            })
            .collect();
        *self.shown_query.borrow_mut() = Some(query);
        let mut cache = self.matches.borrow_mut();
        *cache = matches;
        cache.clone()
    }

    /// The last rendered search snapshot (GPUI's `self.matches`): Enter and
    /// pick clicks apply what the user sees, not a newer list recomputed after
    /// the search text changed without a render.
    fn cached_matches(&self) -> Vec<Pick> {
        self.matches.borrow().clone()
    }

    pub fn apply_first(&mut self) {
        let Some(binding) = self
            .cached_matches()
            .first()
            .map(|pick| pick.binding.clone())
        else {
            self.status = self.report("No matching key");
            return;
        };
        self.apply_binding(&binding);
    }

    pub fn apply_pick(&mut self, index: usize) {
        let Some(binding) = self
            .cached_matches()
            .get(index)
            .map(|pick| pick.binding.clone())
        else {
            return;
        };
        self.apply_binding(&binding);
    }

    pub fn undo(&mut self) {
        let step = self.history.undo(&mut self.keymap);
        self.finish_history(step, "Undone", "Nothing to undo", "Undo failed");
    }

    pub fn redo(&mut self) {
        let step = self.history.redo(&mut self.keymap);
        self.finish_history(step, "Redone", "Nothing to redo", "Redo failed");
    }

    fn finish_history(
        &mut self,
        step: Result<HistoryStep, ParseError>,
        restored: &str,
        end: &str,
        failed: &str,
    ) {
        let message = match step {
            Ok(HistoryStep::Restored) => {
                // A restored file may have a different layer count than the
                // one the pending replacement was diffed against.
                self.replacement = None;
                self.clamp_layer();
                self.refresh_binding();
                restored.to_owned()
            }
            Ok(HistoryStep::End) => end.to_owned(),
            Err(error) => format!("{failed}: {error}"),
        };
        self.status = self.report(&message);
    }

    pub fn refresh_binding(&mut self) {
        let Some(index) = self.selected else {
            return;
        };
        let text = self
            .keymap
            .binding(self.layer, index)
            .unwrap_or("")
            .to_owned();
        self.binding.replace_text(text);
    }

    pub fn apply_binding(&mut self, binding: &str) {
        if self.selected.is_none() {
            self.status = self.report("Select a key first");
            return;
        }
        self.binding.replace_text(binding.to_owned());
        let _ = self.commit_field();
    }

    pub fn dismiss_guide(&mut self) {
        let Some(path) = guide_flag_path(&self.path) else {
            self.status = self.report("Could not save the guide flag");
            return;
        };
        match std::fs::write(&path, "dismissed\n") {
            Ok(()) => self.show_guide = false,
            Err(error) => {
                self.status = self.report(&format!("Could not save the guide flag: {error}"));
            }
        }
    }

    #[must_use]
    pub fn aligned(&self) -> bool {
        self.keymap.matches_layout_len(self.layout.len())
    }

    #[must_use]
    pub fn keyword_for(&self, index: usize) -> (String, String) {
        // (visible label, spoken/accessible plain name) for keycap `index`.
        let aligned = self.aligned();
        let key = &self.layout.keys()[index];
        let binding = if aligned {
            self.keymap.binding(self.layer, index)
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
        (label, plain)
    }

    /// The binding note below the Binding field, if the field names an action.
    #[must_use]
    pub fn binding_note(&self) -> Option<(String, String)> {
        describe_binding(&self.field_text())
            .map(|action| (action.title.clone(), action.detail.clone()))
    }

    /// Whether the Function row quick action is offered.
    #[must_use]
    pub fn function_row_available(&self) -> bool {
        function_row_available(&self.keymap)
    }

    /// Modifier toggle buttons: (key id, label, on/off label).
    #[must_use]
    pub fn modifier_buttons(&self) -> Vec<(String, String, String)> {
        modifier_list()
            .iter()
            .map(|modifier| {
                let id = format!("mod-{}", modifier.keycode.to_ascii_lowercase());
                let on = format!("{} on", modifier.label);
                (id, modifier.label.to_owned(), on)
            })
            .collect()
    }
}

pub fn guide_flag_path(keymap: &Path) -> Option<PathBuf> {
    let name = keymap.file_name()?.to_string_lossy();
    let mut flag = keymap.to_path_buf();
    flag.set_file_name(format!(".{name}.keyloom-guide"));
    Some(flag)
}

#[must_use]
pub fn guide_is_dismissed(keymap: &Path) -> bool {
    guide_flag_path(keymap).is_some_and(|path| path.is_file())
}

#[must_use]
pub fn layout_mismatch_for(keymap: &KeymapFile, expected: usize) -> String {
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

#[must_use]
pub fn keys_word(count: usize) -> &'static str {
    if count == 1 { "key" } else { "keys" }
}

/// The next key that has a binding. Stays put at either end. `None` when this
/// layer has nothing to select.
#[must_use]
pub fn neighbor(indexes: &[usize], selected: Option<usize>, forward: bool) -> Option<usize> {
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

pub fn load_layout(keymap_path: &Path) -> Result<(PhysicalLayout, bool), String> {
    if let Some(parent) = keymap_path.parent() {
        let sibling = parent.join("info.json");
        if sibling.is_file() {
            let text = std::fs::read_to_string(&sibling).map_err(|error| error.to_string())?;
            return PhysicalLayout::parse(&text)
                .map(|layout| (layout, false))
                .map_err(|error| error.to_string());
        }
    }
    PhysicalLayout::parse(BUNDLED_INFO)
        .map(|layout| (layout, true))
        .map_err(|error| error.to_string())
}

/// Read and parse a keymap file. This does not load the layout beside
/// `path`; a replacement candidate must not change the board geometry.
pub fn parse_keymap_file(path: &Path) -> Result<KeymapFile, String> {
    let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
    KeymapFile::parse(&text).map_err(|error| error.to_string())
}

pub fn prepare_open(path: &Path) -> Result<(), String> {
    parse_keymap_file(path)?;
    load_layout(path)?;
    Ok(())
}
