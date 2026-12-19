# Headless testing the Rune Keyloom window

Audit date: 2026-12-18; cutover update 2026-12-19. Applies to the Rune editor
in `crates/keyloom-rune` on the pinned Rune rev
`c0dd5bae36d5f76eb437ba91a6dd8d1763adcf47` (see `PINS.md`). The default
`keyloom` binary (`crates/keyloom`) is the Rune editor; GPUI was removed in the
S13 cutover.

## Commands

All gates run locally without a display server or Xvfb:

```sh
# whole workspace: keyloom-keymap, keyloom (CLI + binary smoke), keyloom-rune
CARGO_BUILD_JOBS=4 bash script/test.sh

# Rune crate only (integration test binaries)
CARGO_BUILD_JOBS=4 cargo test -p keyloom-rune --all-targets

# lint gates
cargo fmt --all --check
CARGO_BUILD_JOBS=4 cargo clippy --workspace --all-targets -- -D warnings
cargo deny check

# headless binary scenes + scripted input proof (real default binary, no display)
bash script/rune_smoke.sh
```

## Rune tooling used by the default `keyloom` binary

Debug and CI builds with Rune's default features expose `--snap`, `--tree`,
`--script`, `--scene`, `--list-scenes`, `--at`, `--size`, `--scale`, `--fps`.
`crates/keyloom-rune/src/tooling.rs` detects these flags before the file-command
parser so the Rune runtime consumes them. Release builds do not enable Rune's
`tooling` feature: the flag table is empty, and the default release build is
the real desktop window plus the file commands with no tooling.

```sh
# list the named scenes
target/debug/keyloom --list-scenes
# welcome board finder modifiers quick replace guide close-prompt

# render a scene to a PNG and dump its element tree
target/debug/keyloom --scene board --snap /tmp/board.png --tree /tmp/board.json --scale 1

# open a keymap (never the real fixture if the script saves: use a temp copy
# with a sibling info.json and the bundled layout beside it)
target/debug/keyloom --script /tmp/script.json --tree /tmp/tree.json \
  --tree-at 'mark:selected+0.05,mark:typed+0.05,mark:saved+0.05,mark:layer1+0.05,mark:undone+0.05' \
  --snap /tmp/scripted.png --scale 1 /tmp/keyloom-copy/stock.keymap
```

Scenes are deterministic in-memory states over the bundled Adv360 stock keymap
(`fixtures/adv360/stock.keymap` with `fixtures/adv360/info.json`): `welcome`,
`board`, `finder` (key 0 selected, search `q`), `modifiers` (key 15 selected,
Left Shift toggled on), `quick` (Colemak preview open), `replace` (key 0 edited
to `&kp Q`, Reload-from-disk preview open), `guide` (first-run guide shown), and
`close-prompt` (dirty close modal open). A scene always replaces the initial
state, so the CLI ignores a path argument for `--scene` runs (even a
nonexistent one); scenes run over the bundled fixture state.

Snapshots are 8-bit RGBA PNGs at `points × scale` (default 1240×760 points,
scale 2 → 2480×1520; `--scale 1` → 1240×760). `script/rune_smoke_check.py` is a
stdlib-only PNG/tree checker: PNG signature + IHDR (8-bit, colour type 6),
unique colours > 1, non-background pixel share, gray standard deviation, and
`--tree` element assertions (role, accessible name/label, text, focused,
inert, viewport, warnings).

## Scripted input proof (verified)

`script/rune_smoke.sh` writes this script into a temp directory, runs the
default `keyloom` binary on a temp copy of the stock keymap (never the fixture),
and checks the per-mark tree dumps and disk bytes:

```json
{
  "events": [
    {"t": 0.10, "type": "tap", "key": "key-0"},
    {"t": 0.35, "type": "mark", "name": "selected"},
    {"t": 0.45, "type": "key", "name": "a", "cmd": true},
    {"t": 0.60, "type": "type", "text": "&kp Q", "every": 0.03},
    {"t": 0.90, "type": "mark", "name": "typed"},
    {"t": 1.00, "type": "tap", "key": "save"},
    {"t": 1.25, "type": "mark", "name": "saved"},
    {"t": 1.35, "type": "tap", "key": "layer-1"},
    {"t": 1.60, "type": "mark", "name": "layer1"},
    {"t": 1.70, "type": "tap", "key": "undo"},
    {"t": 1.95, "type": "mark", "name": "undone"}
  ]
}
```

What the trees and disk prove:

