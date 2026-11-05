"""Offline constraints on a rail-driven MOS LEVEL 1 channel from MC14007UB/D and
MC14069UB/D typical anchors. Pure arithmetic, no simulator. Body bias is zero
(source on its rail), as in every page 3 test. Fails on nonfinite input.

Usage: python3 -I offline_constraints.py [fig34.json]
"""
import json
import math
import sys

MC14007 = {"near": [(5.0, 0.4, 1.0, 0.05), (10.0, 0.5, 2.5, 0.05), (15.0, 1.5, 10.0, 0.5)],
           "mid": (5.0, 2.5, 5.0, 0.05)}
MC14069 = {"near": [(5.0, 0.4, 0.88, 0.005), (10.0, 0.5, 2.25, 0.005), (15.0, 1.5, 8.8, 0.05)],
           "mid": (5.0, 2.5, 4.2, 0.05)}


def finite(*xs):
    for x in xs:
        if not isinstance(x, (int, float)) or not math.isfinite(x):
            raise ValueError(f"nonfinite or non-numeric value {x!r}")


def level1(beta, t, lam, vgs, vds):
    """MOS1 drain current (A per unit beta in A/V^2) with zero body bias, vds >= 0."""
    finite(beta, t, lam, vgs, vds)
    if vds < 0:
        raise ValueError("vds must be nonnegative here")
    vov = vgs - t
    if vov <= 0:
        return 0.0
    if vds < vov:
        return beta * (vov - vds / 2) * vds * (1 + lam * vds)
    return beta / 2 * vov * vov * (1 + lam * vds)


def beta_required(t, lam, rs, rd, vgs, vds, i):
    """Beta that makes the channel carry current i (A) through ohmic source rs and
    drain rd (MOS1 RS/RD); infinite where no beta can."""
    finite(t, lam, rs, rd, vgs, vds, i)
    if i <= 0:
        raise ValueError("target current must be positive")
    vgsi, vdsi = vgs - i * rs, vds - i * (rs + rd)
    if vdsi <= 0:
        return math.inf
    g = level1(1.0, t, lam, vgsi, vdsi)
    return i / g if g > 0 else math.inf


def lead_bound():
    """15 V / 5 V near-rail ratio for constant-parameter LEVEL 1, R = 0."""
    ts = [i * 0.01 for i in range(0, 500)]
    lams = [0.0, 0.01, 0.05, 0.1]
    ratios = [level1(1, t, l, 15, 1.5) / level1(1, t, l, 5, 0.4) for t in ts for l in lams
              if level1(1, t, l, 5, 0.4) > 0]
    r0 = level1(1, 0, 0, 15, 1.5) / level1(1, 0, 0, 5, 0.4)
    mono = all(level1(1, a, 0, 15, 1.5) / level1(1, a, 0, 5, 0.4)
               < level1(1, b, 0, 15, 1.5) / level1(1, b, 0, 5, 0.4) for a, b in zip(ts, ts[1:]))
    return {"ratio_at_t0_lambda0": r0, "min_ratio_grid": min(ratios), "monotone_in_t": mono,
            "mc14007_max_allowed": 10.5 / 0.95, "mc14069_max_allowed": 8.85 / 0.875}


def series_family(part, lam=0.01, where="rs"):
    """(t, R) grid points for which one beta meets all three near-rail typical
    intervals; the 5 V mid-swing source point is checked separately."""
    out = []
    for ti in range(0, 201):
        t = ti * 0.02
        for r in range(0, 401):
            rs, rd = (float(r), 0.0) if where == "rs" else (0.0, float(r))
            spans = [(beta_required(t, lam, rs, rd, v, d, (c - tol) * 1e-3),
                      beta_required(t, lam, rs, rd, v, d, (c + tol) * 1e-3)) for v, d, c, tol in part["near"]]
            lo, hi = max(a for a, _ in spans), min(b for _, b in spans)
            if lo <= hi and math.isfinite(lo):
                v, d, c, tol = part["mid"]
                m = (beta_required(t, lam, rs, rd, v, d, (c - tol) * 1e-3),
                     beta_required(t, lam, rs, rd, v, d, (c + tol) * 1e-3))
                out.append({"t": round(t, 2), "r_ohm": r, "beta_span": [lo, hi],
                            "mid_ok": max(lo, m[0]) <= min(hi, m[1])})
    return out


def series_current(beta, t, lam, rs, rd, vgs, vds):
    """Channel current through ohmic source rs and drain rd, by bisection."""
    finite(beta, rs, rd)
    lo, hi = 0.0, level1(beta, t, lam, vgs, max(vds, 0.0))
    for _ in range(60):
        mid = (lo + hi) / 2
        vdsi = vds - mid * (rs + rd)
        f = level1(beta, t, lam, vgs - mid * rs, vdsi) if vdsi > 0 else 0.0
        if f > mid:
            lo = mid
        else:
            hi = mid
    return (lo + hi) / 2


