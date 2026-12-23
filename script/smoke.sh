#!/usr/bin/env bash
# Headless smoke for the built keyloom binary: version, validate, set, diff,
# validate, import and render on a temp copy of the Adv360 kit. The fixture is
# never written.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
export PATH="$HOME/.blood/bin:$PATH"
if [[ "$(uname -s)" == "Linux" && -z "${BLOOD_CC:-}" ]]; then
  export BLOOD_CC="$root/script/blood-cc.sh"
fi
blood pkg fetch >/dev/null
bin="${KEYLOOM_BIN:-$root/keyloom}"
if [[ -z "${KEYLOOM_BIN:-}" ]]; then
  blood build keyloom.main -o "$bin" >/dev/null
fi
[[ -x "$bin" ]] || { echo "smoke: missing executable $bin" >&2; exit 1; }

tmp="$(mktemp -d "${TMPDIR:-/tmp}/keyloom-smoke.XXXXXX")"
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/kit"
cp fixtures/adv360/stock.keymap "$tmp/kit/stock.keymap"
cp fixtures/adv360/info.json "$tmp/kit/info.json"
fixture_sha="$(sha256sum fixtures/adv360/stock.keymap | awk '{print $1}')"

"$bin" --version
"$bin" validate "$tmp/kit/stock.keymap" | grep -qx ok
# A failing validate prints to stderr, not stdout, and exits 1.
if "$bin" validate "$tmp/nonexistent.keymap" 1>"$tmp/out.txt" 2>"$tmp/err.txt"; then
  echo "smoke: validate of a missing keymap should fail" >&2
  exit 1
fi
test ! -s "$tmp/out.txt"
grep -q "could not read" "$tmp/err.txt"
before="$("$bin" get "$tmp/kit/stock.keymap" --layer 0 --key 0 --json)"
printf '%s\n' "$before" | grep -q '"binding": "&kp EQUAL"'
"$bin" set "$tmp/kit/stock.keymap" --layer 0 --key 0 --binding '&kp Q' --dry-run --json | grep -q '"wrote": false'
"$bin" set "$tmp/kit/stock.keymap" --layer 0 --key 0 --binding '&kp Q' --json | grep -q '"wrote": true'
"$bin" get "$tmp/kit/stock.keymap" --layer 0 --key 0 --json | grep -q '"binding": "&kp Q"'
"$bin" validate "$tmp/kit/stock.keymap" | grep -qx ok
"$bin" diff "$tmp/kit/stock.keymap" --json | grep -q '"compared": false'
"$bin" render "$tmp/kit/stock.keymap" --out "$tmp/layout.svg" | grep -q '^wrote '
test "$(wc -c < "$tmp/layout.svg")" -eq 71960
"$bin" render "$tmp/kit/stock.keymap" --out "$tmp/layout.png" --json | grep -q '"bytes": 3334166'
python3 - "$tmp/layout.png" <<'PY'
import struct, sys
b = open(sys.argv[1], "rb").read()
assert b[:8] == b"\x89PNG\r\n\x1a\n"
assert struct.unpack(">II", b[16:24]) == (536, 2072)
PY
"$bin" import "$tmp/kit" --out "$tmp/copy.keymap" | grep -q '^wrote '
cmp "$tmp/kit/stock.keymap" "$tmp/copy.keymap"
"$bin" --json inspect "$tmp/kit/stock.keymap" | grep -q '"command": "inspect"'
after_sha="$(sha256sum fixtures/adv360/stock.keymap | awk '{print $1}')"
test "$fixture_sha" = "$after_sha"
echo "smoke: OK"
