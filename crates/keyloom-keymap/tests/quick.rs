use std::fmt::Write;
use std::fs;
use std::path::PathBuf;

use keyloom_keymap::{
    EditHistory, HistoryStep, KeymapFile, LetterLayout, PhysicalLayout, alt_gui_preview,
    function_preview, function_row_available, letter_preview, transparent_preview,
};

fn read(path: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(path);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}

fn stock() -> (KeymapFile, PhysicalLayout) {
    let file = KeymapFile::parse(&read("adv360/stock.keymap")).unwrap();
    let layout = PhysicalLayout::parse(&read("adv360/info.json")).unwrap();
    (file, layout)
}

fn letter_indexes(layout: &PhysicalLayout) -> Vec<(usize, char)> {
    layout
        .keys()
        .iter()
        .enumerate()
        .filter_map(|(index, key)| {
            let legend = key.legend.trim();
            let mut chars = legend.chars();
            let letter = chars.next()?;
            if chars.next().is_some() || !letter.is_ascii_alphabetic() {
                return None;
            }
            Some((index, letter.to_ascii_uppercase()))
        })
        .collect()
}

#[test]
fn colemak_on_base_lists_every_change_and_every_letter_left_alone() {
    let (file, layout) = stock();
    let preview = letter_preview(&file, &layout, 0, LetterLayout::Colemak).unwrap();
    assert_eq!(preview.changes.len(), 16);
    assert_eq!(preview.unchanged.len(), 10);
    let letters = letter_indexes(&layout);
    assert_eq!(letters.len(), 26);
    for (index, _) in &letters {
        let changed = preview.changes.iter().any(|edit| edit.index == *index);
        let kept = preview.unchanged.iter().any(|edit| edit.index == *index);
        assert!(changed ^ kept, "letter key {index} should be listed once");
    }
    for edit in preview.changes.iter().chain(&preview.unchanged) {
        assert!(
            letters.iter().any(|(index, _)| *index == edit.index),
            "non-letter key {} was listed",
            edit.index
        );
    }
    let e = preview
        .changes
        .iter()
        .find(|edit| edit.from == "&kp E")
        .unwrap();
    assert_eq!(e.to, "&kp F");
    assert_eq!(e.label(), "&kp E -> &kp F");
    let p = preview
        .changes
        .iter()
        .find(|edit| edit.from == "&kp P")
        .unwrap();
    assert_eq!(p.to, "&kp SEMI");
    assert!(
        preview
            .unchanged
            .iter()
            .any(|edit| edit.from == "&kp Q" && edit.label() == "&kp Q unchanged")
    );
    for letter in ["Q", "W", "A", "Z", "X", "C", "V", "B", "H", "M"] {
        let binding = format!("&kp {letter}");
        assert!(
            preview
                .unchanged
                .iter()
                .any(|edit| edit.from == binding && edit.to == binding),
            "{binding} should stay"
        );
    }

    let original = file.source().to_owned();
    let mut edited = file.clone();
    let mut history = EditHistory::new();
    let before = edited.source().to_owned();
    edited.apply_quick(0, &preview).unwrap();
    history.record(&before, edited.source());
    assert_eq!(edited.binding(0, e.index), Some("&kp F"));
    assert!(edited.source().contains("#include <behaviors.dtsi>"));
    assert!(edited.source().contains("homerow_mods"));
    assert_eq!(history.undo_available(), 1);
    assert_eq!(history.undo(&mut edited).unwrap(), HistoryStep::Restored);
    assert_eq!(edited.source(), original);
}

#[test]
fn a_letter_already_moved_and_qwerty_and_dvorak_follow_the_legend() {
    let (mut file, layout) = stock();
    let preview = letter_preview(&file, &layout, 0, LetterLayout::Qwerty).unwrap();
    assert_eq!(preview.changes, Vec::new());
    assert_eq!(preview.unchanged.len(), 26);

    let dvorak = letter_preview(&file, &layout, 0, LetterLayout::Dvorak).unwrap();
    assert_eq!(
        dvorak
            .changes
            .iter()
            .find(|edit| edit.from == "&kp Q")
            .unwrap()
            .to,
        "&kp SQT"
    );
    assert_eq!(
        dvorak
            .changes
            .iter()
            .find(|edit| edit.from == "&kp W")
            .unwrap()
            .to,
        "&kp COMMA"
    );
    assert_eq!(
        dvorak
            .changes
            .iter()
            .find(|edit| edit.from == "&kp Z")
            .unwrap()
            .to,
        "&kp SEMI"
    );
    assert!(
        dvorak
            .unchanged
            .iter()
            .any(|edit| edit.from == "&kp A" && edit.to == "&kp A")
    );
    assert!(
        dvorak
            .unchanged
            .iter()
            .any(|edit| edit.from == "&kp M" && edit.to == "&kp M")
    );

    let e = (0..file.layers()[0].len())
        .find(|index| file.binding(0, *index) == Some("&kp E"))
        .unwrap();
    file.replace_binding(0, e, "&kp W").unwrap();
    file.replace_binding(0, 0, "&kp E").unwrap();
    let moved = letter_preview(&file, &layout, 0, LetterLayout::Colemak).unwrap();
    assert!(
        moved
            .changes
            .iter()
            .all(|edit| edit.index != e && edit.index != 0)
    );
    assert!(
        moved
            .unchanged
            .iter()
            .any(|edit| edit.index == e && edit.from == "&kp W")
    );
    assert_eq!(file.binding(0, 0), Some("&kp E"));
}

