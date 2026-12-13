use std::fs::{File, OpenOptions};
use std::io::{self, ErrorKind, Write as _};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use tree_sitter::Node;

use crate::error::{EditError, ParseError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectiveKind {
    Include,
    Define,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Directive {
    kind: DirectiveKind,
    text: String,
}

impl Directive {
    #[must_use]
    pub fn kind(&self) -> DirectiveKind {
        self.kind
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layer {
    name: String,
    display_name: Option<String>,
    reserved: bool,
    spans: Vec<Range<usize>>,
    node: Range<usize>,
    display_value: Option<Range<usize>>,
    status_property: Option<Range<usize>>,
    bindings_property: Option<Range<usize>>,
}

/// What a cleared layer's bindings become.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlankBinding {
    /// `&trans`, so the key falls through to the layer below.
    Trans,
    /// `&none`, so the key sends nothing.
    None,
}

/// Whether the edited layer can be entered from layer 0 and can get back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayerNotice {
    pub reachable_from_base: bool,
    pub returns_to_base: bool,
}

impl LayerNotice {
    /// A warning for the status line. `None` means the edit needs no warning.
    #[must_use]
    pub fn warning(self) -> Option<&'static str> {
        match (self.reachable_from_base, self.returns_to_base) {
            (true, true) => None,
            (false, true) => Some("This layer cannot be reached from the base layer."),
            (true, false) => Some("There is no path back to the base layer."),
            (false, false) => {
                Some("This layer cannot be reached from the base layer, and there is no path back.")
            }
        }
    }
}

impl Layer {
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn display_name(&self) -> Option<&str> {
        self.display_name.as_deref()
    }

    #[must_use]
    pub fn is_reserved(&self) -> bool {
        self.reserved
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.spans.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }
}

/// A keymap whose source bytes are the only copy of the file text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeymapFile {
    source: String,
    layers: Vec<Layer>,
    directives: Vec<Directive>,
}

