"""Every REV 1 take against the drawn circuit at its factory trims and at the fitted adaptation, both
relative to their open setting; rms dB over the reference's usable harmonics, and the resonant peaks."""
import json, numpy as np
from pathlib import Path
F = json.load(open('out/filters.json')); SP = Path('spice4')
def resp(n):
    d = np.loadtxt(SP / f'{n}.csv'); return d[:, 0], d[:, 1]
def rel(c, n):
    fo, ho = resp(f'{c}-open'); f, h = resp(f'{c}-{n}'); return f, 20 * np.log10(h / ho)
def ref_peak(r):
    f = np.array([x[0] for x in r['response_db']]); h = np.array([x[1] for x in r['response_db']])
    if len(h) < 3: return None
    i = int(np.argmax(h))
    if i == 0 or i == len(h) - 1 or f[i] > 14000: return None
    a, b, c = np.polyfit(np.log(f[i - 1:i + 2]), h[i - 1:i + 2], 2)
    return float(np.exp(-b / (2 * a))) if a < 0 else None
rows = []
for r in F['takes']:
    if r['filter_type'] != 'REV 1' or len(r['response_db']) < 3: continue
    n = f"{r['kind']}-pk{r['peak']}-m{r['mark']}"
    mf = np.array([x[0] for x in r['response_db']]); mh = np.array([x[1] for x in r['response_db']])
    row = dict(kind=r['kind'], peak=r['peak'], mark=r['mark'], harmonics=len(mf))
    for c in ('factory', 'fitted'):
        f, h = rel(c, n); d = mh - np.interp(np.log(mf), np.log(f), h)
        row[f'{c}_rms_db'] = float(np.sqrt(np.mean(d ** 2))); row[f'{c}_mean_db'] = float(d.mean())
        if r['peak']:
            sel = (f > 100) & (f < 25000); i = np.argmax(h[sel]); row[f'{c}_peak_hz'] = float(f[sel][i]); row[f'{c}_peak_db'] = float(h[sel][i])
    if r['peak']:
        row['reference_peak_hz'] = ref_peak(r); row['reference_peak_db'] = float(mh.max())
    rows.append(row)
json.dump(rows, open('out/filters_factory_vs_fitted.json', 'w'), indent=1)
print('kind pk mark  n | factory rms/mean | fitted rms/mean | peak Hz: reference factory fitted | peak dB: reference factory fitted')
for x in rows:
    s = f"{x['kind']}  {x['peak']}  {x['mark']:3d} {x['harmonics']:2d} |   {x['factory_rms_db']:5.1f} {x['factory_mean_db']:+5.1f}   |  {x['fitted_rms_db']:5.1f} {x['fitted_mean_db']:+5.1f}  |"
    if x['peak']:
        rp = x['reference_peak_hz']; s += f" {rp or 0:6.0f} {x['factory_peak_hz']:6.0f} {x['fitted_peak_hz']:6.0f} | {x['reference_peak_db']:+5.1f} {x['factory_peak_db']:+5.1f} {x['fitted_peak_db']:+5.1f}"
    print(s)
for c in ('factory', 'fitted'):
    for pk in (0, 7):
        v = [x[f'{c}_rms_db'] for x in rows if x['peak'] == pk and 3 <= x['mark'] <= 9]
        print(f'{c} PEAK {pk}, marks 3 to 9: median rms {np.median(v):.1f} dB')
