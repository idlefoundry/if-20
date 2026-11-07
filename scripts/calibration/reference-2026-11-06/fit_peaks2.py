"""The cutoff trim and the knob's summing resistor (R129 low-pass, R91 high-pass) fitted together to the
reference's PEAK 7 resonant frequencies at marks 4 to 9 (as fit_peaks.py places them)."""
import json, re, numpy as np
from pathlib import Path
exec(open('fit_peaks.py').read().split('out = {}')[0].replace("SP = Path('spice')", "SP = Path('spice2')"))
grid = sorted({(m.group(1), m.group(2)) for p in SP.glob('*-open.csv') for m in [re.match(r'lpR([^-]+)-T([^-]+)-open', p.stem)] if m}, key=lambda x: (float(x[0]), float(x[1])))
def cpk(kind, R, t, m):
    fo, ho = resp(f'{kind}R{R}-T{t}-open'); f, h = resp(f'{kind}R{R}-T{t}-pk7-m{m}'); rel = 20 * np.log10(h / ho)
    sel = (f > 100) & (f < 25000); i = np.argmax(rel[sel]); return float(f[sel][i])
out = {}
for kind in ('lp', 'hp'):
    marks = [m for m in range(4, 10) if ref_peak(ref[(kind, 7, m)])]
    rp = {m: ref_peak(ref[(kind, 7, m)]) for m in marks}
    table = []
    for R, t in grid:
        c = [1200 * np.log2(cpk(kind, R, t, m) / rp[m]) for m in marks]
        table.append((float(np.sqrt(np.mean(np.square(c)))), R, t, c))
    table.sort()
    print(f'== {kind} marks {marks}: reference', {m: round(v) for m, v in rp.items()})
    for rms, R, t, c in table[:3]:
        print(f'  R {float(R)/1e3:.0f}k trim {t}: rms {rms:.0f} cents', {m: round(x) for m, x in zip(marks, c)})
    for R in sorted({g[0] for g in grid}, key=float):
        b = min((x for x in table if x[1] == R))
        print(f'  at R {float(R)/1e3:.0f}k the best trim is {b[2]}: rms {b[0]:.0f} cents')
    rms, R, t, c = table[0]
    out[kind] = dict(resistor_ohms=float(R), trim=float(t), rms_cents=rms, cents=dict(zip(marks, c)), reference_peak_hz=rp)
json.dump(out, open('out/trim_resistor_fit.json', 'w'), indent=1)
