# Rune migration swarm ledger

Every delegated agent that ran for this PR. Model for every delegated agent:
`opencode / opencode-go/deepseek-v4.1-flash` (DeepSeek V4.1 Flash 1214).
The master coordinator is the parent session and is not counted. T3 Code's
child-task tool (`delegate_task`, provider `opencode`, isolation `shared`) was
available and used for every entry below; no work was silently done "in-thread"
by a child. Task ids are the T3 delegated-task UUIDs.

## Honest count

- **50 delegated agent tasks ran**, across **48 distinct scopes** plus **2 duplicate re-launches**:
  the first final-audit batch lost its tool response on a validation error, so F1
  and F2 were launched again; both the originals (#49, #50) and the re-launches
  (#43, #44) completed and are counted. One delegate (F3 a11y, #45) failed with an
  agent tool error after starting; the coordinator completed the tree-level a11y
  audit directly in `notes/FINAL-a11y.md`.
- Will asked for a swarm of 100. **100 did not run and is not claimed.** Keyloom's
  whole UI is one 1793-line file (`crates/keyloom/src/editor.rs`), so the honest
  scale is the work's real seams: 10 UI/state slices on disjoint files + 4 GPUI
  parity-test port agents + 1 smoke-script agent, 2 state/shell parity reviews,
  1 license audit, 1 scripted-proof plan, 1 upstream/size risk note, 1 IME
  comparison, 4 adversarial reviews, 6 per-row-group parity verifications,
  4 gap-closure test agents, 1 temp-dir hygiene pass, 6 final audits (with 2
  duplicate launches). No make-work agents were created to inflate the count.
- Concurrency: at most **3 build-heavy agents** at a time (cargo target lock
  serializes builds); read-only research/review agents ran wider (6 in Wave 1,
  6–10 concurrent during Waves 3–4). One shared target dir (`keyloom/target`),
  `CARGO_BUILD_JOBS=4`, `[profile.dev.package."*"] debug = false`.
- One agent (IME comparison, #23) was cancelled after it had already written its
  deliverable `notes/IME-compare.md`; the notes were used and its conclusion was
  re-verified directly against the Rune source and `gpui-base` source.

## Summary by wave

| Wave | Purpose | Agents |
| --- | --- | ---: |
| 1 | Rune API research (read-only) | 6 |
| 2 | Implementation slices, research, reviews, parity port, smoke (incl. 1 cancelled after notes) | 21 |
| 3 | Adversarial reviews, per-row-group parity verification, gap-closure tests, hygiene | 15 |
| 4 | Final src/repo/a11y/visual/portability/performance audits (incl. 2 duplicate re-launches; 1 failed) | 8 |
| **Total** | | **50** |

## Wave 1 — Rune API research (read-only)

| # | Task id | Title | Slice / role | Model | Outcome |
| ---: | --- | --- | --- | --- | --- |
| 1 | `446082ac-ec66-4e44-9557-0e9f87e5e921` | R1 TextEdit/text_input API | S5/S9 pre-work | deepseek-v4.1-flash | completed |
| 2 | `82622f7e-cd13-4178-a358-ed842f75100b` | R2 Key routing/focus API | S9 pre-work | deepseek-v4.1-flash | completed |
| 3 | `d2c7fbb2-3baa-485b-a179-c58a47bd25ab` | R3 Close request + modal API | S4 pre-work | deepseek-v4.1-flash | completed |
| 4 | `07908990-94ba-4514-994d-73793de1350b` | R4 Headless tooling + Runtime test API | S11/S12 pre-work | deepseek-v4.1-flash | completed |
| 5 | `f4d546ab-632a-4c05-bc04-253c5b5d89c1` | R5 Rune styling/theme primitives | S2-S10 pre-work | deepseek-v4.1-flash | completed |
| 6 | `f5e81c98-394d-4ef1-98b1-a187cd06e73a` | R6 Rune accessibility tree + queries | S11 pre-work | deepseek-v4.1-flash | completed |

## Wave 2 — implementation slices, research and parity-test port

| # | Task id | Title | Slice / role | Model | Outcome |
| ---: | --- | --- | --- | --- | --- |
| 7 | `71ce5172-0efd-459e-b278-d1568ff9ac7e` | S3 Board + layout | S3 | deepseek-v4.1-flash | completed |
| 8 | `b5398138-64de-452c-94b6-e40ce6103d82` | S5 Finder + binding field | S5 | deepseek-v4.1-flash | completed |
| 9 | `d46982d1-1089-4977-89c7-3995cd3aeece` | S8 Replace / reload / stock | S8 | deepseek-v4.1-flash | completed |
| 10 | `aebe580f-e939-4448-9ddd-2618b40c3726` | L1 License/deny/THIRD-PARTY audit | K14 pre-work | deepseek-v4.1-flash | completed |
| 11 | `71ed55ca-604f-4a8e-961c-d3b222380dbf` | P1 Scripted proof + scenes plan | S11/S12 pre-work | deepseek-v4.1-flash | completed |
| 12 | `dc2edfc8-bfe1-46d2-80e9-7e6fd80e0371` | A1 Upstream churn + binary size risk note | risk note | deepseek-v4.1-flash | completed |
| 13 | `4689f0bd-1b66-4327-8f63-9bdcd3b51b42` | REV-state state machine parity review | state review | deepseek-v4.1-flash | completed |
| 14 | `8d497b26-7651-444f-8e5f-6f69da658aa5` | REV-shell scaffold/string parity review | shell review | deepseek-v4.1-flash | completed |
| 15 | `6ad9f9c7-9072-4e36-b8ba-0e050c80f599` | S4a Toolbar + layer tabs | S4a | deepseek-v4.1-flash | completed |
| 16 | `494974fe-5c51-40e1-831b-6232224c14cf` | S4b Layer actions | S4b | deepseek-v4.1-flash | completed |
| 17 | `dbe32ee5-5585-478d-bbf2-4eaa693e728f` | S4c Close prompt modal | S4c | deepseek-v4.1-flash | completed |
| 18 | `3126b249-6138-4951-bcc5-a89d75f4df38` | S6 Modifiers row | S6 | deepseek-v4.1-flash | completed |
| 19 | `030707a3-edee-404c-a1eb-612a2f86b497` | S7 Quick layouts + preview panel | S7 | deepseek-v4.1-flash | completed |
| 20 | `c8939d2c-c8fb-4922-9ed6-992772866e5a` | S9 Keyboard routing + focus model | S9 | deepseek-v4.1-flash | completed |
| 21 | `ed5d1cef-d91e-48e2-9727-0ef87f7d74fc` | S10 Guide panel tests | S10 | deepseek-v4.1-flash | completed |
| 22 | `b47c06e6-3087-4fcf-a745-dc45e2641fc0` | S12 Rune smoke script + binary smoke tests | S12 | deepseek-v4.1-flash | completed |
| 23 | `a3c6ac2b-f556-4b39-ab76-4b641cf890eb` | IME live-search parity comparison | J11 pre-work | deepseek-v4.1-flash | cancelled after writing notes/IME-compare.md (deliverable used) |
| 24 | `e0663d88-1e96-412c-99a1-ca681c58d620` | S11a Port GPUI editing-flow tests (6) | S11a | deepseek-v4.1-flash | completed |
| 25 | `2a5df47f-5c5b-4ff3-84ac-5108c30c71ae` | S11b Port GPUI layer/modifier/error tests (6) | S11b | deepseek-v4.1-flash | completed |
| 26 | `65a89008-4574-4475-bbfc-918224b4140f` | S11c Port GPUI welcome/board/quick tests (6) | S11c | deepseek-v4.1-flash | completed |
| 27 | `136ab1f8-48ba-4c46-8026-ff4b036aa125` | S11d Port GPUI replace/keyboard/sibling/guide tests (6) | S11d | deepseek-v4.1-flash | completed |

## Wave 3 — adversarial reviews, parity verification, gap closure, hygiene

| # | Task id | Title | Slice / role | Model | Outcome |
| ---: | --- | --- | --- | --- | --- |
| 28 | `b2e38238-38d7-4c01-b5f0-df93f2db0a64` | ADV1 Adversarial review: state/shell/keys/board | review | deepseek-v4.1-flash | completed |
| 29 | `240fdc62-c9c1-4997-ae27-d7652183ee29` | ADV2 Adversarial review: UI slices vs GPUI | review | deepseek-v4.1-flash | completed |
| 30 | `b8be561d-9dce-4f63-b787-93a3f1fb5385` | ADV3 Adversarial review: test port fidelity + §5 | review | deepseek-v4.1-flash | completed |
| 31 | `03a9abc4-0e28-4e02-8f89-77885aa79cc5` | ADV4 API-invention + clippy/unsafe/docs hygiene | review | deepseek-v4.1-flash | completed |
| 32 | `7218365e-f1ef-4476-ac24-b3f76c17bbc5` | V1 Parity verification: A1-A10 | verify | deepseek-v4.1-flash | completed |
| 33 | `2106fafd-9b84-40c3-980d-d702bb38040b` | V2 Parity verification: B1-B3, C1-C13 | verify | deepseek-v4.1-flash | completed |
| 34 | `52794521-e636-433f-8354-f7293ef55c35` | V3 Parity verification: D1-D11, E1-E4 | verify | deepseek-v4.1-flash | completed |
| 35 | `132ea6b3-b06c-4ad6-88f3-fb8a4a91c7cb` | V4 Parity verification: F1-F6, G1-G6 | verify | deepseek-v4.1-flash | completed |
| 36 | `d3d58eac-6f89-49bc-9dfc-434fef98c5ba` | V5 Parity verification: H1-H7, I1-I8 | verify | deepseek-v4.1-flash | completed |
| 37 | `5b67a465-3527-4826-8205-b3b1d43ab127` | V6 Parity verification: J1-J11, K1-K14 | verify | deepseek-v4.1-flash | completed |
| 38 | `adfc2f95-6bf0-48b7-af8a-6c8508de628c` | G1 IME + five-fields headless tests (J1/J11/D2) | test | deepseek-v4.1-flash | completed |
| 39 | `b9238e9c-f40a-4364-915a-5d67c22d8762` | G2 Board/a11y/tooltip parity gap tests | test | deepseek-v4.1-flash | completed |
| 40 | `512c47a2-9ca4-4ecd-866a-8bd06515a425` | G3 State/error-catalogue parity gap tests | test | deepseek-v4.1-flash | completed |
| 41 | `9fd905f3-19f6-418b-9c48-9a2d8ed1c395` | G4 Remaining parity-gap tests (state/layout/§5) | gap tests | deepseek-v4.1-flash | completed |
| 42 | `ade167bf-606b-4fa8-bbce-6df384734ec3` | H1 Temp-dir RAII hygiene in tests | hygiene | deepseek-v4.1-flash | completed |

## Wave 4 — final verification audits

| # | Task id | Title | Slice / role | Model | Outcome |
| ---: | --- | --- | --- | --- | --- |
| 43 | `35bd6a2d-c513-4380-8d80-5c4c702bbf64` | F1 Final full-diff review: runtime src | final review | deepseek-v4.1-flash | completed |
| 44 | `88386cfa-b8e7-4407-b033-1af14b217f78` | F2 Final full-diff review: tests/docs/manifests consistency | final review | deepseek-v4.1-flash | completed |
| 45 | `acca16586-4d43-466f-95d4-05e5fe516887` | F3 Final a11y audit on scene trees | final review | deepseek-v4.1-flash | failed (agent tool error; a11y audit completed directly by coordinator in notes/FINAL-a11y.md) |
| 46 | `4f2b42da-3d51-4f12-a2c1-65b34f9dcb9f` | F4 Final visual/geometry audit of scene artifacts | final review | deepseek-v4.1-flash | completed |
| 47 | `6936dfa2-9b32-457e-be95-97bcae848a6a` | F5 Portability audit (Windows/macOS/Linux) | final review | deepseek-v4.1-flash | completed |
| 48 | `60449d26-8abd-4a4b-88c9-878bdec442c9` | F6 Performance/binary size note | final review | deepseek-v4.1-flash | completed |
| 49 | `ce49f7cb-d241-452c-89b2-75472cd92cbe` | F1 (original batch) Final full-diff review: runtime src | final review (duplicate launch) | deepseek-v4.1-flash | completed |
| 50 | `e35ec67a-955d-4bff-9f3f-a8ae6321cf3d` | F2 (original batch) Final full-diff review: tests/docs/manifests consistency | final review (duplicate launch) | deepseek-v4.1-flash | completed |

## Outcomes that changed the code

- **R1–R6, IME comparison**: verified Rune APIs (TextEdit display/preedit, key
  routing skips `El::on_key` while a text input is focused, close/modal,
  headless flags/scripts, style palette, a11y JSON). Led to `live_text` preedit
  handling and the board-scoped `El::on_key` design.
- **REV-shell**: found macOS Cmd-Z rejected by a `!logo` guard, incomplete
  `--` flag table in main, and the dropped focus target on rejected moves — all
  fixed (platform-aware chord, `rune::tooling::flags()` metadata, focus apply).
- **REV-state**: search snapshot cache finding — implemented `shown_query`/
  `matches` cache with `cached_matches()` for Enter/pick and live preedit query.
- **S3–S12**: landed the Rune window, state machine, board, toolbar/layers/
  close modal, finder/binding, modifiers, quick, replace, keyboard, guide,
  smoke script; 24 GPUI tests ported name-for-name in parity_01..04.
- **ADV1–ADV4 / V1–V6 / G1–G4 / H1**: fixed quick-scene board clipping
  (bounded preview list), toolbar overflow (wrap + wrapping status), close
  prompt button order (Discard then Keep open), board keycap radius 6, removed
  `select_all_on_focus` from Binding to match GPUI refocus/Tab caret behavior,
  made `--help`/`--list-scenes`/`--list-windows`/`--scene` ignore a stale path
  while a bad path still exits 1 cleanly, made the guide-flag failure test
  deterministic (EISDIR instead of chmod), added panic-safe temp dir RAII
  (0 leaked dirs), added 50+ gap tests (IME, five fields, paints, cursor,
  tooltips, candidate sibling layout, stale previews, undo/redo error
  catalogue, save-failure suffix, zoom hit testing, field rendered text).
- **ADV4 blocker fixed**: removed unconditional Unix-only permissions code from
  the guide test so the Windows test compile is not blocked by it.
- **F1/F2 finale**: added `--list-windows` to path-ignoring tooling flags,
  primed the search cache at open, removed dead public constants, updated
  README/HEADLESS/PINS/THIRD-PARTY/script freshness checks, and pinned
  `KeyPlatform::Linux` in the non-macOS chord test (F5's one macOS CI blocker).
- **Final-delta verification (resolved)**: the small fixes after `e888be5`
  were re-gated on pushed head `8ff0d781333273d13e855f0550ee20eead7d2b43`
  (`8ff0d78`) after disk recovery, on a fresh `target/` with
  `CARGO_BUILD_JOBS=4`: `cargo fmt --all --check` exit 0; full
  `bash script/test.sh` **276 passed / 0 failed / 0 ignored** across 38 binaries
  (keyloom 46, keyloom-keymap 81, keyloom-rune 149); workspace clippy both
  variants and `clippy -p keyloom-rune --all-targets -- -D warnings` exit 0;
  `cargo test -p keyloom-rune --all-targets` **149 passed / 0 failed** across
  22 binaries; `bash script/rune_smoke.sh` exit 0 (`rune-smoke: OK`, fixture
  sha256 `21e247ecc246c6c2a8c546cf0f14c65a432de1c992770cda64ec71caa4db4751`).
  This note is in the docs-only follow-up commit after the gate; the gate sha
  is `8ff0d78` and the docs sha is the commit adding this text.

