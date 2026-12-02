#!/usr/bin/env python3
"""Compare compiled Zephyr devicetree (zephyr.dts) and Kconfig (.config)
against the stock Adv360 baseline.

Asserts that:
1. No Kconfig symbol changed compared to the unedited stock baseline.
2. No devicetree node or property outside /keymap changed (ignoring
   compiler-assigned numeric `phandle` properties, which Zephyr/dtc allocates
   on demand when a keymap newly references an existing behavior node).
3. Inside /keymap, only the layers, display-name/status properties, and exact
   binding indices declared in the scenario manifest changed, and every active
   layer still has the expected number of bindings (76 for Adv360).
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from dataclasses import dataclass, field
from pathlib import Path


@dataclass
class DtsNode:
    name: str
    labels: list[str] = field(default_factory=list)
    properties: dict[str, str] = field(default_factory=dict)
    children: list[DtsNode] = field(default_factory=list)


def strip_comments(text: str) -> str:
    """Remove /* ... */ and // ... comments while preserving string literals."""
    out: list[str] = []
    i = 0
    n = len(text)
    in_string = False
    while i < n:
        ch = text[i]
        if in_string:
            out.append(ch)
            if ch == "\\" and i + 1 < n:
                out.append(text[i + 1])
                i += 2
                continue
            if ch == '"':
                in_string = False
            i += 1
            continue

        if ch == '"':
            in_string = True
            out.append(ch)
            i += 1
        elif ch == "/" and i + 1 < n and text[i + 1] == "*":
            end = text.find("*/", i + 2)
            if end == -1:
                raise ValueError("unterminated block comment in DTS")
            out.append(" ")
            i = end + 2
        elif ch == "/" and i + 1 < n and text[i + 1] == "/":
            end = text.find("\n", i + 2)
            if end == -1:
                break
            out.append("\n")
            i = end + 1
        else:
            out.append(ch)
            i += 1
    return "".join(out)


def normalize_value(raw: str) -> str:
    """Collapse whitespace outside string literals."""
    out: list[str] = []
    i = 0
    n = len(raw)
    in_string = False
    pending_space = False
    while i < n:
        ch = raw[i]
        if in_string:
            out.append(ch)
            if ch == "\\" and i + 1 < n:
                out.append(raw[i + 1])
                i += 2
                continue
            if ch == '"':
                in_string = False
            i += 1
            continue

        if ch == '"':
            if pending_space and out:
                out.append(" ")
            pending_space = False
            in_string = True
            out.append(ch)
            i += 1
        elif ch.isspace():
            pending_space = True
            i += 1
        else:
            if pending_space and out:
                out.append(" ")
            pending_space = False
            out.append(ch)
            i += 1
    return "".join(out).strip()


