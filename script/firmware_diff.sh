#!/usr/bin/env bash
# Run firmware_diff self-tests, then compare every compiled scenario's
# zephyr.dts and .config against the unedited stock baseline for both halves
# and every built variant (legacy, clique).
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
SCENARIOS_DIR="${SCENARIOS_DIR:?Set SCENARIOS_DIR to the output of firmware_scenarios}"
OUT_DIR="${OUT_DIR:?Set OUT_DIR to the output directory from firmware_build.sh}"

python3 -m unittest -v "$root/script/test_firmware_diff.py"

manifest="$SCENARIOS_DIR/manifest.json"
baseline="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["baseline"])' "$manifest")"
scenarios="$(python3 -c 'import json,sys; print("\n".join(s["id"] for s in json.load(open(sys.argv[1]))["scenarios"]))' "$manifest")"

found_variant=0
failed=0
for variant_dir in "$OUT_DIR/dts"/*; do
  [[ -d "$variant_dir" ]] || continue
  found_variant=1
  variant="$(basename "$variant_dir")"
  for half in left right; do
    base_dts="${variant_dir}/${baseline}/${half}.dts"
    base_cfg="${variant_dir}/${baseline}/${half}.config"
    if [[ ! -s "$base_dts" || ! -s "$base_cfg" ]]; then
      echo "ERROR: missing baseline files for ${variant}/${half}" >&2
      failed=1
      continue
    fi
    while read -r scenario_id; do
      [[ -z "$scenario_id" ]] && continue
      if ! python3 "$root/script/firmware_diff.py" \
        --manifest "$manifest" \
        --scenario "$scenario_id" \
        --baseline-dts "$base_dts" \
        --candidate-dts "${variant_dir}/${scenario_id}/${half}.dts" \
        --baseline-config "$base_cfg" \
        --candidate-config "${variant_dir}/${scenario_id}/${half}.config" \
        --label "${variant}/${half}/${scenario_id}"; then
        failed=1
      fi
    done <<< "$scenarios"
  done
done

if [[ "$found_variant" == "0" ]]; then
  echo "ERROR: no variant directories found under $OUT_DIR/dts" >&2
  exit 1
fi

exit "$failed"
