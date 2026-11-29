# keyloom

Native desktop editor for ZMK `.keymap` files. The first board is the Kinesis Advantage360 Pro.

Milestone 1 opens a real Adv360 keymap, draws both halves from `info.json`, and saves a binding by splicing that span. The rest of the file, including comments and `#include` lines, stays byte for byte. Live ZMK Studio, GitHub firmware builds, and `keymap.json` sync are later milestones and are not in this tree.

## Build

Rust 1.100.1 (`rust-toolchain.toml`). On Linux, GPUI needs the libraries in `script/linux-gui-deps.sh`, including `mold`, which `.cargo/config.toml` uses as the linker. macOS keeps the system linker. A local debug build compiles dependencies at opt-level 1 and keeps line tables only. Pull-request jobs pass `--profile ci`, which leaves those dependencies unoptimized so the check stays fast. The release profile uses fat LTO, one codegen unit, and strips symbols. Panic stays unwind, because GPUI catches a markdown-parser panic instead of exiting.

```sh
script/linux-gui-deps.sh
cargo run -p keyloom -- path/to/file.keymap
```

Put `info.json` next to the keymap. If it is absent, keyloom uses the bundled Adv360 layout. The window title is `keyloom`. Undo and Redo put an earlier copy of the keymap back. Save writes that copy. An edit still changes one binding span.

The same binary answers file commands for scripts and agents. `keyloom inspect`, `get`, `set`, `diff`, `validate`, `render`, and `import` share the keymap crate with the window. `set` splices one binding. `--dry-run` prints the result and does not write. `--json` prints one JSON document. Exit 0 is success, 1 is a keymap or file error, and 2 is a bad command line. `skills/keyloom/SKILL.md` is the agent skill. A path with no subcommand still opens the window.

![Adv360 keymap open in keyloom](docs/open.png)

![The same keymap after changing the equals key to Q](docs/edited.png)

## Tests

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --all-targets --features keyloom/test-support -- -D warnings
cargo nextest run --workspace --all-targets --features keyloom/test-support
bash script/coverage.sh
```

`keyloom-keymap` is the byte-stable parser. Its tests are unit cases, `proptest` splice round-trips, `insta` snapshots, and golden files under `fixtures/`. `keyloom` has GPUI tests that open a temp keymap, select a key, replace or search for a binding, undo, and save. `script/smoke.sh` launches the real binary under an X server and checks that the screenshot contains the keycaps.

The weekly fuzz workflow runs `cargo fuzz` against the parser for two minutes. It is not a pull-request check.

## Branch protection

This repository is public, so GitHub-hosted minutes are free. Required checks, as they appear in the branch protection list:

| Check | What it runs |
| --- | --- |
| `ci / lint` | `cargo fmt --check`, clippy `--profile ci` `-D warnings` (pedantic, with the allows in `Cargo.toml`), `cargo deny`, `cargo machete`, `typos`, `actionlint` |
| `ci / test (ubuntu-latest)` | `cargo nextest --cargo-profile ci` for the library and the GPUI interaction test |
| `ci / test (macos-latest)` | the same nextest suite |
| `ci / coverage` | `cargo llvm-cov --profile ci` for the workspace. The job fails when `keyloom-keymap` line coverage drops below `coverage-floor.txt`. The first measurement was 85.99% (448 of 521 lines). The floor is 85, that percentage rounded down. The lcov file is uploaded. |
| `ci / smoke` | `--profile ci` binary under Xvfb, screenshot artifact, keycap pixel check |

`ci / test (windows-latest)` runs the same suite and is allowed to fail until GPUI links there. Do not require it yet. `fuzz / fuzz parse` is weekly. `release / release (...)` builds a binary per OS on `main` and uploads it. The Windows release is allowed to fail. Pull requests cancel older runs on the same branch. Workflows do not use path filters.

## Credits

What Clique does, and what keyloom still owes, is in `docs/clique-parity.md`.

The keymap bytes are the file. tree-sitter-devicetree parses them. The Adv360 layout and stock keymap come from Kinesis `Adv360-Pro-ZMK` (MIT). The mouse keymap is from Will Craig's branch of that repo. The other fixtures are MIT ZMK examples. UI is GPUI Kit 0.11.0 (Apache-2.0). See `THIRD-PARTY.md`.
