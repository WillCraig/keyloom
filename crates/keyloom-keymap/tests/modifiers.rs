use std::fs;
use std::path::PathBuf;

use keyloom_keymap::{
    EditError, EditHistory, HistoryStep, KeymapFile, ModifierOutcome, ModifierSet, ModifierStyle,
};

fn read_keymap(path: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(path);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}

const SOURCE: &str = r#"
#include <dt-bindings/zmk/keys.h>
/* neighbor */
/ {
    keymap {
        compatible = "zmk,keymap";
        default_layer {
            bindings = <
                &kp Q &kp W
            >;
        };
    };
};
"#;

fn apply(
    file: &mut KeymapFile,
    index: usize,
    mods: ModifierSet,
    style: ModifierStyle,
) -> Result<ModifierOutcome, EditError> {
    file.apply_modifier(0, index, mods, style)
}

#[test]
fn shift_tap_on_q_undoes_and_keeps_the_include() {
    let original = SOURCE;
    let mut file = KeymapFile::parse(original).unwrap();
    let mut history = EditHistory::new();
    let before = file.source().to_owned();
    let outcome = apply(&mut file, 0, ModifierSet::only(0), ModifierStyle::Tap).unwrap();
    assert_eq!(outcome, ModifierOutcome::Wrote(None));
    history.record(&before, file.source());
    assert_eq!(file.binding(0, 0), Some("&kp LS(Q)"));
    assert_eq!(file.binding(0, 1), Some("&kp W"));
    assert!(file.source().contains("#include <dt-bindings/zmk/keys.h>"));
    assert!(file.source().contains("/* neighbor */"));
    assert_eq!(history.undo_available(), 1);
    assert_eq!(history.undo(&mut file).unwrap(), HistoryStep::Restored);
    assert_eq!(file.source(), original);
}

#[test]
fn sticky_and_hold_write_one_modifier_and_a_second_stays_on_tap() {
    let mut file = KeymapFile::parse(SOURCE).unwrap();
    let shift = ModifierSet::only(0);
    assert_eq!(
        apply(&mut file, 0, shift, ModifierStyle::Sticky).unwrap(),
        ModifierOutcome::Wrote(None)
    );
    assert_eq!(file.binding(0, 0), Some("&sk LSHFT"));

    let mut file = KeymapFile::parse(SOURCE).unwrap();
    assert_eq!(
        apply(&mut file, 0, shift, ModifierStyle::HoldTap).unwrap(),
        ModifierOutcome::Wrote(None)
    );
    assert_eq!(file.binding(0, 0), Some("&mt LSHFT Q"));

    let mut file = KeymapFile::parse(SOURCE).unwrap();
    let shift_ctrl = ModifierSet::with(&[0, 1]);
    let outcome = apply(&mut file, 0, shift_ctrl, ModifierStyle::Sticky).unwrap();
    assert_eq!(
        outcome,
        ModifierOutcome::Wrote(Some("Sticky is one modifier."))
    );
    assert_eq!(file.binding(0, 0), Some("&kp LS(LC(Q))"));

    let mut file = KeymapFile::parse(SOURCE).unwrap();
    let outcome = apply(&mut file, 0, shift_ctrl, ModifierStyle::HoldTap).unwrap();
    assert_eq!(
        outcome,
        ModifierOutcome::Wrote(Some("Hold-then-tap is one modifier."))
    );
    assert_eq!(file.binding(0, 0), Some("&kp LS(LC(Q))"));
    assert_eq!(file.binding(0, 1), Some("&kp W"));
    assert!(file.source().contains("/* neighbor */"));
}

#[test]
fn modifier_order_is_outermost_from_shift_through_gui() {
    let mut file = KeymapFile::parse(SOURCE).unwrap();
    let all = ModifierSet::with(&[0, 1, 2, 3, 4, 5, 6, 7]);
    apply(&mut file, 0, all, ModifierStyle::Tap).unwrap();
    assert_eq!(
        file.binding(0, 0),
        Some("&kp LS(LC(LA(LG(RS(RC(RA(RG(Q))))))))")
    );

    let mut file = KeymapFile::parse(SOURCE).unwrap();
    apply(&mut file, 0, ModifierSet::only(7), ModifierStyle::Sticky).unwrap();
    assert_eq!(file.binding(0, 0), Some("&sk RGUI"));

    let mut file = KeymapFile::parse(SOURCE).unwrap();
    apply(&mut file, 0, ModifierSet::with(&[4, 5]), ModifierStyle::Tap).unwrap();
    assert_eq!(file.binding(0, 0), Some("&kp RS(RC(Q))"));
}

