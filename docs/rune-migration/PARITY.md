# Rune migration parity matrix (Wave 0 audit)

Audit date: 2026-12-18. Base: `main` at `735130b8ab5bc7d07d0c553c2842ecfe8736c2eb`
(`Merge pull request #74 from WillCraig/t3/64183475`, 2026-12-17). This file is
documentation only; no code changed.

> **Implementation status (2026-12-18):** the Rune implementation
> (`crates/keyloom-rune`, first added alongside GPUI in PR #76 and then made the
> default `keyloom` window with GPUI removed in the S13 cutover) is tracked
> row-by-row in [§9](#9-rune-implementation-status-2026-12-19-cutover).
> The audit rows in sections 1–8 are preserved as written.

Every line reference below is in the base commit. Paths are relative to the
repository root. `crates/keyloom/src/editor.rs` is the only file that imports
`gpui_kit`; the keymap crate, the CLI, and the software picture renderer are
framework-free.

## 1. File classification (UI-free core vs GPUI view vs mixed)

LOC are `wc -l`. `tests~` is the approximate number of lines from the inline
`#[cfg(test)] mod tests` block to end of file, not a separate count.

| File | LOC | tests~ | Class | Why |
| --- | ---: | ---: | --- | --- |
| `crates/keyloom-keymap/src/lib.rs` | 27 | 0 | UI-FREE CORE | Module wiring and re-exports only. |
| `crates/keyloom-keymap/src/error.rs` | 35 | 0 | UI-FREE CORE | `ParseError`, `EditError`, `LayoutError` strings. |
| `crates/keyloom-keymap/src/history.rs` | 81 | 0 | UI-FREE CORE | `EditHistory`, 100 byte snapshots of the file. |
| `crates/keyloom-keymap/src/keymap.rs` | 1416 | 365 | UI-FREE CORE | tree-sitter parse, binding spans, splice/validate/reparse, layer fill/rename/clear, atomic checked write. |
| `crates/keyloom-keymap/src/label.rs` | 276 | 58 | UI-FREE CORE | `key_label`; the "Shift Q" spoken/label form lives here. |
| `crates/keyloom-keymap/src/layout.rs` | 196 | 27 | UI-FREE CORE | `PhysicalLayout` from `info.json`: rotation, centers, hit test, extent. |
| `crates/keyloom-keymap/src/modifiers.rs` | 221 | 0 | UI-FREE CORE | Modifier table, `ModifierSet`, `apply_modifier` (`&kp LS(...)`, `&sk`, `&mt`). |
| `crates/keyloom-keymap/src/quick.rs` | 259 | 0 | UI-FREE CORE | QWERTY/Dvorak/Colemak/Alt-Gui/function/transparent previews and apply. |
| `crates/keyloom-keymap/src/replace.rs` | 326 | 152 | UI-FREE CORE | Whole-file `replace_preview` diff + `apply_replace` stale guard. |
| `crates/keyloom-keymap/src/catalog.rs` | 1108 | 252 | UI-FREE CORE | Searchable action catalog, ranking, `describe_binding`, synthesized modifier descriptions. |
| `crates/keyloom-keymap/examples/firmware_scenarios.rs` | 544 | 94 | UI-FREE CORE | CI firmware scenario generator; depends only on the core crate + serde. |
| `crates/keyloom-keymap/tests/*.rs` | 1531 | 0 | UI-FREE CORE | roundtrip, property, fuzz, history, layers, model, modifiers, quick; all headless. |
| `crates/keyloom/src/cli.rs` | 987 | 0 | UI-FREE CORE | `launch`, 7 file commands (inspect/get/set/diff/validate/render/import), help/version, `Launch::{Ask,Gui,Finished}` seam; imports only std, `keyloom_keymap`, `serde_json`, `picture`. |
| `crates/keyloom/src/picture.rs` | 479 | 108 | UI-FREE CORE | Software SVG/PNG renderer for `keyloom render`; no GPU, no GPUI. |
| `crates/keyloom/src/editor.rs` | 3462 | 1669 | MIXED (GPUI view + editor state) | Sole GPUI file. Imports `gpui_kit` at lines 3-10; `Editor`/`Welcome` state, inputs (`Entity<InputState>`), and all view methods take `&mut Window`/`&mut Context<Self>`. Pure helpers inside it: `guide_flag_path` 1553-1558, `guide_is_dismissed` 1560-1562, `layout_mismatch_for` 1564-1586, `keys_word` 1588-1590, `history_chords` 1592-1598, `neighbor` 1610-1636, `load_layout` 1638-1651, `parse_keymap_file` 1655-1658, `prepare_open` 1660-1664, `desktop_options` 1666-1680. Lines 1794-3462 are 23 `#[gpui_kit::test]` cases + 1 plain `#[test]` (`changed_ends`). |
| `crates/keyloom/src/lib.rs` | 13 | 0 | MIXED (entry seam) | No GPUI import; declares `mod editor` and re-exports `editor::{run, run_ask}` (lines 12-13). |
| `crates/keyloom/src/main.rs` | 28 | 0 | MIXED (dispatch seam) | No GPUI import; `Launch::Gui`/`Launch::Ask` call `keyloom::run`/`run_ask` (lines 4-15). |
| `crates/keyloom/build.rs` | 228 | 0 | UI-FREE CORE | Build-time `KEYLOOM_VERSION` / `KEYLOOM_GIT_SHA` from git. |
| `crates/keyloom/tests/{cli,property,render_golden,skill}.rs`, `tests/common/mod.rs` | 1157 | 0 | UI-FREE CORE | CLI snapshots, CLI properties, render goldens, skill contract. |
| `fuzz/fuzz_targets/parse.rs` | 12 | 0 | UI-FREE CORE | Parser fuzz target. |

There is **no pure-view-only source file**. `editor.rs` is the entire GPUI
surface and also holds the editor state machine; the core crate is the only
byte-editing authority. `editor.rs` non-test code is 1793 lines (lines 1-1793)
and its tests are 1669 lines.

### Where "Shift Q" lives (not "LS(Q)")

- `crates/keyloom-keymap/src/label.rs:106-118` `wrapped_label`: unwraps `LS(Q)`
  with `unwrap_modifiers` (`label.rs:81-104`) and joins each modifier's
  `keycode_label(modifier.keycode)`; `LSHFT` maps to `"Shift"` at
  `label.rs:183` (also `label.rs:173-217` `named_keycode`).
- `crates/keyloom-keymap/src/label.rs:27-30`: the `&kp` arm calls
  `wrapped_label(code)` before `keycode_label`.
- `crates/keyloom-keymap/src/modifiers.rs:23-27`: `LSHFT` has `wrap: "LS"` and
  `label: "Left Shift"`.
- Keycap accessible text: `crates/keyloom/src/editor.rs:906-926` computes
  `plain` from `action_for_binding(binding).title`, falling back to
  `key_label(binding)`; then `accessible_label = "{key_place(index)}: {plain}"`
  (`editor.rs:925-926`), attached with `.role(Role::Button).aria_label(...)` at
  `editor.rs:933-934`. `key_place` is `editor.rs:181-190` (`"{layer} key {i}"`).
- Tests that pin it: `editor.rs:2269`
  (`"Base key 15: Shift Q"`) and `label.rs:256-257`
  (`"Shift Q"`, `"Shift+Ctrl Q"`). Commit `cdc423e` changed the test expectation
  from `"LS(Q)"` to `"Shift Q"`.
- Related but different string: the Finder binding note uses
  `describe_binding` (`catalog.rs:123-147`), whose title for `&kp LS(Q)` is
  `"Left shift+Q"` (`catalog.rs:1074-1076`, asserted in `editor.rs:2333`), and
  `Search "equals"` etc. depend on `catalog.rs:251-855` `ROWS` (79 rows).

## 2. Dependency list (with GPUI source/rev)

Workspace (`Cargo.toml`): resolver 2, members `crates/keyloom-keymap`,
`crates/keyloom`; excluded `fuzz`; edition 2024; rust 1.100.1
(`rust-toolchain.toml`). Lockfile has 861 packages and **zero git sources**.

| Crate | Dep | Source in `Cargo.lock` |
| --- | --- | --- |
| `keyloom-keymap` | `serde 1.0.230`, `serde_json 1.0.157`, `thiserror 2.0.21`, `tree-sitter =0.25.10`, `tree-sitter-devicetree =0.15.0` | crates.io registry |
| `keyloom-keymap` dev | `insta 1.49.0`, `proptest 1.12.0` | crates.io registry |
| `keyloom` | `gpui-kit =0.11.0`, `keyloom-keymap` (path), `serde_json 1` | `gpui-kit 0.11.0` crates.io registry |
| `keyloom` dev | `gpui-kit =0.11.0` features `test-support`, `insta 1`, `proptest 1` | crates.io registry |
| GPUI transitive | `gpui-pre 0.3.14`, `gpui-pre-platform 0.3.14`, and the `gpui-pre-*`, `gpui-fast-*`, `gpui-component*`, `gpui-kit-assets 0.11.0` crates | crates.io registry (no git rev; version-pinned) |

`gpui` is not fetched from GitHub: it is `gpui-kit =0.11.0` from crates.io,
which pulls `gpui-pre 0.3.14`. `keyloom`'s only UI dependency is that one line
(`crates/keyloom/Cargo.toml:16`, feature `test-support` at line 21).

Linux build notes: `.cargo/config.toml` forces `-fuse-ld=mold` on Linux;
`script/linux-gui-deps.sh` lists headers needed to link GPUI. Smoke
(`script/smoke.sh`) defaults to lavapipe Vulkan (`lvp_icd.json`) under Xvfb.

## 3. Rune baseline (read-only reference for capability column)

Fetched read-only from `github.com/anomalyco/rune` on 2026-12-18. Default
branch `dev` at `c0dd5bae36d5f76eb437ba91a6dd8d1763adcf47` (`git ls-remote`).
Rune README says: depend on `rune = { git = "https://github.com/anomalyco/rune",
rev = "<dev rev>" }`, pin a `dev` rev, and "requires no `[patch.crates-io]`
entries". (Issue #28's older note about five `[patch.crates-io]` forks is
outdated as of this audit.) Rune also publishes `rune-ui 0.0.0-dev.N`
snapshots, but the supported path is the git rev. `examples/hello` is a single
`AppSpec`/`view`/`El` app; `cargo run -p hello -- --snap hello.png --scene on`
and `Runtime` tests (`rt.find`, `pointer_down/up`, `rt.frame`, `presented`)
are headless.