impl KeymapFile {
    pub fn parse(source: &str) -> Result<Self, ParseError> {
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_devicetree::LANGUAGE.into())
            .map_err(|_| ParseError::Grammar)?;
        let tree = parser.parse(source, None).ok_or(ParseError::Grammar)?;
        let root = tree.root_node();
        if root.has_error() {
            return Err(ParseError::Syntax(syntax_excerpt(source, root)));
        }
        let keymap = find_node(root, source, "keymap").ok_or(ParseError::NoKeymap)?;
        let mut layers = Vec::new();
        let mut cursor = keymap.walk();
        for child in keymap.children(&mut cursor) {
            if child.kind() == "node" {
                layers.push(parse_layer(source, child)?);
            }
        }
        let mut directives = Vec::new();
        collect_directives(root, source, &mut directives);
        Ok(Self {
            source: source.to_owned(),
            layers,
            directives,
        })
    }

    pub fn parse_bytes(bytes: &[u8]) -> Result<Self, ParseError> {
        let source = std::str::from_utf8(bytes).map_err(|_| ParseError::Utf8)?;
        Self::parse(source)
    }

    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    #[must_use]
    pub fn layers(&self) -> &[Layer] {
        &self.layers
    }

    #[must_use]
    pub fn directives(&self) -> &[Directive] {
        &self.directives
    }

    #[must_use]
    pub fn binding(&self, layer: usize, index: usize) -> Option<&str> {
        let span = self.layers.get(layer)?.spans.get(index)?;
        self.source.get(span.clone())
    }

    /// True when every layer has `layout_len` bindings. An empty layer
    /// counts only when it is reserved; a layer with no bindings and no
    /// `status = "reserved"` does not match.
    #[must_use]
    pub fn matches_layout_len(&self, layout_len: usize) -> bool {
        self.layers
            .iter()
            .all(|layer| (layer.is_empty() && layer.is_reserved()) || layer.len() == layout_len)
    }

    pub fn replace_binding(
        &mut self,
        layer: usize,
        index: usize,
        new_text: &str,
    ) -> Result<(), EditError> {
        let new_text = new_text.trim();
        let range = self
            .layers
            .get(layer)
            .and_then(|item| item.spans.get(index))
            .cloned()
            .ok_or(EditError::OutOfRange)?;
        acceptable_binding(new_text)?;
        if self.source.get(range.clone()) == Some(new_text) {
            return Ok(());
        }
        let layer_len = self.layers[layer].len();
        let mut next = String::with_capacity(self.source.len() - range.len() + new_text.len());
        next.push_str(&self.source[..range.start]);
        next.push_str(new_text);
        next.push_str(&self.source[range.end..]);
        let parsed = Self::parse(&next).map_err(|_| EditError::Unstable)?;
        if parsed.layers.len() != self.layers.len()
            || parsed
                .layers
                .get(layer)
                .is_none_or(|item| item.len() != layer_len)
            || parsed.binding(layer, index) != Some(new_text)
        {
            return Err(EditError::Unstable);
        }
        for other_index in 0..layer_len {
            if other_index != index
                && parsed.binding(layer, other_index) != self.binding(layer, other_index)
            {
                return Err(EditError::Unstable);
            }
        }
        for other in 0..self.layers.len() {
            if other == layer {
                continue;
            }
            if parsed.layers[other].len() != self.layers[other].len() {
                return Err(EditError::Unstable);
            }
            for other_index in 0..self.layers[other].len() {
                if parsed.binding(other, other_index) != self.binding(other, other_index) {
                    return Err(EditError::Unstable);
                }
            }
        }
        let outside_before = range.start;
        let outside_after = self.source.len() - range.end;
        if parsed.source[..outside_before] != self.source[..range.start]
            || parsed.source[parsed.source.len() - outside_after..] != self.source[range.end..]
        {
            return Err(EditError::Unstable);
        }
        *self = parsed;
        Ok(())
    }

    /// Replace many bindings on `layer`, or leave these bytes untouched.
    ///
    /// Every target is checked before the file changes. A bad target, a
    /// duplicate key, or a result that does not parse back as those bindings
    /// keeps the previous bytes, including a key that would have succeeded.
    pub fn replace_bindings(
        &mut self,
        layer: usize,
        edits: &[(usize, &str)],
    ) -> Result<(), EditError> {
        if edits.is_empty() {
            return Ok(());
        }
        let Some(layer_spans) = self.layers.get(layer).map(|item| item.spans.clone()) else {
            return Err(EditError::OutOfRange);
        };
        let mut seen = vec![false; layer_spans.len()];
        let mut planned = Vec::with_capacity(edits.len());
        for (index, text) in edits {
            let text = text.trim();
            acceptable_binding(text)?;
            let Some(slot) = seen.get_mut(*index) else {
                return Err(EditError::OutOfRange);
            };
            if *slot {
                return Err(EditError::Unstable);
            }
            *slot = true;
            let Some(range) = layer_spans.get(*index).cloned() else {
                return Err(EditError::OutOfRange);
            };
            planned.push((range, text));
        }
        planned.sort_by_key(|left| std::cmp::Reverse(left.0.start));
        let mut next = self.source.clone();
        for (range, text) in &planned {
            next.replace_range(range.clone(), text);
        }
        let parsed = Self::parse(&next).map_err(|_| EditError::Unstable)?;
        if parsed.layers.len() != self.layers.len()
            || parsed
                .layers
                .get(layer)
                .is_none_or(|item| item.len() != layer_spans.len())
        {
            return Err(EditError::Unstable);
        }
        for (index, text) in edits {
            if parsed.binding(layer, *index) != Some(text.trim()) {
                return Err(EditError::Unstable);
            }
        }
        for (index, used) in seen.iter().enumerate() {
            if *used {
                continue;
            }
            if parsed.binding(layer, index) != self.binding(layer, index) {
                return Err(EditError::Unstable);
            }
        }
        for other in 0..self.layers.len() {
            if other == layer {
                continue;
            }
            if parsed.layers[other].len() != self.layers[other].len() {
                return Err(EditError::Unstable);
            }
            for index in 0..self.layers[other].len() {
                if parsed.binding(other, index) != self.binding(other, index) {
                    return Err(EditError::Unstable);
                }
            }
        }
        *self = parsed;
        Ok(())
    }

    /// Copy `source`'s bindings into an empty reserved `target` and drop
    /// `status = "reserved"`. The layer node is rewritten. No node is inserted.
    /// A failed reparse leaves these bytes in place.
    pub fn fill_layer(&mut self, target: usize, source: usize) -> Result<LayerNotice, EditError> {
        if target >= self.layers.len() || source >= self.layers.len() {
            return Err(EditError::OutOfRange);
        }
        if target == source || !self.layers[target].is_empty() || self.layers[source].is_empty() {
            return Err(EditError::Unavailable);
        }
        let Some(bindings_property) = self.layers[source].bindings_property.clone() else {
            return Err(EditError::Unavailable);
        };
        let node = self.layers[target].node.clone();
        let status = self.layers[target].status_property.clone();
        let names = self.layer_names();
        let copied = (0..self.layers[source].len())
            .map(|index| self.binding(source, index).unwrap_or("").to_owned())
            .collect::<Vec<_>>();
        let mut node_text = self.source[node.clone()].to_owned();
        if let Some(status) = status
            && status.start >= node.start
            && status.end <= node.end
        {
            let start = status.start - node.start;
            let end = status.end - node.start;
            node_text.replace_range(start..end, "");
        }
        let bindings = indented_property(&self.source, &bindings_property);
        let Some(new_node) = insert_before_close(&node_text, &bindings) else {
            return Err(EditError::Unstable);
        };
        let next = splice_range(&self.source, &node, &new_node);
        self.commit_splice(&next, node, |parsed| {
            same_names(parsed, &names)
                && parsed.layers.get(target).is_some_and(|layer| {
                    !layer.is_reserved()
                        && layer.len() == copied.len()
                        && copied.iter().enumerate().all(|(index, binding)| {
                            parsed.binding(target, index) == Some(binding.as_str())
                        })
                })
        })?;
        Ok(layer_notice(self, target))
    }

    /// Replace the display-name value. Bytes outside that value stay.
    pub fn rename_layer(&mut self, layer: usize, display_name: &str) -> Result<(), EditError> {
        let display_name = display_name.trim();
        if display_name.is_empty()
            || display_name.contains(['"', '\\', '\n', '\r', '<', '>', ';', '{', '}'])
        {
            return Err(EditError::Rejected(
                "a binding must be a behavior or a macro call, with no < > ; or newline".to_owned(),
            ));
        }
        let Some(item) = self.layers.get(layer) else {
            return Err(EditError::OutOfRange);
        };
        let Some(value) = item.display_value.clone() else {
            return Err(EditError::Unavailable);
        };
        let current = self.source.get(value.clone()).unwrap_or("");
        let quoted = if current.starts_with('"') {
            format!("\"{display_name}\"")
        } else {
            display_name.to_owned()
        };
        if current == quoted {
            return Ok(());
        }
        let was_reserved = item.is_reserved();
        let count = item.len();
        let node_name = item.name().to_owned();
        let names = self.layer_names();
        let next = splice_range(&self.source, &value, &quoted);
        self.commit_splice(&next, value, |parsed| {
            same_names(parsed, &names)
                && parsed.layers.get(layer).is_some_and(|item| {
                    item.display_name() == Some(display_name)
                        && item.name() == node_name
                        && item.is_reserved() == was_reserved
                        && item.len() == count
                })
        })?;
        Ok(())
    }

    /// Replace every binding on `layer` with `&trans` or `&none`.
    /// One call, so one history record can cover the whole layer.
    pub fn clear_layer(
        &mut self,
        layer: usize,
        blank: BlankBinding,
    ) -> Result<LayerNotice, EditError> {
        if layer >= self.layers.len() {
            return Err(EditError::OutOfRange);
        }
        if self.layers[layer].is_empty() {
            return Err(EditError::Unavailable);
        }
        let text = match blank {
            BlankBinding::Trans => "&trans",
            BlankBinding::None => "&none",
        };
        let spans = self.layers[layer].spans.clone();
        let node = self.layers[layer].node.clone();
        let names = self.layer_names();
        let mut next = self.source.clone();
        for span in spans.iter().rev() {
            next.replace_range(span.clone(), text);
        }
        let count = spans.len();
        self.commit_splice(&next, node, |parsed| {
            same_names(parsed, &names)
                && parsed
                    .layers
                    .get(layer)
                    .is_some_and(|item| item.len() == count)
                && (0..count).all(|index| parsed.binding(layer, index) == Some(text))
        })?;
        Ok(layer_notice(self, layer))
    }

    /// Atomically replace `path` with this file's bytes: write a sibling
    /// temp file, fsync it, then rename it over the destination, so a
    /// failure never leaves a truncated keymap behind.
    ///
    /// This write is unchecked. When the caller holds the bytes the file
    /// had when it was opened or last saved, prefer
    /// [`KeymapFile::write_if_unchanged`], which refuses to overwrite
    /// external edits instead of silently discarding them.
    ///
    /// A symlinked destination is resolved first, so the rename updates
    /// its target and leaves the link intact. Hard links do not survive a
    /// rename-based save: other names for the old path keep the old bytes.
    pub fn write(&self, path: &Path) -> std::io::Result<()> {
        self.write_atomic(path, None)
    }

    /// Atomically replace `path` with this file's bytes, but only when the
    /// destination still holds exactly `expected` — the bytes captured
    /// when the file was loaded or last saved.
    ///
    /// The bytes are re-read and compared immediately before the rename,
    /// after the temp file is written and fsynced. A changed destination
    /// is left untouched and the returned error says the file changed on
    /// disk. A destination deleted since `expected` was captured counts
    /// as changed and is not recreated.
    pub fn write_if_unchanged(&self, path: &Path, expected: &[u8]) -> std::io::Result<()> {
        self.write_atomic(path, Some(expected))
    }

    fn write_atomic(&self, path: &Path, expected: Option<&[u8]>) -> std::io::Result<()> {
        let target = match std::fs::canonicalize(path) {
            Ok(target) => target,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                if expected.is_some() {
                    return Err(changed_on_disk());
                }
                path.to_path_buf()
            }
            Err(error) => return Err(error),
        };
        let dest_permissions = match std::fs::metadata(&target) {
            Ok(metadata) => {
                if metadata.permissions().readonly() {
                    return Err(io::Error::new(
                        ErrorKind::PermissionDenied,
                        "the keymap is read-only",
                    ));
                }
                Some(metadata.permissions())
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {
                if expected.is_some() {
                    return Err(changed_on_disk());
                }
                None
            }
            Err(error) => return Err(error),
        };
        let dir = target
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
        let (mut temp_file, temp_path) = create_temp(&dir)?;
        let mut cleanup = TempCleanup {
            path: temp_path.clone(),
            done: false,
        };
        temp_file.write_all(self.source.as_bytes())?;
        if let Some(permissions) = &dest_permissions {
            temp_file.set_permissions(permissions.clone())?;
        }
        temp_file.sync_all()?;
        drop(temp_file);
        if let Some(expected) = expected {
            match std::fs::read(&target) {
                Ok(current) if current == expected => {}
                Ok(_) => return Err(changed_on_disk()),
                Err(error) if error.kind() == ErrorKind::NotFound => {
                    return Err(changed_on_disk());
                }
                Err(error) => return Err(error),
            }
        }
        std::fs::rename(&temp_path, &target)?;
        cleanup.done = true;
        sync_parent(&dir);
        Ok(())
    }

    fn layer_names(&self) -> Vec<String> {
        self.layers
            .iter()
            .map(|layer| layer.name().to_owned())
            .collect()
    }

    /// Put `next` in place when it parses, the bytes outside `range` match,
    /// and `ok` accepts the new file. Otherwise these bytes stay.
    fn commit_splice(
        &mut self,
        next: &str,
        range: Range<usize>,
        ok: impl Fn(&KeymapFile) -> bool,
    ) -> Result<(), EditError> {
        let parsed = Self::parse(next).map_err(|_| EditError::Unstable)?;
        if !outside_matches(&self.source, &parsed.source, &range) || !ok(&parsed) {
            return Err(EditError::Unstable);
        }
        *self = parsed;
        Ok(())
    }

    /// Put `source` in place of these bytes when it parses.
    /// A parse error leaves the current bytes in place.
    pub(crate) fn restore(&mut self, source: &str) -> Result<(), ParseError> {
        let parsed = Self::parse(source)?;
        *self = parsed;
        Ok(())
    }
}

