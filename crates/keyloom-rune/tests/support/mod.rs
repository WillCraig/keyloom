//! Shared helpers for Keyloom's Rune headless integration tests.
//!
//! Mirrors the GPUI test harness's vocabulary (`click`, `input`, `press`,
//! `find("id").label()`, `value()`, `focused()`, `bounds()`) on top of Rune's
//! public `Runtime` API (`find`, `presented`, `click`, `key`, `frame`,
//! `elements`, `presented_focus_key`).

#![allow(dead_code)]

use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use keyloom_rune::shell::{self, SIZE};
use keyloom_rune::state::{BUNDLED_STOCK, EditorState, Keyloom};
use rune::{App, ElementInfo, Env, Key, KeyEvent, Mods, Runtime};

pub const STOCK: &str = BUNDLED_STOCK;
pub const MOUSE: &str = include_str!("../../../../fixtures/adv360/mouse.keymap");
pub const INFO: &str = include_str!("../../../../fixtures/adv360/info.json");
pub const STOCK_SOURCE: &str = "fixtures/adv360/stock.keymap";

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

/// Best-effort recursive cleanup: clear read-only bits, then remove.
fn remove_dir_all_best_effort(path: &Path) {
    fn clear_readonly(path: &Path) {
        let Ok(meta) = std::fs::symlink_metadata(path) else {
            return;
        };
        if meta.file_type().is_symlink() {
            return;
        }
        if meta.is_dir() {
            let entries = std::fs::read_dir(path).ok().into_iter().flatten();
            for entry in entries.flatten() {
                clear_readonly(&entry.path());
            }
        }
        if meta.permissions().readonly() {
            let mut perms = meta.permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            perms.set_readonly(false);
            let _ = std::fs::set_permissions(path, perms);
        }
    }
    clear_readonly(path);
    let _ = std::fs::remove_dir_all(path);
}

#[derive(Debug)]
struct TempDirInner {
    path: PathBuf,
}

impl Drop for TempDirInner {
    fn drop(&mut self) {
        remove_dir_all_best_effort(&self.path);
    }
}

/// Panic-safe RAII handle to a unique temp directory under the system temp
/// dir, never a user file. Clones share ownership; the last drop removes it.
#[derive(Clone, Debug)]
pub struct TempDir(Arc<TempDirInner>);

impl TempDir {
    fn new(name: &str) -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("keyloom-rune-{name}-{}-{id}", std::process::id()));
        remove_dir_all_best_effort(&path);
        std::fs::create_dir_all(&path).expect("temp dir");
        Self(Arc::new(TempDirInner { path }))
    }

    pub fn path(&self) -> &Path {
        &self.0.path
    }
}

impl Deref for TempDir {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0.path
    }
}

impl AsRef<Path> for TempDir {
    fn as_ref(&self) -> &Path {
        &self.0.path
    }
}

/// A unique temp directory under the system temp dir, never a user file.
pub fn temp_dir(name: &str) -> TempDir {
    TempDir::new(name)
}

/// A temp Adv360 keymap with its sibling `info.json`.
pub fn temp_adv360(name: &str) -> (TempDir, PathBuf, String) {
    let dir = temp_dir(name);
    let path = dir.join("adv360.keymap");
    let original = STOCK.to_owned();
    std::fs::write(&path, &original).expect("keymap");
    std::fs::write(dir.join("info.json"), INFO).expect("layout");
    (dir, path, original)
}

/// An app whose initial state is the editor opened on `path`.
pub fn app_for_path(path: &Path) -> App<Keyloom> {
    let editor = EditorState::open(path.to_path_buf()).expect("open keymap");
    shell::app_with_editor(editor)
}

/// Headless runtime opened on `path`, with the first frame rendered.
pub fn runtime_for_path(path: &Path) -> Runtime<Keyloom> {
    let mut rt = app_for_path(path).headless_runtime(SIZE, Env::new(true, 1.0));
    rt.frame(0.0);
    rt
}

/// Temp Adv360 keymap plus a runtime opened on it and its first frame rendered.
pub fn open_temp(name: &str) -> (TempDir, PathBuf, String, Runtime<Keyloom>) {
    let (dir, path, original) = temp_adv360(name);
    let rt = runtime_for_path(&path);
    (dir, path, original, rt)
}

/// The bare welcome window with its first frame rendered.
pub fn welcome_runtime() -> Runtime<Keyloom> {
    let mut rt = shell::app().headless_runtime(SIZE, Env::new(true, 1.0));
    rt.frame(0.0);
    rt
}

/// Headless runtime seeded with an in-memory editor over `source`.
pub fn runtime_for_source(name: &str, source: &str) -> (TempDir, Runtime<Keyloom>) {
    let dir = temp_dir(name);
    let path = dir.join("adv360.keymap");
    std::fs::write(&path, source).expect("keymap");
    std::fs::write(dir.join("info.json"), INFO).expect("layout");
    let rt = runtime_for_path(&path);
    (dir, rt)
}

pub fn ed(rt: &Runtime<Keyloom>) -> &EditorState {
    rt.state.ed()
}

pub fn frame(rt: &mut Runtime<Keyloom>) {
    rt.frame(1.0 / 60.0);
}