Capability vocabulary used in the matrix (from Rune's `crates/rune/README.md`
and `docs/api-index.md` at that rev): `el/row/col/text/text_input`, `.key()`,
`.role()`, `.label()`, `.help()`, `.hover()`, `.cursor()`, `.on_press()`,
`.on_submit()`, `.on_edit()`, `El::single_line`, `El::placeholder`,
`El::select_all_on_focus`, `El::on_key` / `on_key_preview` /
`App::on_key_capture`, `App::on_close_request` / `CloseResponse`,
`El::modal` / `El::modal_tx` / `El::autofocus`, `El::scroll(ScrollSpec)` /
`El::scroll_xy`, `El::live_scale` / `El::absolute`, `El::help`, `Tx::focus`,
`Tx::copy`, `Tx::close_window`, `Tx::open_files` / `Tx::save_file`,
`Tx::popup_menu`, `Tx::announce`, `App::headless_runtime`, `--snap`, `--tree`,
`--script`, `Runtime::accessibility_json`, `El::on_drop_files`, `El::drag_out`.

## 4. Feature parity matrix

Difficulty scale:

- **Easy** — maps 1:1 to a Rune primitive (often just calling unchanged core).
- **Medium** — needs custom composition or careful behavior parity (focus,
  commit triggers, scroll bounds, close prompt).
- **Hard** — parity must be proven, not assumed: text/IME/clipboard/undo
  isolation, keyboard routing, and the 23-test GPUI harness port.
- **None** — UI-free core/CLI to preserve byte-for-byte; no Rune work.

