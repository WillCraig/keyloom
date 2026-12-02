//! Generate Adv360 `.keymap` fixtures and Keyloom-edited scenarios plus a
//! JSON manifest describing the exact devicetree diff expected against stock.
//!
//! Usage:
//!   cargo run -p keyloom-keymap --example firmware_scenarios -- [output-dir]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use keyloom_keymap::{BlankBinding, KeymapFile, ModifierSet, ModifierStyle, PhysicalLayout};
use serde::Serialize;

#[derive(Debug, Serialize)]
struct Manifest {
    baseline: String,
    expected_keys_per_layer: usize,
    scenarios: Vec<ScenarioEntry>,
}

#[derive(Debug, Serialize)]
struct ScenarioEntry {
    id: String,
    description: String,
    keymap_file: String,
    upload_uf2: bool,
    allowed_added_behavior_nodes: Vec<String>,
    allowed_added_kconfig: Vec<String>,
    layer_changes: Vec<LayerChange>,
}

#[derive(Debug, Serialize)]
struct LayerChange {
    layer_index: usize,
    layer_name: String,
    display_name_changed: bool,
    expected_display_name: Option<String>,
    status_changed: bool,
    expected_reserved: bool,
    binding_changes: Vec<BindingChange>,
    filled_layer_bindings: Vec<FilledBinding>,
}

#[derive(Debug, Serialize)]
struct BindingChange {
    index: usize,
    before: String,
    after: String,
    expected_behavior: String,
}

#[derive(Debug, Serialize)]
struct FilledBinding {
    index: usize,
    after: String,
    expected_behavior: String,
}

struct GeneratedScenario {
    id: &'static str,
    description: &'static str,
    upload_uf2: bool,
    keymap: KeymapFile,
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root two levels above keyloom-keymap")
        .to_path_buf()
}

fn behavior_token(binding: &str) -> String {
    binding
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_owned()
}

/// Built-in ZMK behaviors defined with `/omit-if-no-ref/` in `zmk/app/dts/behaviors/*.dtsi`.
/// Referencing one for the first time on a non-Studio build causes Zephyr to emit its
/// `/behaviors/<name>` node and enable its `CONFIG_DT_HAS_ZMK_BEHAVIOR_*_ENABLED=y` symbol.
fn implied_behavior_additions(token: &str) -> Option<(&'static str, &'static str)> {
    match token {
        "&to" => Some((
            "/behaviors/to_layer",
            "CONFIG_DT_HAS_ZMK_BEHAVIOR_TO_LAYER_ENABLED=y",
        )),
        "&mt" => Some((
            "/behaviors/mod_tap",
            "CONFIG_DT_HAS_ZMK_BEHAVIOR_HOLD_TAP_ENABLED=y",
        )),
        "&lt" => Some((
            "/behaviors/layer_tap",
            "CONFIG_DT_HAS_ZMK_BEHAVIOR_HOLD_TAP_ENABLED=y",
        )),
        "&sk" => Some((
            "/behaviors/sticky_key",
            "CONFIG_DT_HAS_ZMK_BEHAVIOR_STICKY_KEY_ENABLED=y",
        )),
        "&sl" => Some((
            "/behaviors/sticky_layer",
            "CONFIG_DT_HAS_ZMK_BEHAVIOR_STICKY_KEY_ENABLED=y",
        )),
        "&kt" => Some((
            "/behaviors/key_toggle",
            "CONFIG_DT_HAS_ZMK_BEHAVIOR_KEY_TOGGLE_ENABLED=y",
        )),
        "&caps_word" => Some((
            "/behaviors/caps_word",
            "CONFIG_DT_HAS_ZMK_BEHAVIOR_CAPS_WORD_ENABLED=y",
        )),
        "&key_repeat" => Some((
            "/behaviors/key_repeat",
            "CONFIG_DT_HAS_ZMK_BEHAVIOR_KEY_REPEAT_ENABLED=y",
        )),
        "&gresc" => Some((
            "/behaviors/grave_escape",
            "CONFIG_DT_HAS_ZMK_BEHAVIOR_GRAVE_ESCAPE_ENABLED=y",
        )),
        _ => None,
    }
}

fn referenced_behaviors(keymap: &KeymapFile) -> BTreeSet<String> {
    let mut tokens = BTreeSet::new();
    for (layer_index, layer) in keymap.layers().iter().enumerate() {
        for index in 0..layer.len() {
            if let Some(binding) = keymap.binding(layer_index, index) {
                let token = behavior_token(binding);
                if !token.is_empty() {
                    tokens.insert(token);
                }
            }
        }
    }
    tokens
}

