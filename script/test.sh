#!/usr/bin/env bash
# Headless Blood suite: parser, file commands, render goldens, editor state,
# headless window rendering and the agent skill. It does not open a window.
# Extra arguments are passed to `blood test`:
#   bash script/test.sh -k render
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

unset DISPLAY || true
unset WAYLAND_DISPLAY || true
export PATH="$HOME/.blood/bin:$PATH"

blood pkg fetch
blood check
blood test "$@"
