use std::ops::Range;
use std::path::Path;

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

    /// True when every non-empty layer has `layout_len` bindings.
    #[must_use]
    pub fn matches_layout_len(&self, layout_len: usize) -> bool {
        self.layers
            .iter()
            .all(|layer| layer.is_empty() || layer.len() == layout_len)
    }

    pub fn replace_binding(
        &mut self,
        layer: usize,
        index: usize,
        new_text: &str,
    ) -> Result<(), EditError> {
        let new_text = new_text.trim();
        if !acceptable_binding(new_text) {
            return Err(EditError::Rejected);
        }
        let range = self
            .layers
            .get(layer)
            .and_then(|item| item.spans.get(index))
            .cloned()
            .ok_or(EditError::OutOfRange)?;
        if self.source.get(range.clone()) == Some(new_text) {
            return Ok(());
        }
        let mut next = String::with_capacity(self.source.len() - range.len() + new_text.len());
        next.push_str(&self.source[..range.start]);
        next.push_str(new_text);
        next.push_str(&self.source[range.end..]);
        let parsed = Self::parse(&next).map_err(|_| EditError::Unstable)?;
        if parsed.layers.len() != self.layers.len()
            || parsed.binding(layer, index) != Some(new_text)
        {
            return Err(EditError::Unstable);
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
            if !acceptable_binding(text) {
                return Err(EditError::Rejected);
            }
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

    pub fn write(&self, path: &Path) -> std::io::Result<()> {
        std::fs::write(path, self.source.as_bytes())
    }

    /// Put `source` in place of these bytes when it parses.
    /// A parse error leaves the current bytes in place.
    pub(crate) fn restore(&mut self, source: &str) -> Result<(), ParseError> {
        let parsed = Self::parse(source)?;
        *self = parsed;
        Ok(())
    }
}

fn acceptable_binding(text: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    if text
        .chars()
        .any(|c| matches!(c, '<' | '>' | ';' | '{' | '}' | '\n' | '\r'))
    {
        return false;
    }
    text.starts_with('&') || text.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
}

fn node_text<'a>(source: &'a str, node: Node<'_>) -> &'a str {
    &source[node.start_byte()..node.end_byte()]
}

fn parse_layer(source: &str, node: Node<'_>) -> Result<Layer, ParseError> {
    let name = node
        .child_by_field_name("name")
        .map_or_default(|item| node_text(source, item).to_owned());
    let display_name =
        property_node(node, source, "display-name").map(|value| unquote(node_text(source, value)));
    let reserved = property_node(node, source, "status")
        .is_some_and(|value| unquote(node_text(source, value)) == "reserved");
    let spans = if let Some(value) = property_node(node, source, "bindings") {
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
    })
}

fn property_node<'a>(node: Node<'a>, source: &str, property: &str) -> Option<Node<'a>> {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() != "property" {
            continue;
        }
        let Some(name) = child.child_by_field_name("name") else {
            continue;
        };
        if node_text(source, name) == property {
            return child.child_by_field_name("value");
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
            comma: text.contains(','),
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
            while index < items.len()
                && !starts_next_binding(&items[index])
                && items[index].kind != "comment"
            {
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
    use super::KeymapFile;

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
        assert_eq!(file.source(), before);
    }
}
