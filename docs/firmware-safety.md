# Advantage360 Pro Firmware Safety Gates

Keyloom edits ZMK `.keymap` files directly with a byte-preserving parser and splicer (`src/keymap.blood`). Because a bad `.keymap` or unintended devicetree/Kconfig drift can produce broken keyboard firmware, CI gates every PR and `main` commit through real ZMK builds, compiled devicetree diffs, and simulated key-press behavior tests against [`WillCraig/Adv360-Pro-ZMK`](https://github.com/WillCraig/Adv360-Pro-ZMK) (`V3.0`, checked out read-only).

UF2 firmware artifacts are **only** uploaded when every firmware gate passes.

## How the Gates Work

### 1. Blood Parser, Splicer, and Editor Checks (`lint`, `test`, `coverage`, `smoke`)

Before firmware is even built, Keyloom verifies the `.keymap` editor itself:

- Byte-stable round-trip, splice, layer and truncated/arbitrary-byte tests on the parser and splicer (`src/keymap_tests.blood`, `src/devicetree_tests.blood`).
- Validation, `set`, and `diff` checks against `fixtures/adv360/stock.keymap`, `fixtures/adv360/mouse.keymap`, and the corpus fixtures (`src/cli_tests.blood`, `src/state_tests.blood`).
- Headless `ui.Scene` rendering of the window and the real-binary smoke (`script/smoke.sh`). Blood has no line-coverage/mutation tooling; the `coverage` job runs the full headless suite under its existing name for branch protection.

### 2. Real ZMK Firmware Build (`firmware-build`)

`tools/firmware_scenarios` (`src/firmware.blood`) generates a deterministic matrix of Advantage360 Pro keymaps plus a `manifest.json` describing the exact expected changes relative to `fixtures/adv360/stock.keymap`:

- `stock` — unedited `fixtures/adv360/stock.keymap` (baseline)
- `mouse` — `fixtures/adv360/mouse.keymap` (pointing/mouse bindings on the `fn` layer)
- `edit-binding-set` — `replace_binding` + `apply_modifier(..., Tap)` (`&kp J`, `&kp LS(W)`)
- `edit-layer-ops` — `fill_layer` + `rename_layer` + `clear_layer` + `replace_binding` (activating reserved `extra1` as `"Nav"` with `&mo 4`, `&kp K`, `&to 0`)
- `edit-hold-tap` — `apply_modifier(..., HoldTap)` + `replace_binding` (`&mt LSHFT A`, `&hm LCTRL S`)
- `edit-macros` — `replace_binding` with `&macro_quotes`, `&Win_Copy`, `&Double_Click`
- `edit-mouse` — `replace_bindings` with `&mmv`, `&mkp`, `&msc` pointing bindings on `fn`

`script/firmware_build.sh` drops each keymap into a read-only checkout of `WillCraig/Adv360-Pro-ZMK` (`V3.0`) and builds **both left and right halves** inside `zmkfirmware/zmk-build-arm:stable` via `west`, matching `Adv360-Pro-ZMK/.github/workflows/build.yml`:

- **Legacy variant**: `adv360_left` and `adv360_right`.
- **Clique variant**: `adv360_left` with `-S studio-rpc-usb-uart -- -DZMK_CONFIG=/work/config -DCONFIG_ZMK_STUDIO=y`, and `adv360_right`.

Stale `zmk.uf2` files are removed before each scenario, and the job fails immediately if either half fails to compile or does not produce a non-empty `.uf2`, `zephyr.dts`, and `.config`. West modules (`modules/`, `tools/`, `zephyr/`, `bootloader/`, `zmk/`) are cached across runs keyed on `config/west.yml`.

### 3. Compiled Devicetree and Kconfig Diff (`firmware-diff`)

Immediately after `firmware-build`, the `firmware-diff` step (`script/firmware_diff.sh` + `script/firmware_diff.py`) parses and compares the compiled `zephyr.dts` and `.config` of every `(variant, half, scenario)` against the compiled `stock` baseline for the same variant and half:

- **Zero unexpected `.config` drift**: Kconfig must match the baseline build with no removals, modifications, or unlisted additions. The only permitted additions are `CONFIG_DT_HAS_ZMK_BEHAVIOR_*_ENABLED=y` symbols derived directly from built-in ZMK `/omit-if-no-ref/` behaviors newly referenced by the edited keymap (for example, `&to` adding `CONFIG_DT_HAS_ZMK_BEHAVIOR_TO_LAYER_ENABLED=y` on non-Studio builds).
- **Zero unexpected drift outside `/keymap`**: Every board node, peripheral, GPIO, split transport, macro definition, and existing behavior node outside `/keymap` must match the baseline (ignoring only compiler-assigned numeric `phandle` IDs). The only permitted added nodes are `/behaviors/<name>` nodes with `compatible = "zmk,behavior-*"` explicitly implied by newly referenced behaviors in the edited keymap.
- **Exact `/keymap` changes only**: Layer count and ordering must be preserved, each active layer must have exactly 76 bindings, and only the exact layers, `display-name` / `status` properties, and binding indices listed in `manifest.json` (with their expected behavior phandles) may differ from `stock`.

### 4. Native ZMK Behavior Tests (`firmware-behavior`)

`script/firmware_behavior.sh` runs scripted key-press simulations under ZMK's native simulator (`native_posix_64`, the Zephyr 3.5 predecessor to upstream ZMK's `native_sim`, executed via `zmk/app/run-test.sh` inside `zmkfirmware/zmk-build-arm:3.5`) against the Keyloom-generated keymaps in `tests/firmware-behavior/`:

