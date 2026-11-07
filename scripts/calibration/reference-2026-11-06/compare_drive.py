#!/usr/bin/env python3
"""The calibrated filters driven by the takes' signal, against the reference's REV 1 takes.

    compare_drive.py RUNS_DIR FILTERS.json OUT.json

RUNS_DIR holds run_drive.sh's runs (NAME = hpXXpYY-lpXXpYY-dSCALE: marks and peaks times ten, the drive's
scale). Each run's `signal_output` (and `lp_out`, the filter alone) is resampled at 400 kHz over the last
0.2 s and its harmonics at the takes' f0 fitted as analyze_reference.py fits the takes'; the response is
over the open run (HP 0, LP 10, peaks 0) at the same drive. The settling check repeats the fit on the two
halves of the window. A run whose output is mostly not the note's harmonics is self-oscillating.
FILTERS.json is analyze_reference.py's filters.json (the takes' responses and the open take's f0).
"""
import json, math, re, sys
from pathlib import Path
import numpy as np

RUNS, FILT, OUT = Path(sys.argv[1]), json.loads(Path(sys.argv[2]).read_text()), Path(sys.argv[3])
F0 = FILT['open_takes']['REV 1']['f0_hz']
FS = 400000
STOP = 0.45                                            # run_drive.sh's transient length
K = np.arange(1, int(20000 / F0) + 1)


def load(path):
    d = np.loadtxt(path)
    d = d[np.concatenate([[True], np.diff(d[:, 0]) > 0])]
    if d[-1, 0] < STOP - 1e-6:
        raise ValueError(f'ends at {d[-1, 0]} s, before {STOP} s')
    t0, t1 = d[-1, 0] - 0.2, d[-1, 0]
    t = np.arange(t0, t1, 1 / FS)
    return {name: np.interp(t, d[:, 0], d[:, i]) for i, name in ((1, 'mixed'), (2, 'lp_out'), (3, 'signal_output'))}


def harmonics(x):
    t = np.arange(len(x)) / FS
    w = np.hanning(len(x)); x = x - x.mean()
    out = []
    for k in K:
        c, s = np.cos(2 * np.pi * k * F0 * t), np.sin(2 * np.pi * k * F0 * t)
        out.append(math.hypot(2 * np.dot(x * w, c) / w.sum(), 2 * np.dot(x * w, s) / w.sum()))
    return np.array(out)


def harmonic_fraction(x, a):
    """The share of the output's power in the note's harmonics (1 for a steady note; low when self-oscillating)."""
    x = x - x.mean()
    return float(np.sum(a ** 2) / 2 / np.mean(x ** 2))


db = lambda x: 20 * np.log10(np.maximum(x, 1e-30))
runs = {}
for p in sorted(RUNS.glob('hp*-lp*-d*.csv')):
    m = re.fullmatch(r'hp(\d\d)p(\d\d)-lp(\d\d)p(\d\d)-d([0-9.]+)', p.stem)
    if not m or 'ngspice-47 done' not in (p.with_suffix('.log')).read_text():
        continue
    try:
        x = load(p)
    except ValueError as e:                            # a short or broken file: say so and leave it out
        print('skipped', p.name, e); continue
    rec = dict(hp=int(m[1]) / 10, hp_peak=int(m[2]) / 10, lp=int(m[3]) / 10, lp_peak=int(m[4]) / 10, drive=float(m[5]))
    for node in ('lp_out', 'signal_output'):
        a = harmonics(x[node]); h = len(x[node]) // 2
        rec[node] = dict(amp=a, first=harmonics(x[node][:h]), second=harmonics(x[node][h:]),
                         harmonic_fraction=harmonic_fraction(x[node], a), peak_volts=float(np.abs(x[node]).max()))
    rec['drive_peak_to_peak'] = float(x['mixed'].max() - x['mixed'].min())
    runs[p.stem] = rec

ref = {}
for t in FILT['takes']:
    if t['filter_type'] == 'REV 1':
        ref[(t['kind'], t['mark'], t['peak'])] = t

out = []
for name, r in sorted(runs.items()):
    if r['hp_peak'] and r['lp_peak']:
        continue
    kind = 'hp' if (r['hp'] > 0 or r['hp_peak'] > 0) else 'lp'
    if kind == 'lp' and r['lp'] == 1.0 and r['lp_peak'] == 0:
        continue                                       # the open run itself
    op = f"hp00p00-lp10p00-d{name.rsplit('-d', 1)[1]}"
    if op not in runs:
        continue
    mark, peak = round(10 * (r['hp'] if kind == 'hp' else r['lp'])), round(10 * (r['hp_peak'] if kind == 'hp' else r['lp_peak']))
    rec = dict(run=name, kind=kind, mark=mark, peak=peak, drive=r['drive'], drive_peak_to_peak_volts=r['drive_peak_to_peak'])
    for node in ('signal_output', 'lp_out'):
        H = db(r[node]['amp'] / runs[op][node]['amp'])
        settle = float(np.max(np.abs(db(r[node]['first'] / runs[op][node]['first']) - db(r[node]['second'] / runs[op][node]['second']))[:20]))
        rec[node] = dict(response_db=[round(float(v), 3) for v in H], max_db=float(H.max()), max_at_hz=float(K[np.argmax(H)] * F0),
                         harmonic_fraction=r[node]['harmonic_fraction'], peak_volts=r[node]['peak_volts'], halves_differ_db=settle)
    take = ref.get((kind, mark, peak))
    if take and take['response_db']:                   # a take with no usable harmonic (the low-pass shut) has nothing to compare
        fr = np.array([f for f, _ in take['response_db']]); hh = np.array([h for _, h in take['response_db']])
        idx = np.rint(fr / F0).astype(int) - 1
        H = np.array(rec['signal_output']['response_db'])[idx]
        rec['reference'] = dict(stage=take['stage'], max_db=float(hh.max()), max_at_hz=float(fr[np.argmax(hh)]), harmonics=len(hh))
        rec['circuit_on_reference_harmonics'] = dict(max_db=float(H.max()), rms_difference_db=float(np.sqrt(np.mean((H - hh) ** 2))),
                                                     mean_difference_db=float(np.mean(H - hh)))
    out.append(rec)
OUT.write_text(json.dumps(dict(f0_hz=F0, runs=out), indent=1) + '\n')
print(len(out), 'settings')