| ID | Feature / behavior | Source file:line | Core/UI | Difficulty | Rune capability needed |
| --- | --- | --- | --- | --- | --- |
| A1 | Welcome screen (`keyloom` bare): heading "Open a keymap", path input, Open button, status | `crates/keyloom/src/editor.rs:1682-1763,1782-1792`; `main.rs:10-15` | UI | Easy | `col/text/Button`, `text_input` + `on_submit`, app state swap from Welcome to Editor |
| A2 | Welcome typed path: empty -> "Type a keymap path.", invalid -> error text, valid -> open Editor | `editor.rs:1706-1724`; `1655-1664` | UI (+core parse) | Easy | `TextEdit` value read, `std::fs`, conditional view by state |
| A3 | Editor root stack: guide, toolbar, layer actions, quick actions, replace actions, preview, replacement, board, finder | `editor.rs:1502-1551` | UI | Easy | `col()`, flex, `.grow(1)`, `.min_h(0.0)` |
| A4 | Window: single window, title "keyloom", 1240x760 windowed | `editor.rs:1666-1680,1765-1792` | UI | Easy | `AppSpec::new("keyloom", (1240.0, 760.0), ..)` / window options |
| A5 | Toolbar: file basename, layer tabs, Undo/Redo/Save/Zoom out/Zoom in/Close buttons, status | `editor.rs:1424-1489` | UI | Easy | `row()`, buttons with keys/labels, `role("status")` |
| A6 | Single status string; when bytes differ from disk append ". The file on disk is unchanged." | `editor.rs:37,210-218,1478-1487` | UI | Easy | state string + `text` with `.role("status").label(...)` |
| A7 | Layer tabs: display-name or node name, active highlight, click switches layer | `editor.rs:1108-1134,326-346` | UI | Easy | keyed `row()` items, `.on_press`, fill/label |
| A8 | Zoom out/in: x1/1.25 and x1.25, clamp 0.5..2.5; board/key sizes recompute | `editor.rs:44-46,696-699,889,928-939,1514,1544-1545` | UI | Medium | state scale + recomputed `absolute`/size (or `El::live_scale`); hit test must follow drawn rect |
| A9 | Close button + OS close interception: clean closes at once; dirty shows prompt "Discard unsaved keymap bytes?" / "The file on disk is unchanged." / Discard / Keep open | `editor.rs:174-178,701-734,1470-1477` | UI | Medium | `App::on_close_request` -> `CloseResponse`; `El::modal`/`modal_tx` custom dialog (or `MessageDialog`); `Tx::close_window` |
| A10 | No menu bar, no global shortcuts, no tray/deep-link/multi-window behavior | absent; `editor.rs:1666-1680` | UI | Easy | none; do not add `App::menu`, keep single window |
| B1 | First-run guide panel: four steps (`guide-step-1..4`), Dismiss button | `editor.rs:31-36,852-883` | UI | Easy | keyed text rows + button; `.label` per step |
| B2 | Dismiss guide: writes flag file, hides panel, failure -> status "Could not save the guide flag: ..." | `editor.rs:833-846,876-879` | UI | Easy | `.on_press` + `std::fs::write` |
| B3 | Guide flag path `.{name}.keyloom-guide` beside keymap; read on open; no flag on failure | `editor.rs:145,1553-1562` | UI (local fs) | Easy | unchanged pure helpers; `std::fs` |
| C1 | Layout discovery: sibling `info.json` if `is_file()`, else bundled `fixtures/adv360/info.json` | `editor.rs:1638-1651`; `layout.rs:24-46` | UI + core | Easy | `std::fs` + `PhysicalLayout::parse` reused |
| C2 | Bundled-layout note: status "The bundled Advantage360 layout is in use." (+ mismatch) | `editor.rs:43,196-208` | UI | Easy | state string |
| C3 | Layout mismatch status names each wrong layer and says file not written; reserved empty layers skipped | `editor.rs:1564-1590`; test `2692-2747` | UI | Easy | unchanged `layout_mismatch_for` logic in state |
| C4 | Unaligned board: shows layout legends instead of bindings; blank legend reads "unbound"; keys still 0..layout.len | `editor.rs:848-850,896-924` | UI | Easy | same geometry + label selection |
| C5 | Keycap geometry: absolute boxes at rotated centers, `UNIT=50`, `GAP=5`, `PAD=24` | `editor.rs:19-21,885-959`; `layout.rs:63-122` | UI (core math) | Easy | `El::absolute(left, top)`, fixed width/height, `PhysicalLayout` reused |
| C6 | Keycap paints: dark palette, `KEY`/`KEY_CHOSEN`, `ACCENT` border, `INK` text, rounded, centered | `editor.rs:22-29,930-955` | UI | Easy | `fill`, `border`, `radius`, text alignment |
| C7 | Click key: commits pending binding field or rejects; selects key, clears mods, sets binding text select-all, focuses binding | `editor.rs:251-292,952-954` | UI | Medium | `.on_press` -> state; `Tx::focus` + `TextEdit` selection (`select_all`); select-on-focus behavior |
| C8 | Keycap accessible name `"{layer} key {i}: {plain}"`, role Button; plain via catalog title then `key_label` (Shift Q) | `editor.rs:906-934`; `label.rs:5-57,106-118,158-217`; `catalog.rs:41-45` | UI + core | Medium | `El::role("button").label(...)`; `Runtime::accessibility_json` asserts; preserve label strings |
| C9 | Board vertical scroll (`overflow_y_scroll`), content sized to extent*unit+PAD*2 | `editor.rs:1529-1548` | UI | Medium | `El::scroll(ScrollSpec)` / `scroll_xy` with bounded height and `min_h(0.0)`; clip |
| C10 | Board inner size follows zoom factor | `editor.rs:1541-1546` | UI | Easy | width/height from state |
| C11 | Left/Right moves selection to previous/next binding-bearing key (numeric order, clamps at ends, skips missing); keeps focus on board | `editor.rs:294-324,1612-1636,1600-1607` | UI | Medium | focus-scoped `El::on_key`/`App::keymap`; must not fire when a text field has focus |
| C12 | Hover/cursor: pointer cursor on keycaps and layer tabs; no custom hover colors | `editor.rs:949,1123` | UI | Easy | `El::cursor(Cursor::Pointer)`; `.hover()` optional |
| C13 | Drag and drop: none on board or files | absent | UI | Easy | none; `El::on_drop_files`/`drag_out` not needed |
| D1 | Finder row: "Find" label, search input id `find-key` (w 280, placeholder "backspace, equals, layer", aria "Search keys") | `editor.rs:122-124,977-983` | UI | Easy | `text_input` + `.single_line()`, `.placeholder`, `.label`, `.key`, width |
| D2 | Search results recomputed from live field text during render (covers composition) | `editor.rs:124-133,736-750,1504` | UI + core | Medium | `TextEdit` in state + `on_edit`/render read; region/memo; keep `shown_query` cache semantics |
| D3 | Catalog search: empty -> featured (<=8); multi-word AND; rank title/legend/prefix; cap 8; synthesized descriptions | `catalog.rs:20-37,59-158,224-249,251-855` | Core | None | unchanged core call |
| D4 | Pick buttons `pick-0..`: title label, tooltip detail, click splices binding | `editor.rs:1038-1054,761-766` | UI | Easy | wrapped `row()`, buttons + `.help(detail)`, `.on_press` |
| D5 | Enter in search applies top match; no matches -> "No matching key"; no selected key -> "Select a key first" | `editor.rs:130-132,752-759,817-831` | UI | Easy | `El::on_submit` on single-line field + state status |
| D6 | Hint text "Type a plain name. Save changes only the selected key." (id/hint aria) | `editor.rs:30,984-990` | UI | Easy | `text().label(...)` |
| D7 | Binding row: "Binding" label + input id `binding` (w 360, placeholder "Binding", aria "Binding") | `editor.rs:111-112,1001-1007` | UI | Easy | `text_input` single-line + key/label |
| D8 | Binding note: `describe_binding(field)` -> title (`binding-name`) + detail (`binding-detail`); hidden if None | `editor.rs:1013-1036`; `catalog.rs:59-158` | UI + core | Easy | conditional text rows; core reused |
| D9 | Binding commit triggers: save, click key, layer change, style, fill/rename/clear, replace offer, pick; rejected edit names key, keeps bytes, refocuses field | `editor.rs:224-249,269-272,323-325,576-605,607-654,671-675,490-500,817-831` | UI | Medium | extracted state `commit_field`; Rune `TextEdit` value read; focus on reject |
| D10 | Text field keeps caret/selection/own undo; board Undo/Redo chords do not fire while find/binding field focused; uncommitted text survives undo | `editor.rs:48-56,768-801,3271-3283` | UI | Hard | Rune key routing steps (focused `TextEdit` owns undo/clipboard; `App::on_key_capture` must skip `tx.text_focused()`); verify selection/caret parity |
| D11 | Statuses: "No binding on this layer", "No matching key", "Select a key first" | `editor.rs:264-266,578-580,753-756,818-821` | UI | Easy | state status text |
| E1 | Modifier row: 8 toggle buttons id `mod-lshft` etc., label toggles "Left Shift on" | `editor.rs:571-574,1056-1071`; `modifiers.rs:23-64` | UI + core | Easy | keyed buttons, dynamic label, `.on_press` |
| E2 | Style buttons Tap / Sticky / Hold then tap write `&kp LS(...)`, `&sk LSHFT`, `&mt LSHFT Q`; one history step; refresh field | `editor.rs:576-605,1072-1095`; `modifiers.rs:134-183` | UI + core | Easy | buttons -> core `apply_modifier`; state refresh |
| E3 | Kept outcomes status: "The raw field is the editor for that binding.", "Pick a modifier.", "Sticky is one modifier.", "Hold-then-tap is one modifier." | `modifiers.rs:10-13,141-158`; `editor.rs:596-598` | Core (+UI status) | Easy | unchanged core strings; status text |
| E4 | Modifier parse/wrap order (outermost Shift through Gui) and reparse stability | `modifiers.rs:162-221` | Core | None | unchanged core |
| F1 | Layer actions: layer-name input id `layer-name` (w 160, placeholder/aria "Layer name") + Rename button | `editor.rs:118-121,342-344,623-638,1408-1418` | UI + core | Easy | `text_input` single-line + button -> core `rename_layer` |
| F2 | Rename validation: trims, rejects empty/quotes/backslash/newline/`<>;{}`; preserves reserved/status; error text is the binding-shaped sentence | `keymap.rs:364-403`; note message `369-371` | Core | None | unchanged core (keep the quirky message verbatim) |
| F3 | Fill-from buttons on empty layer: `fill-from-{i}` for each other non-empty layer, label "Fill from {name}" | `editor.rs:607-621,1362-1381` | UI + core | Easy | conditional keyed buttons -> core `fill_layer` |
| F4 | Clear buttons on non-empty layer: `clear-trans` "Clear to transparent", `clear-none` "Clear to none" | `editor.rs:640-654,1382-1398` | UI + core | Easy | buttons -> core `clear_layer` |
| F5 | LayerNotice warning when layer unreachable from base / no path back; status shows warning instead of "Edited" | `keymap.rs:56-76,662-710`; `editor.rs:656-669` | Core (+UI status) | Easy | core computes; UI shows string |
| F6 | Switching layer: commit field or abort; clears selection/preview/mods; sets layer-name field | `editor.rs:326-346` | UI | Medium | state method + programmatic `TextEdit` set value |
| G1 | Quick actions: QWERTY / Dvorak / Colemak / Alt/Gui buttons -> preview or status error | `editor.rs:1136-1160,354-375`; `quick.rs:58-111` | UI + core | Easy | row buttons -> core preview |
| G2 | Function row button shown only when `fn` layer has `&kp F1..F12` once each; copies onto current layer leaving `&tog`/`&mo` | `editor.rs:376-385,1161-1168`; `quick.rs:113-151,243-258` | UI + core | Easy | conditional button; core reused |
| G3 | Transparent button -> preview all `&trans` | `editor.rs:387-396,1169-1174`; `quick.rs:153-173` | UI + core | Easy | button -> core preview |
| G4 | Quick preview panel `quick-preview`: Cancel/Apply (`preview-cancel`, `preview-apply`), rows `preview-change-{i}` / `preview-keep-{i}`, status "Preview"/"Canceled"/"Nothing to change"/"Edited" | `editor.rs:348-427,1190-1232,1492-1500` | UI | Easy | keyed rows + buttons; state preview |
| G5 | Quick preview labels `"from -> to"` / `"from unchanged"` | `quick.rs:20-44` | Core | None | unchanged core |
| G6 | Quick apply: one splice, stale `from` -> Unstable, one history record | `quick.rs:175-191` | Core | None | unchanged core |
| H1 | Replace actions: path input `replace-path` (w 360, placeholder "Path to a .keymap file", aria "Replace from path"), Enter or "Replace from…" previews candidate; empty -> "Type a keymap path to replace from." | `editor.rs:134-144,432-452,1234-1258` | UI | Easy | `text_input` single-line + `on_submit` + button |
| H2 | "Restore bundled V3.0 stock" button: preview `fixtures/adv360/stock.keymap` (`include_str!`), source label names repo stock and "not the firmware on the keyboard" | `editor.rs:38-40,454-466,1259-1266` | UI + core | Easy | button + `include_str!` const, core parse |
| H3 | "Reload from disk" button: preview candidate parsed from last-loaded/saved `disk` snapshot, label "the file on disk (path)" | `editor.rs:470-483,1267-1274` | UI | Easy | button -> core parse + state |
| H4 | Offer replace: candidate must match current layout; commits pending field; identical -> "Nothing to change"; bad parse/missing -> "Replace failed: ... The file was not written."; mismatch -> "Replace: ..." | `editor.rs:432-511` | UI | Medium | state logic; file read errors; pending-field commit ordering |
| H5 | Replace preview panel `replace-preview`: Cancel / "Replace open keymap", `replace-source`, `replace-dest`, layer rows, first 40 binding rows (`REPLACE_ROW_CAP`), count summary, scrollable rows `max_h 180` | `editor.rs:41-42,1279-1360` | UI | Medium | `El::scroll` bounded-height list (`.min_h(0.0)`/max height), keyed rows |
| H6 | Apply replace: one history step, "Replaced", clamp layer, clear selection/preview/mods/fields; Cancel -> "Canceled"; stale preview -> error, panel stays | `editor.rs:513-569` | UI | Medium | state method + programmatic field value updates |
| H7 | Replace diff/labels/stale guard: layers pair by position, Added/Removed/Renamed, binding from/to labels, `identical`, `before` byte guard | `replace.rs:11-162` | Core | None | unchanged core |
| I1 | Undo/Redo toolbar buttons | `editor.rs:1443-1454,768-776` | UI + core | Easy | buttons -> state -> `EditHistory` |
| I2 | Board-scoped shortcuts: Left/Right, undo `cmd-z` (macOS) / `ctrl-z` (else), redo `cmd-shift-z` / `ctrl-shift-z`; context excludes Find/Binding fields | `editor.rs:48-56,1592-1608` | UI | Medium | Rune key routing: `App::keymap`/`El::on_key` on board or `App::on_key_capture` skipping `tx.text_focused()`; `Mods::cmd` maps ctrl on Linux/Windows |
| I3 | Undo/redo statuses: "Undone"/"Redone"/"Nothing to undo"/"Nothing to redo"/"Undo failed: {err}"; restore drops pending replace, clamps layer, updates binding field | `editor.rs:778-801`; `history.rs:59-80` | UI | Easy | state method + field refresh |
| I4 | EditHistory: 100 full-text snapshots, drops redo on real edit, identical edit no snapshot, unparseable snapshot dropped | `history.rs:9-80` | Core | None | unchanged core |
| I5 | Save: commit field; `write_if_unchanged(path, disk)`; on success set disk baseline and status "Saved"; undo after save leaves disk alone until next Save | `editor.rs:671-694`; `keymap.rs:466-528` | UI + core | Easy | button -> state -> core; `std::fs` only in core |
| I6 | Atomic save: sibling temp + fsync + rename + parent fsync; symlink resolved to target; permission bits preserved; read-only refused; external change/deletion refused as InvalidData "the file changed on disk since it was loaded" | `keymap.rs:441-612` | Core | None | unchanged core |
| I7 | Dirty test for close: current bytes != disk OR trimmed binding field != stored binding on selected key | `editor.rs:701-711` | UI | Easy | state helper |
| I8 | Save failure message: "{Base key 0: }Save failed: {error}. The file was not written." + dirty suffix; baseline not rolled forward | `editor.rs:684-691`; tests `2519-2569` | UI | Easy | state string |
| J1 | Five text entry points: `keymap-path`, `find-key`, `binding`, `layer-name`, `replace-path`; single-line editing, caret, selection, clipboard, own undo, backspace, IME | `editor.rs:111-144,979-983,1003-1007,1246-1250,1409-1413,1691-1693,1742-1746` | UI | Hard | Rune `text_input`/`TextEdit` (single_line, placeholder, selection, clipboard, paired IME bridges); parity proof incl. real IME, not just scripted input |
| J2 | Initial focus: Editor opens with board focused (tab_stop); Welcome opens with path field focused | `editor.rs:109,172,1691-1692` | UI | Medium | `Tx::focus` / `.autofocus()` on mount; focus restoration |
| J3 | Focus choreography: click key focuses Binding and selects all; keyboard move focuses board; failed commit refocuses Binding; Binding keeps focus after pick/undo | `editor.rs:269-290,592-594,803-815`; tests `3238-3283` | UI | Medium | `Tx::focus(key)` + `TextEdit` select-all; focus stable across state commits |
| J4 | Focus is NOT stolen by board keys/undo while find or binding field focused | `editor.rs:3271-3283` | UI | Medium | Rune key routing order (focused TextEdit handles keys; board handlers skipped) |
| J5 | Enter submits in Welcome path, `find-key` (top match), `replace-path` (preview); Enter in Binding just edits line | `editor.rs:131,140-142,1694-1696` | UI | Easy | `El::on_submit` on single-line fields (Return follows submit, not newline) |
| J6 | Tab order / keyboard reachability: board is one tab stop; inputs/buttons are GPUI tabbable; keycaps (`key-N`) and layer tabs are click-only divs (role/label, no focus or Enter handling) | `editor.rs:109,930-955,1114-1131`; `1600-1608` | UI | Medium | `focusable`, Tab order; decide whether to preserve click-only keycaps or use `focus_group` (parity = preserve current reachability first) |
| J7 | Accessibility: keys `role=Button` + label; status `role=Status` + label; layers aria_label; guide steps/hint/binding-note/preview rows labels; buttons labels + tooltips; inputs labels | `editor.rs:856-881,925-934,1017-1034,1124,1444-1487,1492-1500,1752-1760` | UI | Medium | `El::role`, `El::label`, `El::help`, `Runtime::accessibility_json`; Rune exposes native OS a11y bridges |
| J8 | Clipboard: no app-level copy/paste commands; only text fields' built-in edit shortcuts; keycaps/labels not selectable | absent; `editor.rs:979-1007` | UI | Easy | Rune `TextEdit` built-in clipboard shortcuts (and optional `Tx::copy`); do not add new commands |
| J9 | Hover/pressed visuals: pointer cursor on keys/layers; Button component internal hover/press; no custom hover CSS | `editor.rs:949,1123` | UI | Easy | `El::cursor`, `.hover`/`.press_fill` only if matching Button look |
| J10 | Tooltips: pick detail, Replace from…, Restore stock, Reload, Undo, Redo, Close | `editor.rs:1044-1046,1252-1274,1444-1477` | UI | Easy | `El::help(...)` (hover-delay tooltip) |
| J11 | IME composition in search/binding/path fields: live search reads value during render because GPUI `Change` does not fire for marked text | `editor.rs:127-130,736-750`; `docs/headless-testing.md` | UI | Hard | Rune `TextEdit` IME (NSTextInputClient / IMM32 / Wayland text-input-v3), live `on_edit`; must test with real IME; headless scripts only commit text |
| K1 | Persistence scope: only `.keyloom-guide` flag; zoom, layer, selection, window size, recents, theme are not persisted | `editor.rs:1553-1562` | UI (local fs) | Easy | `std::fs`; no settings/saved-state needed |
| K2 | Error status catalogue: open/parse/layout errors, replace failures, rename/clear/fill errors, undo failure, guide flag failure | `editor.rs:435-450,460-464,477-482,493-495,533-536,599-601,633-636,650-652,684-691,797-799,834-844` | UI | Easy | state strings; `role("status")`; same sentence text |
| K3 | Empty states: Welcome "Open a keymap."; empty search hides picks; reserved layer shows "unbound" keys + Fill buttons; missing `fn` hides Function row; no preview/replacement renders empty; no binding note | `editor.rs:1161-1168,1191-1193,1280-1282,1364-1398,1701`; tests `2247-2258,3167-3192` | UI | Easy | conditional children; state defaults |
| K4 | App lifecycle: single window; closing window ends app; no `on_open_files`, no quit hook beyond close | `editor.rs:1765-1792` | UI | Easy | `rune::run`/`AppSpec` single window; `on_close_request` only |
| K5 | CLI dispatch seam: bare -> Ask, `--json` bare -> exit 2, one path -> Gui, subcommand -> Finished; exit 0/1/2 | `cli.rs:15-29,84-140`; `main.rs:1-28`; `lib.rs:12-13` | Core seam | Easy | swap `editor::{run, run_ask}` export to Rune entry; CLI stays Rune-free |
| K6 | CLI file commands: inspect/get/set/diff/validate/render/import/help/version; `studio` exit 2; `--json` anywhere; `--dry-run`; snapshots | `cli.rs:186-987`; tests `cli.rs`, `property.rs`, `skill.rs` | Core | None | unchanged; must keep passing headless |
| K7 | `keyloom render` SVG/PNG software picture: keycap boxes, xmlescape, stored-flate PNG, CRC/adler, goldens | `picture.rs:45-370`; tests `render_golden.rs` | Core | None | unchanged; goldens pin bytes |
| K8 | Build-time version `KEYLOOM_VERSION` / `KEYLOOM_GIT_SHA` from git first-parent count; `--version`/`-V`/`version` | `build.rs:1-228`; `cli.rs:161-184` | Core | None | unchanged |
| K9 | Agent skill contract: `skills/keyloom/SKILL.md` command lines and help agreement | `skills/keyloom/SKILL.md`; `tests/skill.rs:7-45` | Core | None | unchanged |
| K10 | Firmware scenario generator example + tests consumed by CI firmware jobs | `keyloom-keymap/examples/firmware_scenarios.rs`; `ci.yml` firmware jobs | Core | None | unchanged; depends only on `keyloom-keymap` |
| K11 | Weekly parser fuzz target (`fuzz/`) and `mutants.yml` | `fuzz/fuzz_targets/parse.rs`; `.github/workflows/fuzz.yml`, `mutants.yml` | Core | None | unchanged |
| K12 | Headless editor suite: 23 `#[gpui_kit::test]` + 1 plain test in `editor.rs` asserting element tree roles/labels/values/bounds/focus and saved bytes, incl. `pending_prompt`/`simulate_prompt_answer` | `editor.rs:1794-3462`; `docs/headless-testing.md` | UI tests | Hard | Rune `Runtime`/`App::headless_runtime` (`rt.find`, `pointer_down/up`, key/text input, `frame`, `accessibility_json`), `--script`/`--tree`; custom modal state replaces GPUI prompt hooks |
| K13 | Xvfb smoke job: launches real binary, screenshots with ImageMagick, counts keycap pixels (`smoke_check.py`) | `script/smoke.sh`, `script/smoke_check.py`, `ci.yml` `smoke` job | Core/CI | Medium | Rune headless `--snap` + `--tree` (no display needed) can replace or supplement Xvfb; keep required job name `ci / smoke` |
| K14 | Dependency/CI/docs cutover: remove `gpui-kit`, test-support feature, `script/linux-gui-deps.sh` GPUI deps, `THIRD-PARTY.md`, `deny.toml` (git source allow), `docs/headless-testing.md`, README/AGENTS/ROADMAP references | `crates/keyloom/Cargo.toml:16,21`; `deny.toml:43-46`; `script/test.sh:21`; `ci.yml`; docs | Core/CI | Medium | Cargo pin/allowlist for `rune` git rev; `deny.toml` `allow-git`; keep required check names unchanged |

