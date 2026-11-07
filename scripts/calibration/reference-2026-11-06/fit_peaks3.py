"""As fit_peaks2.py, on the 400-points-a-decade sweeps, with the trim found continuously: at each resistor
value the circuit's peak (refined by a parabola) at each mark is interpolated over the trim's fine grid."""
import json, re, numpy as np
from pathlib import Path
from scipy.optimize import minimize_scalar
exec(open('fit_peaks.py').read().split('out = {}')[0].replace("SP = Path('spice')", "SP = Path('spice3')"))
Rs = sorted({re.match(r'lpR([^-]+)-', p.stem).group(1) for p in SP.glob('lpR*-open.csv')}, key=float)
Ts = sorted({re.match(r'lpR[^-]+-T([^-]+)-', p.stem).group(1) for p in SP.glob('lpR*-open.csv')}, key=float)
def cpk(kind, R, t, m):
    fo, ho = resp(f'{kind}R{R}-T{t}-open'); f, h = resp(f'{kind}R{R}-T{t}-pk7-m{m}'); rel = 20 * np.log10(h / ho)
    i = int(np.argmax(rel)); x = np.log(f[i - 1:i + 2]); a, b, c = np.polyfit(x, rel[i - 1:i + 2], 2)
    return float(np.exp(-b / (2 * a)))
out = {}
for kind in ('lp', 'hp'):
    marks = [m for m in range(4, 10) if ref_peak(ref[(kind, 7, m)])]
    rp = {m: ref_peak(ref[(kind, 7, m)]) for m in marks}
    out[kind] = {}
    print(f'== {kind}: reference', {m: round(v) for m, v in rp.items()})
    for R in Rs:
        tv = np.array([float(t) for t in Ts])
        lf = {m: np.array([np.log2(cpk(kind, R, t, m)) for t in Ts]) for m in marks}
        def rms(t): return float(np.sqrt(np.mean([(1200 * (np.interp(t, tv, lf[m]) - np.log2(rp[m]))) ** 2 for m in marks])))
        s = minimize_scalar(rms, bounds=(tv[0], tv[-1]), method='bounded')
        per = {m: round(1200 * (float(np.interp(s.x, tv, lf[m])) - np.log2(rp[m]))) for m in marks}
        cpm = 1200 * np.polyfit(marks, [np.interp(s.x, tv, lf[m]) for m in marks], 1)[0]
        print(f'  R {float(R)/1e3:.0f}k: trim {s.x:.4f}, rms {s.fun:4.0f} cents, circuit minus reference {per}; circuit {cpm:.0f} cents a mark')
        out[kind][R] = dict(trim=float(s.x), rms_cents=float(s.fun), cents=per, circuit_cents_per_mark=float(cpm))
    print(f'  reference: {1200*np.polyfit(marks,[np.log2(rp[m]) for m in marks],1)[0]:.0f} cents a mark')
json.dump(out, open('out/trim_resistor_fit_fine.json', 'w'), indent=1)
