#!/usr/bin/env python3
"""GeoRemind launcher icons: Sailfish "leaf" + random gradient + glyph.

The leaf outline is the same one used by harbour-opencode / harbour-glas;
only the background gradient and the glyph change.  Used both for the
shipping icon and for on-device draft previews:

    python3 tools/gen-icon.py --final --glyph pin_bang --seed 7
    python3 tools/gen-icon.py --drafts

Drafts get unique icon names so lipstick's icon cache can't mix them up.
"""

import argparse
from pathlib import Path
import random

import numpy as np
from PIL import Image, ImageDraw

SIZES = (86, 108, 128, 172)
ROOT = Path(__file__).resolve().parent.parent

# (top-left, bottom-right) colour pairs; the original OpenCode drafts were
# just as randomly coloured, the classic lime -> teal is kept as option 0.
PALETTES = [
    ("#a3e635", "#0d9488"),
    ("#2d18b4", "#d610e5"),
    ("#2563eb", "#4f46e5"),
    ("#0891b2", "#0e7490"),
    ("#7c3aed", "#be185d"),
    ("#0f766e", "#065f46"),
    ("#b45309", "#9a3412"),
    ("#1d4ed8", "#0f172a"),
]

GLYPHS = ("pin", "pin_bang", "pin_side_bang", "bell", "route", "map_bang", "compass")

DRAFTS = [
    ("grm-pin", "pin", 11, "GeoRemind: pin"),
    ("grm-pin-bang", "pin_bang", 23, "GeoRemind: pin + !"),
    ("grm-pin-side", "pin_side_bang", 29, "GeoRemind: pin + side !"),
    ("grm-bell", "bell", 37, "GeoRemind: bell"),
    ("grm-route", "route", 41, "GeoRemind: route"),
    ("grm-map", "map_bang", 53, "GeoRemind: map + !"),
    ("grm-compass", "compass", 67, "GeoRemind: compass"),
]

# Exact Sailfish silhouette from harbour-opencode.svg (86x86 viewBox).
LEAF_PATH = [
    ("M", (84.277, 0.4)),
    ("L", (43, 0.4)),
    ("C", ((43, 0.4), (19.417, 0.4), (0.3, 19.466), (0.3, 42.995))),
    ("L", (0.3, 84.18)),
    ("C", ((0.3, 84.18), (0.3, 84.964), (0.937, 85.6), (1.723, 85.6))),
    ("L", (43, 85.6)),
    ("C", ((43, 85.6), (66.583, 85.6), (85.7, 66.524), (85.7, 42.994))),
    ("L", (85.7, 1.82)),
    ("C", ((85.7, 1.82), (85.7, 1.035), (85.063, 0.4), (84.277, 0.4))),
]


def bezier(p0, p1, p2, p3, steps=48):
    for i in range(1, steps + 1):
        t = i / steps
        u = 1 - t
        yield (
            u**3 * p0[0] + 3 * u * u * t * p1[0] + 3 * u * t * t * p2[0] + t**3 * p3[0],
            u**3 * p0[1] + 3 * u * u * t * p1[1] + 3 * u * t * t * p2[1] + t**3 * p3[1],
        )


def leaf_mask(size: int) -> Image.Image:
    scale = size / 86
    points = []
    for kind, value in LEAF_PATH:
        if kind == "M":
            points.append(value)
        elif kind == "L":
            points.append(value)
        else:
            points.extend(bezier(*value))
    mask = Image.new("L", (size, size), 0)
    ImageDraw.Draw(mask).polygon(
        [(round(x * scale), round(y * scale)) for x, y in points], fill=255
    )
    return mask


def diagonal_gradient(size: int, seed: int) -> Image.Image:
    top, bottom = random.Random(seed).choice(PALETTES)
    c1 = np.array([int(top[i : i + 2], 16) for i in (1, 3, 5)], dtype=np.float32)
    c2 = np.array([int(bottom[i : i + 2], 16) for i in (1, 3, 5)], dtype=np.float32)
    axis = np.linspace(0, 1, size, dtype=np.float32)
    t = ((axis[:, None] + axis[None, :]) / 2)[..., None]
    pixels = (c1[None, None, :] * (1 - t) + c2[None, None, :] * t).clip(0, 255)
    return Image.fromarray(pixels.astype(np.uint8), "RGB")


