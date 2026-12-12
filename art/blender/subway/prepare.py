"""Bake enamel & silkscreen. Mill the board from planar paths before extrusion."""

import itertools
import json
import sys
from functools import lru_cache
from math import cos, radians, sin
from pathlib import Path

import numpy as np
import shapely as geo
from PIL import Image, ImageDraw, ImageFont
from shapely.geometry import LineString, Point, box

from drawing import drawing as spec
work = Path(sys.argv[1]).resolve()
work.mkdir(exist_ok=True, parents=True)
W, H = spec["face"]["w"], spec["face"]["h"]
S = 2
ink = Image.new("RGB", (W * S, H * S), "#252827")
rough = Image.new("L", ink.size, 135)
height = Image.new("L", ink.size, 114)
images = ink, rough, height
pens = [ImageDraw.Draw(p) for p in images]
cream = "#fff1cc"
gold = "#efb560"
black = "#171810"
colors = {
    "slate": "#333a39",
    "board": "#1b2827",
    "iron": "#27302f",
    "field": "#233130",
    "ochre": "#e6a242",
    "blue": "#60b1bd",
    "oxide": "#da6143",
    "jade": "#79b084",
}
FONTS = Path("/System/Library/Fonts/Supplemental")


# Check face legends against the actual footprints, including the lever gaskets.
hardware = {}
for control in spec["controls"]:
    cx, cy = control["pos"]
    rad = control["width"] / 2
    if control["kind"] in ("dial", "jack", "pilot"):
        hardware[control["id"]] = Point(cx, cy).buffer(rad, quad_segs=32)
    elif control["kind"] == "lever":
        half = control["height"] / 2
        hardware[control["id"]] = box(cx - rad, cy - half, cx + rad, cy + half)
for cx, cy, ww, hh, title, _ in spec["plates"]:
    hardware[(title, cx, cy)] = box(
        cx - ww / 2 - 7.5, cy - hh / 2 - 7.5, cx + ww / 2 + 7.5, cy + hh / 2 + 7.5
    )


@lru_cache(None)
def font(face, size):
    return ImageFont.truetype(str(FONTS / (face + ".ttf")), size)


def label(x, y, t, h, w, col=cream, face="DIN Alternate Bold", etched=False, spacing=0):
    if not t:
        return
    f = font(face, round(h * S * 1.4))
    b = f.getbbox(t)
    extra = round(spacing * S)
    mask = Image.new("L", (b[2] - b[0] + extra * (len(t) - 1) + 4, b[3] - b[1] + 4))
    pen = ImageDraw.Draw(mask)
    if extra:
        tx = 2 - b[0]
        for char in t:
            pen.text((tx, 2 - b[1]), char, font=f, fill=255)
            tx += f.getlength(char) + extra
    else:
        pen.text((2 - b[0], 2 - b[1]), t, font=f, fill=255)
    mask = mask.crop(mask.getbbox())
    tw = min(round(w * S), round(mask.width * h * S / mask.height))
    mask = mask.resize((tw, round(h * S)), Image.Resampling.LANCZOS)
    tl = round(x * S - tw / 2), round(y * S - mask.height / 2)
    if not etched:
        bounds = box(
            tl[0] / S, tl[1] / S, (tl[0] + mask.width) / S, (tl[1] + mask.height) / S
        )
        for part, footprint in hardware.items():
            if bounds.distance(footprint) < 2:
                raise ValueError(
                    f"Insufficient clearance for {t!r} at {(x, y)} near {part}"
                )
    for p, v in zip(images, [col, 89, 52 if etched else 175]):
        p.paste(v, tl + (tl[0] + mask.width, tl[1] + mask.height), mask)


def line(pts, color=cream, width=2):
    for d, t in zip(pens, [color, 94, 161]):
        d.line(
            [(round(x * S), round(y * S)) for x, y in pts],
            fill=t,
            width=round(width * S),
        )


def ground(x, y, w, h, col, r, b=114):
    for d, v in zip(pens, [col, r, b]):
        d.rectangle(
            tuple(round(q * S) for q in (x - w / 2, y - h / 2, x + w / 2, y + h / 2)),
            fill=v,
        )


for x, y, X, Y, c in spec["panels"]:
    ground(
        (X + x) / 2, (Y + y) / 2, X - x, Y - y, colors[c], 129 if c == "board" else 142
    )
