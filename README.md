# keyloom

Native editor for ZMK `.keymap` files. The first board is the Kinesis Advantage360 Pro.

Keyloom is a [Blood](https://github.com/anomalyco/blood) app for **Mac and Linux** (Blood v0.0.19 marks Windows experimental, so Windows is not a tested build yet): a native Blood `ui` window plus the `keyloom` command line, both on the byte-preserving core in `src/`. This branch converted the app from Rust + Rune to Blood v0.0.19; see [`docs/blood-conversion.md`](docs/blood-conversion.md). **iPad is deferred, not dropped.** The SwiftUI iPad/Mac app is paused on the `swiftui-apple` branch, which is kept, and comes back after the desktop app and an early command-line release. See [`ROADMAP.md`](ROADMAP.md) for the plan and current status.

Milestone 1 opens a real Adv360 keymap, draws both halves from `info.json`, and saves a binding by splicing that span. The rest of the file, including comments and `#include` lines, stays byte for byte. Live ZMK Studio, firmware building, and `.uf2` bootloader flashing are deferred; see the ROADMAP.

## Build

Requirements: Blood v0.0.19 (`~/.blood/bin/blood`), Clang 16+, and the Linux libraries from `script/linux-gui-deps.sh` (Wayland, XCB, Vulkan, xkbcommon, FreeType, HarfBuzz). With no flags, the script also installs the wgpu-native v29 headers and shared library into `/usr/local` so the native `ui` renderer builds and opens a real window; `--link-only` skips the renderer and runtime packages for headless CI. On Linux, Blood's native C link passes `-fno-gnu-inline-asm` and `-std=c23`; the `ui` package's Linux shell records `.deplibs` with GNU assembly, so `script/blood-cc.sh` wraps Clang and `script/test.sh` / `script/smoke.sh` select it automatically.

```sh
export PATH="$HOME/.blood/bin:$PATH"
script/linux-gui-deps.sh
blood build keyloom.main -o ./keyloom
./keyloom path/to/file.keymap
```

`package.blood` builds the default `keyloom` binary (file commands and the native Blood `ui` window). `src/` holds the parser, model, catalog, layout, renderer, CLI, state machine and window; `tools/firmware_scenarios` builds the firmware scenario generator. Blood package dependencies (`ui`, `ui.app`) are locked in `package.lock`.

Put `info.json` next to the keymap. If it is absent, keyloom draws the bundled Adv360 layout and the status says so. A matching key count is not a confirmed board. The window title is `keyloom`. Undo and Redo put an earlier copy of the keymap back. Save writes that copy. An edit still changes one binding span. Zoom scales the board. Closing asks before discarding bytes that differ from the file on disk.

The same binary answers file commands for scripts and agents. `keyloom inspect`, `get`, `set`, `diff`, `validate`, `render`, and `import` share the keymap core with the window. `set` splices one binding. `--dry-run` prints the result and does not write. `--json` prints one JSON document. Exit 0 is success, 1 is a keymap or file error, and 2 is a bad command line. `skills/keyloom/SKILL.md` is the agent skill. Bare `keyloom` opens the window and asks for a path. A path with no subcommand opens that file.

![Adv360 keymap open in keyloom](docs/open.png)

![The same keymap after changing the equals key to Q](docs/edited.png)

## Tests

The inner loop is one headless command. It does not open a window and it does not start Xvfb:

```sh
bash script/test.sh
```

That runs `blood check` and `blood test`. Pass extra arguments to `blood test` after the script name, for example `bash script/test.sh -k render`.

Before sending a change, also run the project lint (dependency-only advice from `ui`/`abi` is not part of the app tree):

```sh
blood lint src tools
```

`src/` tests cover the devicetree parser (fixtures, comments inside bindings, truncated prefixes, arbitrary bytes), byte-stable splices, layer edits, undo/redo, modifiers, quick layouts, whole-file replacement, physical layout geometry, the action catalog, SVG and PNG golden renders, CLI JSON contracts, editor state, the firmware scenario generator, and headless `ui.Scene` rendering of the welcome screen, board, previews and close modal. The editor tests also drive typed input, selection, IME preedit/commit, field undo, Enter-to-submit, focus choreography, modal dismissal and board shortcuts against the real `ui.TextField` controls. The golden SVG and PNG are compared to the snapshots in `tests/snapshots/` from `src/picture_tests.blood`.

`bash script/smoke.sh` builds the default `keyloom` binary and runs a real-binary smoke on a temp copy of the Adv360 kit: `--version`, `validate`, `inspect`, `get`, `set` (dry-run and write), `diff`, `render` SVG/PNG size checks and `import`; it verifies the fixture hash is unchanged. See [`docs/headless-testing.md`](docs/headless-testing.md). `AGENTS.md` is the loop for an agent changing the code.

## Branch protection

This repository is public, so GitHub-hosted minutes are free. Required checks:

| Check | What it runs |
| --- | --- |
| `ci / lint` | `blood check` and project `blood lint src tools` on Linux plus version-check (built binary reports the git-derived version) |
| `ci / test (ubuntu-latest)` | `bash script/test.sh` on a GitHub-hosted runner, with no display |
| `ci / test (macos-latest)` | the same headless suite on macOS |
| `ci / coverage` | the full headless suite (Blood has no line-coverage floor; the job name is kept for branch protection) |
| `ci / smoke` | `bash script/smoke.sh` against the built `keyloom` binary |
| `ci / firmware-build`, `ci / firmware-behavior`, `ci / firmware-artifacts` | real Adv360 ZMK builds and native behavior tests over keymaps generated by the Blood `firmware_scenarios` tool |

`release / release (...)` builds `keyloom` on `main` for Linux and macOS, checks `keyloom validate` on the stock keymap, and uploads workflow artifacts. Windows is not built until it can be tested. Publishing downloadable releases is planned in #50. Pull requests cancel older runs on the same branch. Workflows do not use path filters.

## Credits

What Clique does, and what keyloom still owes, is in [`docs/clique-parity.md`](docs/clique-parity.md).

The keymap bytes are the file. The Blood devicetree parser in `src/devicetree.blood` parses them. The Adv360 layout and stock keymap come from Kinesis `Adv360-Pro-ZMK` (MIT). The mouse keymap is from Will Craig's branch of that repo. The other fixtures are MIT ZMK examples. The native UI is Blood's first-party `ui` package (MIT, Copyright (c) 2026 Anomaly). See [`THIRD-PARTY.md`](THIRD-PARTY.md).
