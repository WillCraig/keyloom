# Testing Keyloom without a display

Keyloom's pull-request suite runs on GitHub-hosted runners. `bash script/test.sh` is the command an agent runs locally. It covers the parser, the file commands, the render pictures, the agent skill, and the Rune editor window. It does not open a window or start Xvfb. The detailed Rune migration evidence and commands are in [`docs/rune-migration/HEADLESS.md`](rune-migration/HEADLESS.md).

## How the Rune editor is tested headlessly

Keyloom links the Rune UI library in `crates/keyloom-rune` into the default `keyloom` binary in `crates/keyloom`. The editor state machine (`state.rs`) owns opening, commit triggers, undo/redo, save, zoom, search, replace, close-dirty checks, layers, modifiers, quick layouts and the guide flag; the view modules build Rune elements from that state.

The integration tests in `crates/keyloom-rune/tests/` drive Rune's public `Runtime<Keyloom>` directly with no window or display. `tests/support/mod.rs` wraps the runtime in the vocabulary of the editor tests: `click(id)` calls `rt.click`, typing sends one `Key::Text` per character, `press(Key::Enter/Backspace)` sends key events, text fields are edited through the real focused `TextEdit`, `field_value` reads state, `label(id)` reads the element's accessible name/label, `rect(id)` reads geometry, and `focused_key()` reads `presented_focus_key()`. Tests settle frames with `rt.frame(0.0)`. Focus and element roles/labels/values/text are read from the rendered element tree that `Runtime::accessibility_json` and the `--tree` flag expose.

The 23 GPUI editor tests plus `changed_ends` from the pre-cutover implementation were ported name-for-name and assertion-for-assertion into `tests/parity_01_editing.rs`, `parity_02_layers_errors.rs`, `parity_03_welcome_board.rs` and `parity_04_replace_keyboard.rs`. The GPUI native close prompt was replaced by the custom `close-prompt` modal (`close-keep` / `close-discard`), and focus is checked through `presented_focus_key()` and element `focused`. The tests exercise the same flows: open a temp copy of the stock keymap, check the element tree, select keys, search, press Enter, undo/redo, save, layers, modifiers, quick layouts, replace, errors and the guide.

## IME and text fields under the headless runtime

`Runtime::ime(rune::Ime::Preedit(..) / Commit(..))` drives a real `TextEdit` composition in `tests/ime_fields.rs`. What headless proves:

- All five single-line inputs (`keymap-path`, `find-key`, `binding`, `layer-name`, `replace-path`) are text inputs with the expected labels, placeholders, widths and roles, and keep their own caret, selection, undo/redo and clipboard shortcuts.
- Live search reads the composed text: picks change while a preedit is active, before commit; commit updates committed text. The binding note follows preedit, and Enter during a preedit does not submit the Welcome path field.
- Each field isolates the board's history shortcuts: board Left/Right and Ctrl/Cmd-Z do not fire while a field is focused.

What this cannot prove is listed below under "What this suite does not claim".

## Headless binary tooling (`script/rune_smoke.sh`)

Debug and CI builds expose Rune's headless tooling flags through its default `devtools` feature. The default `keyloom` binary detects such an invocation before its file-command parser (`crates/keyloom-rune/src/tooling.rs`) and lets the Rune runtime consume the flags. Release builds leave Rune tooling off and link only the window plus the file commands.

```sh
# named scenes over the bundled Adv360 stock keymap
target/debug/keyloom --list-scenes
# welcome board finder modifiers quick replace guide close-prompt

# render a scene to a PNG and dump its element tree
target/debug/keyloom --scene board --snap /tmp/board.png --tree /tmp/board.json --scale 1

# scripted input proof on a temp copy of stock.keymap
target/debug/keyloom --script /tmp/script.json --tree /tmp/tree.json \
  --tree-at 'mark:selected+0.05,mark:typed+0.05' --snap /tmp/scripted.png --scale 1 \
  /tmp/keyloom-copy/stock.keymap
```

