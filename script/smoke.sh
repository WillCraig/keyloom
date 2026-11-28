#!/usr/bin/env bash
# Launch the real binary on the current DISPLAY and keep a screenshot.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
keymap="${1:?path to a .keymap}"
shot="${2:-$root/smoke.png}"
bin="${3:-$root/target/debug/keyloom}"
export VK_ICD_FILENAMES="${VK_ICD_FILENAMES:-/usr/share/vulkan/icd.d/lvp_icd.json}"
export WGPU_BACKEND="${WGPU_BACKEND:-vulkan}"
export LIBGL_ALWAYS_SOFTWARE="${LIBGL_ALWAYS_SOFTWARE:-1}"

"$bin" "$keymap" &
pid=$!
cleanup() {
  kill "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
}
trap cleanup EXIT

ready=0
for _ in $(seq 1 40); do
  if ! kill -0 "$pid" 2>/dev/null; then
    echo "keyloom exited before a window appeared" >&2
    exit 1
  fi
  if xdotool search --name keyloom >/dev/null 2>&1; then
    ready=1
    break
  fi
  sleep 0.25
done
if [[ "$ready" -ne 1 ]]; then
  echo "keyloom did not open a window" >&2
  exit 1
fi
sleep 1
captured=0
for _ in 1 2 3 4 5; do
  if import -window root -display "${DISPLAY:?}" "$shot"; then
    captured=1
    break
  fi
  sleep 0.4
done
if [[ "$captured" -ne 1 ]]; then
  echo "could not capture the display" >&2
  exit 1
fi
python3 "$root/script/smoke_check.py" "$shot"
echo "smoke screenshot: $shot"
