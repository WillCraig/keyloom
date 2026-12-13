use std::fs;
use std::path::PathBuf;

use keyloom_keymap::{DirectiveKind, KeymapFile, PhysicalLayout};

fn fixture(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(path)
}

fn read_keymap(path: &str) -> String {
    fs::read_to_string(fixture(path)).unwrap_or_else(|error| panic!("read {path}: {error}"))
}

fn assert_round_trip(path: &str) {
    let text = read_keymap(path);
    let file = KeymapFile::parse(&text).unwrap_or_else(|error| panic!("{path}: {error}"));
    assert_eq!(file.source(), text, "{path} changed bytes with no edit");
}

#[test]
fn adv360_files_round_trip() {
    assert_round_trip("adv360/stock.keymap");
    assert_round_trip("adv360/mouse.keymap");
}

#[test]
fn public_corpus_round_trips() {
    for name in ["corne", "cradio", "kyria", "lily58", "sofle"] {
        assert_round_trip(&format!("corpus/{name}.keymap"));
    }
}

#[test]
fn synthetic_define_and_comment_round_trip() {
    assert_round_trip("synthetic/defines.keymap");
}

#[test]
fn comments_inside_bindings_are_one_binding_each() {
    let text = read_keymap("synthetic/comments-inside-bindings.keymap");
    let mut file = KeymapFile::parse(&text).unwrap();
    assert_eq!(file.source(), text);
    let bindings: Vec<&str> = (0..file.layers()[0].len())
        .map(|index| file.binding(0, index).unwrap())
        .collect();
    assert_eq!(
        bindings,
        [
            "&kp /* why */ A",
            "&lt /*c*/ 2 /*d*/ TAB",
            "&mo /*c*/ 2",
            "&bt BT_SEL /*c*/ 0",
            "&msc /*c*/ MOVE_X(-64)",
            "&kp // line why\n                    B",
            "&kp C",
            "&kp D",
            "&msc MOVE_X(/* left, right */ -64)",
            "&kp LS(/* a,b */ Q)",
            "&none",
            "&kp E",
            "&kp F",
        ]
    );
    assert_eq!(file.layers()[1].len(), 2);
    assert_eq!(file.binding(1, 0), Some("&to 0"));
    assert_eq!(file.binding(1, 1), Some("&kp G"));

    file.replace_binding(0, 0, "&kp Q").unwrap();
    assert_eq!(file.layers()[0].len(), 13);
    assert_eq!(file.binding(0, 0), Some("&kp Q"));
    assert_eq!(file.binding(0, 1), Some("&lt /*c*/ 2 /*d*/ TAB"));
    assert!(file.source().contains("/* keep me */"));
    assert!(file.source().contains("/* lead */"));
    assert!(file.source().contains("/* trail */"));
    assert!(!file.source().contains("/* why */"));

    file.replace_binding(0, 7, "&kp Z").unwrap();
    assert_eq!(file.binding(0, 7), Some("&kp Z"));
    assert_eq!(file.binding(0, 6), Some("&kp C"));
    assert!(file.source().contains("/* keep me */"));
}

#[test]
fn editing_the_mouse_fn_layer_changes_one_binding() {
    let text = read_keymap("adv360/mouse.keymap");
    let mut file = KeymapFile::parse(&text).unwrap();
    let fn_layer = file
        .layers()
        .iter()
        .position(|layer| layer.name() == "fn")
        .unwrap();
    let index = (0..file.layers()[fn_layer].len())
        .find(|index| file.binding(fn_layer, *index) == Some("&mmv MOVE_UP"))
        .unwrap();
    let before = file.source().to_owned();
    file.replace_binding(fn_layer, index, "&mmv MOVE_DOWN")
        .unwrap();
    let after = file.source();
    let start = before.find("&mmv MOVE_UP").unwrap();
    let old = "&mmv MOVE_UP";
    let new = "&mmv MOVE_DOWN";
    assert_eq!(&before[..start], &after[..start]);
    assert_eq!(&after[start..start + new.len()], new);
    assert_eq!(&before[start + old.len()..], &after[start + new.len()..]);
    assert!(after.contains("/* Mouse keys replace transparent Fn positions."));
    assert!(after.contains("#include \"macros.dtsi\""));
    assert_eq!(
        file.directives()
            .iter()
            .filter(|item| item.kind() == DirectiveKind::Include)
            .count(),
        9
    );
}

#[test]
fn cradio_macro_calls_are_bindings() {
    let text = read_keymap("corpus/cradio.keymap");
    let file = KeymapFile::parse(&text).unwrap();
    let bindings: Vec<&str> = (0..file.layers()[0].len())
        .map(|index| file.binding(0, index).unwrap())
        .collect();
    assert!(bindings.iter().any(|binding| binding.starts_with("HRML(")));
    assert!(bindings.iter().any(|binding| binding.starts_with("HRMR(")));
    assert!(bindings.contains(&"&kp G"));
    assert!(
        file.directives()
            .iter()
            .any(|item| { item.kind() == DirectiveKind::Define && item.text().contains("HRML") })
    );
}

#[test]
fn a_layer_with_no_bindings_does_not_match_the_layout() {
    let file = KeymapFile::parse(&read_keymap("synthetic/missing-bindings.keymap")).unwrap();
    assert_eq!(file.layers().len(), 3);
    assert_eq!(file.layers()[0].len(), 2);
    assert!(file.layers()[1].is_empty());
    assert!(!file.layers()[1].is_reserved());
    assert!(file.layers()[2].is_empty());
    assert!(file.layers()[2].is_reserved());
    assert!(!file.matches_layout_len(2));

    let reserved_only = r#"
/ {
    keymap {
        compatible = "zmk,keymap";
        default_layer {
            display-name = "Base";
            bindings = < &kp A &kp B >;
        };
        spare_layer {
            display-name = "Spare";
            status = "reserved";
        };
    };
};
"#;
    let file = KeymapFile::parse(reserved_only).unwrap();
    assert!(file.matches_layout_len(2));
}

#[test]
fn adv360_layout_matches_every_active_layer() {
    let json = fs::read_to_string(fixture("adv360/info.json")).unwrap();
    let layout = PhysicalLayout::parse(&json).unwrap();
    assert_eq!(layout.len(), 76);
    for path in ["adv360/stock.keymap", "adv360/mouse.keymap"] {
        let file = KeymapFile::parse(&read_keymap(path)).unwrap();
        assert!(file.matches_layout_len(layout.len()), "{path}");
        let active = file
            .layers()
            .iter()
            .filter(|layer| !layer.is_reserved())
            .count();
        assert_eq!(active, 4, "{path}");
    }
}
