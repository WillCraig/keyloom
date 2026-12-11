use std::fs;
use std::path::PathBuf;

use keyloom_keymap::{BlankBinding, EditError, EditHistory, HistoryStep, KeymapFile};

fn read_keymap(path: &str) -> String {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(path);
    fs::read_to_string(file).unwrap()
}

fn layer_names(file: &KeymapFile) -> Vec<String> {
    file.layers()
        .iter()
        .map(|layer| layer.name().to_owned())
        .collect()
}

fn assert_outside_layer(before: &str, after: &str, layer_name: &str, next_name: &str) {
    let start = before
        .find(layer_name)
        .unwrap_or_else(|| panic!("missing {layer_name}"));
    let end = before
        .find(next_name)
        .unwrap_or_else(|| panic!("missing {next_name}"));
    assert_eq!(
        &before[..start],
        &after[..start],
        "bytes before {layer_name}"
    );
    let tail = &before[end..];
    assert!(
        after.ends_with(tail),
        "bytes from {next_name} through the end of the file"
    );
    assert!(after.contains("#include <behaviors.dtsi>"));
    assert!(after.contains("#include \"macros.dtsi\""));
    assert!(after.contains("homerow_mods"));
    assert!(after.contains("#include \"version.dtsi\""));
}

#[test]
fn fill_rename_and_clear_are_one_undo_each_and_do_not_insert_a_layer() {
    let original = read_keymap("adv360/stock.keymap");
    let mut file = KeymapFile::parse(&original).unwrap();
    let mut history = EditHistory::new();
    let names = layer_names(&file);
    assert_eq!(names.len(), 8);
    assert_eq!(file.layers()[4].name(), "extra1");
    assert_eq!(file.layers()[4].display_name(), Some("Red"));
    assert!(file.layers()[4].is_reserved());
    assert!(file.layers()[4].is_empty());

    let before = file.source().to_owned();
    let notice = file.fill_layer(4, 0).unwrap();
    history.record(&before, file.source());
    let filled = file.source().to_owned();
    assert_eq!(
        notice.warning(),
        Some("This layer cannot be reached from the base layer, and there is no path back.")
    );
    assert_eq!(layer_names(&file), names);
    assert!(!file.layers()[4].is_reserved());
    assert_eq!(file.layers()[4].len(), file.layers()[0].len());
    assert_eq!(file.binding(4, 0), Some("&kp EQUAL"));
    assert_eq!(file.binding(4, 1), file.binding(0, 1));
    assert_outside_layer(&original, &filled, "extra1", "extra2");
    assert!(
        !filled[filled.find("extra1").unwrap()..filled.find("extra2").unwrap()]
            .contains("reserved")
    );
    assert_eq!(history.undo_available(), 1);

    let before = file.source().to_owned();
    file.rename_layer(4, "Nav").unwrap();
    history.record(&before, file.source());
    let renamed = file.source().to_owned();
    assert_eq!(file.layers()[4].display_name(), Some("Nav"));
    assert_eq!(file.layers()[4].name(), "extra1");
    assert_eq!(file.binding(4, 0), Some("&kp EQUAL"));
    assert_outside_layer(&original, &renamed, "extra1", "extra2");
    assert_eq!(history.undo_available(), 2);

    let before = file.source().to_owned();
    let notice = file.clear_layer(4, BlankBinding::Trans).unwrap();
    history.record(&before, file.source());
    let cleared = file.source().to_owned();
    assert!(notice.warning().is_some());
    assert!(!file.layers()[4].is_empty());
    assert!(file.layers().get(4).is_some_and(|layer| {
        (0..layer.len()).all(|index| file.binding(4, index) == Some("&trans"))
    }));
    assert_eq!(file.binding(0, 0), Some("&kp EQUAL"));
    assert_outside_layer(&original, &cleared, "extra1", "extra2");
    assert_eq!(history.undo_available(), 3);
    assert_eq!(layer_names(&file), names);

    assert_eq!(history.undo(&mut file).unwrap(), HistoryStep::Restored);
    assert_eq!(file.source(), renamed);
    assert_eq!(history.undo(&mut file).unwrap(), HistoryStep::Restored);
    assert_eq!(file.source(), filled);
    assert_eq!(history.undo(&mut file).unwrap(), HistoryStep::Restored);
    assert_eq!(file.source(), original);
    assert!(file.layers()[4].is_reserved());
    assert!(file.layers()[4].is_empty());
}

