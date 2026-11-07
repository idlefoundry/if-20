"""Fit each filter's cutoff trim (VR7, VR8) to the hardware reference's REV 1 responses at PEAK 0, then
check it on the PEAK 7 takes' resonant peaks. The circuit's response is relative to its open setting at the
same trim, as the reference's is to its open take."""
import json, sys, numpy as np
from pathlib import Path
F = json.load(open('out/filters.json')); SP = Path('spice')
T = [f'{t:.3f}'.rstrip('0').rstrip('.') if False else None for t in []]
trims = sorted({p.name.split('-')[0][3:] for p in SP.glob('lpT*-open.csv')}, key=float)
def resp(name, col=1):
    d = np.loadtxt(SP / f'{name}.csv'); return d[:, 0], d[:, col]
ref = {(r['kind'], r['peak'], r['mark']): r for r in F['takes'] if r['filter_type'] == 'REV 1'}
FIT = {'lp': [3, 4, 5, 6, 7, 8, 9], 'hp': [5, 6, 7, 8, 9]}
def err(kind, t, pk, marks):
    fo, ho = resp(f'{kind}T{t}-open'); out = []
    for m in marks:
        r = ref[(kind, pk, m)]
        if len(r['response_db']) < 3: continue
        f, h = resp(f'{kind}T{t}-pk{pk}-m{m}'); rel = 20 * np.log10(h / ho)
        mf = np.array([x[0] for x in r['response_db']]); mh = np.array([x[1] for x in r['response_db']])
        out.append(mh - np.interp(np.log(mf), np.log(f), rel))
    return np.concatenate(out)
def peakf(kind, t, m):
    fo, ho = resp(f'{kind}T{t}-open'); f, h = resp(f'{kind}T{t}-pk7-m{m}'); rel = 20 * np.log10(h / ho)
    sel = (f > 150) & (f < 20000); i = np.argmax(rel[sel]); return f[sel][i], rel[sel][i]
res = {}
for kind in ('lp', 'hp'):
    print(f'== {kind}: rms dB over PEAK 0 marks {FIT[kind]} by trim')
    best = None
    for t in trims:
        e = err(kind, t, 0, FIT[kind]); rms = float(np.sqrt(np.mean(e ** 2)))
        print(f'  trim {float(t):.3f}: rms {rms:5.2f} dB, mean {e.mean():+5.2f}')
        if best is None or rms < best[1]: best = (t, rms)
    factory = 0.38037253712937785 if kind == 'lp' else 0.37928061707257466
    res[kind] = dict(trim=float(best[0]), rms_db=best[1], factory=factory)
    print(f'  best {best[0]} ({best[1]:.2f} dB); factory {factory:.4f}')
    print('  PEAK 7 resonant peak, reference against circuit at the best trim (Hz):')
    for m in range(2, 11):
        r = ref[(kind, 7, m)]; mh = r['response_db']
        if not mh: continue
        i = int(np.argmax([x[1] for x in mh])); rf, rh = mh[i]
        cf, ch = peakf(kind, best[0], m)
        print(f'    mark {m:2d}: reference {rf:7.0f} Hz {rh:+5.1f} dB | circuit {cf:7.0f} Hz {ch:+5.1f} dB')
json.dump(res, open('out/trim_fit.json', 'w'), indent=1)
