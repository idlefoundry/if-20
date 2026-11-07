#!/usr/bin/env python3
"""The FILTER TYPE REV 2 takes against REV 1's at the same marks, from the takes alone (no circuit drawn yet).

    compare_rev2.py FILTERS.json OUT.json

For each filter, peak and even mark: the resonant peak's frequency (PEAK 7: the highest harmonic's response,
refined by a parabola through it and its neighbours in dB against log frequency) and its height over the open
take; a peak on the first or last usable harmonic is marked *. Cents a mark use the peaks 6 dB high or more,
below 12 kHz and not marked. (PEAK 0's corners
are not taken: on harmonics 260 Hz apart, with the high-pass's top-end loss and the misset takes, a -10 dB
crossing is not a reliable corner.)
"""
import json, math, sys
from pathlib import Path
import numpy as np

F = json.loads(Path(sys.argv[1]).read_text())
take = {(t['filter_type'], t['kind'], t['mark'], t['peak']): t for t in F['takes']}


def peak(t):
    if not t or len(t['response_db']) < 3: return None
    f = np.array([a for a, _ in t['response_db']]); h = np.array([b for _, b in t['response_db']])
    i = int(np.argmax(h))
    if 0 < i < len(h) - 1:
        x = np.log(f[i - 1:i + 2]); y = h[i - 1:i + 2]; a, b, c = np.polyfit(x, y, 2)
        fx = math.exp(-b / (2 * a)) if a < 0 else f[i]
    else:
        fx = f[i]
    return dict(hz=float(fx), height_db=float(h[i]), at_harmonic_hz=float(f[i]), edge=bool(i in (0, len(h) - 1)))


out = []
for kind in ('lp', 'hp'):
    for m in range(0, 11, 2):
        rec = dict(kind=kind, mark=m)
        for rev in ('REV 1', 'REV 2'):
            rec[rev] = dict(peak7=peak(take.get((rev, kind, m, 7))))
        out.append(rec)
slopes = []
for kind in ('lp', 'hp'):
    for rev in ('REV 1', 'REV 2'):
        pts = [(r['mark'], r[rev]['peak7']['hz']) for r in out if r['kind'] == kind and r[rev]['peak7'] and not r[rev]['peak7']['edge']
               and r[rev]['peak7']['height_db'] >= 6 and r[rev]['peak7']['hz'] < 12000]
        if len(pts) >= 2:
            m, hz = np.array(pts).T
            slopes.append(dict(kind=kind, rev=rev, marks=[int(x) for x in m], cents_a_mark=float(np.polyfit(m, 1200 * np.log2(hz), 1)[0])))
Path(sys.argv[2]).write_text(json.dumps(dict(marks=out, cents_a_mark=slopes), indent=1) + '\n')
f = lambda v, n=0: '-' if v is None else f'{v:.{n}f}'
print('kind mark | PEAK 7 peak Hz and height dB: REV 1 | REV 2 | REV 2 over REV 1, cents')
for r in slopes:
    print(r['kind'], r['rev'], 'marks', r['marks'], f"{r['cents_a_mark']:.0f} cents a mark")
for r in out:
    a, b = r['REV 1']['peak7'], r['REV 2']['peak7']
    c = 1200 * math.log2(b['hz'] / a['hz']) if a and b and not a['edge'] and not b['edge'] else None
    g = lambda x: '-' if not x else f"{x['hz']:.0f} {x['height_db']:.1f}{'*' if x['edge'] else ''}"
    print(f"{r['kind']} {r['mark']:2d} | {g(a)} | {g(b)} | {f(c)}")
