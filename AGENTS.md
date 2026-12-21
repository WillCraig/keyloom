# Agents

Keyloom is a ZMK `.keymap` editor. The bytes of the file are the source of truth. The window and the CLI share `crates/keyloom-keymap`. The desktop UI is built on Rune (`crates/keyloom-rune`), linked into the default `keyloom` binary (`crates/keyloom`). Bare `keyloom` opens the Rune window and asks for a keymap path. A path with no subcommand opens that file. Both wait for a display. Agents pass a subcommand and use `skills/keyloom/SKILL.md`.

## Inner loop

From a clean checkout, after `script/linux-gui-deps.sh` on Linux:

```sh
bash script/test.sh
```

That is the whole headless suite: parser round-trips, bounded fuzz, CLI snapshots, render goldens, `set`/`diff`/`validate` properties on `fixtures/adv360/stock.keymap` and `fixtures/adv360/mouse.keymap`, the skill's commands, the Rune editor flow and parity suites (open, select, search, Enter, undo, redo, save, layers, modifiers, quick layouts, replace, IME fields, close prompt), and the headless `keyloom` binary smoke tests. It unsets `DISPLAY` and does not start Xvfb.

Narrow it while iterating:

```sh
bash script/test.sh search_enter
bash script/test.sh --test render_golden
bash script/test.sh -p keyloom-keymap fuzz
```

Refresh render snapshots only when the picture should change:

```sh
INSTA_UPDATE=1 bash script/test.sh --test render_golden
```

Before sending a change, also run fmt and clippy:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
```

`bash script/coverage.sh` checks the `keyloom-keymap` line-coverage floor in `coverage-floor.txt`. Pull requests run lint, `script/test.sh`, coverage, and the headless Rune smoke job (`script/rune_smoke.sh`) on GitHub-hosted runners. The `smoke nightly` workflow runs the same headless smoke on a schedule and by manual dispatch only, not on pull requests. Do not add a self-hosted runner. Do not rename the `ci / test` or `ci / smoke` jobs; branch protection uses those names.

## What a failure means

A Rune editor test failure in `crates/keyloom-rune` is an editor behavior failure. The headless harness clicks, types, and reads the element tree (`label`/accessible name, `value`, `role`, `text`, `bounds`, `focused`) through Rune's `Runtime<Keyloom>`; it does not open a window or look at pixels. A golden failure in `render_golden` means `keyloom render` changed the SVG or the PNG checksum. A property failure names the shrunk keymap edit. `script/rune_smoke.sh` is separate: it runs the real default `keyloom` binary's Rune scenes (`--scene`, `--snap`, `--tree`) and a scripted select/type/save/layer/undo proof (`--script`), checks the PNG/tree with `script/rune_smoke_check.py`, and verifies the fixture hash is unchanged — all without a display or Xvfb.

The limits of this harness, and the real-OS IME/accessibility gaps, are in `docs/headless-testing.md` and `docs/rune-migration/HEADLESS.md`.

## Rune pin (deliberate bumps only)

`crates/keyloom-rune/Cargo.toml` pins Rune to the exact git revision `c0dd5bae36d5f76eb437ba91a6dd8d1763adcf47` (the explicit `version = "0.0.1"` satisfies cargo-deny's wildcard ban and is not a floating requirement). Never bump it implicitly with `cargo update`. A pin bump is a deliberate change: update the rev (and `version` if upstream's manifest version changed), refresh `Cargo.lock`, update `docs/rune-migration/PINS.md` and `THIRD-PARTY.md`, then re-run the full headless gate (`script/test.sh`, fmt, clippy, `cargo deny`, `script/rune_smoke.sh`) and a real launch check on macOS and Linux. The exact policy and commands are in `docs/rune-migration/PINS.md`.

## Versioning (hard rule)

**Versioning (hard rule)**

Will's rule: the version goes up with every push to the default branch (`main`), so any build shows exactly which point on `main` it is, like `0.0.257` or `1.2.62`. No more runs of TestFlight builds that all say `1.0.0 (x)`.

1. **Format.** The version is `MAJOR.MINOR.PATCH`, always three numbers (so `1.0`, not `1.0.0`, is not allowed).
2. **PATCH follows `main`.** Each squash merge, merge commit or direct push to the default branch adds 1 to `PATCH`. Side-branch commits don't count until they land. To work it out:
   - Use first-parent commit counts on the default branch: `count(c)` is the number of first-parent commits from the root through commit `c`.
   - Pick a baseline commit `B`, the commit where the current `MAJOR.MINOR` line started, and its starting `PATCH`. If a release tag marks that line, `B` is the tagged commit and the starting `PATCH` is the tag's. With no such tag, `B` is the root commit with starting `PATCH` 1, so the root commit is `MAJOR.MINOR.1`.
   - `PATCH(c) = starting PATCH + count(c) - count(B)`.
3. **MINOR and MAJOR are deliberate.** Only Will bumps them. A MINOR or MAJOR bump makes that commit the new baseline. `PATCH` starts again from 0 there (or from another starting value Will picks) and climbs again from there. `PATCH` never resets otherwise.
4. **Never go backwards.** A new version must be higher than every version already released or uploaded (Apple and most package managers reject lower ones). Don't move a `1.x` app to `0.0.x`; keep its current `MAJOR.MINOR` and let `PATCH` climb.
5. **Nobody bumps by hand.** `PATCH` is calculated from git when a build runs, never typed into a PR:
   - `PATCH` uses the baseline formula in point 2.
   - One checked-in version file per repo records `MAJOR.MINOR` and the baseline commit (for example `Config/Version.xcconfig`, `package.json`, `Cargo.toml`, or a small `VERSION` file). It changes only on a deliberate MINOR or MAJOR bump.
   - Apps, CLIs, `--version`, packages and release notes take their version from that calculation, not from a hardcoded string.
   - Hand-bumped PRs are out because two open PRs would both claim the same next `PATCH`, and the second to merge would collide.
6. **Apple build number (`CFBundleVersion`).** It is derived from `main`: the first-parent commit count of the commit being built. It only goes up, it is never reused, and it doesn't reset on a MINOR or MAJOR bump. Each TestFlight upload then matches exactly one commit on `main`. Don't take it from App Store Connect's "latest build + 1" or from `GITHUB_RUN_NUMBER`. If the same commit has to be uploaded again, use a dotted suffix (`123.1`) rather than a new unrelated number.
7. **Enforcement without extra Actions minutes.** Add a step to the CI workflow the repo already runs instead of adding a workflow. The step:
   - calculates the version from git and fails if any checked-in version string or built product disagrees with it, or if a version isn't `X.Y.Z`;
   - fails a PR that changes `MAJOR.MINOR` or the baseline without saying it is a deliberate bump (for example a `version-bump` label or a line in the PR body);
   - uses Bun, not Node, for any script logic, and checks out full history (`fetch-depth: 0`) because a shallow clone gives the wrong count.
8. **Tags.** Every commit on the default branch gets an annotated tag `vX.Y.Z` that matches its version. Push the tag from a workflow that already runs on pushes to the default branch (for TestFlight repos, the existing upload workflow). If pushing a `v*` tag starts a release or publish workflow in that repo, switch that workflow to `workflow_dispatch`, or ask Will before turning on per-commit tags.
9. **Agents.** Every agent follows this rule. It goes in `AGENTS.md` and in any other agent rules files in the repo (`CLAUDE.md`, `.cursor/rules/`, `.claude/agents/`). Releasing docs that say otherwise are updated to match.

<!-- will-agent-hygiene v1 2026-12-21 -->
## Agent hygiene — finish clean (hard rule)

You are not done when the code works. You are done when nothing you created
is left lying around. Disk and branches have run away before (Mac 5 GiB free,
Dec 2026); do not add to it.

1. **Work only where you were put.** Your assigned worktree/project. Never
   edit root `main`, never scratch-clone a repo that has a registered T3
   project, scratch in `/tmp`, not the repo.
2. **Commit and push everything you intend to keep.** Uncommitted or
   unpushed work at the end of a run is a failure, not a handover. If you
   cannot finish, still commit+push what exists on your branch (WIP commit
   is fine) and say so.
3. **PR it.** Code changes go up as a PR against `main` (`Closes #N` when
   there is an issue, tests actually run with counts). Docs-only and
   clean+safe+green PRs self-merge; holds are only art gates Will named,
   data/signing/release risk, credentials, destructive ops, explicit
   eyeballs. Merge with `--delete-branch` (repos also delete head on merge).
   Never squash a subtree/monorepo history merge — merge commit.
