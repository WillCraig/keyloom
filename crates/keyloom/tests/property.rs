mod common;

use keyloom_keymap::{EditError, KeymapFile};
use proptest::prelude::*;
use proptest::string::string_regex;
use proptest::test_runner::TestCaseError;
use serde_json::{Value, json};

fn binding_strategy() -> impl Strategy<Value = String> {
    prop_oneof![
        Just("&kp Q".to_owned()),
        Just("&none".to_owned()),
        Just("&trans".to_owned()),
        Just("&kp N1".to_owned()),
        Just("&mo 2".to_owned()),
        Just("&kp Q;".to_owned()),
        Just(String::new()),
        Just("  &kp W  ".to_owned()),
        string_regex("[A-Za-z0-9_ &]{1,16}").expect("binding regex"),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn set_diff_and_validate_follow_the_parser_on_adv360(
        which in 0usize..2,
        layer_pick in 0usize..16,
        key_pick in 0usize..80,
        binding in binding_strategy(),
        dry_run in proptest::bool::ANY,
    ) {
        let name = if which == 0 {
            "adv360/stock.keymap"
        } else {
            "adv360/mouse.keymap"
        };
        check_edit(name, layer_pick, key_pick, &binding, dry_run)?;
    }

    #[test]
    fn validate_rejects_a_bindings_less_layer(
        broken_name in string_regex("[A-Za-z][A-Za-z0-9_]{0,15}").expect("name regex"),
    ) {
        let scratch = common::Scratch::new("validate-no-bindings");
        let source = std::fs::read_to_string(common::fixture("synthetic/missing-bindings.keymap"))
            .expect("fixture");
        let source = source.replace("Broken", &broken_name);
        let path = scratch.dir.join("board.keymap");
        std::fs::write(&path, &source).expect("keymap");
        let (code, stdout, _) = common::run(&["validate", common::utf8(&path), "--json"]);
        prop_assert_eq!(code, 1, "{}", stdout);
        prop_assert!(
            stdout.contains(&format!("{broken_name} has no bindings")),
            "{}",
            stdout
        );
        prop_assert!(!stdout.contains("Spare has no bindings"), "{}", stdout);
    }

    #[test]
    fn validate_accepts_or_rejects_arbitrary_text_without_panic(
        text in "\\PC{0,240}",
    ) {
        let scratch = common::Scratch::new("fuzz-validate");
        let path = scratch.dir.join("noise.keymap");
        std::fs::write(&path, &text).expect("noise");
        let (code, stdout, _) = common::run(&["validate", common::utf8(&path), "--json"]);
        prop_assert!(
            matches!(code, 0 | 1),
            "validate exited {}\n{}",
            code,
            stdout
        );
        let value: Value = serde_json::from_str(&stdout).expect("json");
        prop_assert_eq!(value["ok"].as_bool(), Some(code == 0));
    }
}

fn check_edit(
    name: &str,
    layer_pick: usize,
    key_pick: usize,
    binding: &str,
    dry_run: bool,
) -> Result<(), TestCaseError> {
    let (scratch, path, original) = common::copy_adv360("prop-edit", name);
    let text = String::from_utf8(original.clone()).expect("utf8 keymap");
    let mut model = KeymapFile::parse(&text).expect("fixture parses");
    let layer = layer_pick % model.layers().len();
    let len = model.layers()[layer].len();
    let index = if len == 0 { 0 } else { key_pick % len };
    let library = if len == 0 {
        Err(EditError::OutOfRange)
    } else {
        model.replace_binding(layer, index, binding)
    };

    let layer_s = layer.to_string();
    let key_s = index.to_string();
    let path_str = common::utf8(&path).to_owned();
    let mut args = vec![
        "set",
        path_str.as_str(),
        "--layer",
        layer_s.as_str(),
        "--key",
        key_s.as_str(),
        "--binding",
        binding,
        "--json",
    ];
    if dry_run {
        args.push("--dry-run");
    }
    let (code, stdout, stderr) = common::run(&args);
    let disk = std::fs::read(&path).expect("read back");

    match library {
        Ok(()) => {
            prop_assert_eq!(code, 0, "stderr={}\nstdout={}", stderr, stdout);
            let value: Value = serde_json::from_str(&stdout).expect("set json");
            prop_assert_eq!(value["command"].as_str(), Some("set"));
            prop_assert_eq!(value["dry_run"].as_bool(), Some(dry_run));
            if dry_run {
                prop_assert_eq!(value["wrote"].as_bool(), Some(false));
                prop_assert_eq!(disk, original);
            } else {
                prop_assert_eq!(disk.as_slice(), model.source().as_bytes());
                prop_assert_eq!(value["wrote"].as_bool(), Some(disk != original));
            }
        }
        Err(error) => {
            prop_assert_eq!(code, 1, "library {}, stdout={}", error, stdout);
            prop_assert_eq!(disk, original);
        }
    }

    let current = std::fs::read_to_string(&path).expect("current");
    let parsed = KeymapFile::parse(&current).expect("on-disk keymap still parses");
    let matched = layers_json(&parsed);
    std::fs::write(scratch.dir.join("keymap.json"), &matched).expect("json");
    let (diff_code, diff_out, diff_err) = common::run(&["diff", &path_str, "--json"]);
    prop_assert_eq!(diff_code, 0, "{}\n{}", diff_err, diff_out);
    let diff: Value = serde_json::from_str(&diff_out).expect("diff json");
    prop_assert_eq!(diff["differences"].as_array().map(Vec::len), Some(0));
    let (ok_code, ok_out, _) = common::run(&["validate", &path_str, "--json"]);
    prop_assert_eq!(ok_code, 0, "{}", ok_out);

    if let Some(broken) = mismatch_json(&parsed) {
        let before = std::fs::read(&path).expect("before mismatch");
        std::fs::write(scratch.dir.join("keymap.json"), broken).expect("broken json");
        let (diff_code, diff_out, _) = common::run(&["diff", &path_str, "--json"]);
        prop_assert_eq!(diff_code, 0);
        let diff: Value = serde_json::from_str(&diff_out).expect("diff json");
        let rows = diff["differences"].as_array().map_or(0, Vec::len);
        prop_assert!(rows > 0, "{}", diff_out);
        let (bad_code, bad_out, bad_err) = common::run(&["validate", &path_str, "--json"]);
        prop_assert_eq!(bad_code, 1, "{}\n{}", bad_err, bad_out);
        prop_assert!(bad_out.contains("does not match"), "{}", bad_out);
        prop_assert_eq!(std::fs::read(&path).expect("untouched"), before);
    }
    Ok(())
}

fn layers_json(file: &KeymapFile) -> String {
    let layers: Vec<Vec<&str>> = file
        .layers()
        .iter()
        .enumerate()
        .map(|(layer, item)| {
            (0..item.len())
                .map(|key| file.binding(layer, key).unwrap_or(""))
                .collect()
        })
        .collect();
    serde_json::to_string(&json!({"layers": layers})).expect("json")
}

fn mismatch_json(file: &KeymapFile) -> Option<String> {
    let mut layers: Vec<Vec<String>> = file
        .layers()
        .iter()
        .enumerate()
        .map(|(layer, item)| {
            (0..item.len())
                .map(|key| file.binding(layer, key).unwrap_or("").to_owned())
                .collect()
        })
        .collect();
    let first = layers.iter_mut().find_map(|row| row.first_mut())?;
    first.push_str("_X");
    Some(serde_json::to_string(&json!({"layers": layers})).expect("json"))
}
