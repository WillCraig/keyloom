# Keyloom Roadmap

Keyloom is transitioning from the Linux-first Rust/GPUI desktop app (preserved unchanged on the [`linux`](https://github.com/WillCraig/keyloom/tree/linux) branch) to a native multiplatform Apple SwiftUI app for **iPad** (targeting iPad Air 4th gen on iPadOS 27 with Apple Pencil 2, plus forward compatibility for Apple Pencil Pro / hover) and **Mac**.

The byte-preserving Rust core in `crates/keyloom-keymap` remains the single source of truth — keeping its fuzz suite, `proptest` invariants, and line-coverage floor intact — exposed to Swift through a minimal UniFFI bridge (`crates/keyloom-ffi`) packaged as `KeyloomFFI.xcframework`.

## Architecture

- **Core parser & splicer (`crates/keyloom-keymap`)**: pure Rust (`unsafe_code = "forbid"`), tree-sitter-devicetree span splicing, 100-step undo/redo byte snapshots, `info.json` KLE layout math, plain-language action catalog, modifier combo synthesis, and quick-layout diff previews.
- **UniFFI bridge (`crates/keyloom-ffi`)**: thin `uniffi` 0.33 crate (`unsafe_code = "allow"` isolated here) exposing `KeymapSession`, `PhysicalLayoutHandle`, and catalog/label helpers. Built via `script/build-xcframework.sh` for macOS, iOS, and iOS Simulator.
- **Native Apple app (`apps/keyloom-apple`)**: single multiplatform SwiftUI app (iPadOS 17+ / macOS 14+) backed by the `KeyloomCore` Swift package and XcodeGen `project.yml`.
- **Diagnostics**: first-party Apple `MetricKit` (`DiagnosticsManager`) only — zero third-party SDKs.
- **CI**: GitHub-hosted `macos-latest` runners only (public repository; never self-hosted).

## Milestones & Status

### Phase 0: Preservation & UniFFI Bridge
- [x] Preserve the Rust/GPUI Linux edition unchanged on the `linux` branch.
- [x] Create `crates/keyloom-ffi` UniFFI bridge with full session, layout, catalog, modifier, layer, quick-preview, and history APIs.
- [x] Add Rust integration tests for `keyloom-ffi` (`crates/keyloom-ffi/tests/ffi_bridge.rs`).
- [x] Add `script/build-xcframework.sh` to build `KeyloomFFI.xcframework` for macOS, iOS, and iOS Simulator and regenerate `keyloom_ffi.swift`.
- [x] Add GitHub-hosted macOS CI workflow (`.github/workflows/apple.yml`).

### Phase 1: Multiplatform SwiftUI Editor (iPad + Mac Parity)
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

### Phase 2: Firmware Build & Bootloader Flashing
- [x] GitHub Actions workflow status/dispatch client (`GitHubActionsClient`) with Keychain-stored optional PAT.
- [x] `.uf2` magic-header validator and security-scoped bootloader drive writer (`BootloaderFlashWriter`).
- [x] `FirmwareFlashSheetView` UI for GitHub Actions builds and `.uf2` bootloader drive selection.
- [ ] End-to-end hardware test flashing Advantage360 Pro left/right halves via USB-C on iPad Air (Files bootloader volume) and Mac.
- [ ] Direct artifact `.zip` download & `.uf2` extraction inside the app (currently links directly to the GitHub Actions run artifacts page).

### Phase 3: ZMK Studio Live Wireless Editing (CoreBluetooth)
- [x] Design stub (`ZMKStudioStub.swift`, `ZMKStudioStubSheetView.swift`) with GATT service/RPC UUIDs, transport protocol, and `&studio_unlock` safety audit.
- [ ] Implement `CBCentralManager` / `CBPeripheralDelegate` transport and ZMK Studio protobuf RPC framing.
- [ ] Bidirectional sync keeping `.keymap` bytes as the source of truth and blocking edits that remove the last `&studio_unlock` binding.

### Phase 4: Beyond Clique & GPUI Retirement
- [ ] `macros.dtsi` editor without a 12-macro cap.
- [ ] Structured editors for home-row mods, tap dance, and mod-morph while preserving raw round-tripping.
- [ ] Retire `crates/keyloom` GPUI window from `main` once the Apple app is verified on iPad and Mac (keeping `linux` branch archived and CLI commands intact as needed).