def exclamation(draw, cx, cy, r, fill):
    draw.rounded_rectangle(
        [cx - r * 0.12, cy - r * 0.75, cx + r * 0.12, cy + r * 0.2],
        radius=r * 0.12,
        fill=fill,
    )
    draw.ellipse([cx - r * 0.14, cy + r * 0.38, cx + r * 0.14, cy + r * 0.66], fill=fill)


def glyph_pin(draw, s, accent):
    cx, cy, r = s * 0.5, s * 0.40, s * 0.165
    draw.ellipse([cx - r, cy - r, cx + r, cy + r], fill="white")
    draw.polygon(
        [(cx - r * 0.78, cy + r * 0.55), (cx + r * 0.78, cy + r * 0.55), (cx, s * 0.82)],
        fill="white",
    )
    hr = r * 0.42
    draw.ellipse([cx - hr, cy - hr, cx + hr, cy + hr], fill=accent)


def glyph_pin_bang(draw, s, accent):
    cx, cy, r = s * 0.5, s * 0.40, s * 0.175
    draw.ellipse([cx - r, cy - r, cx + r, cy + r], fill="white")
    draw.polygon(
        [(cx - r * 0.78, cy + r * 0.55), (cx + r * 0.78, cy + r * 0.55), (cx, s * 0.82)],
        fill="white",
    )
    hr = r * 0.58
    draw.ellipse([cx - hr, cy - hr, cx + hr, cy + hr], fill=accent)
    exclamation(draw, cx, cy, hr * 0.9, "white")


def glyph_pin_side_bang(draw, s, accent):
    """Pin on the left, a same-sized exclamation mark on the right."""
    cx, cy, r = s * 0.36, s * 0.44, s * 0.15
    draw.ellipse([cx - r, cy - r, cx + r, cy + r], fill="white")
    draw.polygon(
        [(cx - r * 0.78, cy + r * 0.55), (cx + r * 0.78, cy + r * 0.55), (cx, s * 0.76)],
        fill="white",
    )
    hr = r * 0.42
    draw.ellipse([cx - hr, cy - hr, cx + hr, cy + hr], fill=accent)

    bx, top, bottom = s * 0.66, s * 0.28, s * 0.62
    bar = s * 0.045
    draw.rounded_rectangle(
        [bx - bar, top, bx + bar, bottom], radius=bar, fill="white"
    )
    dot = s * 0.052
    draw.ellipse(
        [bx - dot, s * 0.67 - dot, bx + dot, s * 0.67 + dot], fill="white"
    )


def glyph_bell(draw, s, accent):
    cx, cy, r = s * 0.5, s * 0.42, s * 0.19
    draw.rounded_rectangle(
        [cx - r, cy - r * 0.85, cx + r, cy + r * 0.55], radius=r * 0.9, fill="white"
    )
    draw.polygon(
        [
            (cx - r * 0.95, cy + r * 0.25),
            (cx + r * 0.95, cy + r * 0.25),
            (cx + r * 0.62, cy + r * 0.95),
            (cx - r * 0.62, cy + r * 0.95),
        ],
        fill="white",
    )
    draw.ellipse([cx - r * 0.22, cy + r * 0.88, cx + r * 0.22, cy + r * 1.32], fill="white")


def glyph_route(draw, s, accent):
    points = [
        (s * 0.26, s * 0.76),
        (s * 0.34, s * 0.66),
        (s * 0.42, s * 0.58),
        (s * 0.50, s * 0.50),
        (s * 0.58, s * 0.42),
    ]
    for x, y in points:
        rr = s * 0.022
        draw.ellipse([x - rr, y - rr, x + rr, y + rr], fill="white")
    cx, cy = s * 0.68, s * 0.34
    r = s * 0.115
    draw.ellipse([cx - r, cy - r, cx + r, cy + r], fill="white")
    draw.polygon(
        [(cx - r * 0.75, cy + r * 0.5), (cx + r * 0.75, cy + r * 0.5), (cx, s * 0.62)],
        fill="white",
    )
    hr = r * 0.4
    draw.ellipse([cx - hr, cy - hr, cx + hr, cy + hr], fill=accent)


