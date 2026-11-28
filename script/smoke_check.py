"""Fail when a smoke screenshot does not show the keymap board."""

import sys
from collections import Counter
from pathlib import Path

from PIL import Image

KEY_FILL = (42, 40, 51)
MINIMUM_KEY_PIXELS = 5_000


def key_pixels(image: Image.Image) -> int:
    raw = image.convert("RGB").tobytes()
    count = 0
    for offset in range(0, len(raw), 3):
        pixel = raw[offset : offset + 3]
        if all(abs(channel - target) <= 8 for channel, target in zip(pixel, KEY_FILL)):
            count += 1
    return count


def common_colors(image: Image.Image) -> list[tuple[tuple[int, int, int], int]]:
    raw = image.convert("RGB").tobytes()
    samples: Counter[tuple[int, int, int]] = Counter()
    for offset in range(0, len(raw), 3 * 17):
        pixel = raw[offset : offset + 3]
        samples[(pixel[0], pixel[1], pixel[2])] += 1
    return samples.most_common(5)


def main() -> None:
    report = "--report" in sys.argv
    args = [arg for arg in sys.argv[1:] if arg != "--report"]
    path = Path(args[0])
    image = Image.open(path)
    width, height = image.size
    if width < 800 or height < 500:
        raise SystemExit(f"{path} is {width}x{height}, expected a full window")
    count = key_pixels(image)
    if report:
        print(count)
        return
    if count < MINIMUM_KEY_PIXELS:
        print(
            f"{path} has {count} key-colored pixels, wanted at least {MINIMUM_KEY_PIXELS}",
            file=sys.stderr,
        )
        for color, seen in common_colors(image):
            print(f"  common color {color} x{seen}", file=sys.stderr)
        raise SystemExit(1)
    print(f"{path}: {width}x{height}, {count} key-colored pixels")


if __name__ == "__main__":
    main()
