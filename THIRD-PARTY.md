# Third-party notices

keyloom is MIT. `cargo deny` refuses a dependency whose license is not in `deny.toml`. GPL is not on that list, so Zed's GPL editor crates cannot land here by accident. Nothing in this repository is copied from zmk.dev.

Regenerate the crate list after a lockfile change:

```sh
cargo metadata --format-version 1 --locked \
  | jq -r '.packages[] | select(.source != null) | "\(.name) \(.version) \(.license // "unknown") \(.repository // "")"' \
  | sort -u
```

## Fixtures

| Path | Source | License |
| --- | --- | --- |
| `fixtures/adv360/info.json` | Kinesis `Adv360-Pro-ZMK` `config/info.json` | MIT |
| `fixtures/adv360/stock.keymap` | Kinesis `Adv360-Pro-ZMK` V3.0 `config/adv360.keymap` | MIT |
| `fixtures/adv360/mouse.keymap` | Will Craig's `Adv360-Pro-ZMK` branch `cursor/mouse-emulation-1-42b0` | MIT |
| `fixtures/corpus/*.keymap` | ZMK app example keymaps (headers name The ZMK Contributors) | MIT |
| `fixtures/synthetic/*.keymap` | Written for these tests | MIT |

The corpus is input for the byte-stable round trip. keyloom does not ship those keymaps as product data.

## Rune (migration, alongside GPUI until cutover)

| Component | Source | Pinned revision | License |
| --- | --- | --- | --- |
| `rune` and its sibling workspace crates (57 git packages; see `Cargo.lock`) | [anomalyco/rune](https://github.com/anomalyco/rune) | `c0dd5bae36d5f76eb437ba91a6dd8d1763adcf47` | MIT (Copyright (c) 2026 Anomaly); `rune-svg` is MIT AND BSD-3-Clause; `rune-text-fonts` is MIT AND OFL-1.1 |

Rune is used only by the `keyloom-rune` implementation crate, which lands
alongside the GPUI editor until the cutover is approved. The GPUI `keyloom`
crate and its dependencies remain in the workspace and are still the shipped
editor; this entry is additive. All Rune crates come from one pinned git
revision, so `deny.toml` allows `https://github.com/anomalyco/rune` in
`[sources].allow-git` while keeping `unknown-git = "deny"`.

Rune is MIT-licensed, but binaries built with it also carry Rune's third-party
notices:

- Rune `LICENSE` — MIT, Copyright (c) 2026 Anomaly.
- Rune `THIRD_PARTY_NOTICES.md` — Chromium Windows cursor PNG files (BSD-3-Clause,
  `crates/rune-el/src/input/cursor/*.png`); Win32 FFI bindings derived from
  `windows-sys`/`windows-link` (MIT, `crates/rune-win32/LICENSE-MIT`, Windows
  builds); and, only when the `math` feature is enabled, KaTeX fonts
  (OFL-1.1) and RaTeX/unicode-normalization/wasmi. `math` is not in the
  current dependency graph.
- Bundled asset licenses in the current graph: Inter fonts (OFL-1.1,
  `crates/rune-text-fonts/assets/Inter-LICENSE.txt`) and IBM Plex Mono
  (OFL-1.1, `IBMPlexMono-LICENSE.txt` in the same crate); `rune-svg` path-stroke
  code (BSD-3-Clause, `crates/rune-svg/LICENSE-BSD-3-CLAUSE`); `rune-brotli`
  (`LICENSE-MIT` and `LICENSE-BSD-3-CLAUSE`); `rune-a11y`
  (`THIRD_PARTY_NOTICES.md`: AccessKit, Chromium and kurbo notices).