- `binding-set`: verifies edited `&kp J` and shifted `&kp LS(W)` produce the expected HID keycode press/release events.
- `layers`: verifies holding `&mo 4` activates the newly filled/renamed/cleared `"Nav"` layer, presses `&kp K`, and returns to base via `&to 0`.
- `hold-tap`: verifies both tap and hold paths of `&mt LSHFT A` and `&hm LCTRL S` (including hold-plus-other-key modifier chords).
- `macros`: verifies `&macro_quotes`, `&Win_Copy`, and `&Double_Click` expand to the expected keycode and mouse-button event sequences.
- `mouse-keys` and `mouse-fixture`: verifies `&mo 2` + `&mmv`, `&mkp`, and `&msc` produce the expected mouse movement, button mask, and scroll events.

#### What `firmware-behavior` Cannot Cover

ZMK's native simulator compiles the keymap, behaviors, and HID report layer for a single logical keyboard on Linux (`CONFIG_ZMK_BLE=n`, `CONFIG_GPIO=n`). It **cannot** verify:

- **BLE split synchronization** between the left (central) and right (peripheral) halves, or matrix key-position propagation over BLE GATT.
- **Bluetooth host pairing, profile switching (`&bt`), and radio power/sleep behavior.**
- **Physical hardware peripherals**: real nRF52840 GPIO matrix scanning, RGB underglow (`&rgb_ug`), indicator LEDs, backlight (`&bl`), battery reporting, and USB-C enumeration.
- **Flash persistence / NVS**: ZMK Settings and Clique/ZMK Studio runtime keymap overrides stored in internal flash.

### 5. Gated UF2 Artifacts (`firmware-artifacts`)

`firmware-build` stages the compiled `stock` and `mouse` UF2 pairs (plus `SHA256SUMS.txt`) into a run-scoped cache rather than uploading them directly. A separate `firmware-artifacts` job (`needs: [firmware-build, firmware-behavior]`) restores and uploads them **only after `firmware-build`, `firmware-diff`, and `firmware-behavior` all pass**.

Artifacts are named clearly by variant and commit SHA:

