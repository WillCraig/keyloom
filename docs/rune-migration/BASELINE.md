# Keyloom baseline before the Rune migration

Recorded 2026-12-18 on Delvargo (Linux, Ryzen 7 3700X, 32 GB RAM) in
`/home/delvargo/.t3/scratch/2026-12-18-host-lane-you-are-on-307d58fb/keyloom`.
This is the working tree at `main` `735130b8ab5bc7d07d0c553c2842ecfe8736c2eb`
before any migration code change. All gates below ran with `CARGO_BUILD_JOBS=4`,
one target directory (`keyloom/target`), and no other checkout created.

## 1. Live repository state

| Item | Value | Command |
| --- | --- | --- |
| Default branch / HEAD | `main` at `735130b8ab5bc7d07d0c553c2842ecfe8736c2eb` (2026-12-17 15:43:31 -0500, "Merge pull request #74 from WillCraig/t3/64183475") | `git ls-remote`/`gh repo view`, `git log -1` |
| Repo description | "Native Rust + GPUI keymap editor for ZMK keyboards (Kinesis Advantage360 Pro first). Working name." | `gh repo view WillCraig/keyloom --json ...` |
| Last push to origin | 2026-12-17T22:44:06Z (branch `ci/release-tags-dispatch-dec17`) | `gh repo view`, `gh pr list` |
| Cargo version baseline | `0.1.35` (`bun script/version.ts --print`) | see §3 |
| Open PRs | **#75** "ci: run release builds only on v* tags and workflow_dispatch", head `ci/release-tags-dispatch-dec17` @ `1511503`, MERGEABLE, 1 commit ahead of main, touches `.github/workflows/ci.yml` and `.github/workflows/release.yml`; all PR checks pass (lint, test ubuntu/macos/windows, coverage, smoke, firmware-build/behavior/artifacts, version-check) | `gh pr list --state open`, `gh pr checks 75` |
| PR #74 | **MERGED** as `735130b` (2026-12-17T20:43:31Z), title "CI: speed up keyloom workflows"; no open PR remains for it | `gh pr view 74` |
| Open issues | **#73** CI structural speedups: firmware west-build parallelism, cache consolidation, matrix/tagging policy; **#72** [Prospecting] Improvement proposals from factory survey 2026-12-12; **#57** Audit how many firmware test keymaps CI should build; **#50** Early CLI release and an AUR package for Omarchy (labels enhancement, release); **#46** Post-quantum readiness: crypto and certificates; **#41** `render` can allocate ~1 GB and write a 194 MB PNG from a two-key layout (app/cursor); **#29** iPad version: edit, build, and flash Advantage360 firmware (deferred, direction); **#28** Optional later spike: evaluate Rune (anomalyco/rune) as a second UI (deferred, spike) | `gh issue list --state open` |
| Remote branches | 34 refs under `refs/remotes/origin` | `git branch -r \| wc -l` |

### In-flight branches and collision risk

Only one branch is a live PR and it is CI-workflow-only:

| Branch | Ahead / behind `main` | Last commit | Note |
| --- | --- | --- | --- |
| `origin/ci/release-tags-dispatch-dec17` | +1 / 0 | `1511503` ci: gate release builds to v* tags and workflow_dispatch | **Open PR #75. Owns `ci.yml` + `release.yml` edits.** |

All other remote branches are either stale feature branches (0 ahead of main,
last touched 2026-11-28..2026-12-13) or the paused Apple/SwiftUI track:

- Ahead of main (stale, no open PR): `cursor/1-build-speed-f9e6` +2,
  `cursor/1-clique-parity-f9e6` +1, `cursor/1-m1-keymap-model-f9e6` +4,
  `cursor/4-agent-cli-f9e6` +4, `cursor/4-undo-redo-2b4f` +1,
  `cursor/four-step-guide-b8a7` +3, `cursor/keyboard-move-undo-18eb` +1,
  `cursor/layer-fill-rename-clear-b8a7` +4, `cursor/modifier-row-b8a7` +4,
  `cursor/name-failed-key-18eb` +1, `cursor/open-zoom-unsaved-18eb` +1,
  `cursor/plain-binding-names-18eb` +1, `cursor/quick-layout-preview-b8a7` +3.
- Paused Apple track: `origin/swiftui-apple` +13, `origin/swiftui-apple-polish` +12.
- All remaining branches are 0 ahead of `main` (`t3/*`, `fix/*`,
  `cursor/*`, `47-versioning-rule`, `linux`, etc.). Do not delete or reuse them.

