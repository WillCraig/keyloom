# Third-party notices

keyloom is MIT. Nothing in this repository is copied from zmk.dev.

## Blood

Keyloom is written in [Blood](https://blood-lang.org/) v0.0.24 (MIT, Copyright (c) 2026 Anomaly). `package.lock` pins the Blood packages used by the build:

| Package | Source | License |
| --- | --- | --- |
| `abi`, `color`, `gpu`, `motion`, `ui`, `ui.app`, `ui.authority`, `ui.doc`, `ui.handoff`, `ui.render_plan`, `ui.tokens` | [anomalyco/blood](https://github.com/anomalyco/blood) `pkg/` at tag `v0.0.24` | MIT (Copyright (c) 2026 Anomaly) |

The `ui` package links native desktop shell code from its own package tree. On Linux that includes optional Wayland/XCB/xkbcommon, Vulkan/wgpu, FreeType/HarfBuzz and DBus system libraries; on macOS AppKit/Metal/CoreText/CoreGraphics/ImageIO; on Windows D3D12/DirectWrite/DComp/IMM32/UIA. Binaries built with Blood also carry the notices in the compiler toolchain's `THIRD-PARTY-NOTICES.md` and `UNICODE-LICENSE.txt`.

## Fixtures

| Path | Source | License |
| --- | --- | --- |
| `fixtures/adv360/info.json` | Kinesis `Adv360-Pro-ZMK` `config/info.json` | MIT |
| `fixtures/adv360/stock.keymap` | Kinesis `Adv360-Pro-ZMK` V3.0 `config/adv360.keymap` | MIT |
| `fixtures/adv360/mouse.keymap` | Will Craig's `Adv360-Pro-ZMK` branch `cursor/mouse-emulation-1-42b0` | MIT |
| `fixtures/corpus/*.keymap` | ZMK app example keymaps (headers name The ZMK Contributors) | MIT |
| `fixtures/synthetic/*.keymap` | Written for these tests | MIT |

The corpus is input for the byte-stable round trip. keyloom does not ship those keymaps as product data.
