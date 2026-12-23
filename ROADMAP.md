# Keyloom Roadmap

Keyloom is a native editor for ZMK `.keymap` files. The working name is keyloom. The first board is the Kinesis Advantage360 Pro. The goal is Clique parity for that board, and then the things Clique leaves out, with less ceremony than a browser, a cable, and a serial-port prompt.

The `.keymap` bytes are the source of truth. A key change replaces one binding span. Comments, `#include` lines, `#define` lines, and the `behaviors` block stay where they were. Save writes the file that was opened. It does not flash the keyboard.

## Direction (updated 2026-12-22; original 2026-12-08)

**Blood first, desktop first.** Keyloom is now a [Blood](https://blood-lang.org/) v0.0.19 app (a native Blood `ui` window plus the `keyloom` command line) for **Mac and Linux**. Blood v0.0.19 marks Windows experimental; Windows is not a tested build yet. The full conversion from Rust + Rune to one Blood package landed on 2026-12-22: the CLI contract, byte-stable core, golden renders and editor behavior were ported with their tests. **iPad is deferred, not dropped:** the SwiftUI iPad/Mac app is paused on the `swiftui-apple` branch (kept, never deleted) and comes back after the desktop app and an early CLI release are out.

The byte-preserving Blood core in `src/` (devicetree parser, `KeymapFile`, layout, catalog, modifiers, history, quick/replace, pictures, CLI, state and native `ui` window) is the single source of truth for every UI. Tests include fixture round-trips, splice invariants, bounded arbitrary-byte/truncation checks, CLI contracts, golden SVG/PNG renders and headless `ui.Scene` rendering.

`docs/clique-parity.md` is the comparison with Clique, taken from public Kinesis and ZMK pages. Its "today" column describes the editor before search, undo, and the file commands. This file is the status. The parity doc is still the list of Clique behavior to match, and the reminder that keyloom writes its own sentences. `&kp` and `&mo` are the file format.

This file has two parts. Direction, Architecture, and Milestones & Status are the plan and the current status. The detailed file-mode product roadmap further below is the spec for the editor and the CLI: the splice rule, the search catalog, the file commands, and the slice specs. Read Milestones & Status for what is done now. A statement in the file-mode sections about what this tree does or does not contain describes an earlier baseline; where the two differ, Milestones & Status and the code on `main` win.

File-mode Next slices 1 to 9 shipped in the original editor, in slice order as #21, #22, #24, #25, #20, #23, #26, #27, and #44 (slice 9, replacing the open file with a keymap the person chooses); the cutover ported those behaviors and their tests to Rune, and the 2026-12-22 Blood conversion ported them again with the CLI and render goldens. Headless editor, CLI, and skill tests (#19) and the Advantage360 Pro firmware safety gates (#32, `docs/firmware-safety.md`) also landed after the file-mode text was written. Later topics that appear in both parts, such as ZMK Studio, `macros.dtsi`, behaviors, and firmware, are kept in both places on purpose: the checklists give the status and the file-mode text keeps the fuller spec. The detailed file-mode sections below keep the original acceptance wording; the behavior is now covered by the Blood test suite (`bash script/test.sh`).

## Architecture

- **Core parser & splicer (`src/devicetree.blood`, `src/keymap.blood`, `src/*.blood`)**: pure Blood, byte-span devicetree parsing and splicing, 100-step undo/redo byte snapshots, `info.json` KLE layout math, plain-language action catalog, modifier combo synthesis, quick-layout diff previews, SVG/PNG renderer and git-derived version.
- **Desktop app and CLI (`src/cli.blood`, `src/state.blood`, `src/app.blood`, `src/main.blood`)**: one Blood package builds the default `keyloom` binary with `inspect`, `get`, `set`, `diff`, `validate`, `render`, `import`, `--version` and the native Blood `ui` window. A headless CLI release is part of the early release (#50).
- **CI**: GitHub-hosted runners only (public repository; never self-hosted). Tests run on Ubuntu and macOS with Blood; firmware scenario generation and ZMK firmware/behavior jobs run with the Blood `firmware_scenarios` tool. A release build runs per OS.
- **Deferred, Apple**: `crates/keyloom-ffi` (UniFFI bridge), `apps/keyloom-apple` (SwiftUI), `.github/workflows/apple.yml`, and `script/build-xcframework.sh` came in with #30 and live only on the paused `swiftui-apple` branch (kept, never deleted). Will decided on 2026-12-08 to remove them from `main` with a revert PR (#51) and to leave `swiftui-apple` as-is and documented. They are not part of the desktop plan.

## Milestones & Status

### Desktop first (current)
- [x] Blood editor on the shared core: file-mode slices 1 to 8, undo and redo, search, quick layouts, headless tests, the CLI, and the agent skill. Full conversion from Rust + Rune completed 2026-12-22.
- [x] Advantage360 Pro firmware safety gates (#32).
- [x] Windows tests and the Windows build passed on GitHub-hosted runners before the Blood conversion; Blood v0.0.19 marks Windows experimental, so after the conversion the test matrix and release build are Ubuntu/macOS only until Windows is validated.
- [ ] Windows check no longer allowed to fail, and added to branch protection (#45). The Blood conversion temporarily leaves Windows out of CI and release builds until it can be validated (Blood v0.0.19 marks Windows experimental).
- [x] `--version` (#43): reports the package version and the short git SHA.
- [x] The git-derived versioning rule (#47): PATCH is the first-parent commit count from `src/version.blood`; `keyloom --version` and `script/version.sh` report it.
- [ ] Early command-line release for Mac and Linux (Windows once validated) with checksums, plus an AUR package for Arch and Omarchy (#50).
- [x] Slice 9: replace the open file with another keymap (#44).
- [ ] `macros.dtsi` editor without a 12-macro cap, and structured editors for home-row mods, tap dance, and mod-morph, while preserving raw round-tripping.
- [ ] Live ZMK Studio on the desktop (see "Live Studio, then MCP" below).
- [x] Blood native `ui` window: replaced the Rust/Rune window on 2026-12-22 while preserving the 1240×760 editor, board, finder, modifiers, quick/replace previews, guide, close prompt and CLI. The board paints rotated thumb keycaps, all five inputs are real `ui.TextField`s (select-all on key click, IME preedit/commit, Enter-to-submit in Welcome/Find, field-local undo and clipboard), focus follows the old board/field rules, and the close modal is a blocking Escape/outside-click dialog focused on Keep open.

### Deferred: iPad / Apple (paused on `swiftui-apple`; #29, #49)

Parked on purpose, not dropped. The checklists below are kept as they were so the work can restart where it stopped.

#### Phase 0: Preservation & UniFFI Bridge
- [x] Preserve the Rust/GPUI Linux edition unchanged on the `linux` branch.
- [x] Create `crates/keyloom-ffi` UniFFI bridge with full session, layout, catalog, modifier, layer, quick-preview, and history APIs.
- [x] Add Rust integration tests for `keyloom-ffi` (`crates/keyloom-ffi/tests/ffi_bridge.rs`).
- [x] Add `script/build-xcframework.sh` to build `KeyloomFFI.xcframework` for macOS, iOS, and iOS Simulator and regenerate `keyloom_ffi.swift`.
- [x] Add GitHub-hosted macOS CI workflow (`.github/workflows/apple.yml`).

#### Phase 1: Multiplatform SwiftUI Editor (iPad + Mac Parity)
- [x] Document open/save via system document picker (`.fileImporter` / `.fileExporter`) with security-scoped URLs and no typed paths.
- [x] Optional sibling `info.json` layout loading with fallback to bundled Advantage360 layout and mismatch warnings.
- [x] Visual keyboard canvas rendering physical `info.json` geometry with zoom controls, pinch-to-zoom (`MagnifyGesture`), hover highlight, and quick-preview diff badges.
- [x] Layer list and layer editing: switch layers, rename display-name, fill reserved layers from an active layer, clear to `&trans` or `&none`, and base-layer reachability warnings.
- [x] Key inspector: plain-language search with ranked picks and Return-to-apply, 8-modifier toggle row (`Tap`, `Sticky`, `Hold then tap`), raw ZMK binding field with plain-language title/detail, and key-named validation errors.
- [x] Whole-layer quick layouts (QWERTY, Dvorak, Colemak, Alt/Gui swap, Function row, Transparent) with mandatory diff preview before splicing.
- [x] 100-step byte-exact Undo/Redo and unsaved-changes tracking.
- [x] SwiftUI `Commands` keyboard shortcuts for Mac menu bar and iPad hardware keyboards.
- [x] Apple Pencil 2 double-tap tool toggle (`Select` / `Stamp Transparent`) and Apple Pencil Pro squeeze palette / hover hooks (`@available(iOS 17.5, *)`).
- [x] First-run 4-step guide banner with dismiss persistence.
- [x] First-party `MetricKit` diagnostics subscriber (`DiagnosticsManager`).
- [x] SwiftPM unit tests (`KeyloomAppKitTests`) and deterministic XCUITest journeys (`KeyloomUITests`, zero sleeps, animations off).
- [ ] Run and verify macOS CI (`swift test` + `xcodebuild`), Mac XCUITest proof (10/10), and on-device iPad Air (4th gen) + Apple Pencil 2 verification.
- [ ] Add macOS unsaved-changes window-close prompt and split-pane/compact iPad layout polish.

#### Phase 2: Firmware Build & Bootloader Flashing
- [x] GitHub Actions workflow status/dispatch client (`GitHubActionsClient`) with Keychain-stored optional PAT.
- [x] `.uf2` magic-header validator and security-scoped bootloader drive writer (`BootloaderFlashWriter`).
- [x] `FirmwareFlashSheetView` UI for GitHub Actions builds and `.uf2` bootloader drive selection.
- [ ] End-to-end hardware test flashing Advantage360 Pro left/right halves via USB-C on iPad Air (Files bootloader volume) and Mac.
- [ ] Direct artifact `.zip` download & `.uf2` extraction inside the app (currently links directly to the GitHub Actions run artifacts page).

#### Phase 3: ZMK Studio Live Wireless Editing (CoreBluetooth)
- [x] Design stub (`ZMKStudioStub.swift`, `ZMKStudioStubSheetView.swift`) with GATT service/RPC UUIDs, transport protocol, and `&studio_unlock` safety audit.
- [ ] Implement `CBCentralManager` / `CBPeripheralDelegate` transport and ZMK Studio protobuf RPC framing.
- [ ] Bidirectional sync keeping `.keymap` bytes as the source of truth and blocking edits that remove the last `&studio_unlock` binding.


The earlier Phase 4 plan to retire `crates/keyloom` from `main` is cancelled. The other Phase 4 items (`macros.dtsi`, structured behavior editors) moved to Desktop first.


## File-mode product roadmap

The sections below are the file-mode roadmap in full, with headings moved down one level so they sit under this heading. Nothing substantive was dropped in the merge. The Shipped baseline and the Next bar describe the editor at the time of writing, before slices 1 to 8 landed; use Milestones & Status above for current status and this text for the behavior each slice was required to keep, including the done-when tests.

### How to read this

Shipped means the behavior is in this tree. Next is the file-mode work that makes an Advantage360 keymap easier to change than Clique. The order is the order to build. Each slice keeps the splice rule and lands with an interaction test. Later is named work that has not started. Live ZMK Studio and an MCP server are Later. Issue #4 named them, and that issue is closed. The file commands and `skills/keyloom/SKILL.md` from it are already shipped. Studio and MCP have no implementation in this tree.

The bar for Next: a person with `fixtures/adv360/stock.keymap` or `fixtures/adv360/mouse.keymap` can open it from the window, read the selected key in plain language, change it from search or a modifier row, move across keys from the keyboard, undo, fill the reserved Red layer and see a warning if that layer has no way back, preview a Colemak change, and save. The rest of the file is untouched. No cable is required. `keyloom set` still changes one binding.

### Shipped

#### Window

`keyloom <file.keymap>` opens a window titled `keyloom`, 1240 by 760. The bar shows the file name, one button per layer, Undo, Redo, Save, and a status line. An empty command line exits 2 with the usage text. There is no file picker.

The board is both halves and the thumb cluster. Positions come from a sibling `info.json` (`layouts.LAYOUT`). If that file is absent, the window uses the bundled Advantage360 layout in `fixtures/adv360/info.json` (76 keys) and does not say so. Keycaps rotate with their `info.json` rotation (the twelve thumb keys turn ±15°) while the legends stay upright, so the thumb clusters do not overlap and stay readable. The window scrolls. It does not zoom. Clicks hit the keycap elements. `PhysicalLayout::hit_test` is covered by the layout tests and is not what the window uses.

When every non-empty layer has the same number of bindings as the layout, a keycap shows `key_label` (`=`, `Bksp`, `Mo 2`, `·`). When a layer's length differs, the status line is `Layout has N keys and a layer does not`, and the keycaps show the `info.json` legends instead of the bindings. Reserved layers count as matching because they have no bindings. Their keycaps are blank. Clicking one sets the status to `No binding on this layer`.

The stock and mouse fixtures have eight layers. Four are active: Base, Kp, Fn, Mod. Four are reserved, with display names Red, Purple, Cyan, Yellow. The window can show every layer. Switching layers commits a pending binding edit, then clears the selection. Nothing in the tree adds, copies, renames, or clears a layer.

#### One key

Clicking a key copies its binding into the Binding field, selects that text, and focuses the field. The next typed characters replace the raw binding. Save writes the file. Undo and Redo do not. A rejected edit leaves the previous bytes in place and blocks the layer change, the key change, and the save that tried to commit it.

A binding is accepted when, after trim, it is non-empty, contains none of `< > ; { }` or a newline, and starts with `&` or an ASCII letter or `_`. A behavior keyloom names (`&kp`, `&mo`, `&lt`, and the rest of the table in `keymap.rs`) must also have exactly the arguments it takes — `&bt BT_SEL` takes two, the other `&bt` commands one — while an unknown behavior or macro keeps the permissive rule so a hand-written macro still round-trips. The splice reparses. The same layer count, the same binding text at that index, and the same bytes outside the span are required. Otherwise the error is `the edit did not parse back as the same binding`, `a binding must be a behavior or a macro call, with no < > ; or newline`, or a wrong-count message naming the behavior, such as `&mo wants 1 argument, got 0`. The status line shows that sentence. A failed save shows `Save failed:` and the OS error. Neither line names the layer or the key, and neither line says whether the file on disk changed.

`EditHistory` keeps the newest 100 full-file snapshots. A real edit drops the redo branch. Recording identical bytes does not. Undo and Redo put a snapshot back. A snapshot that does not parse is dropped and the current bytes stay. The buttons say Undo and Redo. There is no keyboard shortcut for them, and no previous or next key.

#### Search

The Find field matches a plain title, the detail sentence, the printed legend, and the binding text. Every word must appear. Ranking is exact title, then exact legend, then a title prefix, then anything else, and titles break ties. Enter applies the first hit. A click applies that hit. An empty query shows the eight featured actions, with Backspace first and "Same as the layer below" (`&trans`) included. A query returns at most eight hits. The placeholder is `backspace, equals, layer`. The hint under it is `Type a plain name. Save changes only the selected key.` Each hit's tooltip is its detail sentence. An operating-system note is part of that sentence (Left alt says it is also called Option on a Mac). Nothing is hidden by an operating-system filter.

The catalog can already insert:

- Letters A–Z, number-row digits, keypad digits, F1–F12
- Backspace, Delete, Enter, Escape, Tab, Space, caps lock, caps word
- The punctuation on the stock Base layer, and the arrows, Home, End, Page up, Page down
- Left and right Shift, Control, Alt, and Gui
- Hold layer 1, hold layer 2, hold layer 3, toggle layer 1, go to the base layer, transparent, do nothing
- Left, right, and middle click, and pointer move up, down, left, and right (`&mmv`)
- Bluetooth profile 1 (`&bt BT_SEL 0`) and clear Bluetooth
- Backlight toggle, brighter, dimmer, and indicator-light toggle
- Unlock programming (`&studio_unlock`) and bootloader

The featured set is Backspace, Delete, Enter, Escape, Left shift, Left control, Hold layer 2, and transparent.

The catalog has a group string on each row. The window does not show it. The selected key does not show the catalog title. The keycap stays the short label, and the field stays the raw binding. That is readable on a one-unit key. It is also why a selected `&mo 2` reads `Mo 2` on the cap and `&mo 2` in the field, while search calls the same binding "Hold layer 2".

These bindings are on the stock or mouse keymap and are not in the catalog. The keycap falls through to a raw-ish label (`BT 1`, `stp`, `Mb4`, `KP_PLUS`, `macro_ver`):

- `&bt BT_SEL 1` through `&bt BT_SEL 4` on the Mod layer
- `&stp STP_BAT` on the Mod layer
- `&mkp MB4` and `&mkp MB5` on the mouse Fn layer
- `&msc MOVE_X(-64)`, `&msc MOVE_X(64)`, `&msc MOVE_Y(64)`, and `&msc MOVE_Y(-64)` on the mouse Fn layer. The fixture comment calls the ±64 moves scroll
- Keypad operators on the Kp layer: `KP_NUM`, `KP_EQUAL`, `KP_DIVIDE`, `KP_MULTIPLY`, `KP_MINUS`, `KP_PLUS`, `KP_ENTER`, `KP_DOT`
- `macro_ver` on the Mod layer

`&sys_reset` is on the cradio corpus keymap. `key_label` already prints `Reset` for both `&sys_reset` and `&bootloader`. Search offers only bootloader.

`&lt` and `&sk` are labeled only in the generic way (`Lt` plus a key, or the behavior name). They are not search results. The stock `hm: homerow_mods` node is a hold-tap behavior in the `behaviors` block. The stock and mouse bindings never reference `&hm`. The window does not show that node.

There is no modifier row, no Dvorak or Colemak transform, and no "restore this other file".

#### What an edit leaves alone

The parser reads the keymap node and records `#include` and `#define` text. It does not rewrite them. The stock file's `behaviors` block, the `#include "macros.dtsi"` and `#include "version.dtsi"` lines inside it, and the cradio `conditional_layers` node survive because they sit outside a spliced span. Cradio home-row mods are `#define HRML` / `HRMR` calls stored as the binding text. They round-trip. They are not expanded. A binding that is not a leading `&` reference, including those calls and `macro_ver`, is still one span and can be replaced if the new text follows the edit rule.

There is no model of combos, tap dance, or mod-morph. None of the fixtures define those nodes. There is no editor for `macros.dtsi`. The include line is preserved. `macro_ver` is just a binding.

#### File commands

The same binary and the same keymap crate answer scripts and agents. `skills/keyloom/SKILL.md` tells an agent to dry-run, show the before and after, and refuse to flash. A path with no subcommand still opens the window.

| Command | What it does |
| --- | --- |
| `inspect` | Layers, display names, reserved flags, bindings, and short labels, as JSON or a one-line summary. |
| `get` | One binding. `--key` is a position, or a case-insensitive exact match on the binding, the short label, the `info.json` legend, or the second token. |
| `set` | Splices one binding. `--dry-run` prints the result and does not write. A failed edit does not write. |
| `diff` | Compares binding strings with a sibling or explicit `keymap.json`. Exact text. A missing file reports that there is nothing to compare. |
| `validate` | Exits 1 when a non-reserved layer has no bindings, when a layer length disagrees with sibling `info.json`, or when `keymap.json` disagrees. A missing sibling skips the length check, not treated as the bundled Advantage360 layout. |
| `render` | One SVG or PNG of every layer. SVG includes the layer title and the key label. PNG is the rectangles. A missing or mismatched layout becomes a grid. |
| `import` | Finds the one `.keymap` in the start directory or a subdirectory up to three levels down, skipping names that start with `.` and directories named `target`. `--out` copies those bytes. It does not copy `info.json` and it does not flash. Two keymaps is an error. |
| `help` | Prints the usage. `--json` and `--dry-run` may appear anywhere. |

Exit 0 means the command finished (`diff` stays 0 when the files differ). Exit 1 is a keymap or file error. Exit 2 is a bad command line. `keyloom studio` is exit 2 and the message `studio get/set is not available yet`. There is no `mcp` subcommand. Issue #4 is closed: the file commands and the skill from that issue are the part that shipped.

`diff` and `validate` never write `keymap.json`. A space-only difference is a mismatch.

#### Checks and builds

Pull requests run `blood check`, project `blood lint src tools`, and the git-derived version check (`ci / lint`), `script/test.sh` on Ubuntu and macOS, the full headless suite under the existing `ci / coverage` job name, and the built-binary headless smoke (`script/smoke.sh`) in `ci / smoke`. Firmware build/behavior/artifact jobs run with the Blood firmware scenario generator.

Pushing `main` builds `keyloom-linux-x86_64` and `keyloom-macos-aarch64` as workflow artifacts, and runs `keyloom validate` on the stock keymap with each one. Windows is not built until Blood Windows support can be tested. That workflow does not publish a download page and does not build keyboard firmware.

The corpus keymaps (corne, cradio, kyria, lily58, sofle) and `fixtures/synthetic/defines.keymap` round-trip and are valid CLI fixtures. `THIRD-PARTY.md` says they are test input, not product data. Opening one in the window without its own `info.json` draws the Advantage360.

### Next

File mode only. Each slice is one pull request with a Blood test that saves a temp copy and checks the bytes outside the edit. Update this file and the "today" column in `docs/clique-parity.md` in that same slice.

#### 1. The selected key, and the bindings the Adv360 files already use

The line beside Binding shows the catalog title and detail when the selected binding matches a row exactly. The keycap keeps the short label. The field keeps the raw text.

Add catalog rows, and matching short labels, for the bindings listed above that are already on the stock or mouse keymap:

- Bluetooth profiles 2–5, in the same voice as profile 1 (`&bt BT_SEL 0` is profile 1)
- Battery, for `&stp STP_BAT`. The sentence says this is the key that asks the keyboard. The window still has no battery level
- Mouse buttons 4 and 5
- The four `&msc` distances on the mouse Fn layer, called scroll because that file's comment calls them scroll. Another distance stays a raw binding
- The eight keypad operators on the Kp layer
- `macro_ver`, described as that call. The body stays in `macros.dtsi`

Add `&sys_reset` as "System reset", distinct from bootloader, because the labeler already collapses both to `Reset` and the cradio fixture uses `&sys_reset`.

Keep the cap of eight and the current ranking. Titles have to be the words a person types (`battery`, `bluetooth`, `scroll`, `keypad plus`) so the exact-title rank still wins. A query for `bluetooth` fits profiles 1–5 and clear inside the cap.

Done when an editor test opens the mouse keymap, selects `&mkp MB4`, shows a plain name, searches `battery`, applies `&stp STP_BAT`, and the bytes outside that span still contain the homerow behavior and `#include "macros.dtsi"`.

#### 2. Name the key when something fails

On a rejected binding or a failed save, the status names the layer display name and the key index, and says the file was not written. A length mismatch names each layer whose count is wrong and says the file was not written. A successful save still says the file was written.

The commit rule stays: a rejected field blocks key changes, layer changes, and save. The temp file in the interaction test stays byte for byte equal to the copy opened.

#### 3. Previous, next, undo, and redo from the keyboard

Previous and next move the selection across keys on the current layer that have bindings. They commit a valid pending edit the same way a click does. On a reserved layer there is no binding to select, and the status stays `No binding on this layer`.

Undo and Redo shortcuts call the same history as the buttons and still do not write the file. Enter in Find still applies the top hit.

Shortcuts apply when Find and Binding are not focused. Typing in Binding still replaces that binding. Typing in Find still searches. Taking those characters would fight the fields.

Done when an editor test moves off key 0 without a click, undoes with the shortcut, and Save writes the undone bytes.

#### 4. Open, zoom, and keep unsaved bytes

Bare `keyloom`, with no arguments, opens the window and asks for a keymap path, then uses `Editor::open`. `keyloom --json` with no command stays exit 2, so a script does not open a window. The CLI test that expects no arguments to exit 2 changes with this slice. The skill text changes with it: bare `keyloom` is the window, and an agent passes a subcommand.

When the sibling `info.json` is missing, the status says the bundled Advantage360 layout is in use. A 76-key file that is not this board must not look like a confirmed Advantage360.

Zoom scales the board. Both halves stay in the layout. Legends stay upright. The existing vertical scroll stays.

The window remembers the source it loaded or last saved. Undo can make the window differ from disk again, which is already true and easy to miss because the status then says `Undone`. When the sources differ, the status says the file on disk is unchanged. Closing the window asks before discarding that difference.

Done when an editor test opens a path from the empty window, zooms, undoes a saved edit, and the file on disk changes only after the next Save.

#### 5. A four-step guide

A short panel, in the window, with four steps that match the real controls: open a keymap, click a key, type a plain name such as `equals`, press Enter, then Save. The hint line under Find stays. Dismiss writes a local flag outside the keymap, so the next launch stays quiet and the keymap bytes do not change. The guide is not a manual and it does not mention USB.

#### 6. Layers, including the four reserved colors

`replace_binding` cannot fill Red, Purple, Cyan, or Yellow. Those layers have no spans. This slice splices a layer node that is already in the file: copy another layer's bindings into a reserved layer and drop `status = "reserved"`, rename `display-name`, or clear an active layer's bindings to `&trans` or `&none`. It does not insert a new layer node. A failed reparse restores the previous bytes, same as a rejected key edit. Bytes outside that layer node stay, including the `behaviors` block and every `#include`.

Stay inside the eight layer nodes the stock file already has. This slice has no control that inserts another node.

After a fill or a clear, scan the file's bindings for `&mo`, `&tog`, `&to`, and `&lt` that mention the layer. If the layer cannot be reached, or the file has no path back to layer 0, the status warns. The warning does not block the edit. A file the person already wrote that way still opens.

One layer action is one `EditHistory::record` of the whole file, so Undo returns the previous layer in one step.

Done when a test fills Red from Base, renames it, clears it to transparent, undoes all three, and the include lines and the homerow node are unchanged at each save.

#### 7. Modifiers on the selected key, still one binding

A row for the selected key: left and right Shift, Control, Alt, and Gui, and a style of tap, sticky, or hold-then-tap. It writes one binding the current parser accepts. The field shows that binding.

- Tap wraps the current `&kp` keycode with the `keys.h` forms the stock file already includes, nested in one `&kp`, for example `&kp LS(Q)` or `&kp LS(LC(Q))`.
- Sticky writes `&sk` and one modifier, for example `&sk LSHFT`. A second modifier stays on the tap form, and the status says sticky is one modifier.
- Hold-then-tap writes `&mt` and one modifier plus the key, for example `&mt LSHFT Q`, with the same one-modifier rule.

If the selected binding is not a plain `&kp` keycode, the row does not overwrite it until the person picks a style, and the status says the raw field is the editor for that binding. A result that fails the splice rule leaves the file untouched.

Done when a test turns Q into `&kp LS(Q)`, undoes it, and a neighboring `#include` is unchanged.

#### 8. Quick layouts, previewed before they splice

Each action lists the from/to bindings and waits. Cancel writes nothing. Apply is one history step. A failure on any key restores the original bytes.

- QWERTY, Dvorak, and Colemak use the `info.json` letter legend as the key's QWERTY position. A key changes only when its legend is a letter and its binding is `&kp` of that same letter. A letter that was already moved onto a thumb or a non-letter key stays. The preview lists every change and every letter key left unchanged.
- Alt and Gui swap exact `&kp LALT` with `&kp LGUI`, and `&kp RALT` with `&kp RGUI`, on the current layer.
- Function row copies `&kp F1` through `&kp F12` from the layer named `fn` onto the same indexes of the current layer, and leaves the `&tog` and `&mo` keys on that row. If the open file has no such Fn bindings, the action is unavailable.
- Transparent sets every binding on the current layer to `&trans`.

Done when a test previews Colemak on Base, cancels, asserts the file is unchanged, applies, and undoes back to the original bytes in one step.

#### 9. Replace the open file with a keymap the person chooses

Clique restores a factory image. Keyloom shows a diff against a second keymap the person picks, then replaces the open bytes on confirm. The bundled V3.0 stock keymap can be offered as that choice. The confirm copy says it is the stock file in the repo, not the firmware on the keyboard. One undo step. Cancel writes nothing. There is no silent wipe.

### Later

These are not started. Issue #4's studio and MCP items live here.

#### Live Studio, then MCP

`keyloom studio get` and `keyloom studio set` read and write a keyboard over ZMK Studio, using the same board and the same picker as the window. The subcommand today only exists so a request exits 2. File mode stays. A file Save stays a file write, including while a keyboard is connected, because a Studio write and a file write are different copies. The live slice refuses to remove the only unlock binding. The Advantage360 path in the parity doc is the Clique firmware, USB, on the left half. Bluetooth Studio is not established in this repo, so it is not part of that slice.

`keyloom mcp` would expose the file commands to an agent. It waits until those commands are the set worth freezing. Agents already have the CLI and the skill. Building either of these is a new slice, not a continuation of one that is open.

#### Write `keymap.json` on purpose

Comparison is shipped. Writing is not. A later slice can update `keymap.json` from the keymap, or the keymap from JSON, after a dry-run diff. The exact string compare stays available, so a spacing-only change can still be seen.

#### `macros.dtsi`

An editor that opens the included macro file, edits a macro, and splices a trigger binding into the keymap. No cap of twelve. String macros and delays belong here. Clique's double-click has no binding in the fixtures, so it waits for this slice rather than a made-up token. The Next row for `macro_ver` only inserts the call.

#### Behaviors, defines, and conditional layers

Show the stock `homerow_mods` node, the cradio `#define HRML` / `HRMR` lines, and the cradio `conditional_layers` node as themselves. A key edit does not rewrite them. A later, separate splice can change a tapping term or a define, with the same restore-on-failure rule. Hold-tap, mod-morph, and tap dance, when a file actually contains them, stay editable as raw bindings and get a plain sentence. They do not get disguised as simple keys.

Scroll distances other than the four in the mouse fixture, and any pointer behavior the file does not already contain, wait for a real binding in the tree.

#### Firmware

Commit the keymap to a config repo, start that repo's firmware build, and download the artifact. Still no flash command until the person asks. The release workflow that builds the keyloom binary is not this.

#### Other boards, Windows, and a download

The CLI already inspects, edits, and renders the corpus. The window is an Advantage360 editor until a sibling `info.json` matches. After the Next bar, ship layouts for other boards the same way: geometry from that board's `info.json`, bindings from the file, grid only when the length does not match. The corpus files stay fixtures.

The Windows tests and artifact passed before the Blood conversion; Blood v0.0.19 marks Windows experimental, so Windows is not built or tested after the conversion. Next: restore and validate a Windows build and check (#45), and publish a build a person can run without cloning the repo (#50).

### Decisions that stay

- The bytes are the file. There is no pretty-printer.
- Both halves stay on screen.
- Operating-system notes stay on the search result. They do not hide keys.
- The Advantage360 keymap has eight layer nodes.
- Picker sentences are keyloom's. Clique's wording and artwork stay on Kinesis's site.
- `deny.toml` does not allow GPL, so Zed's GPL editor crates cannot land here by accident.
- The agent skill keeps its rule: dry-run first, show the change, and do not flash.
