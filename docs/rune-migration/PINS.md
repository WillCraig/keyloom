# Pinned dependency record

## Rune

- Dependency:
  ```toml
  rune = { git = "https://github.com/anomalyco/rune", rev = "c0dd5bae36d5f76eb437ba91a6dd8d1763adcf47", version = "0.0.1" }
  ```
  in `crates/keyloom-rune/Cargo.toml`.
- Repository: <https://github.com/anomalyco/rune> (default branch `dev`, no tags
  or crates.io releases; MIT, Copyright (c) 2026 Anomaly).
- Pinned revision: `c0dd5bae36d5f76eb437ba91a6dd8d1763adcf47`
  (committer date 2026-12-18T11:47:30+11:00; 8193 commits on dev at pin time).
- Features: default features (includes the debug/headless tooling; release
  builds that need `--snap`/`--tree`/`--script` require Rune's `tooling`
  feature). `native-file-dialog` is not enabled because Keyloom never opens a
  native file dialog.
- `Cargo.lock`: 861 → 919 packages (+57 Rune workspace git crates + the
  `keyloom-rune` workspace crate; 0 new crates.io packages; 859 registry
  packages unchanged).
- Workspace profile: `[profile.dev.package."*"]` and `[profile.ci.package."*"]`
  set `debug = false` (dependencies build without debug info, including GPUI's;
  workspace crates keep line tables) to keep the shared target small.
- `deny.toml`: `[sources] allow-git = ["https://github.com/anomalyco/rune"]`
  with `unknown-git = "deny"` kept; `"OFL-1.1"` added to the license allowlist
  for `rune-text-fonts` (Inter fonts). `rune-svg` is `MIT AND BSD-3-Clause`.
  No GPL/unknown-license crate is in the graph. See `THIRD-PARTY.md`.
- Upstream churn: `git log --since=30.days --oneline | wc -l` in the clone at
  the pinned rev was 5716 (counted at 2026-12-18T01:42:33Z; the window ran from
  2026-11-17T20:56:23-06:00 through the pin commit at 2026-12-18T00:47:30Z). Treat `dev` as moving quickly; bumping the pin is a
  deliberate change with the same gate.
- macOS/Windows: Rune has native code for both (AppKit window/IME/a11y, Win32
  window/IMM32/UI Automation), but this PR verifies Linux only. Upstream CI on
  `dev` was red for macOS test shards and several scheduled Linux/Windows test
  shards at audit time; Windows PR coverage is compile-only. macOS and Windows
  Keyloom behaviour is unverified (see `PARITY.md` J1/J11 and the PR body).
