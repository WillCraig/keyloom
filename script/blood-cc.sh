#!/usr/bin/env bash
# Blood's native C link passes -fno-gnu-inline-asm and -std=c23 to clang.
# The ui package's Linux shell records .deplibs with GNU inline assembly, so
# this wrapper keeps GNU assembly enabled and uses gnu23 on Linux.
set -euo pipefail
out=()
for a in "$@"; do
  case "$a" in
    -fno-gnu-inline-asm) continue ;;
    -std=c23) out+=("-std=gnu23") ;;
    *) out+=("$a") ;;
  esac
done
exec "${BLOOD_REAL_CC:-clang}" "${out[@]}"
