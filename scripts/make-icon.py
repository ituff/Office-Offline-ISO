#!/usr/bin/env python3
"""Renders the application icon into `src/crates/officeiso-winui/assets/officeiso.ico`.

The wizard and the builder share one mark: a blue rounded square holding a white
document, which is what both programs produce (a disc with an installer on it).

Each size is drawn on its own (not downscaled from 256) so the 16 px entry keeps
a legible glyph, and the payloads are written as PNG entries.

    python scripts/make-icon.py
    python scripts/make-icon.py --from path/to/artwork.png

`--from` swaps in your own square artwork: it is centre-cropped and resized into
every size. Artwork has to be yours to use — Microsoft's Office logo is their
trademark, and shipping it as this tool's identity would read as an official
Microsoft installer, which this is not.
"""

import argparse
from pathlib import Path

from PIL import Image, ImageDraw

SIZES = (16, 20, 24, 32, 40, 48, 64, 128, 256)
OUT = Path(__file__).resolve().parent.parent / "src/crates/officeiso-winui/assets/officeiso.ico"

BLUE_TOP = (59, 130, 246)      # #3B82F6
BLUE_BOTTOM = (29, 78, 216)    # #1D4ED8
PAGE = (255, 255, 255)
FOLD = (219, 234, 254)         # #DBEAFE
LINE = (37, 99, 235)           # #2563EB


def rounded_mask(size: int, radius: float) -> Image.Image:
    mask = Image.new("L", (size, size), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, size - 1, size - 1), radius=radius, fill=255)
    return mask


def gradient(size: int) -> Image.Image:
    img = Image.new("RGB", (size, size))
    draw = ImageDraw.Draw(img)
    for y in range(size):
        t = y / max(size - 1, 1)
        draw.line(
            [(0, y), (size, y)],
            fill=tuple(round(a + (b - a) * t) for a, b in zip(BLUE_TOP, BLUE_BOTTOM)),
        )
    return img


def render(size: int) -> Image.Image:
    # Draw at 8x and downsample: the fold and the rounded corners need it.
    scale = 8
    s = size * scale
    canvas = Image.new("RGBA", (s, s), (0, 0, 0, 0))

    body = gradient(s).convert("RGBA")
    body.putalpha(rounded_mask(s, radius=s * 0.22))
    canvas.alpha_composite(body)

    draw = ImageDraw.Draw(canvas)
    # Document: x 0.30..0.70, y 0.20..0.80 of the tile.
    left, right = s * 0.30, s * 0.70
    top, bottom = s * 0.20, s * 0.80
    fold = (right - left) * 0.34

    draw.polygon(
        [(left, top), (right - fold, top), (right, top + fold), (right, bottom), (left, bottom)],
        fill=PAGE,
    )
    # The turned corner sits on top of the page, a shade lighter than the tile.
    draw.polygon(
        [(right - fold, top), (right, top + fold), (right - fold, top + fold)],
        fill=FOLD,
    )

    # Text lines: dropped at 16 px where they would only smear.
    if size >= 24:
        inset = (right - left) * 0.16
        line_h = max((bottom - top) * 0.07, 1.0)
        for i, frac in enumerate((0.46, 0.62, 0.78)):
            width = 1.0 if i == 2 else 0.72
            y = top + (bottom - top) * frac
            draw.rounded_rectangle(
                (left + inset, y, left + inset + (right - left - 2 * inset) * width, y + line_h),
                radius=line_h / 2,
                fill=LINE,
            )

    return canvas.resize((size, size), Image.LANCZOS)


def from_artwork(path: Path) -> list[Image.Image]:
    """Centre-crops a square out of `path` and resizes it into every size."""
    source = Image.open(path).convert("RGBA")
    side = min(source.size)
    left = (source.width - side) // 2
    top = (source.height - side) // 2
    square = source.crop((left, top, left + side, top + side))
    return [square.resize((size, size), Image.LANCZOS) for size in SIZES]


def main() -> None:
    parser = argparse.ArgumentParser(description="Render the application icon.")
    parser.add_argument(
        "--from",
        dest="source",
        type=Path,
        help="square artwork to use instead of the built-in mark",
    )
    args = parser.parse_args()

    images = from_artwork(args.source) if args.source else [render(size) for size in SIZES]
    OUT.parent.mkdir(parents=True, exist_ok=True)
    images[-1].save(OUT, format="ICO", sizes=[(s, s) for s in SIZES], append_images=images[:-1])
    print(f"wrote {OUT} ({OUT.stat().st_size} bytes, sizes {SIZES})")

    preview = OUT.parent / "officeiso-preview.png"
    strip = Image.new("RGBA", (sum(SIZES) + 8 * len(SIZES), 256), (244, 245, 247, 255))
    x = 0
    for img in images:
        strip.alpha_composite(img, (x, 256 - img.height))
        x += img.width + 8
    strip.save(preview)
    print(f"wrote {preview}")


if __name__ == "__main__":
    main()
