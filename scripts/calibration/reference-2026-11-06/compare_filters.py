"""The hardware reference's filter responses (filters.json) against the drawn circuit's small-signal
responses (filter_ac, ngspice 47), both relative to their own open setting (HP 0, LP 10, peaks 0)."""
import json, sys, numpy as np
from pathlib import Path
F = json.load(open(sys.argv[1])); SP = Path(sys.argv[2])
def spice(name):
    d = np.loadtxt(SP / f'{name}.csv'); return d[:, 0], d[:, 1]
fo, ho = spice('hp-pk0-m0')
def rel(name):
    f, h = spice(name); return f, 20 * np.log10(h / ho)
def crossing(f, h, level, kind):
    """LP: the lowest frequency where the response falls through `level`; HP: the highest where it rises through it."""
    f, h = np.asarray(f), np.asarray(h)
    if kind == 'lp':
        idx = np.flatnonzero((h[:-1] > level) & (h[1:] <= level))
        if not len(idx): return None
        i = idx[0]
    else:
        idx = np.flatnonzero((h[:-1] < level) & (h[1:] >= level))
        if not len(idx): return None
        i = idx[-1]
    t = (level - h[i]) / (h[i + 1] - h[i]); return float(np.exp(np.log(f[i]) + t * (np.log(f[i + 1]) - np.log(f[i]))))
def peak(f, h, lo=200, hi=20000):
    f, h = np.asarray(f), np.asarray(h); m = (f >= lo) & (f <= hi)
    if not m.any(): return None, None
    i = np.argmax(h[m]); return float(f[m][i]), float(h[m][i])
rows = []
for r in F['takes']:
    if r['filter_type'] != 'REV 1': continue
    kind, pk, m = r['kind'], r['peak'], r['mark']
    mf = [x[0] for x in r['response_db']]; mh = [x[1] for x in r['response_db']]
    sf, sh = rel(f'{kind}-pk{pk}-m{m}')
    band = (sf >= 250) & (sf <= 20000)
    row = dict(kind=kind, peak=pk, mark=m)
    for lv in (-3, -10, -20):
        row[f'ref_{-lv}db_hz'] = crossing(mf, mh, lv, kind) if len(mf) > 1 else None
        row[f'circuit_{-lv}db_hz'] = crossing(sf[band], sh[band], lv, kind)
    if pk:
        row['ref_peak_hz'], row['ref_peak_db'] = peak(mf, mh) if mf else (None, None)
        row['circuit_peak_hz'], row['circuit_peak_db'] = peak(sf, sh)
    # the circuit's response at the reference's harmonics, and the difference
    if mf:
        ch = np.interp(np.log(mf), np.log(sf), sh)
        row['difference_rms_db'] = float(np.sqrt(np.mean((np.array(mh) - ch) ** 2)))
    rows.append(row)
json.dump(rows, open(sys.argv[3], 'w'), indent=1)
fmt = lambda v: '     -' if v is None else f'{v:6.0f}'
print('kind pk mark |  ref -3  cir -3 | ref -10 cir -10 | ref -20 cir -20 | peak ref Hz/dB   circuit Hz/dB | rms diff')
for r in rows:
    pkp = f"{fmt(r.get('ref_peak_hz'))}/{r.get('ref_peak_db') or 0:+5.1f} {fmt(r.get('circuit_peak_hz'))}/{r.get('circuit_peak_db') or 0:+5.1f}" if r['peak'] else ' ' * 27
    print(f"{r['kind']}  {r['peak']}  {r['mark']:3d} | {fmt(r['ref_3db_hz'])} {fmt(r['circuit_3db_hz'])} | {fmt(r['ref_10db_hz'])} {fmt(r['circuit_10db_hz'])} | {fmt(r['ref_20db_hz'])} {fmt(r['circuit_20db_hz'])} | {pkp} | {r.get('difference_rms_db', 0):5.1f}")