Recent main history (first 10, `git log --oneline -10`):

```
735130b Merge pull request #74 from WillCraig/t3/64183475
d977951 CI: make lint gate fail-closed and always run required firmware checks
ea5b66f CI: include firmware-behavior tests in firmware path filter
82a98bc CI: gate firmware builds on relevant paths, parallelize lint, trim GUI deps
d5aedbf Merge pull request #58 from WillCraig/47-versioning-rule
611a01e version: standalone --check-built, fail-closed bump gate, GH_REPO for publish
c0206e9 Merge remote-tracking branch 'origin/main' into 47-versioning-rule
0ef976c Merge pull request #71 from WillCraig/t3/a5a032f2
cdc423e Fix keycaps spoken-name test expectation (Shift Q)
dcd16ac Merge pull request #70 from WillCraig/t3/895b4daf
```

### CI workflows

- `.github/workflows/ci.yml`: triggers `pull_request` and `push main` (+ nothing
  else; PR #75 adds `workflow_dispatch` and changes release gating). Jobs:
  `lint-checks` (fmt, clippy `--profile ci` with and without
  `keyloom/test-support`, cargo deny, cargo machete, typos, actionlint, Bun
  version tests), `version-check` (builds CLI, `bun script/version.ts --check
  --check-built`), `lint` (fail-closed gate over both), `test (ubuntu-latest /
  macos-latest / windows-latest)` (`bash script/test.sh` headless),
  `coverage` (`bash script/coverage.sh`, floor 85%), `smoke` (build `--profile
  ci`, run `script/smoke.sh` under `xvfb-run` with lavapipe, upload screenshot),
  `firmware-build`, `firmware-behavior`, `firmware-artifacts`, `tag` (push only:
  annotated `vX.Y.Z` tag), `release` (reusable `release.yml`).
- `.github/workflows/fuzz.yml`: daily + manual `cargo fuzz` parse target
  (nightly toolchain via `RUSTUP_TOOLCHAIN`, 2-minute PR-less job).
- `.github/workflows/mutants.yml`: weekly + manual `cargo mutants --package
  keyloom-keymap` (non-blocking, `continue-on-error: true`).
- `.github/workflows/release.yml`: `workflow_call` / `workflow_dispatch`; matrix
  Linux x86_64, macOS aarch64, Windows x86_64; publish gated by manual input
  (PR #75 adds `push: tags: ['v*']`).
- Composite action `.github/actions/rust-setup/action.yml`: Rust 1.100.1,
  sccache, rust-cache, `script/linux-gui-deps.sh --link-only` or full script
  for smoke.
- Branch protection checks named in `README.md`: `ci / lint`,
  `ci / test (ubuntu-latest)`, `ci / test (macos-latest)`, `ci / coverage`,
  `ci / smoke`, plus `firmware-build`, `firmware-behavior`,
  `firmware-artifacts` (per `ci.yml` comment); Windows test is required
  (#45 closed). Never rename these job names.

### Conventions from `AGENTS.md` / `README.md`

- Inner headless loop: `bash script/test.sh` (runs `cargo test --workspace
  --all-targets --features keyloom/test-support`, adds `--profile ci` when
  `CI=true`). Narrowing: `bash script/test.sh search_enter`,
  `bash script/test.sh --test render_golden`, `bash script/test.sh -p
  keyloom-keymap fuzz`. Snapshots refresh: `INSTA_UPDATE=1 bash script/test.sh
  --test render_golden`.
- Lint: `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --
  -D warnings`; `cargo clippy --workspace --all-targets --features
  keyloom/test-support -- -D warnings`.
- Coverage floor: `bash script/coverage.sh` vs `coverage-floor.txt` = `85`.
- Versioning hard rule (`AGENTS.md`): version is `MAJOR.MINOR.PATCH`,
  `MAJOR.MINOR` = `0.1` in `Cargo.toml`, `PATCH` derived from first-parent git
  count from baseline `4c70bb00...` with `starting_patch = 1`; never hand-bump;
  every push to `main` gets annotated tag `vX.Y.Z`. `build.rs` computes
  `KEYLOOM_VERSION`/`KEYLOOM_GIT_SHA`; `script/version.ts` is the Bun check.
- Safety: Rust `unsafe_code = "forbid"`; clippy `all` + `pedantic` warn and
  CI denies warnings; `cargo deny` license allowlist + `unknown-git = "deny"`.
- Rust 1.100.1 via `rust-toolchain.toml`; Linux link flag `-fuse-ld=mold`.

## 2. Baseline gates (before any change)

Toolchain present: `rustc 1.100.1 (20ddd0171 2025-11-25)` (active via
`rust-toolchain.toml`), `cargo 1.100.1`, `bun 1.4.5`, `mold` at
`/home/delvargo/.local/bin/mold`; pkg-config confirms `xkbcommon`, `fontconfig`,
`wayland-client`, `xcb`. `DISPLAY`/`WAYLAND_DISPLAY` are unset by
`script/test.sh`.

### 2.1 `CARGO_BUILD_JOBS=4 bash script/test.sh`

Command (log: `/tmp/opencode/keyloom-audit/baseline-test.log`):

```sh
CARGO_BUILD_JOBS=4 bash script/test.sh > /tmp/opencode/keyloom-audit/baseline-test.log 2>&1
```

Result: **exit 0**. Build: `Finished test profile [unoptimized + debuginfo]
target(s) in 2m 40s` (cold dependency build; 861-package lockfile). No warnings
or failures in the test log. **127 passed, 0 failed, 0 ignored** across 16 test
binaries:

| Crate | Test binary | Passed | Failed | Ignored | Time |
| --- | --- | ---: | ---: | ---: | ---: |
| `keyloom` | `unittests src/lib.rs` (23 `#[gpui_kit::test]` editor + 1 plain editor + 2 picture tests) | 26 | 0 | 0 | 3.23s |
| `keyloom` | `unittests src/main.rs` | 0 | 0 | 0 | 0.00s |
| `keyloom` | `tests/cli.rs` | 14 | 0 | 0 | 1.23s |
| `keyloom` | `tests/property.rs` | 3 | 0 | 0 | 0.43s |
| `keyloom` | `tests/render_golden.rs` | 1 | 0 | 0 | 1.09s |
| `keyloom` | `tests/skill.rs` | 2 | 0 | 0 | 0.56s |
| **`keyloom` subtotal** | | **46** | **0** | **0** | |
| `keyloom-keymap` | `unittests src/lib.rs` (keymap 16, catalog 11, label 3, layout 1, replace 7) | 38 | 0 | 0 | 0.01s |
| `keyloom-keymap` | `tests/fuzz.rs` | 4 | 0 | 0 | 0.21s |
| `keyloom-keymap` | `tests/history.rs` | 10 | 0 | 0 | 0.15s |
| `keyloom-keymap` | `tests/layers.rs` | 5 | 0 | 0 | 0.01s |
| `keyloom-keymap` | `tests/model.rs` | 2 | 0 | 0 | 0.01s |
| `keyloom-keymap` | `tests/modifiers.rs` | 6 | 0 | 0 | 0.00s |
| `keyloom-keymap` | `tests/property.rs` | 2 | 0 | 0 | 0.06s |
| `keyloom-keymap` | `tests/quick.rs` | 5 | 0 | 0 | 0.01s |
| `keyloom-keymap` | `tests/roundtrip.rs` | 8 | 0 | 0 | 0.01s |
| `keyloom-keymap` | `unittests examples/firmware_scenarios.rs` | 1 | 0 | 0 | 0.04s |
| **`keyloom-keymap` subtotal** | | **81** | **0** | **0** | |
| **Workspace total** | | **127** | **0** | **0** | |

Notes: `--all-targets` does not run doc-tests, so none were run. GPUI Linux
linking succeeded with the installed system libraries; there was no need to
fall back to testing core crates separately. Every test in the run is named in
the log; no known-red or ignored test exists at this commit.

Editor tests (23, all `#[gpui_kit::test]`, `crates/keyloom/src/editor.rs:1794-3462`):
`selecting_a_key_and_saving_changes_only_that_binding`,
`searching_for_a_key_and_saving_changes_only_that_binding`,
`undo_after_save_writes_the_earlier_bytes`,
`redo_reapplies_an_edit_until_a_new_one`,
`undo_keeps_uncommitted_text_until_a_binding_is_stored`,
`search_enter_undo_redo_and_save_round_trip_the_bytes`,
`keycaps_name_the_layer_key_and_binding`,
`modifier_row_writes_one_binding_and_undoes_it`,
`fill_rename_and_clear_undo_one_layer_at_a_time`,
`a_rejected_binding_names_the_key_and_leaves_the_file`,
`a_failed_save_names_the_key_and_leaves_the_file`,
`a_stale_save_is_refused_and_external_bytes_stay`,
`opens_a_path_zooms_and_keeps_unsaved_bytes`,
`a_length_mismatch_names_each_wrong_layer`,
`mouse_button_has_a_plain_name_and_battery_search_splices_one_span`,
`colemak_preview_cancels_and_apply_undoes_in_one_step`,
`replace_from_file_previews_cancels_applies_and_undoes_in_one_step`,
`replace_stock_and_invalid_candidates_leave_the_window_alone`,
`replace_commits_a_dirty_field_and_clamps_to_fewer_layers`,
`function_row_is_hidden_without_fn_bindings`,
`keyboard_moves_undo_and_redo_without_writing`,
`a_missing_sibling_uses_the_bundled_layout_without_confirming_it`,
`guide_shows_four_steps_and_dismiss_leaves_the_keymap`.
Plus one plain unit test `changed_ends_ignores_a_shared_prefix_and_suffix`
(`editor.rs:3385-3391`).

### 2.2 Formatting

```sh
cargo fmt --all --check
```

Result: exit 0, no output.

### 2.3 Clippy

Log: `/tmp/opencode/keyloom-audit/baseline-clippy.log`. Local dev profile (as in
`AGENTS.md`; CI additionally passes `--profile ci`).

```sh
CARGO_BUILD_JOBS=4 cargo clippy --workspace --all-targets -- -D warnings
```

Result: exit 0, `Finished dev profile [unoptimized + debuginfo] target(s) in
1m 11s` (72 s wall), zero warnings.

```sh
CARGO_BUILD_JOBS=4 cargo clippy --workspace --all-targets --features keyloom/test-support -- -D warnings
```

Result: exit 0, `Finished dev profile [unoptimized + debuginfo] target(s) in
3.02s`, zero warnings.

### 2.4 Bun version tests

```sh
bun test script/version.test.ts
```

Result: exit 0 — `33 pass, 2 skip, 0 fail`, 74 `expect()` calls, 35 tests
across 1 file (816 ms). `bun script/version.ts --print` -> `0.1.35` (exit 0).

### 2.5 Gates not run locally (tool absent) and their CI state

`which cargo-llvm-cov cargo-deny cargo-machete typos xvfb-run` found none
installed on Delvargo, so these were not run locally: `bash
script/coverage.sh` (coverage floor 85), `cargo deny check`, `cargo machete`,
`typos`, and the Xvfb `script/smoke.sh` (also needs a display stack). On PR
#75 at the time of this audit, GitHub Actions reported all of these passing:
`lint checks`, `version-check`, `lint`, `test (ubuntu-latest)`,
`test (macos-latest)`, `test (windows-latest)`, `coverage`, `smoke`,
`firmware-build`, `firmware-behavior`, `firmware-artifacts`.

### 2.6 Known reds / external state

- Push run `50153258952` on `main` (`735130b`, 2026-12-17T20:43:35Z) has
  conclusion **failure**: every job passed except `release / release
  (windows-x86_64.exe)` step **"Verify built binary reports the tag version"**.
  This is a pre-existing Windows release verification failure, not a Rust
  test/lint failure. PR #75's run `50175893268` is green on all its checks.
- Weekly fuzz runs `50068917178` (2026-12-17) and `49862142229` (2026-12-16)
  succeeded.

## 3. Disk use and hygiene

- Started with `/home` at 34 GB free (`df -h /home`: 464G size, 429G used, 34G
  avail, 93%). Other agents on Delvargo were building Rune concurrently during
  this audit, so free space fell faster than this repo's own use: 25G during
  the test build, 23G after tests, 19G after clippy. No disk errors or failures
  occurred.
- This repo uses exactly one target directory (`keyloom/target`), no duplicate
  clone, no worktree. Scratch directory after gates: **5.2G**
  (`keyloom/target` 5.2G; `keyloom/.git` 852K; everything else in the repo
  1.5M). Logs and read-only Rune text extracts live in
  `/tmp/opencode/keyloom-audit` (small; Rune was inspected through the GitHub
  API, not cloned).
- After the baseline gates: `df -h /home` -> 464G size, 445G used, **19G avail
  (97%)**. Future migration slices should assume ~5G per full GPUI+Rune clean
  target on this box and keep `CARGO_BUILD_JOBS=4`.
- Nothing outside this scratch directory was written or deleted; no other
  person's worktree or files were touched.

## 4. Branch/build artifacts of this audit

- Branch `rune-migration-audit` from `main` `735130b`, docs only:
  `docs/rune-migration/PARITY.md` and `docs/rune-migration/BASELINE.md`.
- No code, manifest, lockfile, workflow, fixture, or test changed.
- Commit identity: `Will Craig <24501963+WillCraig@users.noreply.github.com>`.
