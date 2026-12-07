#!/usr/bin/env bash
# Stage Keyloom-generated Adv360 .keymap files into tests/firmware-behavior
# and execute them under ZMK's native simulator (native_posix_64 via
# zmk/app/run-test.sh inside zmkfirmware/zmk-build-arm:3.5, matching
# WillCraig/Adv360-Pro-ZMK V3.0 / refil/zmk adv360-z3.5-2).
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
ADV360_WORKSPACE="${ADV360_WORKSPACE:?Set ADV360_WORKSPACE to a checkout of Adv360-Pro-ZMK}"
SCENARIOS_DIR="${SCENARIOS_DIR:?Set SCENARIOS_DIR to the output of firmware_scenarios}"
STAGE_DIR="${STAGE_DIR:-$root/target/firmware-behavior-stage}"
ZMK_TEST_IMAGE="${ZMK_TEST_IMAGE:-zmkfirmware/zmk-build-arm:3.5}"
J="${J:-2}"

ADV360_WORKSPACE="$(cd "$ADV360_WORKSPACE" && pwd)"
SCENARIOS_DIR="$(cd "$SCENARIOS_DIR" && pwd)"

rm -rf "$STAGE_DIR"
mkdir -p "$STAGE_DIR/tests"
cp -R "$root/tests/firmware-behavior" "$STAGE_DIR/tests/firmware-behavior"

# Generate deterministic version.dtsi in Adv360 workspace (required by #include "version.dtsi")
(
  cd "$ADV360_WORKSPACE"
  bash bin/get_version.sh test 0000000 . >/dev/null
)

for case_dir in "$STAGE_DIR/tests/firmware-behavior"/*; do
  [[ -d "$case_dir" && -f "$case_dir/scenario.txt" ]] || continue
  snapshot="$case_dir/keycode_events.snapshot"
  if [[ -f "$snapshot" ]] && grep -En '0x[0-9A-Fa-f]*[a-f]' "$snapshot" >&2; then
    echo "ERROR: non-canonical lowercase hex in $(basename "$case_dir")/keycode_events.snapshot (use uppercase 0xXX)" >&2
    exit 1
  fi
  scenario_id="$(tr -d '[:space:]' < "$case_dir/scenario.txt")"
  src_keymap="$SCENARIOS_DIR/${scenario_id}.keymap"
  if [[ ! -f "$src_keymap" ]]; then
    echo "ERROR: missing generated keymap $src_keymap for $(basename "$case_dir")" >&2
    exit 1
  fi
  cp "$src_keymap" "$case_dir/scenario.keymap"
  cp "$ADV360_WORKSPACE/config/macros.dtsi" "$case_dir/macros.dtsi"
  cp "$ADV360_WORKSPACE/config/version.dtsi" "$case_dir/version.dtsi"
done

HOST_UID="$(id -u)"
HOST_GID="$(id -g)"

docker run --rm \
  -v "$ADV360_WORKSPACE":/work \
  -v "$STAGE_DIR":/stage \
  -w /work \
  -e J="$J" \
  -e ZMK_TESTS_VERBOSE="${ZMK_TESTS_VERBOSE:-}" \
  -e HOST_UID="$HOST_UID" \
  -e HOST_GID="$HOST_GID" \
  "$ZMK_TEST_IMAGE" \
  bash -c '
set -euo pipefail

cleanup() {
  chown -R "${HOST_UID}:${HOST_GID}" /work /stage 2>/dev/null || true
}
trap cleanup EXIT

git config --global --add safe.directory "*"

if [[ ! -d .west ]]; then
  west init -l config
fi
west update
west zephyr-export

export ZMK_SRC_DIR=/work/zmk/app
export ZMK_BUILD_DIR=/work/build-tests
mkdir -p "$ZMK_BUILD_DIR"

set +e
/work/zmk/app/run-test.sh /stage/tests/firmware-behavior
status=$?
set -e

if [[ "$status" -ne 0 ]]; then
  echo "=== Behavior test failure diagnostics ===" >&2
  for case_dir in /stage/tests/firmware-behavior/*; do
    [[ -d "$case_dir" && -f "$case_dir/native_posix_64.keymap" ]] || continue
    cname="$(basename "$case_dir")"
    actual="$ZMK_BUILD_DIR/tests/firmware-behavior/$cname/keycode_events.log"
    if [[ -f "$actual" ]]; then
      if ! diff -auZ "$case_dir/keycode_events.snapshot" "$actual" >/dev/null 2>&1; then
        echo "--- DIFF for $cname ---" >&2
        diff -auZ "$case_dir/keycode_events.snapshot" "$actual" >&2 || true
        echo "--- FULL ACTUAL LOG for $cname ---" >&2
        cat "$actual" >&2
      fi
    else
      echo "--- NO ACTUAL LOG for $cname (build likely failed) ---" >&2
      west build -s "$ZMK_SRC_DIR" -d "$ZMK_BUILD_DIR/tests/firmware-behavior/$cname" \
        -b native_posix_64 -p -- -DCONFIG_ASSERT=y -DZMK_CONFIG="$case_dir" || true
    fi
  done
  exit "$status"
fi
'