class _DtsParser:
    def __init__(self, text: str) -> None:
        self.text = strip_comments(text)
        self.n = len(self.text)
        self.i = 0

    def skip_ws(self) -> None:
        while self.i < self.n and self.text[self.i].isspace():
            self.i += 1

    def peek(self) -> str:
        self.skip_ws()
        return self.text[self.i] if self.i < self.n else ""

    def read_until(self, stop_chars: str) -> str:
        start = self.i
        in_string = False
        angle_depth = 0
        bracket_depth = 0
        while self.i < self.n:
            ch = self.text[self.i]
            if in_string:
                if ch == "\\" and self.i + 1 < self.n:
                    self.i += 2
                    continue
                if ch == '"':
                    in_string = False
                self.i += 1
                continue
            if ch == '"':
                in_string = True
                self.i += 1
                continue
            if ch == "<":
                angle_depth += 1
                self.i += 1
                continue
            if ch == ">" and angle_depth > 0:
                angle_depth -= 1
                self.i += 1
                continue
            if ch == "[":
                bracket_depth += 1
                self.i += 1
                continue
            if ch == "]" and bracket_depth > 0:
                bracket_depth -= 1
                self.i += 1
                continue
            if angle_depth == 0 and bracket_depth == 0 and ch in stop_chars:
                break
            self.i += 1
        return self.text[start : self.i]

    def parse_root(self) -> DtsNode:
        root = DtsNode(name="/")
        while True:
            self.skip_ws()
            if self.i >= self.n:
                break
            header = self.read_until("{;").strip()
            if self.i >= self.n:
                break
            delim = self.text[self.i]
            self.i += 1
            if delim == ";":
                # Top-level directive like /dts-v1/;
                continue
            if delim == "{":
                if header == "/":
                    self.parse_node_body(root)
                else:
                    child = self._make_node(header)
                    self.parse_node_body(child)
                    root.children.append(child)
                self.skip_ws()
                if self.i < self.n and self.text[self.i] == ";":
                    self.i += 1
        return root

    def _make_node(self, header: str) -> DtsNode:
        # Handle optional /omit-if-no-ref/ prefix and label1: label2: node_name
        cleaned = re.sub(r"/omit-if-no-ref/\s*", "", header).strip()
        labels: list[str] = []
        while ":" in cleaned:
            left, right = cleaned.split(":", 1)
            # Only treat as label if left side is a simple identifier
            if re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*", left.strip()):
                labels.append(left.strip())
                cleaned = right.strip()
            else:
                break
        return DtsNode(name=cleaned, labels=labels)

    def parse_node_body(self, node: DtsNode) -> None:
        while True:
            self.skip_ws()
            if self.i >= self.n:
                raise ValueError(f"unexpected EOF inside node {node.name}")
            if self.text[self.i] == "}":
                self.i += 1
                return
            chunk = self.read_until("{=;").strip()
            if self.i >= self.n:
                raise ValueError(f"unexpected EOF after {chunk!r} in node {node.name}")
            delim = self.text[self.i]
            self.i += 1
            if delim == "{":
                child = self._make_node(chunk)
                self.parse_node_body(child)
                self.skip_ws()
                if self.i < self.n and self.text[self.i] == ";":
                    self.i += 1
                node.children.append(child)
            elif delim == "=":
                val_raw = self.read_until(";")
                if self.i >= self.n or self.text[self.i] != ";":
                    raise ValueError(f"missing ';' for property {chunk!r} in node {node.name}")
                self.i += 1
                node.properties[chunk] = normalize_value(val_raw)
            elif delim == ";":
                if chunk:
                    node.properties[chunk] = "<bool>"


def parse_dts(text: str) -> DtsNode:
    return _DtsParser(text).parse_root()


def collect_nodes(node: DtsNode, prefix: str = "") -> dict[str, DtsNode]:
    path = "/" if not prefix and node.name == "/" else f"{prefix}/{node.name}".replace("//", "/")
    out = {path: node}
    for child in node.children:
        out.update(collect_nodes(child, path))
    return out


def filtered_properties(node: DtsNode) -> dict[str, str]:
    """Return node properties excluding compiler-assigned numeric phandles."""
    return {k: v for k, v in node.properties.items() if k != "phandle"}


def unquote(val: str | None) -> str | None:
    if val is None:
        return None
    val = val.strip()
    if len(val) >= 2 and val.startswith('"') and val.endswith('"'):
        return val[1:-1]
    return val


def split_bindings(prop_value: str) -> list[str]:
    """Split a compiled DTS bindings property `< &kp 0x70004 &mo 0x2 ... >` into
    individual binding strings, each starting with `&<behavior>`."""
    text = prop_value.strip()
    if not (text.startswith("<") and text.endswith(">")):
        raise ValueError(f"unexpected bindings format: {prop_value[:80]!r}")
    inner = text[1:-1].strip()
    if not inner:
        return []
    # Tokenize keeping parenthesized expressions together (in case any remain)
    tokens: list[str] = []
    i = 0
    n = len(inner)
    while i < n:
        while i < n and inner[i].isspace():
            i += 1
        if i >= n:
            break
        start = i
        paren = 0
        while i < n:
            ch = inner[i]
            if ch == "(":
                paren += 1
            elif ch == ")" and paren > 0:
                paren -= 1
            elif ch.isspace() and paren == 0:
                break
            i += 1
        tokens.append(inner[start:i])

    bindings: list[str] = []
    current: list[str] = []
    for tok in tokens:
        if tok.startswith("&"):
            if current:
                bindings.append(" ".join(current))
            current = [tok]
        else:
            if not current:
                raise ValueError(f"binding cell without leading behavior reference: {tok!r}")
            current.append(tok)
    if current:
        bindings.append(" ".join(current))
    return bindings