fn derive_implied_additions(
    baseline: &KeymapFile,
    candidate: &KeymapFile,
) -> (Vec<String>, Vec<String>) {
    let base_tokens = referenced_behaviors(baseline);
    let cand_tokens = referenced_behaviors(candidate);
    let mut nodes = BTreeSet::new();
    let mut kconfigs = BTreeSet::new();
    for token in cand_tokens.difference(&base_tokens) {
        if let Some((node, kconfig)) = implied_behavior_additions(token) {
            nodes.insert(node.to_owned());
            kconfigs.insert(kconfig.to_owned());
        }
    }
    (nodes.into_iter().collect(), kconfigs.into_iter().collect())
}

fn make_binding_set(stock: &KeymapFile) -> KeymapFile {
    let mut keymap = stock.clone();
    keymap
        .replace_binding(0, 15, "&kp J")
        .expect("replace Base Q with J");
    keymap
        .apply_modifier(0, 16, ModifierSet::only(0), ModifierStyle::Tap)
        .expect("wrap Base W with Left Shift");
    keymap
}

fn make_layer_ops(stock: &KeymapFile) -> KeymapFile {
    let mut keymap = stock.clone();
    keymap
        .fill_layer(4, 0)
        .expect("fill reserved layer extra1 from Base");
    keymap
        .rename_layer(4, "Nav")
        .expect("rename layer 4 to Nav");
    let _clear_notice = keymap
        .clear_layer(4, BlankBinding::Trans)
        .expect("clear layer 4 to &trans");
    keymap
        .replace_binding(4, 15, "&kp K")
        .expect("bind layer 4 pos 15 to K");
    keymap
        .replace_binding(4, 16, "&to 0")
        .expect("bind layer 4 pos 16 back to layer 0");
    keymap
        .replace_binding(0, 6, "&mo 4")
        .expect("bind Base pos 6 to hold layer 4");
    keymap
}

fn make_hold_tap(stock: &KeymapFile) -> KeymapFile {
    let mut keymap = stock.clone();
    keymap
        .apply_modifier(0, 29, ModifierSet::only(0), ModifierStyle::HoldTap)
        .expect("apply hold-tap Left Shift on Base A");
    keymap
        .replace_binding(0, 30, "&hm LCTRL S")
        .expect("bind Base S to homerow mod LCTRL");
    keymap
}

fn make_macros(stock: &KeymapFile) -> KeymapFile {
    let mut keymap = stock.clone();
    keymap
        .replace_binding(0, 20, "&macro_quotes")
        .expect("bind Base pos 20 to macro_quotes");
    keymap
        .replace_binding(0, 34, "&Win_Copy")
        .expect("bind Base pos 34 to Win_Copy");
    keymap
        .replace_binding(0, 39, "&Double_Click")
        .expect("bind Base pos 39 to Double_Click");
    keymap
}

fn make_mouse_edit(stock: &KeymapFile) -> KeymapFile {
    let mut keymap = stock.clone();
    keymap
        .replace_bindings(
            2,
            &[
                (24, "&mmv MOVE_UP"),
                (41, "&mmv MOVE_LEFT"),
                (42, "&mmv MOVE_DOWN"),
                (43, "&mmv MOVE_RIGHT"),
                (69, "&mkp RCLK"),
                (70, "&mkp LCLK"),
                (71, "&msc MOVE_Y(64)"),
                (72, "&msc MOVE_Y(-64)"),
            ],
        )
        .expect("splice mouse bindings onto Fn layer");
    keymap
}