for x, y, w, h, t, style in spec["plates"]:
    if style == "station":
        ground(x, y, w, h, "#efdcad", 98)
        label(x, y, t, h * 0.48, w - 43, black, etched=True, spacing=1.7)
    elif style == "title":
        ground(x, y, w, h, "#1b211e", 101)
        label(x, y + 16, t, 63, w - 76, cream, "DIN Condensed Bold", True, 4.5)
        label(x, y - 34, "IDLE FOUNDRY", 20, 500, gold, etched=True, spacing=8)
        for k in (-1, 1):
            for dy in [-2, 3]:
                line(
                    [(x + k * 197, y - 34 + dy), (x + k * 448, y - 34 + dy)], gold, 1.8
                )
    elif style == "red":
        ground(x, y, w, h, "#a33119", 104)
        label(x, y, t, 78, w - 67, cream, "DIN Condensed Bold", True, 4.5)
    else:
        brass = style == "gold"
        ground(x, y, w, h, "#c79b56" if brass else "#171e1d", 103)
        label(
            x,
            y,
            t,
            h * 0.49,
            w - 55,
            black if brass else cream,
            "DIN Alternate Bold",
            True,
            2.8,
        )
for x, t in [
    (1169, "EXT IN"),
    (1582, "HP CV"),
    (2107, "LP CV"),
    (2581, "EG 2"),
    (2288, "GAIN"),
]:
    label(x, 598, t, 20, 144, cream, spacing=1)
for x, t in [(695, "01  /  02"), (3298, "03    /    04")]:
    label(x, 321 if x == 695 else 591, t, 17, 147, "#d5bf97", spacing=3)
for x in (670, 1890, 3080):
    line([(x, 2012), (x, 2288)], "#a89267", 2)
for c in spec["controls"]:
    i, t, (x, y), k = c["id"], c["label"], c["pos"], c["kind"]
    w = c["width"]
    r = w / 2
    if k == "dial":
        ticks = c.get("ticks")
        if ticks:
            for a, tx in zip(
                np.linspace(
                    -37 if len(ticks) == 2 else -56,
                    37 if len(ticks) == 2 else 56,
                    len(ticks),
                ),
                ticks,
            ):
                if len(ticks) == 4:
                    a *= 1.24
                dx, dy = sin(radians(a)), -cos(radians(a))
                line(
                    [
                        (x + dx * (r + 4), y + dy * (r + 4)),
                        (x + dx * (r + 12), y + dy * (r + 12)),
                    ],
                    gold,
                    3,
                )
                label(
                    x + dx * (r + 36),
                    y + dy * (r + 33) - (8 if len(ticks) < 4 else 0),
                    tx,
                    17,
                    51 if len(ticks) == 4 else 83,
                    cream,
                )
        else:
            for j in range(21):
                a = radians(-137 + j * 13.7)

                def at(rad, x=x, y=y, a=a):
                    return (x + sin(a) * rad, y - cos(a) * rad)

                big = j % 5 == 0
                line(
                    [at(r + 6), at(r + (20 if big else 13))],
                    cream if not big else gold,
                    3.7 if big else 2.6,
                )
                if i == "voices" and j % 5 == 0:
                    label(*at(r + 33), str(int(j * 0.4 + 2)), 15, 35)
        label(
            x,
            y + (92 if x < 887 and y < 1200 else r + 27),
            t,
            24 if y < 2000 else 26,
            177 if y < 2000 else 235,
            spacing=0.7,
        )
    elif k == "pilot":
        label(x, y + r + 22, t, 21, 144)
    elif k == "lever":
        label(x, y + 97, t, 24, 184, spacing=1)
        if c["labels"]:
            for j, txt in enumerate(c["labels"]):
                if i == "ftype":
                    label(
                        x + (2 * j - 1) * 115,
                        y + (2 * j - 1) * 29,
                        txt,
                        23,
                        96,
                        cream,
                    )
                else:
                    label(
                        x + (2 * j - 1) * 48,
                        y - 90,
                        txt,
                        16,
                        51,
                        cream,
                    )
            if i == "ftype":
                label(x - 112, y - 2, "HYBRID", 15, 82, "#d7bb8a")
                label(x + 112, y + 56, "OTA", 15, 76, "#d7bb8a")
    elif k == "jack":
        if c["bank"] == "output":
            label(x, y - 77, t, 24, 205)
        else:
            label(x, y + 74, t, 22, 184, spacing=0.4)
            label(
                x + 74,
                y - 24,
                c["direction"],
                15,
                41,
                cream if c["direction"] == "IN" else gold,
            )
    elif k == "button":
        style = c["style"]
        col = {
            "bone": "#edd6a4",
            "dark": "#262a27",
            "red": "#9f3118",
            "display": "#121914",
        }[style]
        ground(x, y, w, c["height"], col, 102)
        if t and t not in ("◀", "▶"):
            label(
                x,
                y,
                t,
                31 if style == "display" else 24,
                w - 31,
                black if style == "bone" else gold if style == "display" else cream,
                "DIN Alternate Bold",
                True,
                1.3,
            )
    elif k == "scope":
        ground(x, y, w, c["height"], "#142320", 98)
        label(x, y - 57, t, 24, 369, cream, spacing=4)
        for j, txt in enumerate(["L", "C", "R"]):
            label(x + (j - 1) * 196, y + 56, txt, 18, 45)
        for j in range(-10, 11):
            xx = x + j * 19.6
            line([(xx, y + 24), (xx, y + (39 if j % 5 == 0 else 31))], gold, 2)