#[test]
fn clear_to_none_and_a_rejected_rename_keep_the_other_bytes() {
    let original = read_keymap("adv360/stock.keymap");
    let mut file = KeymapFile::parse(&original).unwrap();
    let notice = file.clear_layer(0, BlankBinding::None).unwrap();
    assert!(notice.reachable_from_base);
    assert!(notice.returns_to_base);
    assert_eq!(notice.warning(), None);
    assert!(file.layers().first().is_some_and(|layer| {
        (0..layer.len()).all(|index| file.binding(0, index) == Some("&none"))
    }));
    assert_eq!(file.binding(1, 0), Some("&kp EQUAL"));
    let cleared = file.source().to_owned();
    assert_outside_layer(&original, &cleared, "default_layer", "\n    keypad {");
    assert!(file.rename_layer(0, "bad\"name").is_err());
    assert_eq!(file.source(), cleared);
    assert!(file.rename_layer(0, "   ").is_err());
    assert_eq!(file.source(), cleared);
    file.rename_layer(0, "Alpha").unwrap();
    assert_eq!(file.layers()[0].display_name(), Some("Alpha"));
    assert_outside_layer(&original, file.source(), "default_layer", "\n    keypad {");
}

#[test]
fn fill_warns_only_when_the_layer_cannot_be_reached_or_cannot_return() {
    let linked = r#"
#include <dt-bindings/zmk/keys.h>
/ {
    keymap {
        compatible = "zmk,keymap";
        base {
            display-name = "Base";
            bindings = < &mo 2 &kp A >;
        };
        upper {
            display-name = "Up";
            bindings = < &to 0 &kp B >;
        };
        extra1 {
            display-name = "Red";
            status = "reserved";
        };
    };
};
"#;
    let mut file = KeymapFile::parse(linked).unwrap();
    let before = file.source().to_owned();
    let notice = file.fill_layer(2, 1).unwrap();
    assert_eq!(
        notice.warning(),
        None,
        "base already holds &mo 2 and the copy holds &to 0"
    );
    assert_eq!(file.binding(2, 0), Some("&to 0"));
    assert_eq!(file.binding(2, 1), Some("&kp B"));
    assert_eq!(file.layers().len(), 3);
    assert!(file.source().contains("#include <dt-bindings/zmk/keys.h>"));
    let split = before.find("extra1").unwrap();
    assert_eq!(&file.source()[..split], &before[..split]);

    let unreachable = r#"
#include <dt-bindings/zmk/keys.h>
/ {
    keymap {
        base {
            display-name = "Base";
            bindings = < &kp A &kp B >;
        };
        upper {
            display-name = "Up";
            bindings = < &to 0 &kp C >;
        };
        extra1 {
            display-name = "Red";
            status = "reserved";
        };
    };
};
"#;
    let mut file = KeymapFile::parse(unreachable).unwrap();
    let notice = file.fill_layer(2, 1).unwrap();
    assert_eq!(
        notice.warning(),
        Some("This layer cannot be reached from the base layer.")
    );
    assert_eq!(file.binding(2, 0), Some("&to 0"));

    let no_return = r#"
#include <dt-bindings/zmk/keys.h>
/ {
    keymap {
        base {
            display-name = "Base";
            bindings = < &mo 2 &kp A >;
        };
        upper {
            display-name = "Up";
            bindings = < &kp B &kp C >;
        };
        extra1 {
            display-name = "Red";
            status = "reserved";
        };
    };
};
"#;
    let mut file = KeymapFile::parse(no_return).unwrap();
    let notice = file.fill_layer(2, 1).unwrap();
    assert_eq!(
        notice.warning(),
        Some("There is no path back to the base layer.")
    );

    let mut file = KeymapFile::parse(linked).unwrap();
    let notice = file.clear_layer(1, BlankBinding::Trans).unwrap();
    assert_eq!(
        notice.warning(),
        Some("This layer cannot be reached from the base layer, and there is no path back.")
    );
    assert_eq!(file.binding(1, 0), Some("&trans"));
    assert_eq!(file.binding(0, 0), Some("&mo 2"));
}

#[test]
fn a_comment_before_a_layer_number_still_links_the_layer() {
    let linked = r#"
#include <dt-bindings/zmk/keys.h>
/ {
    keymap {
        base {
            display-name = "Base";
            bindings = < &mo /*c*/ 2 &kp A >;
        };
        upper {
            display-name = "Up";
            bindings = < &to 0 &kp B >;
        };
        extra1 {
            display-name = "Red";
            status = "reserved";
        };
    };
};
"#;
    let mut file = KeymapFile::parse(linked).unwrap();
    assert_eq!(file.binding(0, 0), Some("&mo /*c*/ 2"));
    let notice = file.fill_layer(2, 1).unwrap();
    assert_eq!(notice.warning(), None);
    assert!(notice.reachable_from_base);
    assert!(notice.returns_to_base);
}

#[test]
fn filling_an_active_layer_or_a_missing_one_leaves_the_bytes() {
    let original = read_keymap("adv360/stock.keymap");
    let mut file = KeymapFile::parse(&original).unwrap();
    assert_eq!(file.fill_layer(0, 1), Err(EditError::Unavailable));
    assert_eq!(file.fill_layer(4, 4), Err(EditError::Unavailable));
    assert_eq!(file.fill_layer(9, 0), Err(EditError::OutOfRange));
    assert_eq!(
        file.clear_layer(4, BlankBinding::Trans),
        Err(EditError::Unavailable)
    );
    assert_eq!(file.source(), original);
}