Row count: 93. Difficulty counts are in section 6.

## 5. Behaviors that are easy to miss in a port

1. **Commit-on-transition, not commit-on-change.** Typing in Binding does not
   touch the keymap until Save, clicking another key, switching layer, applying
   a modifier/style, fill/rename/clear, offering a replace, or applying a pick
   (`editor.rs:224-249` and call sites). Undo/Redo before a commit leaves the
   keymap untouched (`editor.rs:2070-2113`).
2. **Dirty check includes the uncommitted field.** A typed but uncommitted
   binding that differs from the stored binding triggers the close prompt
   (`editor.rs:701-711`).
3. **Save is checked and atomic.** It refuses external edits and read-only
   files; baseline stays at the old disk bytes after a failure, so a second
   Save refuses again (`editor.rs:2541-2569`; `keymap.rs:466-528`).
4. **Undo restores whole-file bytes.** Save after undo writes the earlier bytes;
   undo itself does not write disk (`editor.rs:1994-2032`).
5. **Replace never changes the open path or disk baseline.** Applying another
   keymap's bytes keeps the open path and disk snapshot, so Save writes over the
   open file and the close prompt still compares to disk (`editor.rs:519-539`).
6. **Candidate layout is never adopted.** Replace candidates must match the open
   window's layout length; source sibling `info.json` is ignored
   (`editor.rs:429-431,490-496`).
