"""The registration negative for the inlaid scales, ink and cut lettering.
Only surface finishes here. All hardware, outlines, trim and light are in model.py.
"""

from drawing import drawing as sp
import sys
from functools import lru_cache
from math import cos, radians, sin
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

base = Path("/System/Library/Fonts/Supplemental")
fonts = {
    "sans": ("DIN Alternate Bold.ttf", 0),
    "narrow": ("DIN Condensed Bold.ttf", 0),
    "art": ("Futura.ttc", 0),
    "roman": ("Copperplate.ttc", 0),
    "book": ("Bodoni 72.ttc", 2),
    "gill": ("GillSans.ttc", 4),
}
S = 2
mask = Image.new("L", (sp["face"]["w"] * S, sp["face"]["h"] * S))
draw = ImageDraw.Draw(mask)


@lru_cache(None)
def font(f, cap):
    file, index = fonts[f]
    ref = ImageFont.truetype(str(base / file), 100, index=index)
    _, t, _, b = ref.getbbox("H")
    return ref.font_variant(size=round(100 * cap * S / (b - t)))


def text(x, y, word, size, width=999, face="sans", space=0, level=255, rotate=0):
    if not word:
        return 0
    ft = font(face, size)
    if space:
        advances = [ft.getlength(c) + space * S for c in word]
        w = sum(advances) - space * S
    else:
        w = ft.getlength(word)
    pad = 12 * S
    tile = Image.new("L", (int(w + pad * 2), int(size * S * 2.5) + 2 * pad))
    pen = ImageDraw.Draw(tile)
    if space:
        at = pad
        for ch, a in zip(word, advances):
            pen.text((at, pad), ch, font=ft, fill=level)
            at += a
    else:
        pen.text((pad, pad), word, font=ft, fill=level)
    tile = tile.crop(tile.getbbox())
    if tile.width > width * S:
        tile = tile.resize((round(width * S), tile.height), Image.Resampling.LANCZOS)
    w = tile.width / S
    if rotate:
        tile = tile.rotate(-rotate, Image.Resampling.BICUBIC, expand=True)
    box = (round(x * S - tile.width * 0.5), round(y * S - tile.height * 0.5))
    mask.paste(tile, box)
    return w


def line(x, y, u, v, t=2, c=225):
    draw.line((x * S, y * S, u * S, v * S), fill=c, width=max(1, round(S * t)))


def heading(a, b, y, label):
    w = text((a + b) / 2, y, label, 25, b - a - 30, "roman", 3.25)
    for side in (-1, 1):
        m = (a + b + side * w) / 2 + side * 25
        edge = a if side < 0 else b
        if (edge - m) * side < 15:
            continue
        for dy in [-4, 4]:
            line(m, y + dy, edge, y + dy, 1.8)
        draw.polygon(
            [(m * S - 10, y * S), (m * S, y * S - 12), (m * S + 10, y * S), (m * S, y * S + 12)], fill=255
        )


def polar(x, y, r, a):
    return x + r * sin(radians(a)), y - r * cos(radians(a))