fn build_scenarios(root: &Path) -> (usize, Vec<GeneratedScenario>) {
    let stock_text =
        fs::read_to_string(root.join("fixtures/adv360/stock.keymap")).expect("read stock.keymap");
    let mouse_text =
        fs::read_to_string(root.join("fixtures/adv360/mouse.keymap")).expect("read mouse.keymap");
    let info_text =
        fs::read_to_string(root.join("fixtures/adv360/info.json")).expect("read info.json");

    let expected_keys = PhysicalLayout::parse(&info_text)
        .expect("parse adv360 info.json")
        .len();
    let stock = KeymapFile::parse(&stock_text).expect("parse stock.keymap");
    let mouse = KeymapFile::parse(&mouse_text).expect("parse mouse.keymap");

    let scenarios = vec![
        GeneratedScenario {
            id: "edit-binding-set",
            description: "Keyloom replace_binding and tap-modifier splice on Base",
            upload_uf2: false,
            keymap: make_binding_set(&stock),
        },
        GeneratedScenario {
            id: "edit-layer-ops",
            description: "Keyloom fill_layer, rename_layer, clear_layer, and layer navigation",
            upload_uf2: false,
            keymap: make_layer_ops(&stock),
        },
        GeneratedScenario {
            id: "edit-hold-tap",
            description: "Keyloom HoldTap modifier (&mt) and Adv360 home-row mod (&hm)",
            upload_uf2: false,
            keymap: make_hold_tap(&stock),
        },
        GeneratedScenario {
            id: "edit-macros",
            description: "Keyloom macro bindings (&macro_quotes, &Win_Copy, &Double_Click)",
            upload_uf2: false,
            keymap: make_macros(&stock),
        },
        GeneratedScenario {
            id: "edit-mouse",
            description: "Keyloom mouse movement, click, and scroll bindings on Fn",
            upload_uf2: false,
            keymap: make_mouse_edit(&stock),
        },
    ];

    let mut all = Vec::with_capacity(scenarios.len() + 2);
    all.push(GeneratedScenario {
        id: "stock",
        description: "Unedited stock Adv360 fixture (baseline)",
        upload_uf2: true,
        keymap: stock,
    });
    all.push(GeneratedScenario {
        id: "mouse",
        description: "Adv360 mouse fixture (fixtures/adv360/mouse.keymap)",
        upload_uf2: true,
        keymap: mouse,
    });
    all.extend(scenarios);

    for scenario in &all {
        assert!(
            scenario.keymap.matches_layout_len(expected_keys),
            "scenario {} does not match layout length {expected_keys}",
            scenario.id
        );
        let reparsed = KeymapFile::parse(scenario.keymap.source())
            .unwrap_or_else(|err| panic!("scenario {} failed reparse: {err}", scenario.id));
        assert_eq!(reparsed.source(), scenario.keymap.source());
    }

    (expected_keys, all)
}

fn diff_against_baseline(baseline: &KeymapFile, candidate: &KeymapFile) -> Vec<LayerChange> {
    assert_eq!(
        baseline.layers().len(),
        candidate.layers().len(),
        "layer count must not change"
    );
    let mut changes = Vec::new();
    for (layer_index, (base_layer, cand_layer)) in baseline
        .layers()
        .iter()
        .zip(candidate.layers().iter())
        .enumerate()
    {
        assert_eq!(
            base_layer.name(),
            cand_layer.name(),
            "layer node name at index {layer_index} must not change"
        );
        let display_name_changed = base_layer.display_name() != cand_layer.display_name();
        let status_changed = base_layer.is_reserved() != cand_layer.is_reserved();

        let mut binding_changes = Vec::new();
        let mut filled_layer_bindings = Vec::new();

        if base_layer.is_empty() && !cand_layer.is_empty() {
            for index in 0..cand_layer.len() {
                let after = candidate
                    .binding(layer_index, index)
                    .expect("filled binding")
                    .to_owned();
                let expected_behavior = behavior_token(&after);
                filled_layer_bindings.push(FilledBinding {
                    index,
                    after,
                    expected_behavior,
                });
            }
        } else {
            assert_eq!(
                base_layer.len(),
                cand_layer.len(),
                "binding count changed on layer {}",
                base_layer.name()
            );
            for index in 0..base_layer.len() {
                let before = baseline
                    .binding(layer_index, index)
                    .expect("baseline binding");
                let after = candidate
                    .binding(layer_index, index)
                    .expect("candidate binding");
                if before != after {
                    binding_changes.push(BindingChange {
                        index,
                        before: before.to_owned(),
                        after: after.to_owned(),
                        expected_behavior: behavior_token(after),
                    });
                }
            }
        }

        if display_name_changed
            || status_changed
            || !binding_changes.is_empty()
            || !filled_layer_bindings.is_empty()
        {
            changes.push(LayerChange {
                layer_index,
                layer_name: cand_layer.name().to_owned(),
                display_name_changed,
                expected_display_name: cand_layer.display_name().map(str::to_owned),
                status_changed,
                expected_reserved: cand_layer.is_reserved(),
                binding_changes,
                filled_layer_bindings,
            });
        }
    }
    changes
}

fn generate_to(out_dir: &Path) -> Manifest {
    let root = repo_root();
    let (expected_keys_per_layer, scenarios) = build_scenarios(&root);
    fs::create_dir_all(out_dir).expect("create scenario output dir");

    let baseline = &scenarios[0].keymap;
    let mut entries = Vec::with_capacity(scenarios.len());

    for scenario in &scenarios {
        let filename = format!("{}.keymap", scenario.id);
        let dest = out_dir.join(&filename);
        scenario
            .keymap
            .write(&dest)
            .unwrap_or_else(|err| panic!("write {}: {err}", dest.display()));

        let (allowed_added_behavior_nodes, allowed_added_kconfig) =
            derive_implied_additions(baseline, &scenario.keymap);
        let layer_changes = diff_against_baseline(baseline, &scenario.keymap);
        entries.push(ScenarioEntry {
            id: scenario.id.to_owned(),
            description: scenario.description.to_owned(),
            keymap_file: filename,
            upload_uf2: scenario.upload_uf2,
            allowed_added_behavior_nodes,
            allowed_added_kconfig,
            layer_changes,
        });
    }

    let manifest = Manifest {
        baseline: "stock".to_owned(),
        expected_keys_per_layer,
        scenarios: entries,
    };
    let manifest_json =
        serde_json::to_string_pretty(&manifest).expect("serialize scenario manifest");
    fs::write(out_dir.join("manifest.json"), format!("{manifest_json}\n"))
        .expect("write manifest.json");
    manifest
}

