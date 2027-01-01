# Agents

Keyloom is a ZMK `.keymap` editor written in [Blood](https://blood-lang.org/) v0.0.24. The bytes of the file are the source of truth. One Blood package at the repo root (`package.blood`, sources in `src/`) holds the byte-preserving keymap parser/splicer, the CLI, and the native Blood `ui` window; `tools/firmware_scenarios` is a small companion package for the firmware test generator. Bare `keyloom` opens the window and asks for a keymap path. A path with no subcommand opens that file. Both wait for a display. Agents pass a subcommand and use `skills/keyloom/SKILL.md`.

## Inner loop

From a clean checkout (Blood installed at `~/.blood/bin/blood`, Clang 16+, and `script/linux-gui-deps.sh` on Linux):

```sh
bash script/test.sh
```

That runs `blood check` and the whole headless Blood suite: parser round-trips, truncated/arbitrary bytes, splice invariants, CLI JSON and write rules, render goldens, catalog/labels/modifiers/layout/quick/replace/history tests, the editor state machine, firmware scenario generation, and headless `ui.Scene` rendering of the welcome screen, board, previews and close modal. It unsets `DISPLAY` and does not start Xvfb.

Narrow it while iterating:

```sh
bash script/test.sh -k render
bash script/test.sh -k "window view"
blood test src/keymap_tests.blood
```

Before sending a change, also run:

```sh
blood build keyloom.main -o ./keyloom
bash script/smoke.sh
blood lint
```

`script/smoke.sh` is the real-binary headless smoke: it builds `keyloom`, runs `--version`, `validate`, `inspect`, `get`, `set` dry-run/write, `diff` and SVG/PNG `render` on a temp copy of the Adv360 kit, checks fixture hashes, and covers `import`.

## What a failure means

A Blood test failure in `src/state_tests.blood` or `src/label_modifier_tests.blood` is an editor behavior failure. A failure in `src/picture_tests.blood` (`golden`) means `keyloom render` changed the SVG or the PNG manifest. A `src/cli_tests.blood` failure means the CLI contract, JSON key order, exit code or write rule changed. A `src/app_tests.blood` failure means the Blood `ui` view did not render into a headless `Scene` with `FakeShell`. A parser failure in `src/devicetree_tests.blood`/`src/keymap_tests.blood` names the fixture or edited binding.

The design and limits are in `docs/headless-testing.md` and `docs/blood-conversion.md`. Package dependencies and toolchain notes are in `package.blood`, `package.lock` and `THIRD-PARTY.md`.

## Blood pin and toolchain

`package.lock` pins Blood's first-party packages (`abi`, `color`, `gpu`, `motion`, `ui`, `ui.app`, `ui.authority`, `ui.doc`, `ui.handoff`, `ui.render_plan`, `ui.tokens`) to the Blood `v0.0.24` tag revision. A compiler or package bump is deliberate: install the matching Blood toolchain, refresh `package.lock`, update `THIRD-PARTY.md` and `docs/headless-testing.md` if behavior changes, then re-run `bash script/test.sh`, `blood build keyloom.main -o ./keyloom`, `bash script/smoke.sh` and `blood lint`. Linux links the native `ui` code with the default Clang driver (no wrapper).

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
   - One checked-in version file per repo records `MAJOR.MINOR` and the baseline commit (in this repo `src/version.blood` with `VERSION_MAJOR_MINOR`, `VERSION_BASELINE_COMMIT` and `VERSION_STARTING_PATCH`). It changes only on a deliberate MINOR or MAJOR bump.
   - Apps, CLIs, `--version`, packages and release notes take their version from that calculation, not from a hardcoded string.
   - Hand-bumped PRs are out because two open PRs would both claim the same next `PATCH`, and the second to merge would collide.
6. **Apple build number (`CFBundleVersion`).** It is derived from `main`: the first-parent commit count of the commit being built. It only goes up, it is never reused, and it doesn't reset on a MINOR or MAJOR bump. Each TestFlight upload then matches exactly one commit on `main`. Don't take it from App Store Connect's "latest build + 1" or from `GITHUB_RUN_NUMBER`. If the same commit has to be uploaded again, use a dotted suffix (`123.1`) rather than a new unrelated number.
7. **Enforcement without extra Actions minutes.** Add a step to the CI workflow the repo already runs instead of adding a workflow. The step:
   - calculates the version from git and fails if any checked-in version string or built product disagrees with it, or if a version isn't `X.Y.Z`;
   - fails a PR that changes `MAJOR.MINOR` or the baseline without saying it is a deliberate bump (for example a `version-bump` label or a line in the PR body);
   - uses `script/version.sh` (POSIX shell over git, matching `src/version.blood`) and checks out full history (`fetch-depth: 0`) because a shallow clone gives the wrong count.
8. **Tags.** Every commit on the default branch gets an annotated tag `vX.Y.Z` that matches its version. Push the tag from a workflow that already runs on pushes to the default branch (for TestFlight repos, the existing upload workflow). If pushing a `v*` tag starts a release or publish workflow in that repo, switch that workflow to `workflow_dispatch`, or ask Will before turning on per-commit tags.
9. **Agents.** Every agent follows this rule. It goes in `AGENTS.md` and in any other agent rules files in the repo (`CLAUDE.md`, `.cursor/rules/`, `.claude/agents/`). Releasing docs that say otherwise are updated to match.

<!-- will-agent-hygiene v4 2026-12-21 -->
## Agent hygiene — finish clean (hard rule)

### ⛔ UNCOMMITTED OR UNPUSHED WORK AT THREAD END = TASK FAILED

Will, Dec 21 2026: "committing and pushing is important, leaving
uncommitted and unpushed work is unacceptable." This is not cleanup. It is
the deliverable. Work that exists only on one disk, in one worktree, in one
thread's context, does not exist — it gets lost, stranded behind a dirty
tree, or rediscovered weeks later by an audit. Code quality does not excuse
it: **a brilliant change left uncommitted or unpushed is a failed task. A
rough WIP committed and pushed is a successful handover.**

- **Commit and push early and often.** First meaningful change: commit+push.
  Before a long build, test run, or risky refactor: commit+push. Whenever
  you have something you would hate to lose: commit+push. Do not save it all
  for the end — threads die, credits run out, machines fill up.
- **WIP commits are fine. Always.** `wip:`, broken build, failing tests,
  half a zone — all fine on your own branch, as long as it is pushed and
  the report says what state it is in. Never leave work local because it
  is "not ready."
- **If you cannot finish, you still push.** Commit everything that exists,
  push it, and say plainly what is done and what is not.
- **Verify the push, don't assume it.** Before your final report:
  `git status --porcelain` empty (or only named, explained leftovers),
  branch has an upstream, ahead count 0. A commit you only made locally
  is unpushed work.
- **If you truly cannot push, say so LOUDLY.** First line of the report,
  not a footnote: `⚠️ NOT PUSHED: <exact reason> <branch> <commit> <path>`.
  Reasons that count: no remote, auth failure, push rejected and
  unresolvable, secrets in the diff. "Ran out of time" and "forgot" do
  not count. Still commit locally even then, unless secrets prevent it.
- **Never commit secrets to satisfy this rule.** `.env`, keys, tokens,
  credentials, personal data stay out. If the diff contains them, commit
  everything else, push that, and flag the held file loudly.
- **Only exceptions:** the brief explicitly says read-only / no commits /
  no push, or there was genuinely nothing to change. Say which exception
  applies in the report. Silence is not an exception.

**Every final report MUST include, explicitly:**
`branch: <name> | commit: <sha> | pushed: YES (ahead 0) / NO + why | PR: <url or none + why> | worktree: <path> safe to remove: yes/no + why`
No such line = not done, whatever else the report claims.

### The rest of finishing clean

You are not done when the code works. You are done when nothing you created
is left lying around. Disk and branches have run away before (Mac 5 GiB free,
Dec 2026); do not add to it.

1. **Work only where you were put.** Your assigned worktree/project. Never
   edit root `main`, never scratch-clone a repo that has a registered T3
   project, scratch in `/tmp`, not the repo.
2. **PR it.** Code changes go up as a PR against `main` (`Closes #N` when
   there is an issue, tests actually run with counts). Docs-only and
   clean+safe+green PRs self-merge; holds are only art gates Will named,
   data/signing/release risk, credentials, destructive ops, explicit
   eyeballs. Merge with `--delete-branch` (repos also delete head on merge).
   Never squash a subtree/monorepo history merge — merge commit.
3. **Delete your branch when it lands.** After merge/close: remote branch
   gone (verify), local branch deleted, `git fetch --prune`. Never delete
   `main`, long-lived/kept branches named in the brief, or anyone else's
   branch.
4. **Clean your build artifacts before you finish.** Remove what you made:
   `target/`, DerivedData for your build, `.build/`, `node_modules` you
   installed, renders/exports not committed. Regenerable = delete it.
   Never delete tracked files, user data, caches other threads are using,
   or anything outside your worktree you did not create.
5. **Worktree:** you usually cannot remove the worktree you are running in.
   Leave it **git-clean and pushed** so settle can remove it, and end your
   report with the exact worktree path + `safe to remove: yes/no + why`.
   If you are a coordinator/merger, remove finished slices' worktrees
   yourself (`git worktree remove`, then prune) — never dirty, unpushed,
   live, or coordinator trees.
6. **NOBODY settles T3 threads except Will himself.** Will, Dec 21 2026
   3:23 PM ET: "Yes do that. I was working on these browser extension
   threads and they are just disappearing. Be sure to let me work in t3
   now. It is not your primary situation anymore." Do NOT settle, archive,
   shut, snooze, or hide your own thread or any other thread — not on
   completion, not after a report is read, not as cleanup, not as a
   coordinator, not ever. This OVERRIDES any older wording anywhere:
   "settle yourself" (v1/v2), "coordinator settles after review" (v3),
   completion-driven settling, repo AGENTS.md, project READMEs, briefs
   repeating old blocks. Only exception: Will himself, in that moment,
   explicitly naming a thread to settle. A brief from an agent does not
   count. T3 is Will's primary work surface now; Muse/agents work there
   only when Will explicitly asks, do not manage or clean his sidebar,
   and do not touch his threads. Finished threads stay visible. Period.
7. **Check disk before heavy builds.** Under 20 GiB free: no parallel
   build-heavy work; clean your own artifacts first or report. Never dump
   whole config directories or print secrets.
8. **Hygiene line:** the branch/commit/pushed line above, plus branch
   deleted or why not, artifacts cleaned (approx size), thread
   left unsettled for review. No hygiene line = not done.
9. **ENV: `grep` is bgrep (Blood, ripgrep-flavored) on this machine** —
   do NOT use `-r` (recursive is default with a directory; `-r` means
   `--replace` and corrupts output), do NOT use `-E` (means `--encoding`;
   plain regex supports alternation, use `-P` for PCRE), use `-g`/`--glob`
   not `--include`. System grep is `/usr/bin/grep` if GNU semantics are
   required.

If a brief contradicts this (e.g. "no merge", "keep the worktree"), the
brief wins for that item — say which item you skipped and why. A brief
that simply doesn't mention committing does NOT waive the commit+push rule.
<!-- /will-agent-hygiene -->
