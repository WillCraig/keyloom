#!/usr/bin/env bash
# Build Adv360 Pro left and right .uf2 firmware for every scenario in
# SCENARIOS_DIR/manifest.json inside zmkfirmware/zmk-build-arm:stable via west,
# mirroring WillCraig/Adv360-Pro-ZMK/.github/workflows/build.yml.
#
# Saves compiled zephyr.dts and .config for every (variant, scenario, half) to
# OUT_DIR/dts/<variant>/<scenario>/ and fixture UF2 pairs to OUT_DIR/uf2/<variant>/.
set -euo pipefail

ADV360_WORKSPACE="${ADV360_WORKSPACE:?Set ADV360_WORKSPACE to a checkout of Adv360-Pro-ZMK}"
SCENARIOS_DIR="${SCENARIOS_DIR:?Set SCENARIOS_DIR to the output of firmware_scenarios}"
OUT_DIR="${OUT_DIR:?Set OUT_DIR to the output directory for dts/config/uf2}"
COMMIT_SHA="${COMMIT_SHA:-local}"
BUILD_CLIQUE="${BUILD_CLIQUE:-1}"
ZMK_IMAGE="${ZMK_IMAGE:-zmkfirmware/zmk-build-arm:stable}"

SHORT_SHA="${COMMIT_SHA:0:7}"
mkdir -p "$OUT_DIR/dts" "$OUT_DIR/uf2"

ADV360_WORKSPACE="$(cd "$ADV360_WORKSPACE" && pwd)"
SCENARIOS_DIR="$(cd "$SCENARIOS_DIR" && pwd)"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"

if [[ ! -f "$SCENARIOS_DIR/manifest.json" ]]; then
  echo "missing $SCENARIOS_DIR/manifest.json" >&2
  exit 1
fi

SCENARIO_ROWS="$(python3 - "$SCENARIOS_DIR/manifest.json" <<'PY'
import json, sys
manifest = json.loads(open(sys.argv[1], encoding="utf-8").read())
for s in manifest["scenarios"]:
    print(f"{s['id']} {s['keymap_file']} {'1' if s['upload_uf2'] else '0'}")
PY
)"

HOST_UID="$(id -u)"
HOST_GID="$(id -g)"

docker run --rm \
  -v "$ADV360_WORKSPACE":/work \
  -v "$SCENARIOS_DIR":/scenarios:ro \
  -v "$OUT_DIR":/out \
  -w /work \
  -e SHORT_SHA="$SHORT_SHA" \
  -e BUILD_CLIQUE="$BUILD_CLIQUE" \
  -e SCENARIO_ROWS="$SCENARIO_ROWS" \
  -e HOST_UID="$HOST_UID" \
  -e HOST_GID="$HOST_GID" \
  "$ZMK_IMAGE" \
  bash -c '
set -euo pipefail

cleanup() {
  chown -R "${HOST_UID}:${HOST_GID}" /work /out 2>/dev/null || true
}
trap cleanup EXIT

git config --global --add safe.directory "*"

if [[ ! -d .west ]]; then
  west init -l config
fi
west update
west zephyr-export

variants=("legacy")
if [[ "${BUILD_CLIQUE}" == "1" ]]; then
  variants+=("clique")
fi

for variant in "${variants[@]}"; do
  echo "::group::Adv360 firmware variant: ${variant}"
  if [[ "$variant" == "clique" ]]; then
    bash bin/get_version.sh keyl "${SHORT_SHA}" clique
  else
    bash bin/get_version.sh keyl "${SHORT_SHA}" .
  fi

  left_dir="build/${variant}-left"
  right_dir="build/${variant}-right"
  rm -rf "$left_dir" "$right_dir"
  mkdir -p "/out/uf2/${variant}"

  first=1
  while read -r scenario_id keymap_file upload_uf2; do
    [[ -z "$scenario_id" ]] && continue
    echo "=== Building [${variant}] scenario: ${scenario_id} (${keymap_file}) ==="
    cp "/scenarios/${keymap_file}" config/adv360.keymap
    touch config/adv360_left.keymap config/adv360_right.keymap

    # Remove any prior .uf2 so a stale file cannot pass the existence check.
    rm -f "${left_dir}/zephyr/zmk.uf2" "${right_dir}/zephyr/zmk.uf2"

    if [[ "$first" == "1" ]]; then
      if [[ "$variant" == "clique" ]]; then
        west build -s zmk/app -d "$left_dir" -b adv360_left -S studio-rpc-usb-uart -- \
          -DZMK_CONFIG=/work/config -DCONFIG_ZMK_STUDIO=y
      else
        west build -s zmk/app -d "$left_dir" -b adv360_left -- \
          -DZMK_CONFIG=/work/config
      fi
      west build -s zmk/app -d "$right_dir" -b adv360_right -- \
        -DZMK_CONFIG=/work/config
      first=0
    else
      west build -d "$left_dir" --cmake
      west build -d "$right_dir" --cmake
    fi

    for half in left right; do
      bdir="build/${variant}-${half}"
      uf2="${bdir}/zephyr/zmk.uf2"
      dts="${bdir}/zephyr/zephyr.dts"
      cfg="${bdir}/zephyr/.config"
      if [[ ! -s "$uf2" ]]; then
        echo "ERROR: missing or empty ${uf2} for ${variant}/${scenario_id}/${half}" >&2
        exit 1
      fi
      if [[ ! -s "$dts" ]]; then
        echo "ERROR: missing or empty ${dts} for ${variant}/${scenario_id}/${half}" >&2
        exit 1
      fi
      if [[ ! -s "$cfg" ]]; then
        echo "ERROR: missing or empty ${cfg} for ${variant}/${scenario_id}/${half}" >&2
        exit 1
      fi
      mkdir -p "/out/dts/${variant}/${scenario_id}"
      cp "$dts" "/out/dts/${variant}/${scenario_id}/${half}.dts"
      cp "$cfg" "/out/dts/${variant}/${scenario_id}/${half}.config"
    done

    if [[ "$upload_uf2" == "1" ]]; then
      cp "${left_dir}/zephyr/zmk.uf2" \
        "/out/uf2/${variant}/adv360-${scenario_id}-${variant}-left-${SHORT_SHA}.uf2"
      cp "${right_dir}/zephyr/zmk.uf2" \
        "/out/uf2/${variant}/adv360-${scenario_id}-${variant}-right-${SHORT_SHA}.uf2"
    fi
  done <<< "$SCENARIO_ROWS"

  (cd "/out/uf2/${variant}" && sha256sum *.uf2 > SHA256SUMS.txt)
  echo "::endgroup::"
done
'
