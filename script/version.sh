#!/usr/bin/env bash
# Print the git-derived MAJOR.MINOR.PATCH (src/version.blood).
# The main first-parent count drives PATCH; a side branch uses merge-base + 1.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
major_minor="$(sed -n 's/^pub const VERSION_MAJOR_MINOR: str = "\([^"]*\)".*/\1/p' src/version.blood)"
baseline="$(sed -n 's/^pub const VERSION_BASELINE_COMMIT: str = "\([^"]*\)".*/\1/p' src/version.blood)"
starting="$(sed -n 's/^pub const VERSION_STARTING_PATCH: u64 = \([0-9][0-9]*\)u64.*/\1/p' src/version.blood)"
[[ -n "$major_minor" && -n "$baseline" && -n "$starting" ]] || {
  echo "version: cannot read baseline from src/version.blood" >&2
  exit 1
}
pkg_version="$(sed -n 's/^[[:space:]]*version: "\([^"]*\)".*/\1/p' package.blood | head -1)"
case "$pkg_version" in
  "$major_minor".*) ;;
  *) echo "version: package.blood version '$pkg_version' does not match src/version.blood '$major_minor'" >&2; exit 1 ;;
esac
main_ref=""
for ref in origin/main main; do
  if git rev-parse --verify "$ref" >/dev/null 2>&1; then main_ref="$ref"; break; fi
done
[[ -n "$main_ref" ]] || { echo "version: no main ref" >&2; exit 1; }
count() { git rev-list --first-parent --count "$1"; }
count_b="$(count "$baseline")"
head_sha="$(git rev-parse HEAD)"
if git rev-list --first-parent "$main_ref" | grep -qx "$head_sha"; then
  count_c="$(count HEAD)"
else
  base="$(git merge-base HEAD "$main_ref")"
  count_c="$(( $(count "$base") + 1 ))"
fi
patch=$(( starting + count_c - count_b ))
echo "${major_minor}.${patch}"
