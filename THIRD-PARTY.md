# Third-party notices

keyloom is MIT. `cargo deny` refuses a dependency whose license is not in `deny.toml`. GPL is not on that list, so Zed's GPL editor crates cannot land here by accident. Nothing in this repository is copied from zmk.dev.

Regenerate the crate list after a lockfile change:

```sh
cargo metadata --format-version 1 --locked \
  | jq -r '.packages[] | select(.source != null) | "\(.name) \(.version) \(.license // "unknown") \(.repository // "")"' \
  | sort -u
```

## Fixtures

| Path | Source | License |
| --- | --- | --- |
| `fixtures/adv360/info.json` | Kinesis `Adv360-Pro-ZMK` `config/info.json` | MIT |
| `fixtures/adv360/stock.keymap` | Kinesis `Adv360-Pro-ZMK` V3.0 `config/adv360.keymap` | MIT |
| `fixtures/adv360/mouse.keymap` | Will Craig's `Adv360-Pro-ZMK` branch `cursor/mouse-emulation-1-42b0` | MIT |
| `fixtures/corpus/*.keymap` | ZMK app example keymaps (headers name The ZMK Contributors) | MIT |
| `fixtures/synthetic/defines.keymap` | Written for these tests | MIT |

The corpus is input for the byte-stable round trip. keyloom does not ship those keymaps as product data.
