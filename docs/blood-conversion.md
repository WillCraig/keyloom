# Blood conversion plan

Blood v0.0.19 is installed at `~/.blood/bin/blood`. This branch converts
keyloom from Rust + Rune into one Blood package so the desktop window, the
file-command CLI, the byte-preserving keymap core and the tests all come from
`.blood` sources. The fixtures under `fixtures/` and the public data stay as
they are; the file bytes remain the source of truth.

## Why the whole app moves

- Blood has native UI (`pkg/ui` + `pkg/ui.app`) on macOS, Linux and Windows,
  so the Rust window and the Rune runtime have no remaining job.
- A single package keeps the map parser, editor state and CLI in one
  language and removes the Rust/Cargo/Rune toolchain from the repo.
- The CLI's observable contract stays put: commands, exit codes, JSON key
  order, text output, byte-stable splices and atomic saves. Existing golden
  SVG/PNG pictures and fixture round-trips stay the acceptance evidence.

## Layout

```
package.blood              one package, name "keyloom"
src/
  bundled.blood            embedded Adv360 stock keymap + info.json
  devicetree.blood         devicetree lexer/parser with byte spans
  keymap.blood             KeymapFile, layers, validation, splicing, saving
  layout.blood             info.json physical layout + geometry
  labels.blood             keycap labels and binding tokens
  catalog.blood            searchable plain-language binding catalog
  modifiers.blood          modifier set and one-binding modifier edits
  history.blood            undo/redo snapshots
  quick.blood              quick layout previews/apply
  replace.blood            whole-file replacement preview/apply
  picture.blood            SVG + PNG renderer (same pixels/bytes as today)
  version.blood            git-derived MAJOR.MINOR.PATCH + short SHA
  cli.blood                inspect/get/set/diff/validate/render/import
  state.blood              editor state machine (files, fields, previews)
  app.blood                Blood UI window (welcome, toolbar, board, finder,
                           guide, layer/quick/replace panels, close prompt)
  main.blood               entry point: tooling/UI vs file commands
  *_tests.blood            native Blood tests
```

## Conversion phases

1. **Skeleton + embedded fixtures + parser.**
   Port the devicetree boundary with a hand-written Blood scanner/parser that
   records exact byte ranges for `keymap`, layers and bindings, rejects bad
   UTF-8/syntax, keeps comments inside bindings and tolerates real ZMK files.
   Embed the bundled Adv360 keymap/layout so a built binary has no runtime
   file dependency for those fallbacks.
2. **Core model.** Port `KeymapFile`, `Layer`, directives, layout parsing and
   geometry, labels, catalog, modifiers, quick layouts, replace previews,
   history and atomic write-if-unchanged saving. Port the Rust test matrix:
   fixture round-trips, splice isolation, comments, layer fill/rename/clear,
   undo/redo, modifiers, quick/replace, layout geometry and catalog search.
3. **CLI + pictures.** Port every command and its exact JSON shape/order,
   human text, exit codes and dry-run/write rules. Port the SVG/PNG renderer
   byte-for-byte (minimal PNG with stored deflate blocks, CRC/Adler) and
   compare against the existing golden SVG and PNG FNV snapshots.
4. **Editor state + window.** Port `EditorState`/`Keyloom` logic first with
   headless tests, then the `pkg/ui` window: welcome path, toolbar/layer tabs,
   undo/redo/save/zoom/close, guide, layer actions, quick/replace bars and
   previews, physical board with selected key and binding labels, finder with
   live picks, modifier row, binding field/note, status/report line and the
   unsaved-close modal. Use Blood's `Runner` close hook for the close prompt.
   Keep the same visible palette and layout intent (1240x760, dark, scrollable
   board). Headless tests drive state and hit-testing; `blood build` proves
   the native window links.
5. **Tooling and parity tests.** Replace `script/test.sh` with Blood's native
   test loop, port smoke/fixture checks and CLI behavioural tests to Blood,
   update the skill/README/AGENTS/ROADMAP/CI references from Rust/Rune to
   Blood. Keep the version rule: derive version at runtime/build from git and
   expose `--version`/`--json`.
6. **Cutover cleanup.** Remove the Rust crates, Cargo manifests/lock,
   tree-sitter/Rune dependencies and dead Rune tooling once Blood tests and
   build are green. Keep fixtures, CLI skill and license/third-party notes
   accurate. Update `.github/workflows` to install/use Blood and run
   `blood test` + `blood build`; remove Rune-only workflows/jobs. Commit and
   push at each green milestone.

## Decisions and checks

- **Parser:** no devicetree `.bstb` grammar ships with Blood, so implement a
  focused devicetree parser in Blood. It matches the Rust parser's observable
  model: nested nodes, named properties, `<...>` integer cell lists, comments,
  preprocessor include/define directives and byte spans. Syntax errors fail
  closed; `replace_binding*` reparses and verifies every byte outside the
  splice and every other binding.
- **Pictures:** keep the same SVG text and stored-deflate PNG algorithm so
  golden output remains comparable. The render and CLI golden snapshots in
  `tests/snapshots/` are referenced by the Blood tests.
- **UI dependency:** `ui` + `ui.app` with the documented `allow_ffi` and
  callback grant. Local Linux clang 23 needs a `-std=gnu23` compatibility
  wrapper for the ui package's GNU `.deplibs` asm (environment note, not a
  source change); Blood VM tests run without linking. Default builds on
  supported toolchains use the normal `BLOOD_CC`.
- **Version:** read git in `version.blood` (`git rev-list --first-parent
  --count`, baseline commit, `starting_patch`, MAJOR.MINOR from a checked-in
  constant/manifest). Fallback without git is `MAJOR.MINOR.0+unknown`, same as
  before. `--version` prints `keyloom X.Y.Z (sha)`.
- **Done:** every phase checked by `blood test`, `blood check`, `blood lint`,
  `blood build keyloom.main` (with local clang flag workaround documented),
  fixture hashes unchanged, old CLI smoke cases green, and commit pushed on
  `blood-conversion`.

## Status (2026-12-22)

All six phases are complete on `blood-conversion`, and the follow-up parity pass closed the remaining UI and lint gaps. The resulting tree has one Blood package at the root (`package.blood`, `src/`), the `tools/firmware_scenarios` companion package, and no Rust/Cargo/Rune source. `bash script/test.sh` runs `blood check` and 50 Blood tests; `bash script/smoke.sh` passes against the built binary; the SVG/PNG golden compares match the pre-conversion snapshots byte for byte; the firmware scenario manifest and all seven keymaps match the pre-conversion Rust output byte for byte; `blood lint src tools` reports zero findings. All five inputs use `ui.TextField` (select-all on key click, IME preedit/commit, Enter-to-submit, field undo/clipboard and focus tracking), the board paints rotated thumb keycaps, and the close modal is a blocking Escape/outside-click dialog. On Linux the scripts select `script/blood-cc.sh` as `BLOOD_CC` so the `ui` package's GNU `.deplibs` asm compiles. A native window needs wgpu-native v29 headers and `libwgpu_native.so`; the default `script/linux-gui-deps.sh` installs them to `/usr/local`, while this conversion host had no write access there and `ui` built its stub renderer, so live-window verification remains a manual/CI follow-up. Windows is left out of the headless test matrix and release build because Blood v0.0.19 marks Windows experimental.
