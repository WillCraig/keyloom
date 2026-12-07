#!/usr/bin/env python3
"""Unit tests for script/firmware_diff.py."""

from __future__ import annotations

import copy
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import firmware_diff  # noqa: E402


BASELINE_DTS = """/dts-v1/;

/* node '/' defined in adv360.dtsi:1 */
/ {
\t#address-cells = < 0x1 >;
\t#size-cells = < 0x1 >;
\tmodel = "Adv360";
\tcompatible = "kinesis,adv360";

\tchosen {
\t\tzephyr,code-partition = &code_partition;
\t\tzmk,kscan = &kscan0;
\t};

\tsoc {
\t\tflash-controller@4001e000 {
\t\t\tflash0: flash@0 {
\t\t\t\tpartitions {
\t\t\t\t\tcode_partition: partition@26000 {
\t\t\t\t\t\treg = < 0x26000 0xc6000 >;
\t\t\t\t\t\tphandle = < 0x1 >;
\t\t\t\t\t};
\t\t\t\t};
\t\t\t};
\t\t};
\t};

\tkscan0: kscan {
\t\tcompatible = "zmk,kscan-gpio-matrix";
\t\twakeup-source;
\t\tphandle = < 0x2 >;
\t};

\tbehaviors {
\t\tkp: key_press {
\t\t\tcompatible = "zmk,behavior-key-press";
\t\t\t#binding-cells = < 0x1 >;
\t\t\tphandle = < 0x3 >;
\t\t};
\t\tmacro_quotes: macro_quotes {
\t\t\tcompatible = "zmk,behavior-macro";
\t\t\t#binding-cells = < 0x0 >;
\t\t\tbindings = < &kp 0x70034 >, < &kp 0x70034 >, < &kp 0x70050 >;
\t\t};
\t};

\tkeymap {
\t\tcompatible = "zmk,keymap";

\t\tdefault_layer {
\t\t\tdisplay-name = "Base";
\t\t\tbindings = < &kp 0x70014 &kp 0x7001a &kp 0x70008 &none >;
\t\t};

\t\textra1 {
\t\t\tdisplay-name = "Red";
\t\t\tstatus = "reserved";
\t\t};
\t};
};
"""

BASELINE_CFG = """
# comment line
CONFIG_BOARD_ADV360_LEFT=y
CONFIG_ZMK_POINTING=y
"""


