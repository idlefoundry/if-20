"""Fit the cutoff trims to the PEAK 7 takes' resonant frequencies: the reference's peak interpolated
between its harmonics (a parabola in dB over log frequency through the highest harmonic and its two
neighbours), the circuit's from its sweep. Marks whose peak lies below the second harmonic or above
14 kHz are left out (the peak cannot be placed between harmonics there)."""
import json, numpy as np
from pathlib import Path
F = json.load(open('out/filters.json')); SP = Path('spice')
trims = sorted({p.name.split('-')[0][3:] for p in SP.glob('lpT*-open.csv')}, key=float)
ref = {(r['kind'], r['peak'], r['mark']): r for r in F['takes'] if r['filter_type'] == 'REV 1'}
def resp(name):
    d = np.loadtxt(SP / f'{name}.csv'); return d[:, 0], d[:, 1]
def ref_peak(r):
    f = np.array([x[0] for x in r['response_db']]); h = np.array([x[1] for x in r['response_db']])
    i = int(np.argmax(h))
    if i == 0 or i == len(h) - 1 or f[i] > 14000: return None
    x = np.log(f[i - 1:i + 2]); y = h[i - 1:i + 2]; a, b, c = np.polyfit(x, y, 2)
    return float(np.exp(-b / (2 * a))) if a < 0 else float(f[i])
def circ_peak(kind, t, m):
    fo, ho = resp(f'{kind}T{t}-open'); f, h = resp(f'{kind}T{t}-pk7-m{m}'); rel = 20 * np.log10(h / ho)
    sel = (f > 100) & (f < 25000); i = np.argmax(rel[sel]); return float(f[sel][i])
out = {}
for kind in ('lp', 'hp'):
    marks = [m for m in range(2, 11) if ref_peak(ref[(kind, 7, m)])]
    rp = {m: ref_peak(ref[(kind, 7, m)]) for m in marks}
    print(f'== {kind}: reference peaks', {m: round(v) for m, v in rp.items()})
    best = None
    for t in trims:
        cents = [1200 * np.log2(circ_peak(kind, t, m) / rp[m]) for m in marks]
        rms = float(np.sqrt(np.mean(np.square(cents))))
        if best is None or rms < best[1]: best = (t, rms, cents)
    t, rms, cents = best
    print(f'  best trim {t}: rms {rms:.0f} cents; per mark (circuit minus reference):', {m: round(c) for m, c in zip(marks, cents)})
    out[kind] = dict(trim=float(t), rms_cents=rms, marks=marks, reference_peak_hz=rp,
                     circuit_peak_hz={m: circ_peak(kind, t, m) for m in marks}, cents=dict(zip(marks, cents)))
json.dump(out, open('out/trim_fit_peaks.json', 'w'), indent=1)