4. **Delete your branch when it lands.** After merge/close: remote branch
   gone (verify), local branch deleted, `git fetch --prune`. Never delete
   `main`, long-lived/kept branches named in the brief, or anyone else's
   branch.
5. **Clean your build artifacts before you finish.** Remove what you made:
   `target/`, DerivedData for your build, `.build/`, `node_modules` you
   installed, renders/exports not committed. Regenerable = delete it.
   Never delete tracked files, user data, caches other threads are using,
   or anything outside your worktree you did not create.
6. **Worktree:** you usually cannot remove the worktree you are running in.
   Leave it **git-clean and pushed** so settle can remove it, and end your
   report with the exact worktree path + `safe to remove: yes/no + why`.
   If you are a coordinator/merger, remove finished slices' worktrees
   yourself (`git worktree remove`, then prune) — never dirty, unpushed,
   live, or coordinator trees.
7. **Settle yourself.** When your run is truly finished, settle your own
   T3 thread if your tools allow it; otherwise say `ready to settle` in
   the final line. Only running work or work genuinely awaiting Will
   stays unsettled.
8. **Check disk before heavy builds.** Under 20 GiB free: no parallel
   build-heavy work; clean your own artifacts first or report. Never dump
   whole config directories or print secrets.
9. **Final report must include a hygiene line:** branch/PR state, branch
   deleted or why not, artifacts cleaned (approx size), worktree path +
   safe-to-remove, thread settled/ready. No hygiene line = not done.

If a brief contradicts this (e.g. "no merge", "keep the worktree"), the
brief wins for that item — say which item you skipped and why.
<!-- /will-agent-hygiene -->