fn changed_on_disk() -> io::Error {
    io::Error::new(
        ErrorKind::InvalidData,
        "the file changed on disk since it was loaded",
    )
}

/// Remove the temp file unless the rename already consumed it.
struct TempCleanup {
    path: PathBuf,
    done: bool,
}

impl Drop for TempCleanup {
    fn drop(&mut self) {
        if !self.done {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn create_temp(dir: &Path) -> io::Result<(File, PathBuf)> {
    for _ in 0..16 {
        let count = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = dir.join(format!(".keyloom-tmp-{}-{count}", std::process::id()));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((file, path)),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        ErrorKind::AlreadyExists,
        "could not create a temporary file beside the keymap",
    ))
}

/// Best-effort fsync of the directory so the rename itself survives a
/// crash. The file is already replaced by the time this runs, so a
/// failure here must not turn a successful save into a reported error.
#[cfg(unix)]
fn sync_parent(dir: &Path) {
    if let Ok(dir_file) = File::open(dir) {
        let _ = dir_file.sync_all();
    }
}

#[cfg(not(unix))]
fn sync_parent(_dir: &Path) {}

fn same_names(parsed: &KeymapFile, names: &[String]) -> bool {
    parsed.layers.len() == names.len()
        && parsed
            .layers
            .iter()
            .zip(names)
            .all(|(layer, name)| layer.name() == name)
}

fn outside_matches(before: &str, after: &str, range: &Range<usize>) -> bool {
    let Some(tail) = before.len().checked_sub(range.end) else {
        return false;
    };
    after.len() >= range.start + tail
        && after.as_bytes().get(..range.start) == before.as_bytes().get(..range.start)
        && after.as_bytes().get(after.len() - tail..) == before.as_bytes().get(range.end..)
}

fn splice_range(source: &str, range: &Range<usize>, replacement: &str) -> String {
    let mut next = String::with_capacity(source.len() - range.len() + replacement.len());
    next.push_str(&source[..range.start]);
    next.push_str(replacement);
    next.push_str(&source[range.end..]);
    next
}

fn indented_property(source: &str, property: &Range<usize>) -> String {
    let line_start = source[..property.start]
        .rfind('\n')
        .map_or(0, |index| index + 1);
    source[line_start..property.end].to_owned()
}

fn insert_before_close(node_text: &str, insertion: &str) -> Option<String> {
    let close = node_text.rfind('}')?;
    let mut out = String::with_capacity(node_text.len() + insertion.len() + 1);
    out.push_str(&node_text[..close]);
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(insertion);
    if !insertion.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&node_text[close..]);
    Some(out)
}

fn layer_notice(file: &KeymapFile, layer: usize) -> LayerNotice {
    let count = file.layers.len();
    let mut edges = vec![Vec::new(); count];
    for (from, item) in file.layers.iter().enumerate() {
        for index in 0..item.len() {
            let Some(binding) = file.binding(from, index) else {
                continue;
            };
            let Some(to) = layer_target(binding) else {
                continue;
            };
            if to < count {
                edges[from].push(to);
            }
        }
    }
    LayerNotice {
        reachable_from_base: layer < count && reaches(&edges, 0)[layer],
        returns_to_base: layer < count && reaches(&edges, layer)[0],
    }
}

fn layer_target(binding: &str) -> Option<usize> {
    let cleaned = without_comments(binding);
    let mut parts = cleaned.split_whitespace();
    let behavior = parts.next()?;
    if !LAYER_FIRST_ARG.contains(&behavior) {
        return None;
    }
    parts.next()?.parse().ok()
}

fn reaches(edges: &[Vec<usize>], start: usize) -> Vec<bool> {
    let mut seen = vec![false; edges.len()];
    if start >= edges.len() {
        return seen;
    }
    let mut stack = vec![start];
    seen[start] = true;
    while let Some(node) = stack.pop() {
        for &next in &edges[node] {
            if !seen[next] {
                seen[next] = true;
                stack.push(next);
            }
        }
    }
    seen
}

/// Arguments each named behavior takes, after the behavior name.
/// Behaviors not listed here (hand-written macros and custom behaviors)
/// keep the permissive rule in [`acceptable_binding`].
const BEHAVIOR_ARGS: &[(&str, usize)] = &[
    ("&kp", 1),
    ("&mo", 1),
    ("&to", 1),
    ("&tog", 1),
    ("&sk", 1),
    ("&sl", 1),
    ("&kt", 1),
    ("&msc", 1),
    ("&mmv", 1),
    ("&mkp", 1),
    ("&bl", 1),
    ("&rgb_ug", 1),
    ("&ext_power", 1),
    ("&stp", 1),
    ("&lt", 2),
    ("&mt", 2),
    ("&trans", 0),
    ("&none", 0),
    ("&bootloader", 0),
    ("&sys_reset", 0),
    ("&caps_word", 0),
    ("&studio_unlock", 0),
    ("&gresc", 0),
    ("&key_repeat", 0),
];

/// Behaviors whose first argument names a layer.
const LAYER_FIRST_ARG: &[&str] = &["&mo", "&to", "&tog", "&lt"];

fn acceptable_binding(text: &str) -> Result<(), EditError> {
    let shape_ok = !text.is_empty()
        && !text
            .chars()
            .any(|c| matches!(c, '<' | '>' | ';' | '{' | '}' | '\n' | '\r'))
        && (text.starts_with('&')
            || text.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_'));
    if !shape_ok {
        return Err(EditError::Rejected(
            "a binding must be a behavior or a macro call, with no < > ; or newline".to_owned(),
        ));
    }
    check_behavior_arity(text)
}

fn check_behavior_arity(text: &str) -> Result<(), EditError> {
    let mut parts = text.split_whitespace();
    let Some(behavior) = parts.next() else {
        return Ok(());
    };
    let args: Vec<&str> = parts.collect();
    // &bt takes a command, plus an index for BT_SEL only:
    // `&bt BT_CLR` is one argument, `&bt BT_SEL 0` is two.
    if behavior == "&bt" {
        let wanted = match args.first() {
            Some(&"BT_SEL") => 2,
            Some(_) => 1,
            None => {
                return Err(EditError::Rejected(
                    "&bt wants 1 or 2 arguments, got 0".to_owned(),
                ));
            }
        };
        if args.len() != wanted {
            return Err(arity_error(behavior, wanted, args.len()));
        }
        return Ok(());
    }
    let Some(&(_, wanted)) = BEHAVIOR_ARGS.iter().find(|(name, _)| *name == behavior) else {
        return Ok(());
    };
    if args.len() != wanted {
        return Err(arity_error(behavior, wanted, args.len()));
    }
    Ok(())
}

fn arity_error(behavior: &str, wanted: usize, found: usize) -> EditError {
    let noun = if wanted == 1 { "argument" } else { "arguments" };
    EditError::Rejected(format!("{behavior} wants {wanted} {noun}, got {found}"))
}

fn node_text<'a>(source: &'a str, node: Node<'_>) -> &'a str {
    &source[node.start_byte()..node.end_byte()]
}

fn parse_layer(source: &str, node: Node<'_>) -> Result<Layer, ParseError> {
    let name = node
        .child_by_field_name("name")
        .map_or_default(|item| node_text(source, item).to_owned());
    let display = named_property(node, source, "display-name");
    let display_value = display
        .and_then(|property| property.child_by_field_name("value"))
        .map(|value| value.start_byte()..value.end_byte());
    let display_name = display_value
        .as_ref()
        .and_then(|span| source.get(span.clone()))
        .map(unquote);
    let status = named_property(node, source, "status");
    let reserved = status
        .and_then(|property| property.child_by_field_name("value"))
        .is_some_and(|value| unquote(node_text(source, value)) == "reserved");
    let status_property = status.map(|property| property.start_byte()..property.end_byte());
    let bindings = named_property(node, source, "bindings");
    let bindings_property = bindings.map(|property| property.start_byte()..property.end_byte());
    let spans = if let Some(property) = bindings {
        let Some(value) = property.child_by_field_name("value") else {
            return Err(ParseError::BindingShape { layer: name });
        };
        if value.kind() != "integer_cells" {
            return Err(ParseError::BindingShape { layer: name });
        }
        group_bindings(source, value).map_err(|()| ParseError::BindingShape {
            layer: name.clone(),
        })?
    } else {
        Vec::new()
    };
    Ok(Layer {
        name,
        display_name,
        reserved,
        spans,
        node: node.start_byte()..node.end_byte(),
        display_value,
        status_property,
        bindings_property,
    })
}

fn named_property<'a>(node: Node<'a>, source: &str, property: &str) -> Option<Node<'a>> {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() != "property" {
            continue;
        }
        let Some(name) = child.child_by_field_name("name") else {
            continue;
        };
        if node_text(source, name) == property {
            return Some(child);
        }
    }
    None
}

