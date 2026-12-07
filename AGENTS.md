# Agents

Keyloom is a ZMK `.keymap` editor. The bytes of the file are the source of truth. The window and the CLI share `crates/keyloom-keymap`. Bare `keyloom` opens the window and asks for a keymap path. A path with no subcommand opens that file. Both wait for a display. Agents pass a subcommand and use `skills/keyloom/SKILL.md`.

## Inner loop

From a clean checkout, after `script/linux-gui-deps.sh` on Linux:

```sh
bash script/test.sh
```

That is the whole headless suite: parser round-trips, bounded fuzz, CLI snapshots, render goldens, `set`/`diff`/`validate` properties on `fixtures/adv360/stock.keymap` and `fixtures/adv360/mouse.keymap`, the skill's commands, and the GPUI editor flow (open, select, search, Enter, undo, redo, save). It unsets `DISPLAY` and does not start Xvfb.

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
cargo clippy --workspace --all-targets --features keyloom/test-support -- -D warnings
```

`bash script/coverage.sh` checks the `keyloom-keymap` line-coverage floor in `coverage-floor.txt`. Pull requests run lint, `script/test.sh`, coverage, and the Xvfb smoke job on GitHub-hosted runners. Do not add a self-hosted runner. Do not rename the `ci / test` jobs; branch protection uses those names.

## What a failure means

A GPUI test failure is an editor behavior failure. The test platform clicks, types, and reads the element tree (`label`, `value`, `role`, `bounds`). It does not look at pixels. A golden failure in `render_golden` means `keyloom render` changed the SVG or the PNG checksum. A property failure names the shrunk keymap edit. `script/smoke.sh` is separate: it needs Xvfb, a window manager, and a screenshot of the real binary.

The limits of this harness, and the GPUI APIs underneath it, are in `docs/headless-testing.md`.
