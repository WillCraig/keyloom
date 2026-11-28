#!/usr/bin/env bash
# Measure keyloom-keymap line coverage and fail when it drops under the floor.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
mkdir -p target
cargo llvm-cov --profile ci --workspace --all-targets --features keyloom/test-support \
  --json --output-path target/cov.json
# `report` does not reuse the profile from the command above. Without
# `--profile ci` it looks for objects under target/llvm-cov-target/debug.
cargo llvm-cov report --profile ci --lcov --output-path target/lcov.info
python3 - "$root/coverage-floor.txt" "$root/target/cov.json" <<'PY'
import json
import sys
from pathlib import Path

floor = float(Path(sys.argv[1]).read_text().strip())
report = json.loads(Path(sys.argv[2]).read_text())
count = 0
covered = 0
for data in report["data"]:
    for item in data["files"]:
        name = item["filename"].replace("\\", "/")
        if "/keyloom-keymap/" not in f"/{name}":
            continue
        lines = item["summary"]["lines"]
        count += lines["count"]
        covered += lines["covered"]
if count == 0:
    raise SystemExit("no keyloom-keymap lines in the coverage report")
percent = 100.0 * covered / count
print(f"keyloom-keymap line coverage {percent:.2f}% ({covered}/{count}), floor {floor:.0f}%")
if percent + 1e-9 < floor:
    raise SystemExit("coverage is below coverage-floor.txt")
PY