struct Cell<'a> {
    kind: &'a str,
    start: usize,
    end: usize,
    comma: bool,
}

/// `text` with `/* ... */` and `//` comments removed. A removed block
/// comment becomes one space so neighbouring tokens stay apart; a removed
/// line comment keeps its newline. Quoted text is copied verbatim.
pub(crate) fn without_comments(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => {
                out.push(b'"');
                index += 1;
                while index < bytes.len() {
                    let byte = bytes[index];
                    out.push(byte);
                    index += 1;
                    if byte == b'\\' && index < bytes.len() {
                        out.push(bytes[index]);
                        index += 1;
                    } else if byte == b'"' {
                        break;
                    }
                }
            }
            b'/' if bytes.get(index + 1) == Some(&b'*') => {
                out.push(b' ');
                index += 2;
                while index + 1 < bytes.len() && !(bytes[index] == b'*' && bytes[index + 1] == b'/')
                {
                    index += 1;
                }
                index = (index + 2).min(bytes.len());
            }
            b'/' if bytes.get(index + 1) == Some(&b'/') => {
                while index < bytes.len() && bytes[index] != b'\n' {
                    index += 1;
                }
                if index < bytes.len() {
                    out.push(b'\n');
                    index += 1;
                }
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    match String::from_utf8(out) {
        Ok(text) => text,
        Err(error) => String::from_utf8_lossy(error.as_bytes()).into_owned(),
    }
}

fn group_bindings(source: &str, cells: Node<'_>) -> Result<Vec<Range<usize>>, ()> {
    let mut items = Vec::new();
    let mut cursor = cells.walk();
    for child in cells.children(&mut cursor) {
        if child.kind() == "<" || child.kind() == ">" {
            continue;
        }
        let text = node_text(source, child);
        items.push(Cell {
            kind: child.kind(),
            start: child.start_byte(),
            end: child.end_byte(),
            comma: without_comments(text).contains(','),
        });
    }
    let mut spans = Vec::new();
    let mut index = 0;
    while index < items.len() {
        let cell = &items[index];
        if cell.kind == "comment" {
            index += 1;
            continue;
        }
        if cell.kind == "reference" {
            let start = cell.start;
            let mut end = cell.end;
            index += 1;
            while index < items.len() {
                if items[index].kind == "comment" {
                    let mut ahead = index;
                    while ahead < items.len() && items[ahead].kind == "comment" {
                        ahead += 1;
                    }
                    if ahead >= items.len() || starts_next_binding(&items[ahead]) {
                        break;
                    }
                    end = items[ahead - 1].end;
                    index = ahead;
                    continue;
                }
                if starts_next_binding(&items[index]) {
                    break;
                }
                end = items[index].end;
                index += 1;
            }
            spans.push(start..end);
        } else if cell.kind == "call_expression" || cell.kind == "identifier" {
            spans.push(cell.start..cell.end);
            index += 1;
        } else {
            return Err(());
        }
    }
    Ok(spans)
}

fn starts_next_binding(cell: &Cell<'_>) -> bool {
    cell.kind == "reference" || (cell.kind == "call_expression" && cell.comma)
}

fn unquote(text: &str) -> String {
    let text = text.trim();
    if text.len() >= 2 && text.starts_with('"') && text.ends_with('"') {
        text[1..text.len() - 1].to_owned()
    } else {
        text.to_owned()
    }
}

fn find_node<'a>(node: Node<'a>, source: &str, name: &str) -> Option<Node<'a>> {
    if node.kind() == "node"
        && let Some(found) = node.child_by_field_name("name")
        && node_text(source, found) == name
    {
        return Some(node);
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if let Some(found) = find_node(child, source, name) {
            return Some(found);
        }
    }
    None
}

