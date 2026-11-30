---
name: keyloom
description: Inspect and edit a ZMK .keymap file from the command line. Use when an agent needs to read bindings, change one key, check keymap.json, or render a layout without opening the Keyloom window.
---

# Keyloom

Keyloom edits a ZMK `.keymap` file. The bytes of that file are the source of truth. `set` replaces one binding span and leaves every other byte alone, including comments and `#include` lines.

Use the commands below. Do not open the window from an agent session. Bare `keyloom` opens the window and asks for a keymap path. A bare path opens that file. An agent passes a subcommand. Both wait for a display.

## Safety

- Run `set` and `import --out` with `--dry-run` first.
- Show the printed before/after lines, or the `--json` `before` and `after` fields, before writing.
- Do not flash firmware. This CLI has no flash command. `studio` is not available. If the user wants a keyboard update or a settings reset, stop and ask.
- Do not delete a keymap to "start over". Copy it, then edit the copy.

## Commands

```sh
keyloom inspect <file.keymap> --json
keyloom get <file.keymap> --layer <n> --key <pos|name> --json
keyloom set <file.keymap> --layer <n> --key <pos|name> --binding "<text>" --dry-run --json
keyloom diff <file.keymap> [keymap.json] --json
keyloom validate <file.keymap> --json
keyloom render <file.keymap> --out layout.svg
keyloom import <config-dir> [--out <file.keymap>] --dry-run --json
```

`--json` and `--dry-run` may appear anywhere on the command line. `--json` prints a single JSON document on stdout for both success and failure. A numeric `--key` is a position. Any other `--key` matches one binding, its legend, or its keycap label.

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | The command finished. `diff` exits 0 even when the files differ; read `differences`. |
| 1 | The keymap, the edit, or a file failed. `validate` exits 1 when a check fails. |
| 2 | The command line is wrong, or `studio` was requested. |

A failed `set` does not write the file. A rejected binding is exit 1 and the original bytes stay put.
