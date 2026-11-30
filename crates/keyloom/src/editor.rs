use std::path::{Path, PathBuf};

use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Bounds, Context, Entity, FocusHandle, IntoElement, KeyBinding, ParentElement, Point,
    Render, Role, SharedString, Styled, Subscription, TestSupportExt as _, TitlebarOptions, Window,
    WindowBounds, WindowOptions, div, px, rgb, size,
};
use keyloom_keymap::{
    BlankBinding, EditError, EditHistory, HistoryStep, KeymapFile, Layer, ParseError,
    PhysicalLayout, action_for_binding, key_label, search_actions,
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

pub struct Editor {
    path: PathBuf,
    keymap: KeymapFile,
    history: EditHistory,
    layout: PhysicalLayout,
    layer: usize,
    selected: Option<usize>,
    binding: Entity<InputState>,
    layer_name: Entity<InputState>,
    search: Entity<InputState>,
    shown_query: Option<String>,
    matches: Vec<Pick>,
    status: SharedString,
    show_guide: bool,
    focus: FocusHandle,
    _search_sub: Subscription,
}

impl Editor {
    pub fn open(
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Self, String> {
        let keymap_text = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
        let keymap = KeymapFile::parse(&keymap_text).map_err(|error| error.to_string())?;
        let layout = load_layout(&path)?;
        bind_board_keys(cx);
        let focus = cx.focus_handle().tab_stop(true);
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
        let show_guide = !guide_is_dismissed(&path);
        let mut editor = Self {
            path,
            keymap,
            history: EditHistory::new(),
            layout,
            layer: 0,
            selected: None,
            binding,
            layer_name,
            search,
            shown_query: None,
            matches: Vec::new(),
            status: "Open".into(),
            show_guide,
            focus,
            _search_sub: search_sub,
        };
        editor.sync_search(cx);
        editor.focus.focus(window, cx);
        if !editor.keymap.matches_layout_len(editor.layout.len()) {
            editor.status = editor.layout_mismatch().into();
        }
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
        let expected = self.layout.len();
        let mut wrong = Vec::new();
        for layer in self.keymap.layers() {
            if layer.is_empty() || layer.len() == expected {
                continue;
            }
            let name = layer.display_name().unwrap_or_else(|| layer.name());
            wrong.push(format!(
                "{name} has {} {}",
                layer.len(),
                keys_word(layer.len())
            ));
        }
        format!(
            "{}. The layout has {expected} {}. The file was not written.",
            wrong.join(", "),
            keys_word(expected)
        )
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
                    self.status = "Edited".into();
                }
                true
            }
            Err(error @ (EditError::Rejected | EditError::Unstable | EditError::Unavailable)) => {
                self.status = format!(
                    "{}: {error}. The file was not written.",
                    self.key_place(index)
                )
                .into();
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
            self.status = "No binding on this layer".into();
            cx.notify();
            return;
        }
        if !self.commit_field(cx) {
            self.binding.update(cx, |state, cx| state.focus(window, cx));
            cx.notify();
            return;
        }
        self.selected = Some(index);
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
            self.status = "No binding on this layer".into();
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

    fn apply_fill(&mut self, source: usize, window: &mut Window, cx: &mut Context<Self>) {
        if !self.commit_field(cx) {
            cx.notify();
            return;
        }
        let before = self.keymap.source().to_owned();
        match self.keymap.fill_layer(self.layer, source) {
            Ok(notice) => self.finish_layer(&before, notice.warning(), window, cx),
            Err(error) => {
                self.status = error.to_string().into();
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
                self.status = error.to_string().into();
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
                self.status = error.to_string().into();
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
            self.status = warning.unwrap_or("Edited").into();
        }
        self.refresh_binding(window, cx);
        cx.notify();
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if !self.commit_field(cx) {
            cx.notify();
            return;
        }
        self.status = match self.keymap.write(&self.path) {
            Ok(()) => "Saved".into(),
            Err(error) => {
                let place = self
                    .selected
                    .map_or_default(|index| format!("{}: ", self.key_place(index)));
                format!("{place}Save failed: {error}. The file was not written.").into()
            }
        };
        cx.notify();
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
            self.status = "No matching key".into();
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
        self.status = match step {
            Ok(HistoryStep::Restored) => {
                self.refresh_binding(window, cx);
                restored.into()
            }
            Ok(HistoryStep::End) => end.into(),
            Err(error) => format!("{failed}: {error}").into(),
        };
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
            self.status = "Select a key first".into();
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
            self.status = "Could not save the guide flag".into();
            cx.notify();
            return;
        };
        match std::fs::write(&path, "dismissed\n") {
            Ok(()) => self.show_guide = false,
            Err(error) => {
                self.status = format!("Could not save the guide flag: {error}").into();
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
        let mut keys = Vec::new();
        for index in 0..self.layout.len() {
            let Some((center_x, center_y)) = self.layout.key_center(index) else {
                continue;
            };
            let key = &self.layout.keys()[index];
            let label = if aligned {
                self.keymap.binding(layer, index).map_or_default(key_label)
            } else {
                key.legend.clone()
            };
            let chosen = selected == Some(index);
            let left = PAD + (center_x - key.w / 2.0) * UNIT;
            let top = PAD + (center_y - key.h / 2.0) * UNIT;
            keys.push(
                div()
                    .id(SharedString::from(format!("key-{index}")))
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .w(px(key.w * UNIT - GAP))
                    .h(px(key.h * UNIT - GAP))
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
        let Some(action) = action_for_binding(&self.field_text(cx)) else {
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
}

impl Render for Editor {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_search(cx);
        let (board_w, board_h) = self.layout.extent();
        let keys = self.key_elements(cx);
        let layers = self.layer_elements(cx);
        let guide = self.guide_panel(cx);
        let layer_actions = self.layer_actions(cx);
        let path_label = self
            .path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("keymap")
            .to_owned();
        let status = self.status.clone();

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(CANVAS))
            .text_color(rgb(INK))
            .children(guide)
            .child(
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
                        div()
                            .id("status")
                            .role(Role::Status)
                            .text_sm()
                            .ml_2()
                            .aria_label(status.clone())
                            .child(status)
                            .test_support(),
                    ),
            )
            .child(layer_actions)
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
                            .w(px(board_w * UNIT + PAD * 2.0))
                            .h(px(board_h * UNIT + PAD * 2.0))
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

fn load_layout(keymap_path: &Path) -> Result<PhysicalLayout, String> {
    if let Some(parent) = keymap_path.parent() {
        let sibling = parent.join("info.json");
        if sibling.is_file() {
            let text = std::fs::read_to_string(&sibling).map_err(|error| error.to_string())?;
            return PhysicalLayout::parse(&text).map_err(|error| error.to_string());
        }
    }
    PhysicalLayout::parse(include_str!("../../../fixtures/adv360/info.json"))
        .map_err(|error| error.to_string())
}

pub fn run(path: PathBuf) -> Result<(), String> {
    let text = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
    KeymapFile::parse(&text).map_err(|error| error.to_string())?;
    load_layout(&path)?;
    let app = gpui_kit::application().with_assets(gpui_kit::assets::Assets);
    app.run(move |cx| {
        gpui_kit::init(cx);
        let bounds = Bounds {
            origin: Point::default(),
            size: size(px(1240.), px(760.)),
        };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("keyloom".into()),
                appears_transparent: false,
                traffic_light_position: None,
            }),
            ..Default::default()
        };
        let open_path = path.clone();
        gpui_kit::open_window(options, cx, move |window, cx| {
            cx.new(|cx| {
                Editor::open(open_path.clone(), window, cx)
                    .unwrap_or_else(|error| panic!("{error}"))
            })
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
            assert_eq!(window.find("status").label(), Some("Undone"));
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
            assert_eq!(window.find("status").label(), Some("Redone"));
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp Q"));
            window.click("undo", cx);
            window.click("key-1", cx);
            replace_binding(window, "&kp W", cx);
            window.click("key-2", cx);
            assert_eq!(editor.read(cx).keymap.binding(0, 1), Some("&kp W"));
            window.click("redo", cx);
            assert_eq!(window.find("status").label(), Some("Nothing to redo"));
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
            assert_eq!(window.find("status").label(), Some("Redone"));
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
            assert_eq!(window.find("status").label(), Some("Edited"));
            assert!(window.find("key-0").visible());
            window.click("save", cx);
            assert_eq!(window.find("status").label(), Some("Saved"));
            let saved = std::fs::read_to_string(&path).expect("saved keymap");
            assert_binding_splice(&original, &saved, "EQUAL", "Q");

            window.click("undo", cx);
            assert_eq!(window.find("status").label(), Some("Undone"));
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp EQUAL"));
            assert_eq!(window.find("binding").value(), Some("&kp EQUAL"));
            assert_eq!(std::fs::read_to_string(&path).expect("keymap"), saved);

            window.click("redo", cx);
            assert_eq!(window.find("status").label(), Some("Redone"));
            assert_eq!(editor.read(cx).keymap.binding(0, 0), Some("&kp Q"));
            assert_eq!(window.find("binding").value(), Some("&kp Q"));
            assert_eq!(window.find("redo").label(), Some("Redo"));

            window.click("undo", cx);
            assert_eq!(window.find("status").label(), Some("Undone"));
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
        assert_eq!(window.find("undo").label(), Some("Undo"));
        assert_eq!(window.find("redo").label(), Some("Redo"));
        assert_eq!(window.find("save").label(), Some("Save"));
        assert!(window.find("layer-0").visible());
        assert!(window.find("find-key").visible());
        assert!(window.find("hint").visible());
        assert!(window.find("binding").visible());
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
            assert_eq!(
                window.find("status").label(),
                Some(
                    "This layer cannot be reached from the base layer, and there is no path back."
                )
            );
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
            assert_eq!(window.find("status").label(), Some("Edited"));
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
            assert_eq!(window.find("status").label(), Some("Undone"));
            assert_eq!(window.find("binding").value(), Some("&kp EQUAL"));
            assert_eq!(window.find("layer-4").label(), Some("Nav"));
            window.click("undo", cx);
            assert_eq!(window.find("layer-4").label(), Some("Red"));
            assert_eq!(editor.read(cx).keymap.binding(4, 0), Some("&kp EQUAL"));
            window.click("undo", cx);
            window.click("key-0", cx);
            assert_eq!(
                window.find("status").label(),
                Some("No binding on this layer")
            );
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
                    "Base key 0: the edit did not parse back as the same binding. The file was not written."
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
            assert_eq!(window.find("status").label(), Some("Edited"));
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
            assert_eq!(window.find("status").label(), Some("Redone"));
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