class FirmwareDiffTests(unittest.TestCase):
    def test_identical_passes(self) -> None:
        scenario = {"id": "stock", "layer_changes": []}
        self.assertEqual(
            firmware_diff.compare_dts(BASELINE_DTS, BASELINE_DTS, scenario, 4, "stock"),
            [],
        )
        self.assertEqual(
            firmware_diff.compare_kconfig(BASELINE_CFG, BASELINE_CFG, scenario, "stock"),
            [],
        )

    def test_phandle_renumbering_and_comment_changes_are_ignored(self) -> None:
        candidate = BASELINE_DTS.replace(
            "/* node '/' defined in adv360.dtsi:1 */",
            "/* node '/' defined in adv360.dtsi:99 */",
        ).replace(
            "phandle = < 0x3 >;",
            "phandle = < 0x10 >;",
        ).replace(
            "bindings = < &kp 0x70034 >, < &kp 0x70034 >, < &kp 0x70050 >;",
            "bindings = < &kp 0x70034 >, < &kp 0x70034 >, < &kp 0x70050 >;\n\t\t\tphandle = < 0x11 >;",
        ).replace(
            "&none >;",
            "&macro_quotes >;",
        )
        scenario = {
            "id": "edit-macros",
            "layer_changes": [
                {
                    "layer_name": "default_layer",
                    "display_name_changed": False,
                    "status_changed": False,
                    "binding_changes": [
                        {
                            "index": 3,
                            "before": "&none",
                            "after": "&macro_quotes",
                            "expected_behavior": "&macro_quotes",
                        }
                    ],
                }
            ],
        }
        self.assertEqual(
            firmware_diff.compare_dts(BASELINE_DTS, candidate, scenario, 4, "macros"),
            [],
        )

    def test_detects_board_drift_outside_keymap(self) -> None:
        candidate = BASELINE_DTS.replace('model = "Adv360";', 'model = "Other";')
        scenario = {"id": "stock", "layer_changes": []}
        errors = firmware_diff.compare_dts(BASELINE_DTS, candidate, scenario, 4, "drift")
        self.assertTrue(any("drift outside /keymap" in e for e in errors), errors)

    def test_detects_unintended_binding_change(self) -> None:
        candidate = BASELINE_DTS.replace("&kp 0x7001a", "&kp 0x7000d")
        scenario = {"id": "stock", "layer_changes": []}
        errors = firmware_diff.compare_dts(BASELINE_DTS, candidate, scenario, 4, "shifted")
        self.assertTrue(any("unintended binding change" in e for e in errors), errors)

    def test_detects_missing_expected_binding_change(self) -> None:
        scenario = {
            "id": "edit-binding-set",
            "layer_changes": [
                {
                    "layer_name": "default_layer",
                    "display_name_changed": False,
                    "status_changed": False,
                    "binding_changes": [
                        {
                            "index": 0,
                            "before": "&kp Q",
                            "after": "&kp J",
                            "expected_behavior": "&kp",
                        }
                    ],
                }
            ],
        }
        errors = firmware_diff.compare_dts(BASELINE_DTS, BASELINE_DTS, scenario, 4, "noop")
        self.assertTrue(any("did not change" in e for e in errors), errors)

    def test_layer_fill_rename_and_clear_passes(self) -> None:
        candidate = BASELINE_DTS.replace(
            '\textra1 {\n\t\t\tdisplay-name = "Red";\n\t\t\tstatus = "reserved";\n\t\t};',
            '\textra1 {\n\t\t\tdisplay-name = "Nav";\n\t\t\tbindings = < &trans &kp 0x7000e &to 0x0 &trans >;\n\t\t};',
        )
        scenario = {
            "id": "edit-layer-ops",
            "layer_changes": [
                {
                    "layer_name": "extra1",
                    "display_name_changed": True,
                    "expected_display_name": "Nav",
                    "status_changed": True,
                    "expected_reserved": False,
                    "binding_changes": [],
                    "filled_layer_bindings": [
                        {"index": 0, "after": "&trans", "expected_behavior": "&trans"},
                        {"index": 1, "after": "&kp K", "expected_behavior": "&kp"},
                        {"index": 2, "after": "&to 0", "expected_behavior": "&to"},
                        {"index": 3, "after": "&trans", "expected_behavior": "&trans"},
                    ],
                }
            ],
        }
        self.assertEqual(
            firmware_diff.compare_dts(BASELINE_DTS, candidate, scenario, 4, "layer-ops"),
            [],
        )

        # Mutate one binding behavior on the filled layer -> must fail
        bad = copy.deepcopy(scenario)
        bad["layer_changes"][0]["filled_layer_bindings"][2]["expected_behavior"] = "&mo"
        errors = firmware_diff.compare_dts(BASELINE_DTS, candidate, bad, 4, "layer-ops-bad")
        self.assertTrue(any("behavior=" in e for e in errors), errors)

    def test_detects_kconfig_drift(self) -> None:
        candidate_cfg = BASELINE_CFG + "CONFIG_ZMK_STUDIO=y\n"
        errors = firmware_diff.compare_kconfig(BASELINE_CFG, candidate_cfg, {"id": "stock"}, "kconfig")
        self.assertEqual(errors, ["[kconfig] Kconfig added: CONFIG_ZMK_STUDIO=y"])

    def test_allowed_implied_behavior_node_and_kconfig_passes(self) -> None:
        candidate_dts = BASELINE_DTS.replace(
            "\t\tmacro_quotes: macro_quotes {",
            '\t\tto: to_layer {\n\t\t\tcompatible = "zmk,behavior-to-layer";\n\t\t\t#binding-cells = < 0x1 >;\n\t\t};\n\t\tmacro_quotes: macro_quotes {',
        )
        candidate_cfg = BASELINE_CFG + "CONFIG_DT_HAS_ZMK_BEHAVIOR_TO_LAYER_ENABLED=y\n"
        scenario = {
            "id": "edit-layer-ops",
            "allowed_added_behavior_nodes": ["/behaviors/to_layer"],
            "allowed_added_kconfig": ["CONFIG_DT_HAS_ZMK_BEHAVIOR_TO_LAYER_ENABLED=y"],
            "layer_changes": [],
        }
        # Passes when newly added (e.g. right half / Legacy left)
        self.assertEqual(
            firmware_diff.compare_dts(BASELINE_DTS, candidate_dts, scenario, 4, "implied-add"),
            [],
        )
        self.assertEqual(
            firmware_diff.compare_kconfig(BASELINE_CFG, candidate_cfg, scenario, "implied-add"),
            [],
        )
        # Also passes when already present in baseline (e.g. Clique left)
        self.assertEqual(
            firmware_diff.compare_dts(candidate_dts, candidate_dts, scenario, 4, "already-present"),
            [],
        )
        self.assertEqual(
            firmware_diff.compare_kconfig(candidate_cfg, candidate_cfg, scenario, "already-present"),
            [],
        )

    def test_undeclared_behavior_node_or_non_behavior_kconfig_fails(self) -> None:
        candidate_dts = BASELINE_DTS.replace(
            "\t\tmacro_quotes: macro_quotes {",
            '\t\tmt: mod_tap {\n\t\t\tcompatible = "zmk,behavior-hold-tap";\n\t\t\t#binding-cells = < 0x2 >;\n\t\t};\n\t\tmacro_quotes: macro_quotes {',
        )
        # Undeclared behavior node must fail
        errors = firmware_diff.compare_dts(
            BASELINE_DTS,
            candidate_dts,
            {"id": "stock", "allowed_added_behavior_nodes": ["/behaviors/to_layer"], "layer_changes": []},
            4,
            "undeclared-behavior",
        )
        self.assertTrue(any("node added outside /keymap: /behaviors/mod_tap" in e for e in errors), errors)

        # Trying to whitelist a non-behavior Kconfig option in manifest must fail
        bad_cfg_errors = firmware_diff.compare_kconfig(
            BASELINE_CFG,
            BASELINE_CFG + "CONFIG_ZMK_STUDIO=y\n",
            {"id": "bad", "allowed_added_kconfig": ["CONFIG_ZMK_STUDIO=y"]},
            "bad-manifest-kconfig",
        )
        self.assertTrue(any("invalid allowed_added_kconfig" in e for e in bad_cfg_errors), bad_cfg_errors)

        # Trying to whitelist a non-/behaviors/ node in manifest must fail
        bad_node_errors = firmware_diff.compare_dts(
            BASELINE_DTS,
            BASELINE_DTS,
            {"id": "bad", "allowed_added_behavior_nodes": ["/soc/extra"], "layer_changes": []},
            4,
            "bad-manifest-node",
        )
        self.assertTrue(any("invalid allowed_added_behavior_nodes" in e for e in bad_node_errors), bad_node_errors)


if __name__ == "__main__":
    unittest.main()