`script/rune_smoke.sh` builds `keyloom` if needed, runs all 8 scenes at 1240×760 RGBA, checks them with the stdlib-only `script/rune_smoke_check.py` (PNG signature/IHDR, unique colours, non-background share, gray standard deviation, tree element roles/labels/text/focus/inert/warnings), then runs a scripted select → type `&kp Q` → save → switch layer → undo proof on a temp copy of the stock keymap. It checks the per-mark trees and disk bytes (save splices one binding, undo does not write) and that the fixture sha256 is unchanged. No display or Xvfb is used. `tests/rune_smoke.rs` asserts the same binary behavior from `cargo test`.

## What `script/test.sh` covers

| Area | How |
| --- | --- |
| Parse and splice | Round-trip of the fixtures, `proptest` splices, truncated prefixes, arbitrary bytes, and one-byte mutations of stock and mouse |
| Editor | `keyloom-rune` integration suites drive `Runtime<Keyloom>`: parity 01–04 (24 ported tests), board, toolbar, layers, close modal, finder, fields, modifiers, quick, replace, machine guide, keyboard/focus, IME fields, parity gap suites, and the smoke/scene suite |
| Binary smoke | `keyloom` runs `--list-scenes`, 8 `--scene` PNG/tree snapshots, scripted select/type/save/layer/undo, and the dirty-close modal scripts |
| CLI | `insta` snapshots of inspect/get/set/diff/render JSON, plus a property test that `set`, `diff`, and `validate` agree with `KeymapFile` on stock and mouse |
| Render | Golden SVG of stock and mouse, and a checksum of the matching PNG. `keyloom render` draws those pictures in software; it does not ask the GPU |
| Skill | `skills/keyloom/SKILL.md` must keep listing the file commands, and those commands run on both Adv360 fixtures |

Linux CI runs that command on `ubuntu-latest` with the libraries from `script/linux-gui-deps.sh` installed and with `DISPLAY` unset. macOS CI runs the same command so the editor links and the suite executes against AppKit. Windows runs the same command and must pass. The headless tests do not need Metal, a window server or Xvfb.

## What this suite does not claim

- **Real OS input methods.** Headless `Runtime::ime` proves composition routing in Rune's text layer. It does not drive macOS `NSTextInputClient`, Windows IMM32 or Wayland `text-input-v3`, dead keys, candidate windows, reconversion, or the native OS clipboard. Those need a real keyboard and OS input method on each platform (tracked follow-up issue).
- **Native window chrome and accessibility bridges.** The element tree records roles, labels and focus; it is not a VoiceOver, Narrator or Orca pass, a title-bar/window-manager test, or a global-shortcut test. A real launch has been checked on macOS (process alive, no errors), but native accessibility APIs and Windows/Linux live-window verification are tracked follow-ups.
- **Live-window pixels and pointer visuals.** Headless scene snapshots are deterministic offscreen 1240×760 RGBA images checked structurally (colours, coverage, contrast) — they are not a pixel-perfect comparison against the old GPUI window. Real pointer hover/cursor pixels and live resize behavior are visual-only checks.
- **Release builds with tooling.** Release builds leave Rune's tooling off. The binary smoke uses the debug/`ci` profile, which enables Rune's `devtools` flag table; the release binary is checked for `--version`, the `validate` CLI path, and a brief launch.
- **ZMK Studio, flashing, and firmware builds.** Those commands are not in this tree. The skill tells an agent to stop.
- **Coverage-guided fuzzing on every pull request.** `script/test.sh` runs a bounded `proptest` and the truncated-prefix walk. The weekly `fuzz / fuzz parse` workflow runs `cargo fuzz` for two minutes on a nightly toolchain. That job is not required for a pull request.

`script/rune_smoke.sh` also runs in the `smoke nightly` workflow on a schedule and by manual dispatch only, not on pull requests.
