"""Cut a pair of matching flitches from a simulated undulating trunk.
The ring coordinate is shared across growth, pore, ray and finish layers.
"""

from pathlib import Path

import numpy as np
from PIL import Image


def mill(folder):
    rng = np.random.default_rng(1938)
    w, h = 3072, 5440
    y, x = np.mgrid[0:h, 0:w].astype("f") / 1.6

    # Diagonal sawing. Deflect the fibres around old branch nodes.
    def field(a, b=None):
        v = rng.standard_normal((round(h / 1.6 / (b or a)) + 1, round(w / 1.6 / a) + 1), dtype="f")
        return np.asarray(Image.fromarray(v).resize((w, h), Image.Resampling.BICUBIC))

    u = (
        0.72 * x
        + y
        + field(255, 170) * 49
        + field(141, 81) * 13
        + field(54, 31) * 3.6
        + field(24, 18) * 1.25
    )
    eyes = np.zeros_like(u)
    for cx, cy, r in [
        (596, 207, 63),
        (970, 659, 115),
        (1475, 319, 92),
        (1294, 455, 60),
        (1669, 1106, 123),
        (885, 1178, 73),
        (256, 1544, 97),
        (1695, 2039, 96),
        (1235, 2609, 131),
        (688, 2305, 161),
        (1410, 3104, 130),
    ]:
        i = slice(int(max(cy - r * 3.8, 0) * 1.6), int((cy + r * 3.8) * 1.6))
        j = slice(int(max(cx - r * 4, 0) * 1.6), int((cx + r * 4) * 1.6))
        X, Y = x[i, j] - cx, y[i, j] - cy
        d = (X**2 + (Y + 0.31 * X) ** 2 * 1.6) / r**2
        u[i, j] += np.exp(-d * 0.55) * (r * 1.7 - 0.6 * Y - 0.2 * X)
        for _ in range(7):
            dx, dy = rng.normal(size=2) * r * 0.42
            d2 = ((X - float(dx)) ** 2 + 1.4 * (Y - float(dy)) ** 2) / (r * r)
            u[i, j] += np.exp(-d2 * 14) * r * 0.22
            eyes[i, j] += np.exp(-d2 * 158)
    u += field(7, 5) * 0.37 + field(2, 2) * 0.20

    def fibres(width, length=90):
        # Vary colour ALONG the fibres to avoid regular, concentric bands.
        a = (u + 4096) / width
        row = x / length
        b = rng.standard_normal((int(row.max()) + 2, int(a.max()) + 2), dtype="f")
        p = a.astype(np.int32)
        q = row.astype(np.int32)
        da = a - p.astype("f")
        dr = row - q.astype("f")
        return (b[q, p] * (1 - da) + b[q, p + 1] * da) * (1 - dr) + (
            b[q + 1, p] * (1 - da) + b[q + 1, p + 1] * da
        ) * dr

    pore = np.clip(fibres(0.86, 10) - 0.39, 0, 2)
    narrow = fibres(1.55, 40)
    ring = fibres(8.5, 193) * 0.6 + fibres(22, 255)
    lace = np.cos(u * 0.203 + ring * 1.4 + fibres(13, 145) * 0.7)
    ray = np.clip(field(1.9, 9.5) - 1.5, 0, 1.5)
    base = (
        128
        + ring * 25
        + lace * 10
        + field(120, 90) * 11
        + fibres(3.71) * 16
        + narrow * 14
        - pore * 42
        - eyes * 78
        + ray * 11
    )

    def write(name, data):
        half = np.clip(data, 0, 255).astype("uint8")
        Image.fromarray(np.hstack((half[:, ::-1], half))).save(folder / (name + ".png"), compress_level=1)

    write("walnut_albedo", base)
    write("walnut_bump", 128 + narrow * 5 - pore * 24 + ring * 4 + ray * 6)
    write("walnut_roughness", 74 - ring * 3 + pore * 11 + field(18) * 2)


if __name__ == "__main__":
    import sys

    mill(Path(sys.argv[1]))
