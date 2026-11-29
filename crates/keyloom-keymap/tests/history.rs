use std::fs;
use std::path::PathBuf;

use keyloom_keymap::{EditHistory, HistoryStep, KeymapFile};
use proptest::prelude::*;

const SAMPLE: &str = "\
#define LAYER_TAP 2
#include <dt-bindings/zmk/keys.h>
/* file comment stays */
/ {
    keymap {
        compatible = \"zmk,keymap\";
        default_layer {
            display-name = \"Base\";
            bindings = <
                &kp A /* keep me */ &kp B
                &msc MOVE_X(-64) &none
            >;
        };
    };
};
";

fn fixture(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(path)
}

fn read_keymap(path: &str) -> String {
    fs::read_to_string(fixture(path)).unwrap_or_else(|error| panic!("read {path}: {error}"))
}

fn edit(file: &mut KeymapFile, history: &mut EditHistory, layer: usize, index: usize, text: &str) {
    let before = file.source().to_owned();
    file.replace_binding(layer, index, text)
        .unwrap_or_else(|error| panic!("edit {text}: {error}"));
    history.record(&before, file.source());
}

#[test]
fn undo_and_redo_restore_exact_file_bytes() {
    let original = read_keymap("adv360/stock.keymap");
    let mut file = KeymapFile::parse(&original).unwrap();
    let mut history = EditHistory::new();
    edit(&mut file, &mut history, 0, 0, "&kp Q");
    let edited = file.source().to_owned();
    assert_ne!(edited, original);
    assert_eq!(
        history.undo(&mut file).unwrap(),
        HistoryStep::Restored,
        "undo"
    );
    assert_eq!(file.source(), original);
    assert_eq!(file.binding(0, 0), Some("&kp EQUAL"));
    assert_eq!(history.redo(&mut file).unwrap(), HistoryStep::Restored);
    assert_eq!(file.source(), edited);
    assert_eq!(file.binding(0, 0), Some("&kp Q"));
    assert!(file.source().contains("#include <behaviors.dtsi>"));
}

#[test]
fn undo_and_redo_at_the_ends_leave_the_bytes() {
    let mut file = KeymapFile::parse(SAMPLE).unwrap();
    let mut history = EditHistory::new();
    let original = file.source().to_owned();
    assert_eq!(history.undo_available(), 0);
    assert_eq!(history.undo(&mut file).unwrap(), HistoryStep::End);
    assert_eq!(file.source(), original);
    edit(&mut file, &mut history, 0, 0, "&kp Q");
    let edited = file.source().to_owned();
    assert_eq!(history.redo(&mut file).unwrap(), HistoryStep::End);
    assert_eq!(file.source(), edited);
}

#[test]
fn two_edits_step_back_one_binding_at_a_time() {
    let mut file = KeymapFile::parse(SAMPLE).unwrap();
    let mut history = EditHistory::new();
    let original = file.source().to_owned();
    edit(&mut file, &mut history, 0, 0, "&kp Q");
    edit(&mut file, &mut history, 0, 1, "&kp W");
    assert_eq!(history.undo(&mut file).unwrap(), HistoryStep::Restored);
    assert_eq!(file.binding(0, 0), Some("&kp Q"));
    assert_eq!(file.binding(0, 1), Some("&kp B"));
    assert_eq!(history.undo(&mut file).unwrap(), HistoryStep::Restored);
    assert_eq!(file.source(), original);
    assert_eq!(history.redo(&mut file).unwrap(), HistoryStep::Restored);
    assert_eq!(file.binding(0, 0), Some("&kp Q"));
    assert_eq!(file.binding(0, 1), Some("&kp B"));
    assert!(file.source().contains("/* keep me */"));
    assert!(file.source().contains("#define LAYER_TAP 2"));
}