def parse_kconfig(text: str) -> list[str]:
    lines = []
    for raw in text.splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        lines.append(line)
    return lines


ALLOWED_KCONFIG_RE = re.compile(r"^CONFIG_DT_HAS_ZMK_BEHAVIOR_[A-Z0-9_]+_ENABLED=y$")
ALLOWED_BEHAVIOR_NODE_RE = re.compile(r"^/behaviors/[a-zA-Z0-9_@-]+$")


def compare_kconfig(
    baseline_cfg: str,
    candidate_cfg: str,
    scenario: dict,
    label: str,
) -> list[str]:
    base_lines = parse_kconfig(baseline_cfg)
    cand_lines = parse_kconfig(candidate_cfg)
    allowed_added: set[str] = set()
    errors: list[str] = []
    for entry in scenario.get("allowed_added_kconfig", []):
        if not ALLOWED_KCONFIG_RE.match(entry):
            errors.append(f"[{label}] invalid allowed_added_kconfig entry in manifest: {entry!r}")
        else:
            allowed_added.add(entry)
    if base_lines == cand_lines:
        return errors
    base_set = set(base_lines)
    cand_set = set(cand_lines)
    for removed in sorted(base_set - cand_set):
        errors.append(f"[{label}] Kconfig removed: {removed}")
    for added in sorted(cand_set - base_set):
        if added not in allowed_added:
            errors.append(f"[{label}] Kconfig added: {added}")
    common_cand = [line for line in cand_lines if line in base_set]
    if common_cand != base_lines and not (base_set - cand_set):
        errors.append(f"[{label}] Kconfig line order changed")
    return errors