7. **Bundled layout is not confirmed board identity.** When `info.json` is
   missing the status says the bundled layout is in use (`editor.rs:196-208`).
8. **Keyboard shortcuts are board-scoped.** Find/Binding/Layer-name/Replace-path
   fields keep their own undo/caret and Left/Right arrows (`editor.rs:48-56`,
   test `3271-3283`).
9. **Spoken keycap name must stay "Shift Q".** Do not route the keycap label
   through `describe_binding` (that produces "Left shift+Q" in the Finder note).
10. **Guide flag is the only persisted state**, written beside the keymap and
    never into it (`editor.rs:1553-1562,3444-3446`).
11. **Zoom is recomputed layout scaling**, not a transform: key bounds and board
    size both change, so Rune hit-testing must follow the drawn rect.
12. **Unaligned board still draws 76 keys from the layout with legends**, not
    bindings (`editor.rs:896-924`).
13. **`clear`/`fill`/`rename` are one history step each**, as are quick apply
    and whole-file replace (`keymap.rs:405-439`; tests `layers.rs`,
    `editor.rs:2825-2887,2889-2996`).
14. **CLI and renderer must stay UI-free.** They share `keyloom-keymap`; their
    snapshots/goldens are byte-level contracts (`cli.rs`, `picture.rs`,
    `render_golden.rs`, `skill.rs`).

## 6. Difficulty summary

| Difficulty | Rows |
| --- | ---: |
| Easy | 55 |
| Medium | 20 |
| Hard | 4 |
| None (core/CLI preserved) | 14 |
| **Total** | **93** |

Hard rows: D10 (field undo isolation), J1 (five text inputs incl. IME/clipboard
parity), J11 (IME composition live search), K12 (23-test GPUI harness port).

## 7. Proposed disjoint migration slices (file ownership, dependency order)

Ownership rule: one slice owns each listed file. Cargo manifests, `Cargo.lock`,
`deny.toml`, and workspace-level files are owned only by S1; later slices add no
dependencies (S1 declares everything the Rune app needs up front: `rune` git
rev, `keyloom-keymap`, `serde_json`). Each new view file is registered in S1's
module skeleton as an empty stub so later slices never edit `mod.rs` or
`Cargo.toml` together. GPUI `editor.rs` stays untouched by feature slices after
S0 and is deleted only in S14.

| Slice | Depends on | Owns (files) | Work | Parity rows |
| --- | --- | --- | --- | --- |
| **S0 State seam** | — | new `crates/keyloom/src/state.rs`; minimal adapter edits in `editor.rs` (moving pure helpers out to `state.rs`); `tests` unchanged | Extract framework-free `EditorState` (fields, commit triggers, undo/redo, save, zoom, search sync, replace offer/apply, close dirty check, guide flag, layout discovery) so GPUI and Rune call one state machine. Existing GPUI tests must stay green as the regression gate. | enables all UI rows; owns A2/A6/C1/C3/D2/D9/F6/I3/I7/K2/K3 logic |
| **S1 Rune scaffold + crate seam** | S0 | workspace `Cargo.toml`, `Cargo.lock`, `deny.toml`, `THIRD-PARTY.md`, new `crates/keyloom-rune/Cargo.toml` + module skeleton/stub files, `script/test.sh` (add rune test target), `.github/actions` if needed; decision recorded: Rune GUI crate split from CLI crate | Pin `rune` git rev `c0dd5bae36d5f76eb437ba91a6dd8d1763adcf47` (or newer audited rev), add `allow-git`/source allowlist, prove Rune binary builds/links on Linux with `CARGO_BUILD_JOBS=4`, hello-level headless `--snap`/`--tree` smoke test. No feature code. | K14 start; de-risks scaffold |
| **S2 Shell + Welcome + status** | S1 | `crates/keyloom-rune/src/{lib.rs,main.rs,shell.rs,welcome.rs,theme.rs}`; `crates/keyloom-rune/tests/shell.rs` | `run(path)` / `run_ask()` entry, `AppSpec` 1240x760 title "keyloom", Welcome path field + Open + status, swap to editor root, status component, error/empty states. | A1, A2, A3, A4, A6, K2, K3, K4 |
| **S3 Board + layout** | S2 | `crates/keyloom-rune/src/board.rs`; `tests/board.rs` | Read-only + click-select board: rotated centers -> absolute boxes, legend modes (aligned/unaligned), colors, keycap accessible labels incl. `Shift Q`, click->binding focus, board vertical scroll, board sizing. | C1-C10, C12, C13, J2 (board focus) |
| **S4 Toolbar + layers + close prompt** | S2 | `crates/keyloom-rune/src/{toolbar.rs,layers.rs,close.rs}`; `tests/toolbar_layers_close.rs` | Toolbar (file name, layer tabs, Undo/Redo/Save/Zoom out/Zoom in/Close, status), layer tabs switching, layer actions (name/Rename, Fill-from, clear trans/none), LayerNotice warning, zoom buttons, unsaved-close modal + `App::on_close_request`. | A5, A7, A8, A9, A10, F1, F3-F6 |
| **S5 Finder + binding field** | S2 | `crates/keyloom-rune/src/{finder.rs,fields.rs}`; `tests/finder.rs` | Search field + live results + picks + tooltips + hint, Binding field + binding-note + commit triggers + "Select a key first"/"No matching key"/"No binding on this layer" statuses; single-line TextEdit wrapper styled once. | D1-D9, D11, J1 (finder/binding fields), J5 (search Enter), J9, J10 |
| **S6 Modifiers** | S2, S5 | `crates/keyloom-rune/src/modifiers.rs`; `tests/modifiers.rs` | Modifier toggle row (8) + Tap/Sticky/Hold buttons + Kept notes + refresh Binding. | E1-E3 |
| **S7 Quick layouts + preview** | S2 | `crates/keyloom-rune/src/quick.rs`; `tests/quick.rs` | Quick action buttons (incl. conditional Function row), preview panel Cancel/Apply + rows + status. | G1-G4 |
| **S8 Replace / reload / stock** | S2, S5 | `crates/keyloom-rune/src/replace.rs`; `tests/replace.rs` | Replace path field + Replace from…, Restore bundled stock, Reload from disk, offer flow, preview panel capped at 40 rows with bounded scroll, apply/cancel/reset/clamp. | H1-H6, J5 (replace Enter) |
| **S9 Undo/Redo/save + keyboard & focus model** | S3, S4, S5 | `crates/keyloom-rune/src/{keys.rs,focus.rs}`; `tests/keyboard.rs` | Board-scoped Left/Right, ctrl/cmd-Z, ctrl/cmd-shift-Z; Enter submits; focus choreography (click key -> select-all binding; keyboard move -> board; reject -> refocus); prove fields keep caret/selection/undo/clipboard and board chords don't fire in fields. | I1-I3, I5-I8, C11, J3, J4, J5, J6, J8, D10, J1 (key routing) |
| **S10 Guide panel** | S2 | `crates/keyloom-rune/src/guide.rs`; `tests/guide.rs` | Four-step guide, Dismiss, `.keyloom-guide` flag read/write/failure status. | B1-B3 |
| **S11 Headless harness + IME parity proof** | S3-S10 | `crates/keyloom-rune/tests/{harness.rs,parity_editor.rs}`; `docs/headless-testing.md` draft in a new `docs/rune-migration/HEADLESS.md` (do not edit existing docs before S14) | Port all 23 editor tests from `editor.rs:1794-3462` to Rune headless assertions (same flows, labels, saved bytes); prompt flow via app-state modal; real-IME manual/OS check for J1/J11; attach evidence table. | K12, J1, J11, J7, D10 |
| **S12 Rune smoke script** | S2 | new `script/rune_smoke.sh` (or extend `script/smoke_check.py`), `crates/keyloom-rune/tests/smoke.rs` | Headless `--snap` + `--tree` check on `fixtures/adv360/stock.keymap` (keycap labels, key count, tree dump); keeps Xvfb script until cutover. | K13 |
| **S13 Cutover: CLI dispatch + deps + CI + docs** | all above | `crates/keyloom/src/{lib.rs,main.rs,cli.rs}` dispatch seam, `crates/keyloom/Cargo.toml` (drop `gpui-kit`), delete `crates/keyloom/src/editor.rs`, `Cargo.lock`, `deny.toml`, `THIRD-PARTY.md`, `script/test.sh`, `script/smoke.sh`, `script/linux-gui-deps.sh`, `.github/workflows/ci.yml` (+ release header if needed), `docs/headless-testing.md`, `README.md`, `AGENTS.md`, `ROADMAP.md` | Switch binary to Rune entry, remove GPUI, update required check job contents without renaming jobs, refresh docs; final full local gate (`script/test.sh`, fmt, clippy, deny, version check) and smoke. | K5, K13, K14 |