#[test]
fn a_new_edit_drops_the_redo_branch() {
    let mut file = KeymapFile::parse(SAMPLE).unwrap();
    let mut history = EditHistory::new();
    edit(&mut file, &mut history, 0, 0, "&kp Q");
    assert_eq!(history.undo(&mut file).unwrap(), HistoryStep::Restored);
    assert_eq!(history.redo_available(), 1);
    edit(&mut file, &mut history, 0, 1, "&kp W");
    assert_eq!(history.redo_available(), 0);
    assert_eq!(history.redo(&mut file).unwrap(), HistoryStep::End);
    assert_eq!(file.binding(0, 0), Some("&kp A"));
    assert_eq!(file.binding(0, 1), Some("&kp W"));
}

#[test]
fn an_identical_edit_keeps_the_redo_branch() {
    let mut file = KeymapFile::parse(SAMPLE).unwrap();
    let mut history = EditHistory::new();
    edit(&mut file, &mut history, 0, 0, "&kp Q");
    let edited = file.source().to_owned();
    assert_eq!(history.undo(&mut file).unwrap(), HistoryStep::Restored);
    history.record(file.source(), file.source());
    assert_eq!(history.redo_available(), 1);
    assert_eq!(history.redo(&mut file).unwrap(), HistoryStep::Restored);
    assert_eq!(file.source(), edited);
}

#[test]
fn a_rejected_edit_is_not_a_snapshot() {
    let mut file = KeymapFile::parse(SAMPLE).unwrap();
    let mut history = EditHistory::new();
    edit(&mut file, &mut history, 0, 0, "&kp Q");
    let edited = file.source().to_owned();
    assert!(file.replace_binding(0, 0, "&kp Q; &kp Z").is_err());
    assert_eq!(file.source(), edited);
    assert_eq!(history.undo_available(), 1);
    assert_eq!(history.undo(&mut file).unwrap(), HistoryStep::Restored);
    assert_eq!(file.binding(0, 0), Some("&kp A"));
}

#[test]
fn a_snapshot_that_does_not_parse_is_dropped() {
    let mut file = KeymapFile::parse(SAMPLE).unwrap();
    let original = file.source().to_owned();
    file.replace_binding(0, 0, "&kp Q").unwrap();
    let edited = file.source().to_owned();
    let mut history = EditHistory::new();
    history.record(&original, "mid");
    history.record("not a keymap", "later");
    assert!(history.undo(&mut file).is_err());
    assert_eq!(file.source(), edited);
    assert_eq!(history.redo_available(), 0);
    assert_eq!(history.undo(&mut file).unwrap(), HistoryStep::Restored);
    assert_eq!(file.source(), original);
    assert_eq!(history.redo_available(), 1);
}

#[test]
fn undo_remembers_one_hundred_versions_and_redoes_them() {
    let mut file = KeymapFile::parse(SAMPLE).unwrap();
    let mut history = EditHistory::new();
    let original = file.source().to_owned();
    for index in 0..101 {
        edit(&mut file, &mut history, 0, 0, &format!("&kp K{index:03}"));
    }
    let newest = file.source().to_owned();
    assert_eq!(file.binding(0, 0), Some("&kp K100"));
    assert_eq!(history.undo_available(), 100);
    for _ in 0..100 {
        assert_eq!(history.undo(&mut file).unwrap(), HistoryStep::Restored);
    }
    assert_eq!(history.undo(&mut file).unwrap(), HistoryStep::End);
    assert_eq!(file.binding(0, 0), Some("&kp K000"));
    assert_ne!(file.source(), original);
    assert!(file.source().contains("/* keep me */"));
    for _ in 0..100 {
        assert_eq!(history.redo(&mut file).unwrap(), HistoryStep::Restored);
    }
    assert_eq!(history.redo(&mut file).unwrap(), HistoryStep::End);
    assert_eq!(file.source(), newest);
    assert_eq!(file.binding(0, 0), Some("&kp K100"));
}

