# Testing Keyloom without a display

Keyloom's pull-request suite runs on GitHub-hosted runners. `bash script/test.sh` is the command an agent runs locally. It covers the parser, the file commands, the render pictures, the agent skill, and the editor window. It does not start Xvfb.

## How a GPUI app is tested headlessly

Keyloom links `gpui-pre` 0.3.14 through GPUI Kit 0.11.0. The editor tests call Kit's wrappers. The GPUI 0.3 testing guide describes the same model underneath them.

GPUI keeps its test helpers behind the `test-support` feature. With that feature, `TestApp` and `TestAppContext` build a real app on a deterministic scheduler and a test platform that does not open a window. `#[gpui::test]` injects a `TestAppContext`. `TestAppContext::add_window_view` returns the root entity and a `VisualTestContext` bound to that window. Input is simulated, then the test reads the entity.

The GPUI testing guide lists the operations: `draw` (so hit testing sees the last frame), `simulate_click`, `simulate_keystrokes` (space-separated key names such as `cmd-s`), `simulate_keystroke`, `simulate_input` (one keystroke per character), mouse move, scroll, and resize. `run_until_parked` drains tasks that can make progress. `advance_clock` fires timers. Windows start inactive; keystrokes still reach the focused element, and `activate` is what runs focus listeners. `debug_selector` plus `VisualTestContext::debug_bounds` reports where an element was painted. Clipboard writes, prompts, and opened URLs stay in memory. `#[gpui::property_test]` shrinks generated inputs. Seeds are replayed with `SEED`.

Sources:

- [GPUI testing guide](https://docs.rs/gpui-ce/latest/gpui/_documentation/guides/testing/index.html) (`gpui` 0.3.0)
- [`TestAppContext`](https://docs.rs/gpui-ce/latest/gpui/struct.TestAppContext.html) and [`VisualTestContext`](https://docs.rs/gpui-ce/latest/gpui/struct.VisualTestContext.html)
- [`test_context.rs`](https://docs.rs/gpui-ce/latest/src/gpui/app/test_context.rs.html) (`simulate_keystrokes`, `simulate_input`, `dispatch_keystroke`)
- [`gpui_platform::headless`](https://docs.rs/gpui_ce_platform/latest/src/gpui_ce_platform/gpui_platform.rs.html) returns an application that does not connect to a display. `current_headless_renderer` (feature `test-support` or `bench-support`) is a Metal renderer on macOS and a WGPU renderer on Linux, and it is absent on other platforms.

Keyloom depends on GPUI Kit 0.11.0, which re-exports that context and adds a component harness. Enable `gpui-kit/test-support` (Keyloom's `keyloom/test-support` feature does this). `#[gpui_kit::test]` provides the context. `gpui_kit::test::TestWindowExt` drives a window that was opened with `open_window`:

| Call | What it does |
| --- | --- |
| `render_frame` | Completes a frame so the next query sees the current tree |
| `find` / `try_find` / `find_all` | Read an `ElementSnapshot` from the last frame. `find_all` includes invisible elements |
| `click`, `press`, `input` | Native pointer and key dispatch. `press("enter")` sends key-down/key-up and does not inject an IME newline. `input` types into the focused control |
| `ElementSnapshot` | `role`, `label`, `value`, `bounds`, `visible`, `focused`, and control state. `label` and `value` are accessibility properties |

`.test_support()` on a `div` registers that element when the feature is on, and is a no-op wrapper in a production build. Kit controls such as `Button` and `Input` register themselves.

Sources for the Kit harness:

- [GPUI Kit 0.11.0 `TESTING.md`](https://docs.rs/crate/gpui-kit/0.11.0/source/TESTING.md)
- [GPUI Kit 0.11.0 `src/test.rs`](https://docs.rs/crate/gpui-kit/0.11.0/source/src/test.rs)

The Kit guide also describes an opt-in `rendering` test that calls GPUI's offscreen renderer (`HeadlessAppContext`, `Window::render_to_image`). That target needs Metal on macOS or a Vulkan adapter such as lavapipe on Linux. The pinned platform has no Windows headless renderer. Those images depend on fonts and the GPU, and the target is excluded from a normal `cargo test` (`test = false`).

## What `script/test.sh` covers

| Area | How |
| --- | --- |
| Parse and splice | Round-trip of the fixtures, `proptest` splices, truncated prefixes, arbitrary bytes, and one-byte mutations of stock and mouse |
| Editor | `#[gpui_kit::test]` opens a temp copy of the stock keymap, checks the element tree (`key-0`, `key-75`, status role, Undo/Redo/Save), selects a key, types a search, presses Enter, undoes, redoes, and saves. Assertions read the entity and the file bytes. The `PressEnter` event is delivered after that window update returns, so the test calls `run_until_parked` before it reads the new binding |
| CLI | `insta` snapshots of inspect/get/set/diff/render JSON, plus a property test that `set`, `diff`, and `validate` agree with `KeymapFile` on stock and mouse |
| Render | Golden SVG of stock and mouse, and a checksum of the matching PNG. `keyloom render` draws those pictures in software; it does not ask the GPU |
| Skill | `skills/keyloom/SKILL.md` must keep listing the file commands, and those commands run on both Adv360 fixtures |

Linux CI runs that command on `ubuntu-latest` with the GPUI link libraries installed and with `DISPLAY` unset. macOS CI runs the same command so the editor links and the suite executes against AppKit. The interaction tests do not need Metal. Windows runs the same command and is allowed to fail until GPUI links there.

## What this suite does not claim

These need something the headless platform does not provide:

- **Pixels of the live GPUI window.** `ElementSnapshot` reads accessibility and geometry. It does not read the framebuffer, child text that was not stored as an accessible label, or an ancestor's opacity. GPUI's offscreen image path needs Metal or WGPU/Vulkan and a pinned font, and it is not part of `script/test.sh`. `script/smoke.sh` launches the production binary under Xvfb, takes a screenshot with ImageMagick, and counts keycap-colored pixels. That is the display-server check. It is a separate CI job.
- **A real input method.** `window.input` types committed characters. `window.press("enter")` is a key binding. Neither one drives OS composition or marked text. The search field reads its value while rendering; an uncommitted preedit is outside this harness.
- **The operating system's window.** Title-bar traffic lights, the window manager, screen readers, the system clipboard, and global shortcuts are outside `TestAppContext`. A status role and label in the element tree are the accessibility properties GPUI recorded, which is not a VoiceOver or NVDA pass.
- **The production binary's bytes.** `test-support` registers elements for the harness, so the test build is not the release build. Smoke is the check that uses the normal binary, and it only checks that keycaps were painted.
- **ZMK Studio, flashing, and firmware builds.** Those commands are not in this tree. The skill tells an agent to stop.
- **Coverage-guided fuzzing on every pull request.** `script/test.sh` runs a bounded `proptest` and the truncated-prefix walk. The weekly `fuzz / fuzz parse` workflow runs `cargo fuzz` for two minutes on a nightly toolchain. That job is not required for a pull request.

`gpui_platform::headless()` can run an app with no display, and on Linux its renderer still wants a Vulkan adapter. Keyloom's editor tests use the Kit test platform instead, so they do not take that path.
