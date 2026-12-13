use keyloom_keymap::KeymapFile;
use proptest::prelude::*;

fn document(bindings: &[String], gap: &str) -> String {
    let body = bindings.join(gap);
    [
        "#define KEEP 1",
        "#include <dt-bindings/zmk/keys.h>",
        "/* stay */",
        "/ {",
        "    keymap {",
        "        compatible = \"zmk,keymap\";",
        "        default_layer {",
        "            bindings = < ",
        body.as_str(),
        " >;",
        "        };",
        "    };",
        "};",
        "",
    ]
    .join("\n")
}

proptest! {
    #[test]
    fn splice_round_trips_comments_inside_bindings(count in 1usize..12) {
        let bindings: Vec<String> = (0..count).map(|index| format!("&kp /*c*/ K{index:02}")).collect();
        let source = document(&bindings, " ");
        let mut file = KeymapFile::parse(&source).unwrap();
        prop_assert_eq!(file.layers()[0].len(), count);
        prop_assert_eq!(file.source(), source.as_str());
        for (index, binding) in bindings.iter().enumerate() {
            prop_assert_eq!(file.binding(0, index), Some(binding.as_str()));
        }
        let target = count / 2;
        file.replace_binding(0, target, "&kp Q").unwrap();
        prop_assert_eq!(file.layers()[0].len(), count);
        prop_assert_eq!(file.binding(0, target), Some("&kp Q"));
        for (index, binding) in bindings.iter().enumerate() {
            if index == target {
                continue;
            }
            prop_assert_eq!(file.binding(0, index), Some(binding.as_str()));
        }
        let again = KeymapFile::parse(file.source()).unwrap();
        prop_assert_eq!(again.source(), file.source());
        prop_assert_eq!(again.layers()[0].len(), count);
    }
}

proptest! {
    #[test]
    fn splice_round_trips_random_binding_lists(count in 1usize..12, gap in 1usize..6) {
        let bindings: Vec<String> = (0..count).map(|index| format!("&kp K{index:02}")).collect();
        let separator = format!("{comment}{spaces}", comment = " /* c */ ", spaces = " ".repeat(gap));
        let source = document(&bindings, &separator);
        let mut file = KeymapFile::parse(&source).unwrap();
        prop_assert_eq!(file.layers()[0].len(), count);
        prop_assert_eq!(file.source(), source.as_str());
        let target = count / 2;
        let old = bindings[target].clone();
        file.replace_binding(0, target, "&kp Q").unwrap();
        let after = file.source();
        prop_assert!(after.contains("#define KEEP 1"));
        prop_assert!(after.contains("/* stay */"));
        if count > 1 {
            prop_assert!(after.contains("/* c */"));
        }
        prop_assert!(!after.contains(old.as_str()));
        prop_assert_eq!(file.binding(0, target), Some("&kp Q"));
        for (index, binding) in bindings.iter().enumerate() {
            if index == target {
                continue;
            }
            prop_assert_eq!(file.binding(0, index), Some(binding.as_str()));
        }
        let new_len = "&kp Q".len();
        if new_len >= old.len() {
            prop_assert_eq!(after.len(), source.len() + (new_len - old.len()));
        } else {
            prop_assert_eq!(after.len() + (old.len() - new_len), source.len());
        }
    }
}