def transfer_with_family(part, family, where):
    """Can any N and P chosen from the drive-fitting family meet the one-sided typical
    transfer gates at 10 and 15 V together? At input 0.45 VDD the output must stay at or
    above 0.9 VDD: P (gate drive 0.55 VDD, 0.1 VDD across it) must carry at least the N
    current (gate 0.45 VDD, 0.9 VDD across it). VIH mirrors it."""
    lam = 0.01
    rows = []
    for m in family:
        beta = (m["beta_span"][0] + m["beta_span"][1]) / 2
        rs, rd = (m["r_ohm"], 0.0) if where == "rs" else (0.0, m["r_ohm"])
        a = [series_current(beta, m["t"], lam, rs, rd, 0.45 * v, 0.9 * v) for v in (10.0, 15.0)]
        b = [series_current(beta, m["t"], lam, rs, rd, 0.55 * v, 0.1 * v) for v in (10.0, 15.0)]
        rows.append((a, b))
    ok = 0
    for an, bn in rows:
        for ap, bp in rows:
            if all(an[k] <= bp[k] and ap[k] <= bn[k] for k in range(2)):
                ok += 1
    return {"members": len(rows), "feasible_pairs": ok}


def inverter_vout(vin, vdd, tn, tp, bn, bp, lam):
    """Unloaded inverter output by bisection on KCL."""
    lo, hi = 0.0, vdd
    for _ in range(200):
        vo = (lo + hi) / 2
        i_n = level1(bn, tn, lam, vin, vo)
        i_p = level1(bp, tp, lam, vdd - vin, vdd - vo)
        if i_p > i_n:
            lo = vo
        else:
            hi = vo
    return (lo + hi) / 2


def transfer_threshold():
    """Smallest symmetric threshold meeting the one-sided typical VIL/VIH gates as
    implemented (Vout >= 0.9 VDD at 0.45 VDD, Vout <= 0.1 VDD at 0.55 VDD), and the
    threshold giving exactly 0.9 VDD at 0.45 VDD."""
    res = {}
    for lam in (0.0, 0.01):
        row = {}
        for vdd in (5.0, 10.0, 15.0):
            lo, hi = 0.0, 0.45 * vdd
            for _ in range(100):
                t = (lo + hi) / 2
                if inverter_vout(0.45 * vdd, vdd, t, t, 1, 1, lam) >= 0.9 * vdd:
                    hi = t
                else:
                    lo = t
            row[str(vdd)] = hi
        res[str(lam)] = row
    return res


def intercepts():
    """Zero-load intercept divided by slope: an 'equivalent capacitance' in pF."""
    m7 = {"rise": [(1.2, 30), (0.5, 20), (0.4, 15)], "fall": [(1.2, 15), (0.5, 15), (0.4, 10)],
          "plh": [(1.5, 35), (0.2, 20), (0.15, 17.5)], "phl": [(1.0, 10), (0.3, 15), (0.2, 15)]}
    m69 = {"edge": [(1.35, 33), (0.60, 20), (0.40, 20)], "delay": [(0.90, 20), (0.36, 22), (0.26, 17)]}
    table7 = {"rise": [90, 45, 35], "fall": [75, 40, 30], "plh": [60, 30, 25], "phl": [60, 30, 25]}
    table69 = {"edge": [100, 50, 40], "delay": [65, 40, 30]}
    out = {}
    for name, f, tab in (("MC14007", m7, table7), ("MC14069", m69, table69)):
        out[name] = {k: [{"formula_50pF_ns": s * 50 + c, "table_ns": tv, "intercept_over_slope_pF": c / s}
                         for (s, c), tv in zip(v, tab[k])] for k, v in f.items()}
    # Total supply current per gate at 50 pF, ignoring IDD: I = k_f * f; C_eff = I / (V f).
    it = {"MC14007": [0.7, 1.4, 2.2], "MC14069": [0.3, 0.6, 0.9]}
    out["it_equivalent_pF"] = {p: [round(k * 1e-6 / (v * 1e3) * 1e12, 3) for k, v in zip(ks, (5, 10, 15))]
                               for p, ks in it.items()}
    return out


def graph_vs_table(fig):
    pts = {"sink": [("240", "0.4", 1.0), ("272", "0.5", 2.5), ("232", "1.5", 10.0)],
           "source": [("287", "-0.4", -1.0), ("285", "-0.5", -2.5), ("283", "-1.5", -10.0),
                      ("289a", "-1.5", -10.0), ("287", "-2.5", -5.0)]}
    out = []
    for f, rows in pts.items():
        for curve, v, table in rows:
            vals = fig[f]["probes"][curve][v]
            if len(vals) != 1:
                raise ValueError(f"curve {curve} not single valued at {v}")
            finite(vals[0])
            out.append({"figure": f, "curve": curve, "vds": float(v), "graph_ma": vals[0],
                        "table_ma": table, "graph_over_table": vals[0] / table})
    return out


def main(argv):
    res = {"lead_bound": lead_bound(),
           "transfer_symmetric_threshold_V": transfer_threshold(),
           "switching": intercepts()}
    for name, part in (("MC14007", MC14007), ("MC14069", MC14069)):
        for where in ("rs", "rd"):
            fam = series_family(part, where=where)
            res[f"{name}_{where}_family"] = {
                "count": len(fam),
                "t_range": [min(x["t"] for x in fam), max(x["t"] for x in fam)] if fam else None,
                "r_range": [min(x["r_ohm"] for x in fam), max(x["r_ohm"] for x in fam)] if fam else None,
                "with_mid_point": sum(x["mid_ok"] for x in fam),
                "examples": fam[:: max(1, len(fam) // 4)][:5]}
            res[f"{name}_{where}_transfer"] = transfer_with_family(part, fam, where)
    if len(argv) > 1:
        with open(argv[1]) as f:
            res["graph_vs_table"] = graph_vs_table(json.load(f))
    return res


if __name__ == "__main__":
    json.dump(main(sys.argv), sys.stdout, indent=1)