| Mark | `key-0` | `binding` | `status` | Focus |
| --- | --- | --- | --- | --- |
| selected | `Base key 0: Equals` | `&kp EQUAL` | `Open` | `binding` only |
| typed | `Base key 0: Equals` (uncommitted) | `&kp Q` | `Open` | `binding` only |
| saved | `Base key 0: Q` | `&kp Q` | `Saved` | `binding` only |
| layer1 | `Kp key 0: Equals` | `&kp Q` | `Saved` | `binding` only |
| undone / final | `Kp key 0: Equals`, layer-1 active fill `#e2a14aff` | `&kp Q` (stale field: layer switch cleared selection) | `Undone. The file on disk is unchanged.` | `binding` only |

On disk the temp copy changes from 5155 to 5151 bytes: the `EQUAL` token of
the first base key at byte 733 (the first differing byte; `&kp EQUAL` starts at
byte 729) becomes `Q`, and Undo does not write. The fixture
`fixtures/adv360/stock.keymap` keeps its sha256. A second scripted test in
`crates/keyloom/tests/rune_smoke.rs` covers the dirty Close button modal (`close-prompt`,
`close-keep`) and Keep-open dismissal on the real binary; the Discard latch,
Escape, and click-outside dismissal are covered headlessly in
`tests/close.rs`.

## Headless test harness (`tests/`)

`crates/keyloom-rune/tests/support/mod.rs` wraps Rune's public `Runtime` API in
the vocabulary of the original editor harness: `click(id)` → `rt.click`, typing → `Key::Text` per
character, `press(Key::Enter/Backspace)`, `replace_field`, `field_value`,
`label(id)` → `ElementInfo.accessible_name`/`label`, `rect(id)` →
`ElementInfo.rect`, `focused_key()` → `rt.presented_focus_key()`, plus temp
Adv360 fixture helpers (all under the system temp directory, never user files).
Text fields are edited through the real focused `TextEdit`; values are read
from state (`field_value`) and the rendered element tree (`--tree` / element
`text` in smoke tests).

The 23 original editor tests plus the plain `changed_ends` test were ported
name-for-name in `tests/parity_01_editing.rs`,
`tests/parity_02_layers_errors.rs`, `tests/parity_03_welcome_board.rs`, and
`tests/parity_04_replace_keyboard.rs`. Focus is checked with
`presented_focus_key()` and `ElementInfo.focused`; the GPUI native
`pending_prompt`/`simulate_prompt_answer` pair is replaced by the custom modal
(`close-prompt` with `close-keep`/`close-discard`), Escape, and click-outside.

## IME: what headless proves and what it cannot

Headless tests can drive a real `TextEdit` composition through
`Runtime::ime(rune::Ime::Preedit(..) / Commit(..))`. What they prove here:

- The five single-line inputs (`keymap-path`, `find-key`, `binding`,
  `layer-name`, `replace-path`) are `text_input`s with the right labels,
  placeholders, widths and roles.
- Live search reads the composed text (`TextEdit::display()` splices the
  preedit at the selection, mirroring GPUI's `value()` which includes marked
  text): pick-0 changes while a preedit is active, before `Commit`; Commit
  places the text in `search.text`. While a preedit is active Rune swallows
  Escape as an IME key (it does not cancel); ending the composition with an
  empty `Ime::Preedit("", None, [])` cancels it without changing committed
  text. GPUI's scripted Escape path instead commits marked text, so real-IME
  Escape ordering is part of the blocked OS check.
- The binding note follows preedit (`Left shift+Q` appears before commit),
  `Commit` changes only the field text (keymap bytes still change only on the
  next commit trigger such as clicking another key, and disk is never written
  until Save), and Enter during a preedit does not submit the Welcome path
  field.
- Each field keeps its own caret, selection, undo/redo and clipboard shortcuts;
  board Left/Right/Ctrl-Z do not fire while any field is focused.

What headless tests **cannot** prove, and therefore needs a real keyboard and
OS input method (tracked follow-up; not a cutover blocker per Will's default):

- Actual OS IME bridges: macOS `NSTextInputClient`, Windows IMM32, Wayland
  `text-input-v3`, dead keys, candidate windows, reconversion, and the native
  clipboard integration on each platform.
- Native macOS/Windows window chrome, menu bar behaviour from the platform,
  native accessibility bridges (NSAccessibility / UI Automation), and the
  macOS `{cmd, logo}` host modifier shape on a real host (the chord logic is
  tested headlessly by simulating `KeyPlatform::Mac` with that shape).
- Real pointer cursor rendering and hover visuals (headless tests assert the
  runtime `Cursor` state and that keycaps/layer tabs have no custom hover
  fill).
