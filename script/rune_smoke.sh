#!/usr/bin/env bash
# Headless Rune smoke for the default `keyloom` binary: scene snapshots/trees
# plus a scripted edit/save/layer/undo run.
# Never writes to fixtures/; all runs use a fresh temp copy of the Adv360 kit.
set -euo pipefail

if ! command -v python3 >/dev/null 2>&1; then
  echo "rune-smoke: FAIL python3 is required for the PNG/tree checks" >&2
  exit 1
fi
root="$(cd "$(dirname "$0")/.." && pwd)"
bin="${KEYLOOM_BIN:-$root/target/debug/keyloom}"
fixture="$root/fixtures/adv360/stock.keymap"
info="$root/fixtures/adv360/info.json"
check="$root/script/rune_smoke_check.py"

for path in "$fixture" "$info" "$check"; do
  if [[ ! -f "$path" ]]; then
    echo "rune-smoke: FAIL missing $path" >&2
    exit 1
  fi
done

# Build when the binary is missing or older than any keyloom source/manifest.
needs_build=0
if [[ ! -x "$bin" ]]; then
  needs_build=1
elif [[ -z "${KEYLOOM_BIN:-}" ]] && { [[ "$root/crates/keyloom/Cargo.toml" -nt "$bin" ]] || [[ "$root/crates/keyloom-rune/Cargo.toml" -nt "$bin" ]] || [[ "$root/crates/keyloom-keymap/Cargo.toml" -nt "$bin" ]] || [[ "$root/Cargo.toml" -nt "$bin" ]] || [[ "$root/Cargo.lock" -nt "$bin" ]] || [[ -n "$(find "$root/crates/keyloom/src" "$root/crates/keyloom-rune/src" "$root/crates/keyloom-keymap/src" "$root/fixtures/adv360" -type f -newer "$bin" -print -quit)" ]]; }; then
  needs_build=1
fi
if [[ "$needs_build" == "1" ]]; then
  echo "rune-smoke: building keyloom ($bin)"
  (cd "$root" && CARGO_BUILD_JOBS=4 cargo build -p keyloom)
fi
if [[ ! -x "$bin" ]]; then
  echo "rune-smoke: FAIL binary is not executable: $bin" >&2
  exit 1
fi

sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | awk '{print $1}'
  else
    python3 - "$1" <<'PY'
import hashlib, sys
print(hashlib.sha256(open(sys.argv[1], "rb").read()).hexdigest())
PY
  fi
}

tmp="$(mktemp -d "${TMPDIR:-/tmp}/keyloom-smoke.XXXXXX")"
cleanup() {
  rm -rf "$tmp"
}
trap cleanup EXIT

sha_before="$(sha256_of "$fixture")"
mkdir -p "$tmp/kit"
cp "$fixture" "$tmp/kit/stock.keymap"
cp "$info" "$tmp/kit/info.json"
rm -f "$tmp/kit/.stock.keymap.keyloom-guide"

echo "rune-smoke: binary $bin"
echo "rune-smoke: fixture sha256 $sha_before"

# 1. Scene list, in declaration order.
expected_scenes=$'welcome\nboard\nfinder\nmodifiers\nquick\nreplace\nguide\nclose-prompt'
if ! scenes="$("$bin" --list-scenes 2>"$tmp/list-scenes.err")"; then
  echo "rune-smoke: FAIL --list-scenes exited non-zero" >&2
  cat "$tmp/list-scenes.err" >&2
  exit 1
fi
if [[ "$scenes" != "$expected_scenes" ]]; then
  echo "rune-smoke: FAIL --list-scenes output:" >&2
  printf '%s\n' "$scenes" >&2
  echo "expected:" >&2
  printf '%s\n' "$expected_scenes" >&2
  exit 1
fi
echo "rune-smoke: --list-scenes: welcome board finder modifiers quick replace guide close-prompt"

# 2. Every scene: 1240x760 RGBA snapshot + tree JSON.
for scene in welcome board finder modifiers quick replace guide close-prompt; do
  if ! "$bin" --scene "$scene" \
    --snap "$tmp/$scene.png" \
    --tree "$tmp/$scene.json" \
    --scale 1 >"$tmp/$scene.log" 2>&1; then
    echo "rune-smoke: FAIL scene $scene" >&2
    cat "$tmp/$scene.log" >&2
    exit 1
  fi
done

if ! python3 "$check" --scene-check "$tmp" --fixture "$fixture"; then
  echo "rune-smoke: FAIL scene checks" >&2
  exit 1
fi

# 3. Scripted input proof: select key 0, type a binding, save, switch to Kp, undo.
cat >"$tmp/script.json" <<'JSON'
{
  "events": [
    {"t": 0.10, "type": "tap", "key": "key-0"},
    {"t": 0.35, "type": "mark", "name": "selected"},
    {"t": 0.45, "type": "key", "name": "a", "cmd": true},
    {"t": 0.60, "type": "type", "text": "&kp Q", "every": 0.03},
    {"t": 0.90, "type": "mark", "name": "typed"},
    {"t": 1.00, "type": "tap", "key": "save"},
    {"t": 1.25, "type": "mark", "name": "saved"},
    {"t": 1.35, "type": "tap", "key": "layer-1"},
    {"t": 1.60, "type": "mark", "name": "layer1"},
    {"t": 1.70, "type": "tap", "key": "undo"},
    {"t": 1.95, "type": "mark", "name": "undone"}
  ]
}
JSON

if ! "$bin" \
  --script "$tmp/script.json" \
  --tree "$tmp/tree.json" \
  --tree-at 'mark:selected+0.05,mark:typed+0.05,mark:saved+0.05,mark:layer1+0.05,mark:undone+0.05' \
  --snap "$tmp/scripted.png" \
  --scale 1 \
  "$tmp/kit/stock.keymap" >"$tmp/script.log" 2>&1; then
  echo "rune-smoke: FAIL scripted run" >&2
  cat "$tmp/script.log" >&2
  exit 1
fi

if ! python3 "$check" --script-check "$tmp" --fixture "$fixture"; then
  echo "rune-smoke: FAIL scripted checks" >&2
  exit 1
fi

sha_after="$(sha256_of "$fixture")"
if [[ "$sha_before" != "$sha_after" ]]; then
  echo "rune-smoke: FAIL fixture changed during smoke: $sha_before -> $sha_after" >&2
  exit 1
fi
echo "rune-smoke: fixture unchanged sha256 $sha_after"
echo "rune-smoke: OK"