#[test]
fn alt_gui_swaps_exact_bindings_and_a_failed_key_restores_every_byte() {
    let (file, _) = stock();
    let original = file.source().to_owned();
    let preview = alt_gui_preview(&file, 0).unwrap();
    assert!(
        preview
            .changes
            .iter()
            .any(|edit| edit.from == "&kp LALT" && edit.to == "&kp LGUI")
    );
    assert!(
        preview
            .changes
            .iter()
            .any(|edit| edit.from == "&kp LGUI" && edit.to == "&kp LALT")
    );
    assert!(preview.changes.iter().all(|edit| matches!(
        edit.from.as_str(),
        "&kp LALT" | "&kp LGUI" | "&kp RALT" | "&kp RGUI"
    )));
    let mut edited = file.clone();
    edited.apply_quick(0, &preview).unwrap();
    assert_eq!(
        edited.binding(0, preview.changes[0].index).map(str::trim),
        Some(preview.changes[0].to.as_str())
    );
    assert!(edited.source().contains("homerow_mods"));
    let mut history = EditHistory::new();
    history.record(&original, edited.source());
    history.undo(&mut edited).unwrap();
    assert_eq!(edited.source(), original);

    let mut broken = file.clone();
    let before = broken.source().to_owned();
    let mut bad = preview.clone();
    bad.changes[0].to = "&kp Z".to_owned();
    bad.changes[1].to = "&kp W &kp EXTRA".to_owned();
    assert!(broken.apply_quick(0, &bad).is_err());
    assert_eq!(broken.source(), before);
    assert_eq!(
        broken.binding(0, bad.changes[0].index),
        Some(bad.changes[0].from.as_str())
    );
}

#[test]
fn function_row_copies_f_keys_and_hides_when_they_are_missing() {
    let (file, _) = stock();
    assert!(function_row_available(&file));
    let preview = function_preview(&file, 0).unwrap();
    assert_eq!(preview.changes.len(), 12);
    assert_eq!(
        preview
            .changes
            .iter()
            .find(|edit| edit.index == 0)
            .unwrap()
            .to,
        "&kp F1"
    );
    let tog = (0..file.layers()[0].len())
        .find(|index| file.binding(0, *index) == Some("&tog 1"))
        .unwrap();
    let mo = (0..file.layers()[0].len())
        .find(|index| file.binding(0, *index) == Some("&mo 3"))
        .unwrap();
    assert!(
        preview
            .changes
            .iter()
            .all(|edit| edit.index != tog && edit.index != mo)
    );
    let mut edited = file.clone();
    let original = edited.source().to_owned();
    edited.apply_quick(0, &preview).unwrap();
    assert_eq!(edited.binding(0, 0), Some("&kp F1"));
    assert_eq!(edited.binding(0, tog), Some("&tog 1"));
    assert_eq!(edited.binding(0, mo), Some("&mo 3"));
    assert_eq!(edited.binding(0, 15), Some("&kp Q"));
    assert!(edited.source().contains("#include \"macros.dtsi\""));
    let mut history = EditHistory::new();
    history.record(&original, edited.source());
    history.undo(&mut edited).unwrap();
    assert_eq!(edited.source(), original);

    let source = "\n/ {\n    keymap {\n        compatible = \"zmk,keymap\";\n        fn {\n            bindings = < &kp F1 &mo 2 >; \n        };\n        default_layer {\n            bindings = < &kp A &kp B >;\n        };\n    };\n};\n";
    let partial = KeymapFile::parse(source).unwrap();
    assert!(!function_row_available(&partial));
    assert_eq!(function_preview(&partial, 1).unwrap().changes, Vec::new());

    let mut fn_keys = String::new();
    for number in 1..=12 {
        let _ = write!(fn_keys, "&kp F{number} ");
    }
    let source = format!(
        "\n/ {{\n    keymap {{\n        compatible = \"zmk,keymap\";\n        fn {{\n            bindings = < {fn_keys}>;\n        }};\n        default_layer {{\n            bindings = < &mo 2 &kp A &kp A &kp A &kp A &kp A &kp A &kp A &kp A &kp A &kp A &kp A >;\n        }};\n    }};\n}};\n"
    );
    let custom = KeymapFile::parse(&source).unwrap();
    assert!(function_row_available(&custom));
    let preview = function_preview(&custom, 1).unwrap();
    assert!(
        preview
            .unchanged
            .iter()
            .any(|edit| edit.index == 0 && edit.from == "&mo 2")
    );
    assert!(
        preview
            .changes
            .iter()
            .any(|edit| edit.index == 1 && edit.to == "&kp F2")
    );
    assert!(preview.changes.iter().all(|edit| edit.index != 0));
}

#[test]
fn transparent_sets_every_binding_on_the_current_layer() {
    let (file, _) = stock();
    let original = file.source().to_owned();
    let preview = transparent_preview(&file, 0).unwrap();
    assert_eq!(preview.changes.len(), file.layers()[0].len());
    assert!(preview.changes.iter().all(|edit| edit.to == "&trans"));
    let mut edited = file.clone();
    edited.apply_quick(0, &preview).unwrap();
    assert!((0..edited.layers()[0].len()).all(|index| edited.binding(0, index) == Some("&trans")));
    assert_eq!(edited.binding(1, 0), Some("&kp EQUAL"));
    assert!(edited.source().contains("homerow_mods"));
    let mut history = EditHistory::new();
    history.record(&original, edited.source());
    assert_eq!(history.undo_available(), 1);
    history.undo(&mut edited).unwrap();
    assert_eq!(edited.source(), original);
}