fn collect_directives(node: Node<'_>, source: &str, out: &mut Vec<Directive>) {
    let kind = match node.kind() {
        "preproc_include" | "dtsi_include" => Some(DirectiveKind::Include),
        "preproc_def" | "preproc_function_def" => Some(DirectiveKind::Define),
        _ => None,
    };
    if let Some(kind) = kind {
        out.push(Directive {
            kind,
            text: node_text(source, node).trim().to_owned(),
        });
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_directives(child, source, out);
    }
}

fn syntax_excerpt(source: &str, root: Node<'_>) -> String {
    let mut found = None;
    walk_error(root, &mut found);
    let Some(node) = found else {
        return "unknown".to_owned();
    };
    let start = node.start_byte();
    let end = node.end_byte().saturating_add(40).min(source.len());
    let text = source.get(start..end).unwrap_or("").replace('\n', " ");
    format!("byte {start}: {text}")
}

fn walk_error<'a>(node: Node<'a>, found: &mut Option<Node<'a>>) {
    if found.is_some() {
        return;
    }
    if node.is_error() || node.kind() == "ERROR" {
        *found = Some(node);
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        walk_error(child, found);
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{EditError, KeymapFile};

    const SAMPLE: &str = r#"
#define LAYER_TAP 2
#include <dt-bindings/zmk/keys.h>
/* file comment stays */
/ {
    keymap {
        compatible = "zmk,keymap";
        default_layer {
            display-name = "Base";
            bindings = <
                &kp A /* keep me */ &kp B
                &msc MOVE_X(-64) &none
            >;
        };
        extra1 {
            display-name = "Red";
            status = "reserved";
        };
    };
};
"#;

    #[test]
    fn splice_changes_only_the_binding() {
        let mut file = KeymapFile::parse(SAMPLE).unwrap();
        let before = file.source().to_owned();
        file.replace_binding(0, 0, "&kp Q").unwrap();
        let after = file.source();
        let start = before.find("&kp A").unwrap();
        let end = start + "&kp A".len();
        assert_eq!(&before[..start], &after[..start]);
        assert_eq!(&after[start..start + "&kp Q".len()], "&kp Q");
        assert_eq!(&before[end..], &after[start + "&kp Q".len()..]);
        assert!(after.contains("/* keep me */"));
        assert!(after.contains("#define LAYER_TAP 2"));
        assert!(after.contains("#include <dt-bindings/zmk/keys.h>"));
        assert_eq!(file.binding(0, 1), Some("&kp B"));
        assert_eq!(file.binding(0, 2), Some("&msc MOVE_X(-64)"));
        assert!(file.layers()[1].is_reserved());
        assert!(file.layers()[1].is_empty());
    }

    #[test]
    fn a_comment_inside_a_binding_stays_inside_its_span() {
        let source = r"
/ {
    keymap {
        default_layer {
            bindings = <
                &kp /* why */ A &kp B
            >;
        };
    };
};
";
        let mut file = KeymapFile::parse(source).unwrap();
        assert_eq!(file.layers()[0].len(), 2);
        assert_eq!(file.binding(0, 0), Some("&kp /* why */ A"));
        assert_eq!(file.binding(0, 1), Some("&kp B"));

        file.replace_binding(0, 0, "&kp Q").unwrap();
        assert_eq!(file.layers()[0].len(), 2);
        assert_eq!(file.binding(0, 0), Some("&kp Q"));
        assert_eq!(file.binding(0, 1), Some("&kp B"));
        assert!(!file.source().contains("/* why */"));

        let mut file = KeymapFile::parse(source).unwrap();
        file.replace_binding(0, 1, "&kp Z").unwrap();
        assert_eq!(file.binding(0, 0), Some("&kp /* why */ A"));
        assert_eq!(file.binding(0, 1), Some("&kp Z"));
        assert!(file.source().contains("/* why */"));
    }

    #[test]
    fn a_splice_that_changes_the_binding_count_is_unstable() {
        let mut file = KeymapFile::parse(SAMPLE).unwrap();
        let before = file.source().to_owned();
        // An unknown behavior keeps the permissive arity rule (#63), so this
        // reaches the splice and the binding-count guard instead of being
        // rejected up front as `&kp Q &kp R` now is.
        assert_eq!(
            file.replace_binding(0, 0, "&custom Q &kp R"),
            Err(EditError::Unstable)
        );
        assert_eq!(file.source(), before);
    }

    #[test]
    fn identical_edit_keeps_bytes() {
        let mut file = KeymapFile::parse(SAMPLE).unwrap();
        let before = file.source().to_owned();
        file.replace_binding(0, 1, "  &kp B  ").unwrap();
        assert_eq!(file.source(), before);
    }

    #[test]
    fn rejects_a_binding_that_would_break_the_file() {
        let mut file = KeymapFile::parse(SAMPLE).unwrap();
        let before = file.source().to_owned();
        assert!(file.replace_binding(0, 0, "&kp A; &kp Z").is_err());
        assert_eq!(
            file.replace_binding(0, 0, ""),
            Err(EditError::Rejected(
                "a binding must be a behavior or a macro call, with no < > ; or newline".to_owned()
            ))
        );
        assert_eq!(file.source(), before);
    }

    #[test]
    fn rejects_a_named_behavior_with_the_wrong_number_of_arguments() {
        let mut file = KeymapFile::parse(SAMPLE).unwrap();
        let before = file.source().to_owned();
        for (binding, message) in [
            ("&mo", "&mo wants 1 argument, got 0"),
            ("&kp", "&kp wants 1 argument, got 0"),
            ("&kp N1 extra", "&kp wants 1 argument, got 2"),
            ("&lt 3", "&lt wants 2 arguments, got 1"),
            ("&none x", "&none wants 0 arguments, got 1"),
            ("&bt", "&bt wants 1 or 2 arguments, got 0"),
            ("&bt BT_SEL", "&bt wants 2 arguments, got 1"),
            ("&bt BT_CLR 0", "&bt wants 1 argument, got 2"),
        ] {
            assert_eq!(
                file.replace_binding(0, 0, binding),
                Err(EditError::Rejected(message.to_owned())),
                "{binding}"
            );
            assert_eq!(file.source(), before, "{binding}");
        }
        assert_eq!(
            file.replace_bindings(0, &[(0, "&kp A"), (1, "&mo")]),
            Err(EditError::Rejected(
                "&mo wants 1 argument, got 0".to_owned()
            ))
        );
        assert_eq!(file.source(), before);
    }

    #[test]
    fn accepts_named_arities_and_unknown_behaviors() {
        let mut file = KeymapFile::parse(SAMPLE).unwrap();
        for binding in [
            "&kp Q",
            "&mo 2",
            "&tog 1",
            "&to 0",
            "&lt 2 TAB",
            "&mt LSHFT A",
            "&sk LSHFT",
            "&msc MOVE_X(-64)",
            "&mmv MOVE_UP",
            "&mkp LCLK",
            "&bl BL_TOG",
            "&rgb_ug RGB_TOG",
            "&bt BT_SEL 0",
            "&bt BT_CLR",
            "&trans",
            "&none",
            "&bootloader",
            "&caps_word",
            "&macro_ver",
            "&macro_quotes",
            "&hm LCTRL S",
            "MY_MACRO(A, B)",
        ] {
            file.replace_binding(0, 0, binding)
                .unwrap_or_else(|error| panic!("{binding}: {error}"));
            assert_eq!(file.binding(0, 0), Some(binding), "{binding}");
        }
    }

    #[test]
    fn a_missing_key_is_out_of_range_before_the_text_is_judged() {
        let mut file = KeymapFile::parse(SAMPLE).unwrap();
        let before = file.source().to_owned();
        assert_eq!(file.replace_binding(1, 0, ""), Err(EditError::OutOfRange));
        assert_eq!(
            file.replace_binding(0, 9, "not a binding"),
            Err(EditError::OutOfRange)
        );
        assert_eq!(file.source(), before);
    }

    #[test]
    fn a_failed_layer_reparse_keeps_the_previous_bytes() {
        let mut file = KeymapFile::parse(SAMPLE).unwrap();
        let before = file.source().to_owned();
        let node = file.layers[0].node.clone();
        let text = &before[node.clone()];
        assert!(text.contains("default_layer"));
        assert!(text.trim_end().ends_with(';'));
        assert!(!text.contains("extra1"));
        assert_eq!(
            file.commit_splice("not a keymap", node.clone(), |_| true),
            Err(EditError::Unstable)
        );
        assert_eq!(file.source(), before);
        let mut shifted = String::from("/* shifted */\n");
        shifted.push_str(&before);
        assert_eq!(
            file.commit_splice(&shifted, node, |_| true),
            Err(EditError::Unstable)
        );
        assert_eq!(file.source(), before);
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "keyloom-keymap-{tag}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    fn entries(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .expect("read dir")
            .map(|entry| {
                entry
                    .expect("dir entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        names
    }

    fn edited() -> KeymapFile {
        let mut file = KeymapFile::parse(SAMPLE).unwrap();
        file.replace_binding(0, 0, "&kp Q").unwrap();
        file
    }

    #[test]
    fn checked_write_replaces_the_file_and_leaves_no_temp() {
        let dir = temp_dir("checked-write");
        let path = dir.join("board.keymap");
        std::fs::write(&path, SAMPLE).unwrap();
        let file = edited();
        file.write_if_unchanged(&path, SAMPLE.as_bytes()).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), file.source());
        assert_eq!(entries(&dir), ["board.keymap"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn checked_write_refuses_a_same_length_external_edit() {
        let dir = temp_dir("stale-same-length");
        let path = dir.join("board.keymap");
        std::fs::write(&path, SAMPLE).unwrap();
        let external = SAMPLE.replacen("&kp A", "&kp Z", 1);
        assert_eq!(external.len(), SAMPLE.len());
        std::fs::write(&path, &external).unwrap();
        let error = edited()
            .write_if_unchanged(&path, SAMPLE.as_bytes())
            .unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
        assert!(error.to_string().contains("changed on disk"), "{error}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), external);
        assert_eq!(entries(&dir), ["board.keymap"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn checked_write_refuses_a_deleted_file() {
        let dir = temp_dir("deleted");
        let path = dir.join("board.keymap");
        std::fs::write(&path, SAMPLE).unwrap();
        std::fs::remove_file(&path).unwrap();
        let error = edited()
            .write_if_unchanged(&path, SAMPLE.as_bytes())
            .unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
        assert!(!path.exists());
        assert_eq!(entries(&dir), [] as [String; 0]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unchecked_write_creates_a_new_file_without_temp_residue() {
        let dir = temp_dir("new-file");
        let path = dir.join("board.keymap");
        let file = edited();
        file.write(&path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), file.source());
        assert_eq!(entries(&dir), ["board.keymap"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn checked_write_refuses_a_read_only_file_and_leaves_it() {
        let dir = temp_dir("read-only");
        let path = dir.join("board.keymap");
        std::fs::write(&path, SAMPLE).unwrap();
        let saved_permissions = std::fs::metadata(&path).unwrap().permissions();
        let mut permissions = saved_permissions.clone();
        permissions.set_readonly(true);
        std::fs::set_permissions(&path, permissions).unwrap();
        let error = edited()
            .write_if_unchanged(&path, SAMPLE.as_bytes())
            .unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), SAMPLE);
        assert_eq!(entries(&dir), ["board.keymap"]);
        std::fs::set_permissions(&path, saved_permissions).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn checked_write_preserves_permission_bits() {
        let dir = temp_dir("permissions");
        let path = dir.join("board.keymap");
        std::fs::write(&path, SAMPLE).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap();
        let file = edited();
        file.write_if_unchanged(&path, SAMPLE.as_bytes()).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), file.source());
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o640
        );
        assert_eq!(entries(&dir), ["board.keymap"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn checked_write_through_a_symlink_updates_the_target() {
        let dir = temp_dir("symlink");
        let target = dir.join("board.keymap");
        let link = dir.join("link.keymap");
        std::fs::write(&target, SAMPLE).unwrap();
        std::os::unix::fs::symlink(&target, &link).unwrap();
        let file = edited();
        file.write_if_unchanged(&link, SAMPLE.as_bytes()).unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), file.source());
        assert_eq!(std::fs::read_to_string(&link).unwrap(), file.source());
        assert!(
            std::fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(entries(&dir), ["board.keymap", "link.keymap"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
