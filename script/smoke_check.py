"""Fail when a smoke screenshot does not show the keymap board."""

import sys
from pathlib import Path

from PIL import Image

KEY_FILL = (42, 40, 51)
MINIMUM_KEY_PIXELS = 5_000


def main() -> None:
    path = Path(sys.argv[1])
    image = Image.open(path).convert("RGB")
    width, height = image.size
    if width < 800 or height < 500:
        raise SystemExit(f"{path} is {width}x{height}, expected a full window")
    key_pixels = 0
    for pixel in image.getdata():
        if all(abs(channel - target) <= 8 for channel, target in zip(pixel, KEY_FILL)):
            key_pixels += 1
    if key_pixels < MINIMUM_KEY_PIXELS:
        raise SystemExit(
            f"{path} has {key_pixels} key-colored pixels, wanted at least {MINIMUM_KEY_PIXELS}"
        )
    print(f"{path}: {width}x{height}, {key_pixels} key-colored pixels")


if __name__ == "__main__":
    main()