#[test]
fn undo_restores_every_fixture_byte_for_byte() {
    for path in [
        "adv360/stock.keymap",
        "adv360/mouse.keymap",
        "corpus/corne.keymap",
        "corpus/cradio.keymap",
        "corpus/kyria.keymap",
        "corpus/lily58.keymap",
        "corpus/sofle.keymap",
        "synthetic/defines.keymap",
    ] {
        let original = read_keymap(path);
        let mut file =
            KeymapFile::parse(&original).unwrap_or_else(|error| panic!("{path}: {error}"));
        let mut history = EditHistory::new();
        let (layer, index, next) = first_edit(&file, path);
        edit(&mut file, &mut history, layer, index, &next);
        assert_ne!(file.source(), original, "{path} did not change");
        assert_eq!(history.undo(&mut file).unwrap(), HistoryStep::Restored);
        assert_eq!(file.source(), original, "{path} undo");
        assert_eq!(history.redo(&mut file).unwrap(), HistoryStep::Restored);
        assert_eq!(
            file.binding(layer, index),
            Some(next.as_str()),
            "{path} redo"
        );
        assert_eq!(history.undo(&mut file).unwrap(), HistoryStep::Restored);
        assert_eq!(file.source(), original, "{path} second undo");
    }
}

fn first_edit(file: &KeymapFile, path: &str) -> (usize, usize, String) {
    for layer in 0..file.layers().len() {
        for index in 0..file.layers()[layer].len() {
            let Some(current) = file.binding(layer, index) else {
                continue;
            };
            let next = if current == "&kp Q" { "&kp W" } else { "&kp Q" };
            return (layer, index, next.to_owned());
        }
    }
    panic!("{path} has no binding to edit");
}

fn binding_text(index: usize) -> String {
    ["&kp Q", "&kp W", "&none", "&trans", "&mo 1", "  &kp Q  "][index].to_owned()
}

#[derive(Clone, Debug)]
enum Op {
    Edit { index: usize, text: String },
    Reject,
    Undo,
    Redo,
}

fn op_strategy() -> impl Strategy<Value = Op> {
    prop_oneof![
        5 => (0usize..4, 0usize..6).prop_map(|(index, text)| Op::Edit {
            index,
            text: binding_text(text),
        }),
        1 => Just(Op::Reject),
        2 => Just(Op::Undo),
        1 => Just(Op::Redo),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    #[test]
    fn random_edits_undo_back_to_the_original_bytes(ops in prop::collection::vec(op_strategy(), 1..32)) {
        let mut file = KeymapFile::parse(SAMPLE).unwrap();
        let mut history = EditHistory::new();
        let mut versions = vec![file.source().to_owned()];
        let mut cursor = 0usize;
        for op in ops {
            match op {
                Op::Edit { index, text } => {
                    let before = file.source().to_owned();
                    if file.replace_binding(0, index, &text).is_ok() {
                        history.record(&before, file.source());
                        if file.source() != before {
                            versions.truncate(cursor + 1);
                            versions.push(file.source().to_owned());
                            cursor = versions.len() - 1;
                        }
                    } else {
                        prop_assert_eq!(file.source(), before);
                    }
                }
                Op::Reject => {
                    let before = file.source().to_owned();
                    prop_assert!(file.replace_binding(0, 0, "&kp Q; &kp Z").is_err());
                    history.record(&before, file.source());
                    prop_assert_eq!(file.source(), before);
                }
                Op::Undo => {
                    let step = history.undo(&mut file).unwrap();
                    if cursor == 0 {
                        prop_assert_eq!(step, HistoryStep::End);
                    } else {
                        cursor -= 1;
                        prop_assert_eq!(step, HistoryStep::Restored);
                    }
                    prop_assert_eq!(file.source(), versions[cursor].as_str());
                }
                Op::Redo => {
                    let step = history.redo(&mut file).unwrap();
                    if cursor + 1 >= versions.len() {
                        prop_assert_eq!(step, HistoryStep::End);
                    } else {
                        cursor += 1;
                        prop_assert_eq!(step, HistoryStep::Restored);
                    }
                    prop_assert_eq!(file.source(), versions[cursor].as_str());
                }
            }
            prop_assert!(file.source().contains("/* keep me */"));
            prop_assert!(file.source().contains("#define LAYER_TAP 2"));
            prop_assert!(file.source().contains("#include <dt-bindings/zmk/keys.h>"));
        }
        while history.undo(&mut file).unwrap() == HistoryStep::Restored {}
        prop_assert_eq!(file.source(), versions[0].as_str());
        prop_assert_eq!(history.undo(&mut file).unwrap(), HistoryStep::End);
    }
}
