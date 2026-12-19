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
- The explicit `version = "0.0.1"` matches the pinned git package's own
  Cargo.toml (`[package] version = "0.0.1"`). It is not a floating registry
  requirement; it exists so `cargo deny`'s `wildcards = "deny"` ban passes
  without relaxing `deny.toml`. The `rev` is the exact pin.
- Features: Rune's default features (including `devtools`, `headless`, `json`,
  `png`, `text-full`, desktop backends, and accessibility). Debug and CI builds
  satisfy `dev_tooling_enabled()` (`debug_assertions` + `devtools`), so Rune's
  tooling flag table exposes `--snap`, `--tree`, `--script`, `--scene`,
  `--list-scenes`, `--at`, `--size`, `--scale`, `--fps`. Release builds do not
  enable Rune's `tooling` feature, so `rune::tooling::flags()` is empty, Rune
  parses no process flags, and the release binary links only the window plus
  the `keyloom` CLI. `native-file-dialog` is not enabled because Keyloom never
  opens a native file dialog.
- `Cargo.lock` after the cutover removes GPUI: 919 → 145 locked packages
  (−774; the remaining graph is the three workspace crates plus Rune's 57 git
  packages and their crates.io dependencies, **0 `gpui*` entries**). Rune stays
  on the exact pinned rev above; no crates.io versions moved during the
  lockfile prune.
- Workspace profile: `[profile.dev.package."*"]` and `[profile.ci.package."*"]`
  set `debug = false` (dependencies build without debug info, including Rune's;
  workspace crates keep line tables) to keep the shared target small.
- `deny.toml`: `[sources] allow-git = ["https://github.com/anomalyco/rune"]`
  with `unknown-git = "deny"` kept; `"OFL-1.1"` is in the license allowlist
  for `rune-text-fonts` (Inter fonts). `rune-svg` is `MIT AND BSD-3-Clause`.
  No GPL/unknown-license crate is in the graph. See `THIRD-PARTY.md`.
- Upstream churn: `git log --since=30.days --oneline | wc -l` in the clone at
  the pinned rev was 5716 (counted at 2026-12-18T01:42:33Z; the window ran from
  2026-11-17T20:56:23-06:00 through the pin commit at 2026-12-18T00:47:30Z).
  Treat `dev` as moving quickly.

## Pin policy: exact rev, deliberate bumps only

1. **Exact revision, never a branch.** `crates/keyloom-rune/Cargo.toml` names
   one 40-character `rev`. Do not replace it with a branch, tag or wildcard,
   and do not let a routine `cargo update` move it. There are no tags or
   crates.io releases to fall back on.
2. **Bumping is a deliberate PR of its own.** Do not mix a Rune bump with
   feature, CI or docs work. Record the old and new rev, the new commit date,
   why the bump is wanted, and the audit of any new/changed transitive crates
   or licenses in the PR body and `PINS.md`.
3. **How to bump.**
   - Choose and audit a newer `anomalyco/rune` commit.
   - Edit the `rev` in `crates/keyloom-rune/Cargo.toml`; if upstream's
     `[package] version` changed, update `version` to match so the cargo-deny
     wildcard ban still passes.
   - Run `cargo metadata --format-version 1 >/dev/null` (or any cargo
     build/check) to refresh `Cargo.lock`, then review `git diff Cargo.lock`:
     only Rune's git workspace crates and their required transitive changes
     should move; do not run a blanket `cargo update`.
   - Update `docs/rune-migration/PINS.md` and `THIRD-PARTY.md` (revision and any
     new license/notice entries), and `deny.toml` only if a new allowed
     license or source is genuinely required.
   - Re-run the full gate: `cargo fmt --all --check`;
     `CARGO_BUILD_JOBS=4 bash script/test.sh`; `cargo clippy --workspace
     --all-targets -- -D warnings`; `cargo deny check` (cargo-deny 0.22.3+);
     `bash script/rune_smoke.sh`; `bun test script/version.test.ts` plus
     `bun script/version.ts --check --check-built` after building `keyloom`;
     `cargo build --release -p keyloom` (record the release binary size); and a
     real launch check on macOS and Linux (headless scene + brief process-alive
     launch). Re-gate on both macOS and Linux before merging.
4. **Never go backwards or float.** Keep the locked version in `Cargo.lock`
   until a deliberate bump; do not automatically pick up Rune updates in
   dependabot/renovate-style loops.

## Platform status (2026-12-19)

- Linux: headless build/tests/smoke green on the migration branch; the
  cutover PR's Linux gate runs on Delvargo next.
- macOS: PR #76 Mac gate green on 2026-12-19 (Apple Silicon arm64: 276 tests,
  fmt, clippy, workspace build, headless smoke, 6-second real launch with no
  errors). Real IME and native accessibility remain tracked follow-ups.
- Windows: setup and headless tests are part of the CI matrix; real Windows
  launch/IME verification is deferred to a tracked follow-up.
- Real OS IME (macOS `NSTextInputClient`, Windows IMM32, Wayland
  `text-input-v3`) and native accessibility (`NSAccessibility` / UI Automation)
  are not blockers for the cutover; they are tracked issues, not verified
  claims (see `PARITY.md` J1/J11 and `docs/headless-testing.md`).
