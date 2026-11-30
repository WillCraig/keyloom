use std::path::PathBuf;

use keyloom_keymap::KeymapFile;
use proptest::prelude::*;

fn fixture(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name);
    std::fs::read_to_string(path).unwrap_or_else(|error| panic!("read {name}: {error}"))
}

fn fixture_bytes(name: &str) -> Vec<u8> {
    fixture(name).into_bytes()
}

#[test]
fn truncated_stock_and_mouse_do_not_panic() {
    for name in ["adv360/stock.keymap", "adv360/mouse.keymap"] {
        let text = fixture(name);
        let mut end = 0;
        while end <= text.len() {
            let prefix = &text[..end];
            if let Ok(file) = KeymapFile::parse(prefix) {
                assert_eq!(file.source(), prefix, "{name} at {end}");
                let again = KeymapFile::parse(file.source()).expect("reparse");
                assert_eq!(again.source(), file.source());
            }
            end += 64;
        }
        let _ = KeymapFile::parse_bytes(&fixture_bytes(name));
    }
    let seed = include_str!("../../../fuzz/corpus/parse/seed");
    let file = KeymapFile::parse(seed).expect("fuzz seed");
    assert_eq!(file.binding(0, 0), Some("&kp A"));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn arbitrary_bytes_do_not_panic(bytes in proptest::collection::vec(any::<u8>(), 0..320)) {
        if let Ok(file) = KeymapFile::parse_bytes(&bytes) {
            let again = KeymapFile::parse(file.source()).expect("reparse");
            prop_assert_eq!(again.source(), file.source());
            prop_assert_eq!(again.layers().len(), file.layers().len());
        }
    }

    #[test]
    fn mutated_adv360_bytes_do_not_panic(
        which in 0usize..2,
        at in 0usize..8000,
        flip in any::<u8>(),
    ) {
        let name = if which == 0 {
            "adv360/stock.keymap"
        } else {
            "adv360/mouse.keymap"
        };
        let mut bytes = fixture_bytes(name);
        if !bytes.is_empty() {
            let index = at % bytes.len();
            bytes[index] ^= flip;
        }
        if let Ok(mut file) = KeymapFile::parse_bytes(&bytes) {
            let before = file.source().to_owned();
            let edited = file.replace_binding(0, 0, "&kp Q");
            let again = KeymapFile::parse(file.source()).expect("reparse");
            prop_assert_eq!(again.source(), file.source());
            if edited.is_err() {
                prop_assert_eq!(file.source(), before.as_str());
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn splicing_stock_or_mouse_changes_one_binding(
        which in 0usize..2,
        layer_pick in 0usize..16,
        key_pick in 0usize..80,
        binding in prop_oneof![
            Just("&kp Q".to_owned()),
            Just("&none".to_owned()),
            Just("&trans".to_owned()),
            Just("&kp N1".to_owned()),
            Just("&mo 2".to_owned()),
        ],
    ) {
        let name = if which == 0 {
            "adv360/stock.keymap"
        } else {
            "adv360/mouse.keymap"
        };
        let text = fixture(name);
        let original = KeymapFile::parse(&text).expect("fixture");
        let mut file = original.clone();
        let layer = layer_pick % file.layers().len();
        let len = file.layers()[layer].len();
        prop_assume!(len > 0);
        let index = key_pick % len;
        let old = file.binding(layer, index).expect("binding").to_owned();
        file.replace_binding(layer, index, &binding).expect("splice");
        let trimmed = binding.trim();
        prop_assert_eq!(file.binding(layer, index), Some(trimmed));
        for (layer_index, item) in file.layers().iter().enumerate() {
            for key in 0..item.len() {
                if (layer_index, key) == (layer, index) {
                    continue;
                }
                prop_assert_eq!(
                    file.binding(layer_index, key),
                    original.binding(layer_index, key)
                );
            }
        }
        if old == trimmed {
            prop_assert_eq!(file.source().len(), text.len());
        } else if trimmed.len() >= old.len() {
            prop_assert_eq!(file.source().len(), text.len() + (trimmed.len() - old.len()));
        } else {
            prop_assert_eq!(file.source().len() + (old.len() - trimmed.len()), text.len());
        }
        prop_assert!(file.source().contains("#include <behaviors.dtsi>"));
        let again = KeymapFile::parse(file.source()).expect("reparse");
        prop_assert_eq!(again.source(), file.source());
    }
}
