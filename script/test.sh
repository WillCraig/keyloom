#!/usr/bin/env bash
# Headless suite for the keymap crate, the file commands, render goldens,
# and the GPUI editor. This does not open a window and does not start Xvfb.
# Extra arguments are passed to cargo test, after `--` when cargo requires it:
#   bash script/test.sh search_enter
#   bash script/test.sh -- --test-threads=1
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

# Prove the suite does not need a display server. The GPUI cases use
# gpui-kit's test-support platform, which paints into memory.
unset DISPLAY || true
unset WAYLAND_DISPLAY || true

profile="${KEYLOOM_PROFILE:-}"
if [[ -z "$profile" && "${CI:-}" == "true" ]]; then
  profile="ci"
fi

args=(test --workspace --all-targets --features keyloom/test-support)
if [[ -n "$profile" && "$profile" != "dev" ]]; then
  args+=(--profile "$profile")
fi

cargo "${args[@]}" "$@"