fn main() {
    let out_dir = std::env::args().nth(1).map_or_else(
        || repo_root().join("target/firmware-scenarios"),
        PathBuf::from,
    );
    let manifest = generate_to(&out_dir);
    println!(
        "generated {} firmware scenarios in {}",
        manifest.scenarios.len(),
        out_dir.display()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_all_adv360_firmware_scenarios_with_exact_diffs() {
        let out_dir = std::env::temp_dir().join(format!(
            "keyloom-firmware-scenarios-test-{}",
            std::process::id()
        ));
        let manifest = generate_to(&out_dir);
        assert_eq!(manifest.baseline, "stock");
        assert_eq!(manifest.expected_keys_per_layer, 76);

        let ids: Vec<&str> = manifest.scenarios.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "stock",
                "mouse",
                "edit-binding-set",
                "edit-layer-ops",
                "edit-hold-tap",
                "edit-macros",
                "edit-mouse",
            ]
        );

        let by_id = |id: &str| {
            manifest
                .scenarios
                .iter()
                .find(|s| s.id == id)
                .unwrap_or_else(|| panic!("missing scenario {id}"))
        };

        assert!(by_id("stock").layer_changes.is_empty());
        assert_eq!(by_id("mouse").layer_changes.len(), 1);
        assert_eq!(by_id("mouse").layer_changes[0].layer_name, "fn");
        assert_eq!(by_id("mouse").layer_changes[0].binding_changes.len(), 13);

        let binding_set = by_id("edit-binding-set");
        assert_eq!(binding_set.layer_changes.len(), 1);
        assert_eq!(binding_set.layer_changes[0].binding_changes.len(), 2);

        let layer_ops = by_id("edit-layer-ops");
        assert_eq!(layer_ops.layer_changes.len(), 2);
        assert_eq!(layer_ops.layer_changes[0].layer_name, "default_layer");
        assert_eq!(layer_ops.layer_changes[0].binding_changes.len(), 1);
        assert_eq!(layer_ops.layer_changes[1].layer_name, "extra1");
        assert!(layer_ops.layer_changes[1].display_name_changed);
        assert_eq!(
            layer_ops.layer_changes[1].expected_display_name.as_deref(),
            Some("Nav")
        );
        assert!(layer_ops.layer_changes[1].status_changed);
        assert!(!layer_ops.layer_changes[1].expected_reserved);
        assert_eq!(layer_ops.layer_changes[1].filled_layer_bindings.len(), 76);
        assert_eq!(
            layer_ops.allowed_added_behavior_nodes,
            ["/behaviors/to_layer"]
        );
        assert_eq!(
            layer_ops.allowed_added_kconfig,
            ["CONFIG_DT_HAS_ZMK_BEHAVIOR_TO_LAYER_ENABLED=y"]
        );

        let hold_tap = by_id("edit-hold-tap");
        assert_eq!(hold_tap.layer_changes.len(), 1);
        assert_eq!(hold_tap.layer_changes[0].binding_changes.len(), 2);
        assert_eq!(
            hold_tap.allowed_added_behavior_nodes,
            ["/behaviors/mod_tap"]
        );
        assert_eq!(
            hold_tap.allowed_added_kconfig,
            ["CONFIG_DT_HAS_ZMK_BEHAVIOR_HOLD_TAP_ENABLED=y"]
        );

        let macros = by_id("edit-macros");
        assert_eq!(macros.layer_changes.len(), 1);
        assert_eq!(macros.layer_changes[0].binding_changes.len(), 3);
        assert!(macros.allowed_added_behavior_nodes.is_empty());
        assert!(macros.allowed_added_kconfig.is_empty());

        let mouse_edit = by_id("edit-mouse");
        assert_eq!(mouse_edit.layer_changes.len(), 1);
        assert_eq!(mouse_edit.layer_changes[0].binding_changes.len(), 8);
        assert!(mouse_edit.allowed_added_behavior_nodes.is_empty());
        assert!(mouse_edit.allowed_added_kconfig.is_empty());

        let _ = fs::remove_dir_all(&out_dir);
    }
}