Not slices: `keyloom-keymap` (all core files), `cli.rs` command logic,
`picture.rs`, `build.rs`, `skills/keyloom/SKILL.md`, firmware scenario example,
fuzz target, `script/version.ts` — zero changes expected beyond S13's two-line
entry swap in `lib.rs`/`main.rs`/`cli.rs`.

## 8. Collisions and risks

- **Open PR #75** (`ci/release-tags-dispatch-dec17`, +1 commit, mergeable)
  touches `.github/workflows/ci.yml` and `release.yml`. S13 must not edit
  workflow files until #75 lands (or rebase onto it); S1/S12 avoid workflow
  edits if possible.
- **Issue #74** is already merged as `735130b` (CI speedups); no open PR for
  it remains.
- **Other remote branches** are stale (0 ahead of main) except PR #75 and
  `swiftui-apple` / `swiftui-apple-polish` (+13/+12, paused Apple track) and
  `cursor/*` feature branches whose work is already merged; they are not active
  collisions, but do not reuse their names or delete them.
- **`crates/keyloom/src/editor.rs` is a single 3462-line file**: every GPUI
  feature lives there, so two parallel slices editing it would conflict. S0
  must be the only pre-cutover slice that edits it; all later slices own new
  files in `crates/keyloom-rune/`.
- **`Cargo.lock` is shared**: only S1 changes manifests/lock; later slices add
  no dependencies.
- **Rune is pre-release**: `dev` moves; pin one rev and record it in S1
  (`check_rune_pins`-style check optional until cutover). Rune README says no
  `[patch.crates-io]` entries are needed now — verify against the pinned rev.
- **`deny.toml`** has `unknown-git = "deny"` and an allowlist of licenses;
  Rune is MIT but a git source needs an explicit `allow-git` entry. `cargo
  machete` must still pass after the GPUI removal.
- **Windows is a required check** (`ci / test (windows-latest)`); Rune's
  Windows MSVC build/headless path must be proven in S1/S11, not assumed.
- **Headless harness differences**: GPUI element snapshots + `pending_prompt` /
  `simulate_prompt_answer` have no drop-in Rune equivalent; Rune's `Runtime`,
  `accessibility_json`, `--tree`, `--snap`, `--script` need a small custom
  harness in S11. Pixel goldens for `keyloom render` stay software and
  unchanged.
- **IME**: GPUI's own harness does not test composition; Rune's TextEdit has
  native IME bridges but J1/J11 require a real-IME check before cutover.
- **Pre-existing red**: push run `50153258952` on `main` (`735130b`) failed in
  `release / release (windows-x86_64.exe)` step "Verify built binary reports
  the tag version"; PR #75's checks all passed. Not caused by this audit.
- **Disk**: GPUI `target/` is ~2.1 GB for this repo alone; keep one target dir,
  do not clone Rune into the keyloom workspace, and watch shared `/home` space.

## 9. Rune implementation status (updated 2026-12-19 cutover)

Implementation: `crates/keyloom-rune` (Rune UI library) linked into the default
`keyloom` binary in `crates/keyloom`, on Rune rev
`c0dd5bae36d5f76eb437ba91a6dd8d1763adcf47`. PR #76 merged the Rune crate
alongside GPUI; the S13 cutover PR then made Rune the default, removed GPUI and
completed K5/K13/K14. Every row below was originally `done` (implemented and
proven by a named passing test, scene, or smoke check on Linux headless) or
`blocked` (deferred by scope/hardware); no row is missing. Test names refer to
`crates/keyloom-rune/tests/` and `crates/keyloom/tests/`; commands and evidence
paths are in `HEADLESS.md`, `docs/headless-testing.md` and the PR bodies.

Tally: **93 done**, **0 blocked/deferred**. Two rows (J1, J11) are `done
(headless)` with a tracked real-OS IME follow-up: headless tests prove the
Rune text layer's composition routing, while macOS NSTextInputClient, Windows
IMM32, Wayland text-input-v3, dead keys, candidate windows, native clipboard
and real-OS accessibility are tracked issues, not blockers (Will's 2026-12-19
cutover defaults). macOS arm64 gate passed on 2026-12-19; Linux cutover gate
runs next; Windows real launch/IME is deferred to a tracked issue.

