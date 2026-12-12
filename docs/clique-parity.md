# Clique parity and beyond

Keyloom should feel easier than Kinesis Clique for an Advantage360 Pro, and it should still edit the real `.keymap` file. Clique programs a keyboard over USB and keeps the result on the device. Keyloom's source of truth is the file: a change replaces one binding span and leaves the rest of the bytes alone.

This note is a plan, written from public pages. It does not reuse Kinesis wording or artwork.

## Sources

- [Clique help](https://kinesis-ergo.com/clique-help/)
- [Upgrading an Advantage360 Pro for Clique](https://kinesis-ergo.com/360p-clique-upgrade/)
- [Clique app](https://clique.kinesis-ergo.com/)
- [Advantage360 Pro getting started](https://kinesis-ergo.com/advantage360-pro-getting-started/)
- [Advantage360 Pro support](https://kinesis-ergo.com/support/kb360pro/)
- [Advantage360 Pro user's manual, Clique section](https://kinesis-ergo.com/wp-content/uploads/Advantage360-ZMK-KB360-PRO-Users-Manual-v2-5-25-Clique.pdf)
- [Settings reset files](https://kinesis-ergo.com/download/adv360-settings-reset-files-clique/)
- [ZMK Studio](https://zmk.dev/docs/features/studio)

## Feature table

| What a person is trying to do | What Clique offers | Keyloom today | How Keyloom should do it better |
| --- | --- | --- | --- |
| Start | USB on the left half, a Chromium or Firefox browser, a serial-port prompt, then an unlock chord. No phone, no Safari, no wireless programming. | The app opens the file you pass on the command line. | A first-run guide in the window: open a keymap, click a key, search, save. Live USB comes later and uses the same screen. |
| See the board | A zoomable picture of the keys, one layer at a time. | Both halves and the thumb cluster, from `info.json`, with upright legends. | Keep the physical layout. Add zoom. Do not hide a half. |
| Change one key | Pick a key, choose an action, try it, Apply, then Save onto the keyboard. Unsaved edits vanish when the cable comes out. One key at a time unless a setting skips Apply. | Pick a key, type a ZMK binding, Save. The file changes only in that span. | Search writes the binding. Save still splices one span, so comments and `#include` lines stay put. Say that in the window. |
| Find an action | A menu you can browse or search. A symbol search wants the name, not the glyph. An OS filter hides keys; turning on two operating systems shows the intersection. | No search. The binding field wants `&kp EQUAL`. | One box matches the glyph (`=`), the ZMK name, and a sentence ("equals"). An OS note is text on the result, not a filter that hides keys. |
| Know what the current key does | A marker in the menu shows where the current action lives. | The binding field shows the raw text and the keycap shows a short legend. | The search result and the keycap use the same plain name. The raw binding stays visible for people who want it. |
| Undo | An undo control, plus a menu that restores the factory keymap and its macros. | Undo and Redo restore earlier file bytes. Replace from… previews another keymap file, the bundled V3.0 stock keymap, or the bytes on disk, then replaces the open bytes in one undo step. Save writes the current bytes. | Restoring a stock file is a file you choose, not a silent wipe. |
| Drive it from the keyboard | Mostly the pointer. The help page also mentions browser zoom when the window is too small. | After a click, typing replaces the raw binding. | Enter in the search box uses the top match. Previous and next walk the keys. |
| Layers | Up to eight. Add, copy, erase, and delete a layer you added. The four stock layers stay. New layers are named for an LED color. You must give yourself a way on and off, or you get stuck. The board returns to the base layer at boot. | You can view the layers that are already in the file. | Add, copy, rename, and clear a layer by splicing the file. Warn when a layer has no way back. Do not invent a ninth layer the firmware will not boot. |
| Move between layers | Hold, toggle, jump, and sticky, plus a transparent action so a key can fall through. | You can type those bindings. | Results named "Hold layer 2", "Toggle layer 1", "Go to the base layer", and "Same as the layer below". |
| Turn a key off | A clear control on the selected key. | You can type `&none`. | A result named "Do nothing". |
| Modifiers and combos | Up to eight modifiers on a basic action, and a press style: tap, hold, tap-and-hold, sticky. | You can type the binding. | A modifier row on the picked key that still writes one binding. |
| Macros | A Windows and Mac library, combo macros, and 12 experimental string macros of up to 32 actions with short delays. | `#include "macros.dtsi"` is preserved. The editor does not expand or rewrite macros. | An editor that writes `macros.dtsi` and a trigger binding, without a cap of 12. |
| Mouse | Five click buttons and a double-click. Movement and scrolling are not in Clique yet. | Movement and click bindings already in a file are shown and can be edited as text. | Search includes clicks and pointer movement, because the file format already has them. |
| Whole-layout shortcuts | QWERTY, Dvorak, Colemak, Mac or Windows modifiers, a function row, or a transparent copy of a layer. | None. | The same transforms, shown as a diff before they splice the file. |
| Lights and battery | Move the backlight and indicator commands. The manual also describes a battery readout. | Those bindings display if the file has them. | Search entries for backlight, indicators, and battery. |
| Bluetooth profiles | A profile-load action. The manual describes five profiles. | `&bt` bindings display as short labels. | Search entries. Profiles stay on the keyboard; the file records the key that selects one. |
| Locked out | If the unlock chord is overwritten, reflash a reset image. | File edits cannot lock the keyboard. | When live mode exists, refuse to remove the only unlock. |
| What Clique will not edit | Config-file settings, home-row mods, tap dance, mod-morph, and pointer movement. A custom behavior can load and then sit there unchanged. Clique does not write back to GitHub. | Unknown behaviors stay as text and round-trip. | Show them, let the raw field edit them, and do not pretend they are simple keys. |
| Offline | The help page points at the ZMK Studio app and says Kinesis does not support that workflow. | This is the offline app. | Stay native. Live USB is a mode, not a different product. |
| When something fails | Connection, browser, firmware, and "screen too small" notes. | A short status line: rejected text, a layout length mismatch, a failed save. | Name the key, say what was wrong, and say the file was not written. |

## Milestone order

Build these in this order. Each one is a file-mode feature with an interaction test. Live USB stays the later Studio milestone.

1. Searchable key picker with plain-language descriptions.
2. First-run guide, hints, and tooltips.
3. Keyboard editing: previous and next move the selection. Undo and redo are in the window. Enter already applies the top search match.
4. Errors that name the key and leave the file untouched.
5. Layer add, copy, rename, and clear, with a warning when there is no way back.
6. Modifier combos and hold or sticky behavior, written as one binding.
7. Quick layouts, previewed as a diff.
8. Macro editing in `macros.dtsi`, without a twelve-macro cap.
9. Live USB using the same picker, without dropping the file.
10. Behaviors Clique skips (home-row mods, tap dance, mod-morph, pointer movement) kept visible and editable as text.

## Not copied

Kinesis text and images stay on their site. Key names in the picker are keyloom's own sentences. ZMK behavior tokens such as `&kp` and `&mo` are the file format, not Clique copy.
