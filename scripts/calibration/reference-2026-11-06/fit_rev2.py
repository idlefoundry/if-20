#!/usr/bin/env python3
"""Fit the KLM-307 filters' cutoff (FILTER TYPE REV 2) to the reference's REV 2 PEAK 7 peaks, as D86 fit REV 1.

    fit_rev2.py WORK OUT.json

For each filter, CUTOFF sum resistor (the drawn 270K and two smaller E24 values) and FCA ADJ trim on a grid:
`filter_ac --rev2` at marks 6 and 8 (PEAK 7, the other filter open), RCUT_SUM edited in the printed deck
(sed, as run_ac2.sh did for R91 and R129), run through scripts/ngspice.sh, the peak read from the AC sweep
over the open setting's. Targets: compare_rev2.py's REV 2 peaks (1194 and 6183 Hz low-pass, 1025 and
5873 Hz high-pass). Writes every point and, per resistor, the trim with the least rms cents and its cents a
mark.
"""
import json, math, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import numpy as np

W, OUT = Path(sys.argv[1]), Path(sys.argv[2]); W.mkdir(parents=True, exist_ok=True)
E = Path.home() / '.cache/target-ms20-k2/debug/examples/filter_ac'
TARGET = {'lp': {6: 1194.0, 8: 6183.0}, 'hp': {6: 1025.0, 8: 5873.0}}
TRIMS = [round(x, 3) for x in np.arange(0.25, 0.751, 0.05)]
RCUT = [270000, 240000, 220000]


def run(name, args, rcut):
    cir, csv = W / f'{name}.cir', W / f'{name}.csv'
    if not (csv.exists() and 'ngspice-47 done' in (W / f'{name}.log').read_text(errors='ignore')):
        deck = subprocess.run([str(E), '--rev2', *args[:4], str(csv), *args[4:]], capture_output=True, text=True, check=True).stdout
        deck = deck.replace(' 2.7e5 $ RCUT_SUM', f' {rcut:g} $ RCUT_SUM')
        cir.write_text(deck)
        with open(W / f'{name}.log', 'w') as log:
            subprocess.run(['scripts/ngspice.sh', '-b', str(cir)], stdout=log, stderr=subprocess.STDOUT, check=True)
    return np.loadtxt(csv)


def peak(d, o):
    f = d[:, 0]; h = 20 * np.log10(d[:, 1] / o[:, 1]); i = int(np.argmax(h))
    if 0 < i < len(h) - 1:                                         # parabola in log frequency
        x = np.log(f[i - 1:i + 2]); a, b, _ = np.polyfit(x, h[i - 1:i + 2], 2)
        return math.exp(-b / (2 * a)), float(h[i])
    return float(f[i]), float(h[i])


jobs = []
for kind in ('lp', 'hp'):
    for rcut in RCUT:
        for t in TRIMS:
            for m in (6, 8):
                hp = (f'0.{m}', '0.7', '1', '0') if kind == 'hp' else ('0', '0', f'0.{m}', '0.7')
                jobs.append((kind, rcut, t, m, f'{kind}-r{rcut // 1000}k-t{t:.3f}-m{m}', [*hp, f'{t}', f'{t}']))
            jobs.append((kind, rcut, t, None, f'open-r{rcut // 1000}k-t{t:.3f}', ['0', '0', '1', '0', f'{t}', f'{t}']))
with ThreadPoolExecutor(4) as ex:
    res = dict(zip([j[4] for j in jobs], ex.map(lambda j: run(j[4], j[5], j[1]), jobs)))
points, best = [], {}
for kind in ('lp', 'hp'):
    for rcut in RCUT:
        rows = []
        for t in TRIMS:
            o = res[f'open-r{rcut // 1000}k-t{t:.3f}']
            pk = {m: peak(res[f'{kind}-r{rcut // 1000}k-t{t:.3f}-m{m}'], o) for m in (6, 8)}
            cents = [1200 * math.log2(pk[m][0] / TARGET[kind][m]) for m in (6, 8)]
            rec = dict(kind=kind, rcut=rcut, trim=t, peak_hz={m: pk[m][0] for m in pk}, height_db={m: pk[m][1] for m in pk},
                       cents=cents, rms_cents=math.sqrt(sum(c * c for c in cents) / 2),
                       cents_a_mark=600 * math.log2(pk[8][0] / pk[6][0]))
            points.append(rec); rows.append(rec)
        # the trim with the least rms, refined by interpolating the mean error in trim
        mean = np.array([np.mean(r['cents']) for r in rows]); ts = np.array(TRIMS)
        k = int(np.argmin([r['rms_cents'] for r in rows]))
        zero = None
        for i in range(len(ts) - 1):
            if mean[i] * mean[i + 1] <= 0:
                zero = float(ts[i] - mean[i] * (ts[i + 1] - ts[i]) / (mean[i + 1] - mean[i]))
        best[f'{kind} {rcut}'] = dict(grid_best=rows[k], trim_for_zero_mean=zero,
                                      spread_cents=float(np.mean([r['cents'][1] - r['cents'][0] for r in rows])))
OUT.write_text(json.dumps(dict(targets=TARGET, points=points, best=best), indent=1) + '\n')
for k, b in best.items():
    g = b['grid_best']
    print(f"{k:12s} best grid trim {g['trim']:.2f}: rms {g['rms_cents']:5.0f} cents, {g['cents_a_mark']:5.0f} cents a mark;"
          f" zero-mean trim {b['trim_for_zero_mean']}; mark 8 minus mark 6 error {b['spread_cents']:+.0f} cents")
