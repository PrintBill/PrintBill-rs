#!/usr/bin/env python3
"""Build the PrintBill logo and Windows icon assets from assets/logo-source.jpg.

The source logo has white corners and generous padding around the mark. Windows
draws the icon at 16-48 px, where that padding makes the mark unreadably small.
This script keeps the mark and colours unchanged. It only:

- crops the internal padding so the mark fills 82% of the square;
- turns the white rounded corners into transparent corners;
- writes logo-1024.png, logo.png, icon.png and a multi-size app.ico.

The ICO contains 32-bit DIB frames for 16-128 px and a PNG frame for 256 px,
so Explorer, shortcuts, the taskbar and the tray all get a native size.

Requires Pillow.
"""

from __future__ import annotations

import io
import statistics
import struct
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "assets"
SOURCE = ASSETS / "logo-source.jpg"

CANVAS = 1024
GLYPH_FILL = 0.82
ICON_SIZES = (16, 20, 24, 32, 40, 48, 64, 128, 256)


def is_white(pixel: tuple[int, int, int]) -> bool:
    return min(pixel) >= 240


def rounded_mask(size: int, radius: float, supersample: int = 4) -> Image.Image:
    """Anti-aliased rounded-square alpha mask."""
    large = size * supersample
    mask = Image.new("L", (large, large), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        (0, 0, large - 1, large - 1),
        radius=round(radius * supersample),
        fill=255,
    )
    return mask.resize((size, size), Image.Resampling.LANCZOS)


def inspect_source(image: Image.Image) -> tuple[float, tuple[int, int, int], tuple[int, int, int, int]]:
    """Measure the source corner radius, background colour and mark bounds."""
    width, height = image.size
    pixels = image.load()

    left = next(x for x in range(width) if not is_white(pixels[x, 0]))
    right = next(x for x in range(width - 1, -1, -1) if not is_white(pixels[x, 0]))
    radius = (left + (width - 1 - right)) / 2.0

    margin = round(radius) + 8
    samples: list[tuple[int, int, int]] = []
    for y in range(margin, height - margin, 23):
        for x in range(margin, width - margin, 23):
            red, green, blue = pixels[x, y]
            if red + green + blue < 200:
                samples.append((red, green, blue))
    if not samples:
        raise RuntimeError("Could not detect the logo background colour.")
    background = tuple(
        int(statistics.median(sample[channel] for sample in samples))
        for channel in range(3)
    )

    min_x, min_y = width, height
    max_x, max_y = -1, -1
    for y in range(margin, height - margin):
        for x in range(margin, width - margin):
            red, green, blue = pixels[x, y]
            if (
                abs(red - background[0])
                + abs(green - background[1])
                + abs(blue - background[2])
                > 80
            ):
                min_x = min(min_x, x)
                min_y = min(min_y, y)
                max_x = max(max_x, x)
                max_y = max(max_y, y)
    if max_x < 0:
        raise RuntimeError("Could not detect the logo mark.")
    return radius, background, (min_x, min_y, max_x, max_y)


def build_master(source: Image.Image) -> Image.Image:
    """Crop only the padding, centre the mark and round the outer corners."""
    width, height = source.size
    radius, _background, (min_x, min_y, max_x, max_y) = inspect_source(source)
    mark_width = max_x - min_x + 1
    mark_height = max_y - min_y + 1
    center_x = (min_x + max_x) / 2.0
    center_y = (min_y + max_y) / 2.0

    side = round(max(mark_width, mark_height) / GLYPH_FILL)
    left = round(center_x - side / 2.0)
    top = round(center_y - side / 2.0)
    left = max(0, min(left, width - side))
    top = max(0, min(top, height - side))

    crop = source.crop((left, top, left + side, top + side))
    master = crop.resize((CANVAS, CANVAS), Image.Resampling.LANCZOS).convert("RGBA")
    master.putalpha(rounded_mask(CANVAS, radius / min(width, height) * CANVAS))
    return master


def dib_frame(frame: Image.Image) -> bytes:
    """Encode an RGBA frame as a 32-bit bottom-up DIB with an AND mask."""
    size = frame.width
    pixels = frame.load()

    color = bytearray()
    for y in range(size - 1, -1, -1):
        for x in range(size):
            red, green, blue, alpha = pixels[x, y]
            color.extend((blue, green, red, alpha))

    mask_row = ((size + 31) // 32) * 4
    mask = bytearray(mask_row * size)
    for y in range(size):
        source_y = size - 1 - y
        for x in range(size):
            if pixels[x, source_y][3] < 128:
                mask[y * mask_row + x // 8] |= 0x80 >> (x % 8)

    header = struct.pack(
        "<IiiHHIIiiII",
        40,
        size,
        size * 2,
        1,
        32,
        0,
        len(color) + len(mask),
        0,
        0,
        0,
        0,
    )
    return header + bytes(color) + bytes(mask)


def png_frame(frame: Image.Image) -> bytes:
    buffer = io.BytesIO()
    frame.save(buffer, "PNG", optimize=True)
    return buffer.getvalue()


def write_ico(master: Image.Image, target: Path) -> None:
    entries: list[tuple[int, bytes]] = []
    for size in ICON_SIZES:
        frame = master.resize((size, size), Image.Resampling.LANCZOS)
        blob = png_frame(frame) if size >= 256 else dib_frame(frame)
        entries.append((size, blob))

    offset = 6 + 16 * len(entries)
    output = bytearray(struct.pack("<HHH", 0, 1, len(entries)))
    for size, blob in entries:
        output.extend(
            struct.pack(
                "<BBBBHHII",
                0 if size == 256 else size,
                0 if size == 256 else size,
                0,
                0,
                1,
                32,
                len(blob),
                offset,
            )
        )
        offset += len(blob)
    for _size, blob in entries:
        output.extend(blob)
    target.write_bytes(output)


def main() -> None:
    if not SOURCE.exists():
        raise SystemExit(f"Source logo not found: {SOURCE}")
    source = Image.open(SOURCE).convert("RGB")
    master = build_master(source)

    master.save(ASSETS / "logo-1024.png", optimize=True)
    master.resize((512, 512), Image.Resampling.LANCZOS).save(
        ASSETS / "logo.png", optimize=True
    )
    master.resize((256, 256), Image.Resampling.LANCZOS).save(
        ASSETS / "icon.png", optimize=True
    )
    write_ico(master, ASSETS / "app.ico")

    print("Logo assets written to", ASSETS)
    print("ICO sizes:", ", ".join(f"{size}x{size}" for size in ICON_SIZES))


if __name__ == "__main__":
    main()