def compare_dts(
    baseline_dts: str,
    candidate_dts: str,
    scenario: dict,
    expected_keys_per_layer: int,
    label: str,
) -> list[str]:
    errors: list[str] = []
    base_root = parse_dts(baseline_dts)
    cand_root = parse_dts(candidate_dts)

    base_nodes = collect_nodes(base_root)
    cand_nodes = collect_nodes(cand_root)

    allowed_added_nodes: set[str] = set()
    for path in scenario.get("allowed_added_behavior_nodes", []):
        if not ALLOWED_BEHAVIOR_NODE_RE.match(path):
            errors.append(
                f"[{label}] invalid allowed_added_behavior_nodes entry in manifest: {path!r}"
            )
        else:
            allowed_added_nodes.add(path)

    # 1. Zero drift outside /keymap (except explicitly implied /behaviors/* nodes)
    base_outside = {p: n for p, n in base_nodes.items() if p != "/keymap" and not p.startswith("/keymap/")}
    cand_outside = {p: n for p, n in cand_nodes.items() if p != "/keymap" and not p.startswith("/keymap/")}

    for path in sorted(set(base_outside) - set(cand_outside)):
        errors.append(f"[{label}] node removed outside /keymap: {path}")
    for path in sorted(set(cand_outside) - set(base_outside)):
        if path in allowed_added_nodes:
            compat = unquote(cand_outside[path].properties.get("compatible")) or ""
            if not compat.startswith("zmk,behavior-"):
                errors.append(
                    f"[{label}] allowed behavior node {path} has non-behavior compatible={compat!r}"
                )
        else:
            errors.append(f"[{label}] node added outside /keymap: {path}")

    for path in sorted(set(base_outside) & set(cand_outside)):
        bp = filtered_properties(base_outside[path])
        cp = filtered_properties(cand_outside[path])
        if bp != cp:
            for k in sorted(set(bp) | set(cp)):
                if bp.get(k) != cp.get(k):
                    errors.append(
                        f"[{label}] drift outside /keymap at {path}.{k}: "
                        f"baseline={bp.get(k)!r} candidate={cp.get(k)!r}"
                    )

    # 2. Verify /keymap itself
    base_km = base_nodes.get("/keymap")
    cand_km = cand_nodes.get("/keymap")
    if base_km is None or cand_km is None:
        errors.append(f"[{label}] missing /keymap node")
        return errors

    if filtered_properties(base_km) != filtered_properties(cand_km):
        errors.append(
            f"[{label}] /keymap properties changed: "
            f"baseline={filtered_properties(base_km)!r} candidate={filtered_properties(cand_km)!r}"
        )

    base_layer_names = [c.name for c in base_km.children]
    cand_layer_names = [c.name for c in cand_km.children]
    if base_layer_names != cand_layer_names:
        errors.append(
            f"[{label}] /keymap layers changed: baseline={base_layer_names} candidate={cand_layer_names}"
        )
        return errors

    expected_by_layer = {lc["layer_name"]: lc for lc in scenario.get("layer_changes", [])}
    unknown_layers = set(expected_by_layer) - set(base_layer_names)
    for name in sorted(unknown_layers):
        errors.append(f"[{label}] manifest references unknown layer {name!r}")

    for base_layer, cand_layer in zip(base_km.children, cand_km.children):
        lname = base_layer.name
        expected = expected_by_layer.get(lname)

        bp = filtered_properties(base_layer)
        cp = filtered_properties(cand_layer)

        # Check all properties other than display-name, status, bindings
        other_keys = (set(bp) | set(cp)) - {"display-name", "status", "bindings"}
        for k in sorted(other_keys):
            if bp.get(k) != cp.get(k):
                errors.append(
                    f"[{label}] unexpected property change on /keymap/{lname}.{k}: "
                    f"baseline={bp.get(k)!r} candidate={cp.get(k)!r}"
                )

        # display-name check
        base_dn = unquote(bp.get("display-name"))
        cand_dn = unquote(cp.get("display-name"))
        if expected and expected.get("display_name_changed"):
            if cand_dn != expected.get("expected_display_name"):
                errors.append(
                    f"[{label}] /keymap/{lname} display-name={cand_dn!r}, "
                    f"expected {expected.get('expected_display_name')!r}"
                )
        elif base_dn != cand_dn:
            errors.append(
                f"[{label}] unexpected display-name change on /keymap/{lname}: "
                f"{base_dn!r} -> {cand_dn!r}"
            )

        # status check
        base_status = unquote(bp.get("status"))
        cand_status = unquote(cp.get("status"))
        if expected and expected.get("status_changed"):
            want_reserved = bool(expected.get("expected_reserved"))
            is_reserved = cand_status == "reserved"
            if is_reserved != want_reserved:
                errors.append(
                    f"[{label}] /keymap/{lname} status={cand_status!r}, "
                    f"expected reserved={want_reserved}"
                )
        elif base_status != cand_status:
            errors.append(
                f"[{label}] unexpected status change on /keymap/{lname}: "
                f"{base_status!r} -> {cand_status!r}"
            )

        # bindings check
        base_b_raw = bp.get("bindings")
        cand_b_raw = cp.get("bindings")

        if expected and expected.get("filled_layer_bindings"):
            if base_b_raw is not None:
                errors.append(
                    f"[{label}] /keymap/{lname} expected filled layer, but baseline already had bindings"
                )
                continue
            if cand_b_raw is None:
                errors.append(f"[{label}] /keymap/{lname} missing bindings after fill_layer")
                continue
            cand_b = split_bindings(cand_b_raw)
            filled = expected["filled_layer_bindings"]
            if len(cand_b) != expected_keys_per_layer or len(cand_b) != len(filled):
                errors.append(
                    f"[{label}] /keymap/{lname} has {len(cand_b)} bindings, "
                    f"expected {expected_keys_per_layer}"
                )
                continue
            for item in filled:
                idx = item["index"]
                want_beh = item["expected_behavior"]
                got_beh = cand_b[idx].split()[0]
                if got_beh != want_beh:
                    errors.append(
                        f"[{label}] /keymap/{lname}[{idx}] behavior={got_beh!r}, "
                        f"expected {want_beh!r} (full={cand_b[idx]!r})"
                    )
            continue

        if base_b_raw is None and cand_b_raw is None:
            continue
        if base_b_raw is None or cand_b_raw is None:
            errors.append(
                f"[{label}] /keymap/{lname} bindings presence changed unexpectedly "
                f"(baseline={base_b_raw is not None}, candidate={cand_b_raw is not None})"
            )
            continue

        base_b = split_bindings(base_b_raw)
        cand_b = split_bindings(cand_b_raw)
        if len(cand_b) != expected_keys_per_layer or len(base_b) != len(cand_b):
            errors.append(
                f"[{label}] /keymap/{lname} binding count mismatch: "
                f"baseline={len(base_b)} candidate={len(cand_b)} expected={expected_keys_per_layer}"
            )
            continue

        expected_changes = {
            bc["index"]: bc for bc in (expected.get("binding_changes", []) if expected else [])
        }
        for idx, (bb, cb) in enumerate(zip(base_b, cand_b)):
            if idx in expected_changes:
                want = expected_changes[idx]
                if bb == cb:
                    errors.append(
                        f"[{label}] /keymap/{lname}[{idx}] did not change in compiled DTS "
                        f"(expected {want['before']!r} -> {want['after']!r}, stayed {cb!r})"
                    )
                got_beh = cb.split()[0]
                if got_beh != want["expected_behavior"]:
                    errors.append(
                        f"[{label}] /keymap/{lname}[{idx}] behavior={got_beh!r}, "
                        f"expected {want['expected_behavior']!r} (full={cb!r})"
                    )
            elif bb != cb:
                errors.append(
                    f"[{label}] unintended binding change at /keymap/{lname}[{idx}]: "
                    f"baseline={bb!r} candidate={cb!r}"
                )

    return errors


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest", required=True, type=Path, help="Path to manifest.json")
    parser.add_argument("--scenario", required=True, help="Scenario id to check")
    parser.add_argument("--baseline-dts", required=True, type=Path, help="Baseline stock zephyr.dts")
    parser.add_argument("--candidate-dts", required=True, type=Path, help="Candidate zephyr.dts")
    parser.add_argument("--baseline-config", required=True, type=Path, help="Baseline stock .config")
    parser.add_argument("--candidate-config", required=True, type=Path, help="Candidate .config")
    parser.add_argument("--label", default="", help="Human label (e.g. legacy-left)")
    args = parser.parse_args(argv)

    manifest = json.loads(args.manifest.read_text(encoding="utf-8"))
    scenarios = {s["id"]: s for s in manifest["scenarios"]}
    if args.scenario not in scenarios:
        print(f"error: unknown scenario {args.scenario!r}", file=sys.stderr)
        return 2
    scenario = scenarios[args.scenario]
    label = args.label or args.scenario

    errors: list[str] = []
    errors.extend(
        compare_kconfig(
            args.baseline_config.read_text(encoding="utf-8"),
            args.candidate_config.read_text(encoding="utf-8"),
            scenario,
            label,
        )
    )
    errors.extend(
        compare_dts(
            args.baseline_dts.read_text(encoding="utf-8"),
            args.candidate_dts.read_text(encoding="utf-8"),
            scenario,
            int(manifest["expected_keys_per_layer"]),
            label,
        )
    )

    if errors:
        print(f"FAIL {label}: {len(errors)} unexpected difference(s):", file=sys.stderr)
        for err in errors:
            print(f"  - {err}", file=sys.stderr)
        return 1

    changed_layers = len(scenario.get("layer_changes", []))
    changed_bindings = sum(
        len(lc.get("binding_changes", [])) + len(lc.get("filled_layer_bindings", []))
        for lc in scenario.get("layer_changes", [])
    )
    print(
        f"OK {label}: zero board/Kconfig drift; "
        f"{changed_layers} layer(s) and {changed_bindings} binding(s) matched expected diff"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