def legend(c):
    x, y, t, k, name = c["x"], c["y"], c["label"], c["kind"], c["id"]
    if k == "knob":
        r = c["r"]
        sel = c.get("choices")
        big = r > 90
        out = y > 2800
        if sel:
            for i, v in enumerate(sel):
                a = (i / (len(sel) - 1) - 0.5) * {2: 76, 3: 90, 4: 144}[len(sel)]
                line(*polar(x, y, r + 6, a), *polar(x, y, r + 12, a), 3.8)
                xx, yy = polar(x, y, r + (45 if len(sel) == 3 else 40), a)
                # Allow for parallax across the oscillator wheel. Stagger the
                # two end legends that share the gap between wave and scale.
                if len(sel) == 4 and i == 0:
                    xx, yy = (x - 139, y - 55) if name.startswith("wave") else (x - 129, y - 66)
                    line(*polar(x, y, r + 12, a), xx + 24, yy + 9, 2)
                text(
                    xx + (7 if v in ("NOISE", "RING") else 0),
                    yy,
                    v,
                    15 if out else 16,
                    63 if out else 55,
                    "sans",
                    0.25,
                )
        else:
            for i in range(21):
                a = -140 + i * 14
                line(
                    *polar(x, y, r + 6, a),
                    *polar(x, y, r + (17 if i % 2 == 0 else 11), a),
                    3.3 if i % 2 == 0 else 2,
                    255 if i % 2 == 0 else 185,
                )
            if not big:
                end_radius = r + (46 if out else 36 if r >= 75 else 34)
                for a, number in [(-135, "0"), (135, "10")]:
                    if name in ["tune", "pitch"]:
                        number = "−" if a < 0 else "+"
                    elif name == "voices" and a < 0:
                        number = "2"
                    elif name == "level":
                        number = "−30" if a < 0 else "+12"
                    elif name == "double" and a > 0:
                        number = "100"
                    elif name == "drive" and a > 0:
                        number = "24"
                    text(*polar(x, y, end_radius, a), number, 14, 32)
        off = 125 if big else 104 if out else 108 if y in (1036, 1344, 1043) else 93
        width = 156 if big else 220 if y in (1036, 1344, 1043) else 176
        text(
            x + ((17 if x < 1920 else -17) if big else 0),
            y + off,
            t,
            22 if big else 23 if out else 22,
            width,
            "sans",
            1.35,
        )
    if k == "paddle":
        jack = name == "trig_sw"
        text(x, y + (94 if jack else 104), t, 21 if jack else 23, 175, "sans", 1)
        if not jack:
            for i, w in enumerate(["ON", "OFF"]):
                text(x + 72, y - 50 + i * 100, w, 14, 37)
    if k == "jack":
        aux = name in ["phones", "sig_out"]
        text(x, y + (107 if aux else 81), t, 23 if aux else 21, 191 if aux else 171, "sans", 0.8)
        if not aux:
            direction = c["output"]
            text(x + 68, y - 40, "OUT" if direction else "IN", 15, 42, "sans", 1)
    if k == "lamp":
        text(x, y + 107, t, 23, 169, "sans", 1.5)
    if k == "slide":
        text(x, 995, t, 21, 155, "sans", 1)
        for i, z in enumerate(c["choices"]):
            text(x - 63 + i * 126, 1152, z, 17, 90, "sans", 1)
    if k == "key":
        text(
            x,
            y,
            t,
            43 if len(t) == 1 else 29 if name == "preset_box" else 24,
            c["w"] - 38,
            "art" if name == "preset_box" else "sans",
            3 if len(t) > 3 else 1,
        )


for h in sp["headings"]:
    heading(*h)
for control in sp["controls"]:
    legend(control)
# Separate nickel and brass tuning arcs. Zero and ten are the actual stops.
for rad, cap in [(425, 32), (288, 27)]:
    for i in range(11):
        a = -89 + 17.8 * i
        text(*polar(1920, 740, rad, a), str(i), cap, 80, "art", 1, 255, a * 0.94)
for xx, txt in [(1496, "HPF"), (2344, "HPF"), (1635, "LPF"), (2205, "LPF")]:
    text(xx, 787, txt, 19, 90, "sans", 3)
text(1920, 843, "FILTER TUNING", 28, 407, "roman", 4)
text(1920, 1407, "IF-20", 52, 209, "art", 4)
text(1588, 1407, "IDLE FOUNDRY", 27, 322, "roman", 2.8)
text(2252, 1407, "DECO WATERFALL", 27, 322, "roman", 2.2)
text(1814, 2908, "STEREO SCOPE", 20, 400, "art", 3)
for a, txt in enumerate(["L", "C", "R"]):
    text(1644 + 170 * a, 3055, txt, 15, 30)
if __name__ == "__main__":
    dest = Path(sys.argv[1])
    for name, lo, hi in [("albedo", 0, 255), ("roughness", 0, 213), ("bump", 128, 36)]:
        mask.point(lambda i, lo=lo, hi=hi: lo + (hi - lo) * i / 255).save(
            dest / ("etch_" + name + ".png"), compress_level=2
        )