| ID | Status | Evidence |
| --- | --- | --- |
| A1 | done | done — tests/shell.rs::welcome_shows_heading_path_field_open_button_and_status; tests/parity_gaps_board.rs::a1_welcome_heading_text_present; scene `welcome` (smoke) |
| A2 | done | done — tests/shell.rs::welcome_empty_enter_and_bad_path_report_in_status; tests/parity_03_welcome_board.rs::opens_a_path_zooms_and_keeps_unsaved_bytes |
| A3 | done | done — tests/parity_gaps_more.rs::a3_root_stack_order; scene/root order in src/shell.rs |
| A4 | done | done (headless) — tests/shell.rs::window_spec_is_named_keyloom_at_1240_by_760; smoke viewport 1240×760 for all scenes; native titlebar chrome not observable headless |
| A5 | done | done — tests/toolbar.rs::toolbar_shows_labels_roles_file_name_status_and_layer_tabs + button behaviour tests |
| A6 | done | done — tests/toolbar.rs::status_shows_dirty_suffix_until_saved; tests/parity_01_editing.rs (dirty/clean statuses) |
| A7 | done | done — tests/toolbar.rs::clicking_layer_tabs_switches_layer_and_clears_selection; tests/parity_gaps_board.rs::a7_layer_tab_falls_back_to_node_name_without_display_name; scripted smoke layer fills; layer tabs get role button via on_press (click-only, not a Tab stop) |
| A8 | done | done — tests/toolbar.rs::zoom_buttons_scale_keycaps_and_clamp; tests/board.rs::zoom_scales_keycaps_and_clamps; tests/parity_gaps_board.rs::c10_board_inner_size_follows_zoom; tests/parity_gaps_more.rs::zoom_hit_testing_follows_drawn_rect |
| A9 | done | done — tests/close.rs (7 tests: clean/dirty modal, inert background, focus, Keep open, Escape, outside, Discard); tests/toolbar.rs close tests; tests/parity_03/04; smoke scripted close; button order Discard then Keep open matches GPUI prompt (Escape/outside dismiss to Keep open is a custom-modal convention) |
| A10 | done | done (source + spec test) — tests/parity_gaps_board.rs::a10_spec_has_no_global_key_hook_or_setup; no App::menu/tray/deep-link/multi-window calls in src; board-scoped keys tests/keyboard.rs; native macOS platform menu is framework-supplied and unverified |
| B1 | done | done — tests/guide.rs::fresh_temp_keymap_shows_four_step_guide_hint_and_board; tests/parity_04_replace_keyboard.rs::guide_shows_four_steps_and_dismiss_leaves_the_keymap; scene `guide` |
| B2 | done | done — tests/guide.rs::dismiss_hides_guide_writes_flag_and_leaves_keymap_alone; tests/guide.rs::guide_flag_write_failure_reports_and_keeps_guide (EISDIR, deterministic for any uid) |
| B3 | done | done — tests/guide.rs::second_launch_stays_quiet_without_guide; tests/guide.rs::welcome_has_no_guide_and_flag_path_needs_a_file_name |
| C1 | done | done — tests/parity_04_replace_keyboard.rs::a_missing_sibling_uses_the_bundled_layout_without_confirming_it; sibling layout used by every temp Adv360 test |
| C2 | done | done — tests/parity_04_replace_keyboard.rs::a_missing_sibling_uses_the_bundled_layout_without_confirming_it (both exact strings) |
| C3 | done | done — tests/parity_03_welcome_board.rs::a_length_mismatch_names_each_wrong_layer; tests/parity_gaps_state.rs::k2_* statuses |
| C4 | done | done — tests/board.rs::unaligned_small_keymap_draws_layout_legends; tests/parity_gaps_board.rs::c4_unaligned_blank_legend_reads_unbound |
| C5 | done | done — tests/parity_gaps_board.rs::c5_keycaps_use_absolute_layout_from_rotated_centers; tests/board.rs::zoom_scales_keycaps_and_clamps |
| C6 | done | done — tests/parity_gaps_board.rs::c6_selected_key_paints_chosen_fill_accent_border_ink_radius_and_centering; scripted smoke fills |
| C7 | done | done — tests/board.rs::clicking_keycaps_selects_commits_and_reports_unbound_layer; tests/keyboard.rs click/typing; tests/parity_gaps_board.rs::c7_click_clears_mods_and_rejected_click_refocuses_binding |
| C8 | done | done — tests/board.rs (76 buttons, Base/Fn/Kp/Red labels, Shift Q); tests/parity_02_layers_errors.rs::keycaps_name_the_layer_key_and_binding; smoke scene board |
| C9 | done | done — tests/board.rs::board_scrolls_when_content_overflows; tests/parity_gaps_board.rs::c10_board_inner_size_follows_zoom |
| C10 | done | done — tests/parity_gaps_board.rs::c10_board_inner_size_follows_zoom; tests/board.rs::zoom_scales_keycaps_and_clamps |
| C11 | done | done — tests/keyboard.rs::keyboard_moves_select_bindings_without_writing_or_focusing_binding; tests/parity_gaps_board.rs::c11_skips_missing_bindings_and_clamps_at_last |
| C12 | done | done (headless) — tests/parity_gaps_board.rs::c12_pointer_cursor_on_keycaps_and_layer_tabs_buttons_no_custom_hover (runtime cursor state + no hover fill); actual pointer pixel rendering is visual-only |
| C13 | done | done (absence) — no drop/drag handlers in src or tests (grep audit) |
| D1 | done | done — tests/finder.rs::finder_renders_search_binding_hint_and_no_note; tests/ime_fields.rs::five_text_inputs_placeholders_widths_and_roles (w 280, placeholder) |
| D2 | done | done — tests/finder.rs::search_updates_picks_live_and_empty_query_shows_featured; tests/ime_fields.rs::ime_preedit_search_updates_picks_live_then_commits; state.rs search_matches cache (shown_query/matches) + live_text=TextEdit::display() over preedit; cached_matches snapshot for Enter/pick |
| D3 | done | done — core catalog tests unchanged; tests/finder.rs oracle comparisons (empty/featured, AND, cap 8) |
| D4 | done | done — tests/finder.rs::click_pick_splices_binding_and_needs_a_selected_key; tests/parity_gaps_board.rs::tooltips (pick-0 help = detail); tests/parity_03 mouse/battery |
| D5 | done | done — tests/finder.rs::search_enter_applies_top_match_and_no_match_reports; tests/parity_01_editing.rs::search_enter_undo_redo_and_save_round_trip_the_bytes |
| D6 | done | done — tests/finder.rs + tests/parity_04 guide test (exact HINT label) |
| D7 | done | done — tests/finder.rs; tests/ime_fields.rs::five_text_inputs_placeholders_widths_and_roles (w 360, placeholder); tests/keyboard.rs click/select-all |
| D8 | done | done — tests/finder.rs::binding_note_tracks_the_field_without_committing; tests/parity_03 mouse button; scene finder binding-name Equals |
| D9 | done | done — all commit sites tested: save/reject (parity_01/02), click/keyboard (keyboard/parity_04), layer (parity_01/toolbar), style (modifiers), clear/rename/pick (parity_gaps_state d9, layers), replace (replace/parity_04); apply_fill's commit prelude runs on an empty layer where selected is None (no-op, state-verified) |
| D10 | done | done (headless) — tests/keyboard.rs (field isolation, own undo, arrows, select-all, rejected-refocus caret); tests/parity_04 keyboard test; tests/ime_fields.rs five-fields own undo/caret/clipboard; binding no longer selects all on refocus/Tab (GPUI parity) |
| D11 | done | done — statuses asserted in tests/board.rs, finder.rs, layers.rs, parity_01/02/03/04 |
| E1 | done | done — tests/modifiers.rs (8 buttons, labels toggle, no keymap change) |
| E2 | done | done — tests/modifiers.rs full style flow; tests/parity_02_layers_errors.rs::modifier_row_writes_one_binding_and_undoes_it |
| E3 | done | done — tests/modifiers.rs kept outcomes; tests/parity_02 same exact messages |
| E4 | done | done — core modifiers tests unchanged |
| F1 | done | done — tests/layers.rs::stock_layer_actions_show_rename_and_clear_buttons; tests/ime_fields.rs (w 160 + placeholder Layer name) |
| F2 | done | done — core layers tests unchanged (verbatim quirky message); tests/layers.rs::invalid_rename_is_rejected_without_changing_bytes_or_history |
| F3 | done | done — tests/layers.rs::empty_layer_shows_fill_buttons_for_other_non_empty_layers; fill/undo test; parity_02 |
| F4 | done | done — tests/layers.rs::clear_to_transparent_and_none_update_selected_field_and_undo; parity_02 |
| F5 | done | done — tests/layers.rs::fill_from_base_fills_empty_reserved_layer_and_undoes; parity_02; core warning strings |
| F6 | done | done — tests/toolbar.rs::clicking_layer_tab_with_rejected_pending_binding_keeps_layer_and_selection; tests/parity_01 undo_keeps; tests/parity_gaps_more.rs::f6_layer_switch_clears_modifiers_and_preview |
| G1 | done | done — tests/quick.rs::stock_quick_controls_labels_roles_and_hidden_preview + oracle tests; tests/parity_03 colemak test |
| G2 | done | done — tests/quick.rs::function_row_is_hidden_without_fn_bindings; tests/parity_03::function_row_is_hidden_without_fn_bindings; core quick tests |
| G3 | done | done — tests/quick.rs transparent oracle/apply; tests/parity_03 transparent apply |
| G4 | done | done — tests/quick.rs preview/cancel/apply/statuses; tests/parity_03; smoke scene `quick` (bounded preview-rows ≤180, board stays visible/focused, warnings empty) |
| G5 | done | done — core quick labels tests unchanged; tests/quick.rs + parity_03 row labels |
| G6 | done | done — core quick stale-from guard unchanged; tests/parity_gaps_more.rs::g6_h6_stale_quick_preview_apply_reports_error_and_keeps_panel; one-history-step tests |
| H1 | done | done — tests/replace.rs; tests/ime_fields.rs (replace-path w 360 + placeholder); tests/parity_04 Enter/button preview |
| H2 | done | done — tests/replace.rs stock diff/apply; tests/parity_04 replace_stock; smoke scene replace source label |
| H3 | done | done — tests/replace.rs::reload_from_disk_previews_reverting_and_applies; smoke scene replace source |
| H4 | done | done — tests/replace.rs::invalid_candidates_leave_the_window_alone; tests/parity_04 replace_stock_and_invalid |
| H5 | done | done — tests/replace.rs 40-row cap/bounded scroll; tests/parity_04 replace_from_file rows/count; scroll axes/clip asserted |
| H6 | done | done — tests/replace.rs apply/cancel; tests/parity_04 apply/undo/clamp; tests/parity_gaps_more.rs::h6_replace_apply_clears_quick_preview_mods_and_clamps + g6 stale preview keeps panel |
| H7 | done | done — core replace tests unchanged |
| I1 | done | done — tests/toolbar.rs undo/redo buttons; tests/parity_01/02 |
| I2 | done | done — tests/keyboard.rs::board_undo_and_redo_chords_restore_bytes_without_writing + macos_cmd_logo test; tests/parity_04 keyboard test; field isolation |
| I3 | done | done — toolbar/parity_01/04 statuses and refresh; tests/parity_gaps_more.rs::i3_undo_drops_pending_replacement_and_clamps_layer_on_redo; tests/parity_gaps_state.rs Undo failed via seeded snapshot (Redo failed branch not constructible through public EditHistory API) |
| I4 | done | done — core history tests unchanged |
| I5 | done | done — tests/toolbar.rs::save_button_writes_and_undo_after_save_leaves_disk_alone; tests/parity_01 selecting/searching/undo_after_save |
| I6 | done | done — core keymap write tests unchanged (atomic/checked write, symlink/permissions/stale) |
| I7 | done | done — tests/close.rs dirty checks incl. uncommitted field; tests/parity_04 close modal; tests/parity_gaps_more.rs::f9_clean_close_when_uncommitted_field_equals_stored_binding |
| I8 | done | done — tests/parity_02 failed/stale save; tests/parity_gaps_more.rs::i8_save_failure_dirty_suffix_and_no_selection_prefix (exact doubled punctuation matches GPUI's message template + report suffix) |
| J1 | done | done (headless) / blocked (real OS IME) — tests/ime_fields.rs (all five single-line inputs: placeholders/widths/roles, typing, caret, select-all, own undo/redo, copy/cut/paste); tests/keyboard.rs & parity tests for field isolation. Real NSTextInputClient/IMM32/Wayland text-input-v3, dead keys, candidate UI and native clipboard need a real keyboard/OS |
| J2 | done | done — tests/keyboard.rs::initial_focus_on_editor_open_is_board; tests/board.rs::board_is_the_initial_focus_target; tests/shell.rs welcome focus; smoke scene focus (welcome keymap-path, board/finder/close-keep) |
| J3 | done | done — tests/keyboard.rs click/select-all, rejected refocus, pick/undo focus retention; tests/finder.rs programmatic select-all; tests/parity_gaps_state d9 rejected click |
| J4 | done | done — tests/keyboard.rs::fields_keep_focus_caret_and_own_undo_from_board_shortcuts; tests/parity_04 keyboard; tests/ime_fields.rs five fields |
| J5 | done | done — welcome/finder/replace Enter tests; tests/ime_fields.rs::enter_in_binding_and_layer_name_edits_the_line_only |
| J6 | done | done — tests/keyboard.rs::tab_reaches_controls_and_skips_keycaps_and_layer_tabs; board one tab stop; layer tabs click-only (role button deviation from role-less GPUI div, pinned by smoke) |
| J7 | done | done — keys/status/layers/guide/hint/binding-note/preview rows/inputs roles+labels asserted across board/toolbar/guide/finder/quick/replace tests + scenes; final a11y scene-tree audit |
| J8 | done | done (headless) — tests/keyboard.rs::board_has_no_app_clipboard_commands_and_paste_edits_only_the_field; tests/ime_fields.rs copy/cut request + paste across all five fields; native OS clipboard unverified |
| J9 | done | done (headless) — tests/parity_gaps_board.rs::c12_* (Cursor::Pointer on keys/layers/buttons, no hover on keys/layers, button hover fill); pixel hover rendering not observable headless |
| J10 | done | done — tests/replace.rs help strings; tests/parity_gaps_board.rs tooltips test asserts all 7 help strings (pick detail, Replace x3, Undo, Redo, Close) |
| J11 | done | done (headless) / blocked (real OS IME) — state.rs live_text=TextEdit::display() splices preedit; search cache; binding note; tests/ime_fields.rs Preedit/Commit/Select/cancel + Enter-mid-composition + live picks before commit. Real OS IME composition/candidate/escape ordering needs a real keyboard/OS (macOS/Windows unverified) |
| K1 | done | done — only `.keyloom-guide` flag persisted; tests/guide.rs flag tests; no settings/state writes in src |
| K2 | done | done — tests/parity_gaps_state.rs (open parse error, layout parse error, clear/fill error, Undo failed, guide flag no-filename) + existing status tests (open/layout/replace/rename/reject/save/stale/guide failure) across suite |
| K3 | done | done — empty states across board/finder/quick/replace/layers/guide tests and scenes; note: empty search shows featured picks and no-match hides picks (matches GPUI/catalog, correcting the audit's K3 wording) |
| K4 | done | done — shell.rs AppSpec single window + on_close_request only; tests/close.rs + parity_03/04 |
| K5 | done | done — S13 cutover: `crates/keyloom/src/main.rs` routes `Launch::Gui`/`Ask` to `keyloom_rune::run`/`run_ask`; Rune tooling invocations (`--scene`, `--snap`, `--tree`, `--script`, ...) route through `keyloom_rune::tooling` before the CLI parser; CLI unit tests (14) and smoke binary tests pass |
| K6 | done | done — core cli tests unchanged (14 passed) |
| K7 | done | done — render goldens refreshed for the V-1 rotation fix (1 passed) |
| K8 | done | done — build.rs/version checks unchanged; the default `keyloom` binary reports the git-derived `KEYLOOM_VERSION`/`KEYLOOM_GIT_SHA` on `--version`/`-V`/`version` (the pre-cutover internal `keyloom-rune` binary with its `0.1.0` version was removed). Remaining version-polish follow-up tracked in an issue |
| K9 | done | done — skill tests unchanged (2 passed) |
| K10 | done | done — firmware_scenarios example test unchanged (1 passed) |
| K11 | done | done — fuzz target/mutants workflows unchanged |
| K12 | done | done — 23 GPUI editor tests + changed_ends ported name-for-name in tests/parity_01..04 (24 tests); 149 Rune tests on the migration PR plus the cutover V-2 key-54 test; the binary smoke moved to `crates/keyloom/tests/rune_smoke.rs`; custom close modal replaces GPUI native prompt (tracked issue) |
| K13 | done | done — S13 cutover: `script/rune_smoke.sh` + `script/rune_smoke_check.py` + `crates/keyloom/tests/rune_smoke.rs` run the default `keyloom` binary headlessly; `ci / smoke` job name kept and now runs the Rune smoke; `smoke nightly` workflow runs schedule + workflow_dispatch only (not PRs); old Xvfb `script/smoke.sh`/`smoke_check.py` deleted |
| K14 | done | done — S13 cutover: `gpui-kit`/`gpui-pre*` dependencies and lock entries removed, `crates/keyloom/src/editor.rs` deleted (3,462 lines; git history is the fallback), `test-support` feature removed, `Cargo.lock` regenerated, `deny.toml` kept strict (`allow-git` Rune + OFL-1.1), `THIRD-PARTY.md`, `script/test.sh`, `script/coverage.sh`, CI workflows, README/AGENTS/ROADMAP/headless docs updated; `keyloom-keymap` core untouched |

### Known deviations / notes recorded during verification

Will accepted the Rune UI deviations below (2026-12-19 defaults) and they are
tracked in follow-up issues filed with the cutover PR (custom close modal,
click-only layer tabs, wrapping toolbar, bounded previews, real IME, native
accessibility, Windows deferral, and version reporting). V-2 (blank `&kp N` /
key-54 legend) was fixed in the cutover with tests
(`keyloom-keymap/src/label.rs`, `keyloom-rune/tests/board.rs`);
`keyloom-keymap/src/label.rs` no longer treats `"N"` as an empty digit suffix.
V-1 (rotated-thumb keycap overlaps) was fixed after the cutover: KLE rotation
now turns clockwise on screen, keycaps turn with their physical rotation while
legends stay upright, and geometry/headless tests cover overlap and hit testing
(`keyloom-keymap/src/layout.rs`, `keyloom-rune/src/board.rs`).

- **Close prompt modal (A9):** custom Rune dialog (`close-prompt`) replaces
  GPUI's native warning prompt; button order matches (`Discard` then
  `Keep open`), the safer `Keep open` is focused initially, and Escape/outside
  click dismiss the dialog as Keep open (GPUI's native fallback prompt stays
  open). Background is inert and focus is trapped.
- **Layer tab role (A7/J6):** tabs are click-only and not Tab stops like GPUI,
  but Rune's `on_press` promotes their accessible role to `button` (GPUI used
  a role-less div with an aria label).
