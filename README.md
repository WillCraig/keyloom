# keyloom

Native editor for ZMK `.keymap` files. The first board is the Kinesis Advantage360 Pro.

Keyloom is a Rust app for **Mac, Linux and Windows first**: a GPUI window plus the `keyloom` command line, both on the byte-preserving core in `crates/keyloom-keymap`. **iPad is deferred, not dropped.** The SwiftUI iPad/Mac app is paused on the `swiftui-apple` branch, which is kept, and comes back after the desktop app and an early command-line release. Next up: the Windows check is now required (#45), and an early CLI release plus an AUR package for Arch and Omarchy (#50). See [`ROADMAP.md`](ROADMAP.md) for the plan and current status.

Milestone 1 opens a real Adv360 keymap, draws both halves from `info.json`, and saves a binding by splicing that span. The rest of the file, including comments and `#include` lines, stays byte for byte. Live ZMK Studio, firmware building through GitHub Actions, and `.uf2` bootloader flashing on iPad are part of the deferred Apple work (stubbed on `swiftui-apple`); see the ROADMAP.

## Build

Rust 1.100.1 (`rust-toolchain.toml`). On Linux, GPUI needs the libraries in `script/linux-gui-deps.sh`, including `mold`, which `.cargo/config.toml` uses as the linker. macOS keeps the system linker. A local debug build compiles dependencies at opt-level 1 without dependency debug info; workspace crates keep line tables only. Pull-request jobs pass `--profile ci`, which leaves those dependencies unoptimized so the check stays fast. The release profile uses fat LTO, one codegen unit, and strips symbols. Panic stays unwind, because GPUI catches a markdown-parser panic instead of exiting.

```sh
script/linux-gui-deps.sh
cargo run -p keyloom -- path/to/file.keymap
```

Put `info.json` next to the keymap. If it is absent, keyloom draws the bundled Adv360 layout and the status says so. A matching key count is not a confirmed board. The window title is `keyloom`. Undo and Redo put an earlier copy of the keymap back. Save writes that copy. An edit still changes one binding span. Zoom scales the board. Closing asks before discarding bytes that differ from the file on disk.

The same binary answers file commands for scripts and agents. `keyloom inspect`, `get`, `set`, `diff`, `validate`, `render`, and `import` share the keymap crate with the window. `set` splices one binding. `--dry-run` prints the result and does not write. `--json` prints one JSON document. Exit 0 is success, 1 is a keymap or file error, and 2 is a bad command line. `skills/keyloom/SKILL.md` is the agent skill. Bare `keyloom` opens the window and asks for a path. A path with no subcommand opens that file. `keyloom --json` with no command exits 2.

![Adv360 keymap open in keyloom](docs/open.png)

![The same keymap after changing the equals key to Q](docs/edited.png)

## Tests

The inner loop is one headless command. It does not open a window and it does not start Xvfb:

```sh
bash script/test.sh
```

That runs `cargo test --workspace --all-targets --features keyloom/test-support`. On GitHub Actions (`CI=true`) it adds `--profile ci`. Set `KEYLOOM_PROFILE=ci` or `KEYLOOM_PROFILE=dev` to force a profile. Pass extra cargo arguments after the script name, for example `bash script/test.sh search_enter`.

Lint and coverage stay separate:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --all-targets --features keyloom/test-support -- -D warnings
bash script/coverage.sh
```

`keyloom-keymap` is the byte-stable parser. Its tests are unit cases, `proptest` splice round-trips on the stock and mouse fixtures, bounded fuzz (arbitrary bytes, mutated fixtures, and truncated prefixes), `insta` snapshots, and the files under `fixtures/`. `keyloom` drives the editor through GPUI's test platform: open a keymap, select a key, search, press Enter, undo, redo, and save, then checks the view and the saved bytes. The same command snapshots CLI JSON, golden SVG and PNG renders, and runs `set`, `diff`, and `validate` against the stock and mouse keymaps. `skills/keyloom/SKILL.md` is checked against `keyloom help` and those commands.

`script/smoke.sh` is the one test that needs a display. It launches the real binary under Xvfb and checks that the screenshot contains the keycaps. The weekly fuzz workflow runs `cargo fuzz` against the parser for two minutes. It is not a pull-request check. How GPUI testing maps onto this suite is in `docs/headless-testing.md`. `AGENTS.md` is the loop for an agent changing the code.

## Branch protection

This repository is public, so GitHub-hosted minutes are free. Required checks, as they appear in the branch protection list:

| Check | What it runs |
| --- | --- |
| `ci / lint` | `cargo fmt --check`, clippy `--profile ci` `-D warnings` (pedantic, with the allows in `Cargo.toml`), `cargo deny`, `cargo machete`, `typos`, `actionlint` |
| `ci / test (ubuntu-latest)` | `bash script/test.sh` on a GitHub-hosted runner, with no display. Linux libraries are installed so GPUI can link. Xvfb is not started |
| `ci / test (macos-latest)` | the same headless suite, so the editor links and runs against AppKit |
| `ci / coverage` | `cargo llvm-cov --profile ci` for the workspace. The job fails when `keyloom-keymap` line coverage drops below `coverage-floor.txt`. The first measurement was 85.99% (448 of 521 lines). The floor is 85, that percentage rounded down. The lcov file is uploaded. |
| `ci / smoke` | `--profile ci` binary under Xvfb, screenshot artifact, keycap pixel check |

`ci / test (windows-latest)` runs the same suite and must pass; it is no longer allowed to fail. It has been green on every recent run, so add it to the required list when branch protection is turned on. `fuzz / fuzz parse` is weekly. `release / release (...)` builds a binary per OS on `main`, runs `keyloom validate` on the stock keymap with it, and uploads it as a workflow artifact. The Windows release must pass too. Publishing downloadable releases is planned in #50. Pull requests cancel older runs on the same branch. Workflows do not use path filters.

## Credits

What Clique does, and what keyloom still owes, is in `docs/clique-parity.md`.

The keymap bytes are the file. tree-sitter-devicetree parses them. The Adv360 layout and stock keymap come from Kinesis `Adv360-Pro-ZMK` (MIT). The mouse keymap is from Will Craig's branch of that repo. The other fixtures are MIT ZMK examples. UI is GPUI Kit 0.11.0 (Apache-2.0). See `THIRD-PARTY.md`.
