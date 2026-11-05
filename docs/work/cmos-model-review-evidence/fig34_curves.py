"""Map MC14007UB/D page 4 figures 3 and 4 vector curves to volts and milliamperes.

Usage: python3 -I fig34_curves.py page4-paths.json  (from pdf_paths.py)
Axis calibration uses the drawn grid lines; curve identity uses the drawn label
arrow tips. Exits nonzero on missing curves or nonfinite values; an arrow whose two nearest
curves lie within 0.2 units of each other is reported as ambiguous, not resolved.
"""
import json
import math
import sys

# Grid lines read from the same content stream (page points).
FIG = {
    "sink":   {"x0": 339.70, "x1": 545.16, "v0": 0.0, "v1": 10.0, "y0": 178.58, "y1": 322.64, "i0": 0.0, "i1": 20.0},
    "source": {"x0": 89.57, "x1": 295.03, "v0": -10.0, "v1": 0.0, "y0": 178.58, "y1": 322.64, "i0": -20.0, "i1": 0.0},
}
CURVES = {"sink": [230, 232, 233, 290, 236, 272, 239, 240, 242],
          "source": [282, 283, 284, 285, 286, 287, 288, "289a", "289b"]}
# Label arrow tips (page points) and the label each arrow leaves.
ARROWS = {
    "sink": [("15 V", 374.29, 318.3), ("15 V", 384.04, 309.5), ("15 V", 402.86, 306.0),
             ("10 V", 374.06, 273.2), ("10 V", 389.20, 270.0), ("10 V", 409.32, 264.0)],
    "source": [("-15 V", 254.8, 242.4), ("-15 V", 234.9, 234.3), ("-15 V", 258.5, 211.5),
               ("-10 V", 203.0, 240.0), ("-10 V", 235.8, 208.3), ("-10 V", 209.0, 215.3)],
}


def to_eng(fig, x, y):
    f = FIG[fig]
    v = f["v0"] + (x - f["x0"]) * (f["v1"] - f["v0"]) / (f["x1"] - f["x0"])
    i = f["i0"] + (y - f["y0"]) * (f["i1"] - f["i0"]) / (f["y1"] - f["y0"])
    if not (math.isfinite(v) and math.isfinite(i)):
        raise ValueError("nonfinite coordinate")
    return v, i


def curve_points(paths, key):
    if isinstance(key, int):
        return paths[key]["pts"]
    pts = paths[289]["pts"]
    # Path 289 is one stroke: a steep line to the origin and back out along 5 V a.
    k = min(range(len(pts)), key=lambda j: (pts[j][0] - 295.03) ** 2 + (pts[j][1] - 322.64) ** 2)
    return pts[: k + 1] if key == "289a" else pts[k:]


def interp(curve, v):
    """Current at drain voltage v along a polyline, or None if v is outside it."""
    hits = []
    for (v1, i1), (v2, i2) in zip(curve, curve[1:]):
        if min(v1, v2) <= v <= max(v1, v2) and v1 != v2:
            hits.append(i1 + (i2 - i1) * (v - v1) / (v2 - v1))
    return hits


def main(path):
    with open(path) as f:
        paths = json.load(f)
    out = {}
    for fig, keys in CURVES.items():
        eng = {}
        for k in keys:
            pts = curve_points(paths, k)
            if len(pts) < 2:
                raise SystemExit(f"curve {k} too short")
            eng[str(k)] = [to_eng(fig, x, y) for x, y in pts]
        tips = []
        for label, x, y in ARROWS[fig]:
            vt, it = to_eng(fig, x, y)
            d = sorted((min(math.hypot((v - vt) * 2.0, i - it) for v, i in c), k) for k, c in eng.items())
            tips.append({"label": label, "tip_v": round(vt, 3), "tip_ma": round(it, 3),
                         "curve": d[0][1], "distance": round(d[0][0], 3), "next": round(d[1][0], 3),
                         "runner_up": d[1][1], "ambiguous": d[1][0] - d[0][0] < 0.2})
        ends = {k: [[round(a, 3), round(b, 3)] for a, b in (c[0], c[-1])] for k, c in eng.items()}
        out[fig] = {"ends": ends, "arrows": tips, "curves": eng}
    return out


if __name__ == "__main__":
    res = main(sys.argv[1])
    probes = {"sink": [0.4, 0.5, 1.0, 1.5, 2.0, 5.0, 10.0], "source": [-0.4, -0.5, -1.0, -1.5, -2.5, -5.0]}
    summary = {}
    for fig in res:
        summary[fig] = {"ends": res[fig]["ends"], "arrows": res[fig]["arrows"],
                        "probes": {k: {str(v): [round(h, 3) for h in interp(c, v)] for v in probes[fig]}
                                   for k, c in res[fig]["curves"].items()}}
    json.dump(summary, sys.stdout, indent=1)