- **Toolbar/status layout (A5/A6):** the toolbar wraps and the status text
  takes the remaining width with wrapping so long sentences/errors never
  overflow the 1240px window; visual-only difference from GPUI's fixed row.
- **Quick/replace preview lists:** rows live in a bounded 180pt vertical scroll
  viewport so the board and finder stay visible and the board keeps focus.
- **Button/input metrics:** button height (27.5pt) and text-input heights are
  approximations of GPUI medium controls; widths, labels, placeholders and
  colors match. `INPUT` is 14px like GPUI's medium input.
- **Save failure message (I8):** a stale/read-only save keeps GPUI's exact
  template (`{place}Save failed: {error}. The file was not written.`), so an
  error string that already ends in a period yields `..` followed by the dirty
  suffix — identical to GPUI's formatting.
- **`Redo failed:` branch (I3):** implemented in state.rs; unreachable via the
  public `EditHistory` API because only parseable snapshots enter the redo
  stack (`Undo failed:` is tested with a seeded bad snapshot).
- **`keyloom-rune --version` (K8):** the pre-cutover internal binary printed
  its crate version (`keyloom-rune 0.1.0`). The S13 cutover removed that binary
  and made the default `keyloom` binary report `build.rs`'s git-derived
  `KEYLOOM_VERSION`/`KEYLOOM_GIT_SHA` on `--version`/`-V`/`version`; version
  reporting parity is tracked in a follow-up issue for regression coverage.
- **V-2 fixed:** `keycode_label("N")` returned `""` because `strip_prefix('N')`
  left an empty suffix and `all(is_ascii_digit)` was vacuously true. It now
  requires a non-empty digit suffix, so `&kp N` shows `N` and speaks `N`
  (`key_label("&kp N") == "N"`, key-54 board test).
- **V-1 fixed:** `layout.rs` applied KLE rotation counter-clockwise on screen,
  which pulled the two thumb clusters into each other. Rotation now turns
  clockwise, the board and `render` picture turn rotated keycaps with upright
  legends, and `adv360_rotated_thumbs_do_not_overlap` plus
  `rotated_thumb_keycaps_turn_and_keep_legends_upright` pin the geometry and
  rotated hit testing.