#[test]
fn a_non_plain_kp_stays_until_a_style_can_read_its_key() {
    let mut file = KeymapFile::parse(SOURCE).unwrap();
    file.replace_binding(0, 0, "&kp LS(Q)").unwrap();
    let wrapped = file.source().to_owned();
    assert_eq!(
        apply(&mut file, 0, ModifierSet::only(1), ModifierStyle::Tap).unwrap(),
        ModifierOutcome::Wrote(None)
    );
    assert_eq!(file.binding(0, 0), Some("&kp LC(Q)"));

    let mut file = KeymapFile::parse(&wrapped).unwrap();
    assert_eq!(
        apply(&mut file, 0, ModifierSet::default(), ModifierStyle::Tap).unwrap(),
        ModifierOutcome::Kept("Pick a modifier.")
    );
    assert_eq!(file.source(), wrapped);

    let mut opaque = KeymapFile::parse(SOURCE).unwrap();
    opaque.replace_binding(0, 0, "&kp FOO(Q)").unwrap();
    let before = opaque.source().to_owned();
    assert_eq!(
        apply(&mut opaque, 0, ModifierSet::only(0), ModifierStyle::Tap).unwrap(),
        ModifierOutcome::Kept("The raw field is the editor for that binding.")
    );
    assert_eq!(opaque.source(), before);

    let mut other = KeymapFile::parse(SOURCE).unwrap();
    other.replace_binding(0, 0, "&mo 2").unwrap();
    let before = other.source().to_owned();
    assert_eq!(
        apply(&mut other, 0, ModifierSet::only(0), ModifierStyle::HoldTap).unwrap(),
        ModifierOutcome::Kept("The raw field is the editor for that binding.")
    );
    assert_eq!(other.source(), before);
}

#[test]
fn a_comment_inside_a_kp_binding_still_supplies_its_key() {
    let commented = SOURCE.replace("&kp Q", "&kp /*c*/ Q");
    let mut file = KeymapFile::parse(&commented).unwrap();
    assert_eq!(file.binding(0, 0), Some("&kp /*c*/ Q"));
    assert_eq!(
        apply(&mut file, 0, ModifierSet::only(0), ModifierStyle::Tap).unwrap(),
        ModifierOutcome::Wrote(None)
    );
    assert_eq!(file.binding(0, 0), Some("&kp LS(Q)"));
    assert_eq!(file.binding(0, 1), Some("&kp W"));
}

#[test]
fn a_missing_modifier_key_leaves_the_bytes() {
    let original = read_keymap("adv360/stock.keymap");
    let mut file = KeymapFile::parse(&original).unwrap();
    let index = (0..file.layers()[0].len())
        .find(|index| file.binding(0, *index) == Some("&kp Q"))
        .unwrap();
    assert_eq!(index, 15);
    let before = file.source().to_owned();
    assert_eq!(
        file.apply_modifier(0, index + 80, ModifierSet::only(0), ModifierStyle::Tap),
        Err(EditError::OutOfRange)
    );
    assert_eq!(file.source(), before);
    assert_eq!(
        file.apply_modifier(9, index, ModifierSet::only(0), ModifierStyle::Sticky),
        Err(EditError::OutOfRange)
    );
    assert_eq!(file.source(), before);

    file.apply_modifier(0, index, ModifierSet::only(0), ModifierStyle::Tap)
        .unwrap();
    assert_eq!(file.binding(0, index), Some("&kp LS(Q)"));
    assert!(file.source().contains("#include <behaviors.dtsi>"));
    assert!(file.source().contains("homerow_mods"));
    let edited = file.source().to_owned();
    file.apply_modifier(0, index, ModifierSet::only(0), ModifierStyle::Tap)
        .unwrap();
    assert_eq!(file.source(), edited);
}