- `adv360-uf2-legacy-<short-sha>`
  - `adv360-stock-legacy-left-<short-sha>.uf2`
  - `adv360-stock-legacy-right-<short-sha>.uf2`
  - `adv360-mouse-legacy-left-<short-sha>.uf2`
  - `adv360-mouse-legacy-right-<short-sha>.uf2`
  - `SHA256SUMS.txt`
- `adv360-uf2-clique-<short-sha>`
  - `adv360-stock-clique-left-<short-sha>.uf2`
  - `adv360-stock-clique-right-<short-sha>.uf2`
  - `adv360-mouse-clique-left-<short-sha>.uf2`
  - `adv360-mouse-clique-right-<short-sha>.uf2`
  - `SHA256SUMS.txt`

## Keeping a Known-Good Recovery Kit

Before flashing any newly built `.uf2` to your Advantage360 Pro, keep a local backup folder (not only on GitHub) containing:

1. A **known-good UF2 pair** (`left` and `right`) that you have already verified on your keyboard.
2. **`settings-reset.uf2`** from the root of [`WillCraig/Adv360-Pro-ZMK`](https://github.com/WillCraig/Adv360-Pro-ZMK/blob/V3.0/settings-reset.uf2).

Keep a second keyboard (or laptop built-in keyboard) and a paperclip handy when testing unfamiliar keymap changes.

## Bootloader Recovery Steps

The nRF52840 UF2 bootloader lives in a protected flash region that `.uf2` firmware flashes do not overwrite. Even if a broken keymap disables `Mod` or `&bootloader`, you can always recover the keyboard with the physical reset buttons:

### Entering the Bootloader

- **Soft shortcut (when firmware is responsive)**:
  - **Left half**: connect via USB-C and press `Mod + Macro 1` (`&bootloader`).
  - **Right half**: connect via USB-C and press `Mod + Macro 3` (`&bootloader`).
- **Physical reset button (always works)**:
  1. Connect the half directly to your computer with a USB-C data cable.
  2. Insert a paperclip into the recessed reset pinhole near the inner top corner of that module.
  3. **Double-click** the reset button quickly (a single click only reboots the module).
  4. Wait for the `ADV360PRO` USB mass-storage volume to mount.

### Flashing Recovery Firmware

1. Flash the **left half first**: drag your known-good `*-left-*.uf2` onto `ADV360PRO`. The drive will eject automatically as the module reboots (macOS may show a "Disk Not Ejected Properly" warning; this is normal).
2. Flash the **right half second**: put the right half into bootloader mode and drag the matching `*-right-*.uf2` onto `ADV360PRO`.
3. Power both halves off, then turn the **left half on first** followed by the **right half** so the split link reconnects cleanly.

If the halves fail to sync with each other or the keyboard still behaves unexpectedly after flashing known-good firmware, run a full settings reset:

1. Flash `settings-reset.uf2` onto the **left half**, then onto the **right half**.
2. Flash your known-good `*-left-*.uf2` onto the **left half**, then `*-right-*.uf2` onto the **right half**.
3. Power-cycle both halves (left first, then right) to re-establish split pairing, then re-pair your Bluetooth host profiles.

## Warning: Clique-Stored Settings Can Mask a GitHub Flash

Clique (ZMK Studio) persists runtime keymap edits into the left half's non-volatile flash (Zephyr NVS / ZMK Settings). When you flash a new **Clique-enabled** `.uf2` built from GitHub onto a keyboard that previously had Clique edits saved:

- **The saved NVS keymap overrides the compiled keymap in the `.uf2`.**
- Your newly flashed GitHub changes may appear not to take effect at all, or only partially appear where NVS has no override.

To make a freshly flashed GitHub `.uf2` take full effect after using Clique:

1. Flash `settings-reset.uf2` onto **both** halves (left first, then right) to clear the NVS partition.
2. Flash your new `left` and `right` `.uf2` pair (left first, then right).
3. Power-cycle both halves together and re-pair Bluetooth hosts.

Note that flashing `settings-reset.uf2` clears saved Clique edits, split pairing state, and stored Bluetooth host profiles.
