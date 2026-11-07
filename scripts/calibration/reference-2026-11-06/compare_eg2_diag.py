#!/usr/bin/env python3
"""The EG2 diagnostic (D82) in the circuit against the reference's takes, with analyze_reference.py's measures.

    compare_eg2_diag.py RUNS_DIR EG2.json OUT.json

RUNS_DIR holds run_eg2.sh's diag-A, diag-B and diag-C-HOLD runs (the EG2 clip's notes 2.95 s earlier);
EG2.json is analyze_reference.py's eg2.json. For every note: the level just before it starts, its peak, the
level at its end and the time above 90 % of the take's swing, each level as a fraction of the take's swing
from rest (the ES-6 is not calibrated in volts), and the delay from each note's end to the first fall of 2 %.
"""
import json, sys
from pathlib import Path
import numpy as np

RUNS, REF, OUT = Path(sys.argv[1]), json.loads(Path(sys.argv[2]).read_text()), Path(sys.argv[3])
NOTES = [(6, 10), (401 / 25, 4), (511 / 25, 4), (711 / 25, 6), (40, 1 / 5), (1006 / 25, 1 / 5), (46, 4)]
SHIFT = 2.95


def measure(t, x, shift):
    # rest: before the first note, as the takes' first 2.5 s
    fs = 1 / np.median(np.diff(t)); rest = float(np.median(x[t < 3 - shift - 0.01])); top = float(x.max())
    at = lambda s: int(np.searchsorted(t, s))
    rel = lambda v: (v - rest) / (top - rest)
    out = []
    for pos, dur in NOTES:
        on, off = pos / 2 - shift, (pos + dur) / 2 - shift
        i0, i1 = at(on), at(off); w = max(int(0.001 * fs), 1)
        seg = x[i1:at(off + 3)]; lvl = x[i1 - w:i1].mean()
        fall = np.flatnonzero(seg < lvl - 0.02 * (top - rest))
        out.append(dict(on_s=on + shift, level_at_on=rel(x[i0 - w:i0].mean()), peak=rel(x[i0:at(off + 0.5)].max()),
                        level_at_off=rel(lvl), ms_above_90pct=float(1000 * np.sum(x[i0:at(off + 1.0)] > rest + 0.9 * (top - rest)) / fs),
                        fall_delay_ms=float(1000 * (t[i1 + fall[0]] - t[i1])) if len(fall) else None))
    return out


res = dict(reference={}, circuit={})
for r in REF:
    t = np.arange(0, 60, 1 / 48000)  # only the notes' levels are re-expressed; times come from the take's own record
    rest, top = r['rest_fs'], r['peak_fs']; rel = lambda v: (v - rest) / (top - rest)
    res['reference'].setdefault(r['stage'], []).append(dict(take=r['take'], notes=[dict(level_at_on=rel(n['level_at_on_fs']), peak=rel(n['peak_fs']),
                    level_at_off=rel(n['level_at_off_fs']), ms_above_90pct=n['ms_above_90pct']) for n in r['notes']]))
for p in sorted(RUNS.glob('diag-*.csv')):
    if 'ngspice-47 done' not in p.with_suffix('.log').read_text(): continue
    d = np.loadtxt(p); d = d[np.concatenate([[True], np.diff(d[:, 0]) > 0])]
    tt = np.arange(0, d[-1, 0], 1e-4); x = np.interp(tt, d[:, 0], d[:, 1])
    res['circuit'][p.stem] = measure(tt, x, SHIFT)
OUT.write_text(json.dumps(res, indent=1) + '\n')
f = lambda v: '   -' if v is None else f'{v:5.2f}'
for st, takes in res['reference'].items():
    for tk in takes:
        print(f'{st:15s}', 'on', ' '.join(f(n['level_at_on']) for n in tk['notes']), '| peak', ' '.join(f(n['peak']) for n in tk['notes']), '| >90% ms', ' '.join(f'{n["ms_above_90pct"]:5.0f}' for n in tk['notes']))
for st, notes in res['circuit'].items():
    print(f'{st:15s}', 'on', ' '.join(f(n['level_at_on']) for n in notes), '| peak', ' '.join(f(n['peak']) for n in notes), '| >90% ms', ' '.join(f'{n["ms_above_90pct"]:5.0f}' for n in notes))