/// Live element by authored key (ignores exiting/unmounted elements).
pub fn try_el(rt: &Runtime<Keyloom>, key: &str) -> Option<ElementInfo> {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

pub fn el(rt: &Runtime<Keyloom>, key: &str) -> ElementInfo {
    try_el(rt, key).unwrap_or_else(|| {
        let keys: Vec<String> = rt.elements().into_iter().filter_map(|e| e.key).collect();
        panic!("missing element {key}; keys: {keys:?}")
    })
}

/// Accessible name (what GPUI's `label()` read for `aria_label`/Button label).
pub fn name(rt: &Runtime<Keyloom>, key: &str) -> Option<String> {
    let e = el(rt, key);
    e.accessible_name.or(e.label)
}

pub fn label(rt: &Runtime<Keyloom>, key: &str) -> String {
    name(rt, key).unwrap_or_default()
}

pub fn role(rt: &Runtime<Keyloom>, key: &str) -> String {
    el(rt, key).role.to_owned()
}

pub fn rect(rt: &Runtime<Keyloom>, key: &str) -> [f32; 4] {
    el(rt, key).rect
}

pub fn visible(rt: &Runtime<Keyloom>, key: &str) -> bool {
    try_el(rt, key).is_some()
}

pub fn focused_key(rt: &Runtime<Keyloom>) -> Option<String> {
    rt.presented_focus_key().map(str::to_owned)
}

/// Click a keyed element and settle the resulting frame.
pub fn click(rt: &mut Runtime<Keyloom>, key: &str) {
    rt.click(key);
    rt.frame(0.0);
}

/// Send one key through Rune's routing and settle the frame.
pub fn press_event(rt: &mut Runtime<Keyloom>, ev: KeyEvent) {
    rt.key(ev);
    rt.frame(0.0);
}

pub fn press(rt: &mut Runtime<Keyloom>, key: Key) {
    press_event(rt, KeyEvent::from(key));
}

pub fn backspaces(rt: &mut Runtime<Keyloom>, count: usize) {
    for _ in 0..count {
        press(rt, Key::Backspace);
    }
}

/// Type text into the focused field, one character at a time.
pub fn type_text(rt: &mut Runtime<Keyloom>, text: &str) {
    for ch in text.chars() {
        press(rt, Key::Text(ch.to_string()));
    }
}

/// The host-shaped primary-modifier chord: Rune's native hosts report Ctrl as
/// `{cmd, ctrl}` off macOS and Cmd as `{cmd, logo}` on macOS, always as
/// `Key::Command(c)`.
pub fn command_event(c: char, shift: bool) -> KeyEvent {
    KeyEvent {
        key: Key::Command(c),
        mods: Mods {
            cmd: true,
            ctrl: !cfg!(target_os = "macos"),
            logo: cfg!(target_os = "macos"),
            shift,
            ..Mods::default()
        },
    }
}

/// The non-macOS host shape (`{cmd, ctrl}`), independent of the test host OS.
/// Tests that pin `KeyPlatform::Linux` must use this instead of `command_event`,
/// whose `cfg!(target_os = "macos")` would produce the macOS shape on a Mac.
pub fn linux_command_event(c: char, shift: bool) -> KeyEvent {
    KeyEvent {
        key: Key::Command(c),
        mods: Mods {
            cmd: true,
            ctrl: true,
            shift,
            ..Mods::default()
        },
    }
}

/// The macOS host shape: native Cmd sets both `cmd` and `logo`.
pub fn mac_command_event(c: char, shift: bool) -> KeyEvent {
    KeyEvent {
        key: Key::Command(c),
        mods: Mods {
            cmd: true,
            logo: true,
            shift,
            ..Mods::default()
        },
    }
}

/// Read a field's value from state.
pub fn field_value(rt: &Runtime<Keyloom>, key: &str) -> String {
    match key {
        "binding" => ed(rt).binding.text.clone(),
        "find-key" => ed(rt).search.text.clone(),
        "layer-name" => ed(rt).layer_name.text.clone(),
        "replace-path" => ed(rt).replace_path.text.clone(),
        "keymap-path" => rt.state.welcome.path.text.clone(),
        other => panic!("unknown field {other}"),
    }
}

/// Mirror of the GPUI harness helpers `replace_binding` / `type_replace_path`:
/// click an empty field to focus it, backspace the current value away, type.
pub fn replace_field(rt: &mut Runtime<Keyloom>, key: &str, text: &str) {
    let length = field_value(rt, key).chars().count();
    if length == 0 {
        click(rt, key);
    }
    backspaces(rt, length);
    type_text(rt, text);
}

pub fn open_typed(rt: &mut Runtime<Keyloom>, path: &Path) {
    click(rt, "keymap-path");
    type_text(rt, path.to_str().expect("utf8 path"));
    press(rt, Key::Enter);
}

/// Common prefix/suffix-trimmed changed span; same helper as the GPUI tests.
pub fn changed_ends(before: &str, after: &str) -> (usize, usize, usize) {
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

pub fn with_disk(message: &str) -> String {
    format!("{message}. The file on disk is unchanged.")
}

pub fn assert_binding_splice(original: &str, saved: &str, from: &str, to: &str) {
    let (start, end_before, end_after) = changed_ends(original, saved);
    assert!(original[..start].ends_with("&kp "));
    assert_eq!(&original[start..end_before], from);
    assert_eq!(&saved[start..end_after], to);
    assert!(saved.contains("#include <behaviors.dtsi>"));
    assert!(saved.contains("#include \"macros.dtsi\""));
}

/// Find the first index in layer 0 whose binding is `binding`.
pub fn key_index(rt: &Runtime<Keyloom>, binding: &str) -> usize {
    let keymap = &ed(rt).keymap;
    (0..keymap.layers()[0].len())
        .find(|index| keymap.binding(0, *index) == Some(binding))
        .unwrap_or_else(|| panic!("missing {binding}"))
}
