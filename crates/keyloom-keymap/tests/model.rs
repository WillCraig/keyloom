use std::fmt::Write;
use std::fs;

use keyloom_keymap::{DirectiveKind, KeymapFile};

fn fixture(path: &str) -> String {
    let file = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(path);
    fs::read_to_string(file).unwrap()
}

fn model(path: &str) -> String {
    let file = KeymapFile::parse(&fixture(path)).unwrap();
    let mut out = String::new();
    for directive in file.directives() {
        let kind = match directive.kind() {
            DirectiveKind::Include => "include",
            DirectiveKind::Define => "define",
        };
        out.push_str(kind);
        out.push(' ');
        out.push_str(directive.text());
        out.push('\n');
    }
    for (layer_index, layer) in file.layers().iter().enumerate() {
        let status = if layer.is_reserved() {
            "reserved"
        } else {
            "active"
        };
        let display = layer.display_name().unwrap_or("-");
        let _ = writeln!(
            out,
            "layer {} {} {status} {}",
            layer.name(),
            display,
            layer.len()
        );
        for index in 0..layer.len() {
            out.push_str(file.binding(layer_index, index).unwrap());
            out.push('\n');
        }
    }
    out
}

#[test]
fn mouse_keymap_model() {
    insta::assert_snapshot!(model("adv360/mouse.keymap"));
}

#[test]
fn cradio_keymap_model() {
    insta::assert_snapshot!(model("corpus/cradio.keymap"));
}