# A handful of short wear arcs in the finish around selector skirts.
for c in spec["controls"]:
    if c["kind"] == "dial":
        x, y = c["pos"]
        r = c["width"] / 2
        for j in range(2):
            deg = (x * 13 + y * 7 + 89 * j) % 340
            R = r + 1.9 + 1.25 * j
            for pen, value in zip(pens, ["#605945", 95, 91]):
                pen.arc(
                    ((x - R) * S, (y - R) * S, (x + R) * S, (y + R) * S),
                    deg,
                    deg + 13 + j * 16,
                    fill=value,
                    width=1,
                )
# Two scales of raised powder enamel, with a deliberately smoother ink film.
rng = np.random.default_rng(20)


def grain(n):
    grid = rng.normal(127, 33, (H * S // n, W * S // n)).clip(0, 255).astype("uint8")
    return (
        np.array(
            Image.fromarray(grid).resize(ink.size, Image.Resampling.BICUBIC),
            dtype=np.float32,
        )
        - 127
    )


g = grain(4) * 0.72 + grain(12) * 0.42 + grain(2) * 0.58
for p, name, strength in zip(
    images, ["albedo", "roughness", "bump"], [0.10, 0.36, 0.39]
):
    arr = np.asarray(p)
    layer = np.empty_like(arr)
    for y in range(0, H * S, 256):
        sl = slice(y, y + 256)
        noise = g[sl] * strength
        layer[sl] = np.clip(
            arr[sl] + (noise[:, :, None] if p == ink else noise), 0, 255
        )
    Image.fromarray(layer).save(work / f"panel_{name}.png", compress_level=1)
# Triangulate the actual deck openings and stepped rail profiles, retaining all wall loops.
surfaces = []


def slab(name, shape, lo, hi, mat):
    xy = []
    faces = []
    index = {}

    def v(x, y, z):
        pt = (round(x, 5), round(y, 5), z)
        if pt not in index:
            index[pt] = len(xy)
            xy.append(pt)
        return index[pt]

    for poly in geo.get_parts(shape):
        poly = geo.orient_polygons(poly)
        for tri in geo.get_parts(geo.constrained_delaunay_triangles(poly)):
            abc = list(geo.orient_polygons(tri).exterior.coords)[:3]
            faces.extend([[v(*a, lo) for a in abc], [v(*a, hi) for a in reversed(abc)]])
        for ring in [poly.exterior, *poly.interiors]:
            pts = list(ring.coords)
            for a, b in itertools.pairwise(pts):
                faces.append([v(*b, lo), v(*a, lo), v(*a, hi), v(*b, hi)])
    surfaces.append([name, mat, xy, faces])


tracks = spec["tracks"]


def bed(extra, color=None):
    return geo.union_all(
        [
            LineString(pts).buffer(w / 2 + extra, quad_segs=5)
            for cl, w, *pts in tracks
            if cl == color or color is None
        ]
    )


def hole(x, y, r):
    return Point(x, y).buffer(r, quad_segs=16)


wells = geo.union_all(
    [hole(x, y, r * 0.93) for x, y, r, _ in spec["signals"]]
    + [
        hole(*c["pos"], 32)
        for c in spec["controls"]
        if c["kind"] == "jack" and c["bank"] == "output"
    ]
)
deck = box(86, 259, 3754, 621).buffer(12)
slab("Milled diagram", deck - bed(14) - wells, -18, 0, "print")
slab("Channel lining", bed(13) - wells, -14, -6, "blacksteel")
slab("Brass rail shoulders", bed(5) - wells, -8, 4, "brass")
for n, cl in enumerate(dict.fromkeys(t[0] for t in tracks)):
    slab("Vitreous rail " + cl, bed(0, cl) - wells, 3, 8 - n * 0.3, cl)
# Separate actual through-holes for the patch barrels.
field = box(2694, 658, 3753, 1876).buffer(13)
slab(
    "Drilled jack plate",
    field
    - geo.union_all(
        [hole(*c["pos"], 23) for c in spec["controls"] if c.get("bank") == "field"]
    ),
    -20,
    0,
    "print",
)
(work / "milled.json").write_text(json.dumps(surfaces, separators=(",", ":")))