def glyph_map_bang(draw, s, accent):
    left, right = s * 0.28, s * 0.72
    top, bottom = s * 0.31, s * 0.70
    mid_x, mid_y = s * 0.5, s * 0.5
    draw.polygon(
        [(left, top + s * 0.055), (mid_x, top), (mid_x, bottom), (left, bottom - s * 0.055)],
        fill="white",
    )
    draw.polygon(
        [(mid_x, top), (right, top + s * 0.055), (right, bottom - s * 0.055), (mid_x, bottom)],
        fill="#e8eefc",
    )
    draw.line([(mid_x, top), (mid_x, bottom)], fill=accent, width=max(2, int(s * 0.012)))
    exclamation(draw, s * 0.62, s * 0.50, s * 0.070, accent)


def glyph_compass(draw, s, accent):
    cx, cy, r = s * 0.5, s * 0.5, s * 0.23
    width = max(3, int(s * 0.028))
    draw.ellipse([cx - r, cy - r, cx + r, cy + r], outline="white", width=width)
    draw.polygon(
        [(cx, cy - r * 0.78), (cx + r * 0.30, cy), (cx, cy + r * 0.15)], fill="white"
    )
    draw.polygon(
        [(cx, cy + r * 0.78), (cx - r * 0.30, cy), (cx, cy - r * 0.15)], fill="#dbe6ff"
    )
    hr = r * 0.11
    draw.ellipse([cx - hr, cy - hr, cx + hr, cy + hr], fill=accent)


DRAWERS = {
    "pin": glyph_pin,
    "pin_bang": glyph_pin_bang,
    "pin_side_bang": glyph_pin_side_bang,
    "bell": glyph_bell,
    "route": glyph_route,
    "map_bang": glyph_map_bang,
    "compass": glyph_compass,
}


def make(size: int, glyph: str, seed: int) -> Image.Image:
    scale = 4
    hi = size * scale
    icon = Image.new("RGBA", (hi, hi), (0, 0, 0, 0))
    icon.paste(diagonal_gradient(hi, seed), (0, 0), leaf_mask(hi))
    bottom = random.Random(seed).choice(PALETTES)[1]
    accent = tuple(int(bottom[i : i + 2], 16) for i in (1, 3, 5))
    DRAWERS[glyph](ImageDraw.Draw(icon), hi, accent)
    return icon.resize((size, size), Image.Resampling.LANCZOS)


def write_icon(path: Path, glyph: str, seed: int) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    make(int(path.parent.name.split("x")[0]), glyph, seed).save(path)


def desktop(icon_id: str, label: str) -> str:
    return (
        "[Desktop Entry]\n"
        "Type=Application\n"
        f"Name={label}\n"
        f"Comment=Draft icon {icon_id}\n"
        f"Icon={icon_id}\n"
        "Exec=harbour-georeminder\n"
        "\n[X-Sailjail]\nSandboxing=Disabled\n"
    )


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--final", action="store_true", help="write the shipping icon")
    parser.add_argument("--drafts", action="store_true", help="write preview variants")
    parser.add_argument("--glyph", choices=GLYPHS, default="pin_bang")
    parser.add_argument("--seed", type=int, default=7)
    args = parser.parse_args()
    if not args.final and not args.drafts:
        parser.error("pass --final or --drafts")

    if args.final:
        for size in SIZES:
            target = ROOT / "icons" / f"{size}x{size}" / "harbour-georeminder.png"
            write_icon(target, args.glyph, args.seed)
            print(target)

    if args.drafts:
        for icon_id, glyph, seed, label in DRAFTS:
            folder = ROOT / "icon-drafts" / icon_id
            for size in SIZES:
                write_icon(folder / f"{size}x{size}" / f"{icon_id}.png", glyph, seed)
            (folder / f"{icon_id}.desktop").write_text(desktop(icon_id, label))
            print(folder)


if __name__ == "__main__":
    main()
