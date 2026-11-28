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
unset WAYLAND_DISPLAY || true

if [[ ! -f "$VK_ICD_FILENAMES" ]]; then
  found="$(find /usr/share/vulkan /usr/lib -name 'lvp_icd*.json' 2>/dev/null | head -1 || true)"
  if [[ -n "$found" ]]; then
    export VK_ICD_FILENAMES="$found"
  fi
fi
echo "vulkan icd: $VK_ICD_FILENAMES"
ls -l "$(dirname "$VK_ICD_FILENAMES")" 2>/dev/null || true

wm_pid=""
if command -v xprop >/dev/null 2>&1 && ! xprop -root _NET_SUPPORTING_WM_CHECK >/dev/null 2>&1; then
  if command -v openbox >/dev/null 2>&1; then
    openbox >/tmp/keyloom-openbox.log 2>&1 &
    wm_pid=$!
    sleep 0.4
  fi
fi

app_log="${shot}.log"
"$bin" "$keymap" >"$app_log" 2>&1 &
pid=$!
cleanup() {
  kill "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
  if [[ -n "$wm_pid" ]]; then
    kill "$wm_pid" 2>/dev/null || true
    wait "$wm_pid" 2>/dev/null || true
  fi
}
trap cleanup EXIT

count=0
for _ in $(seq 1 40); do
  if ! kill -0 "$pid" 2>/dev/null; then
    echo "keyloom exited before the keymap was on screen" >&2
    cat "$app_log" >&2 || true
    exit 1
  fi
  wid="$(xdotool search --name keyloom 2>/dev/null | head -1 || true)"
  if [[ -z "$wid" ]]; then
    sleep 0.25
    continue
  fi
  if import -window "$wid" -display "${DISPLAY:?}" "$shot" 2>/dev/null; then
    count="$(python3 "$root/script/smoke_check.py" --report "$shot" || echo 0)"
    echo "key pixels: $count"
    if [[ "$count" -ge 5000 ]]; then
      break
    fi
  fi
  sleep 0.5
done

if ! python3 "$root/script/smoke_check.py" "$shot"; then
  echo "--- keyloom log ---" >&2
  cat "$app_log" >&2 || true
  exit 1
fi
echo "smoke screenshot: $shot"
