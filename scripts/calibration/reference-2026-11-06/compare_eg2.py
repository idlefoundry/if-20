#!/usr/bin/env python3
"""EG2 (and EG1 at mark 0) in the circuit against the reference's envelope takes, measured with one code.

    compare_eg2.py SESSION_DIR EG2_RUNS EG1_RUN.csv OUT.json

SESSION_DIR is the capture project; EG2_RUNS holds run_eg2.sh's runs (env-fast, env-attack-F, env-decay-F:
the ENV clip's three notes, 2.95 s earlier); EG1_RUN.csv is `eg1_times 0 0` (a 4 s note from 50 ms).
Every envelope, the reference's and the circuit's, goes through `edges` (analyze_reference.py's, unchanged:
10 to 90 % attack, decay to 63 % of the way to the level before release, release to 63 % from the gate's
end) and `shape` (the release's delay from the gate's end to 2 % down, then its time constant fitted
between 95 % and 5 %; the attack's slope over its first and middle tenths, 1 for a straight ramp).
"""
import json, re, sys
from pathlib import Path
import numpy as np

S, RUNS, EG1RUN, OUT = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3]), Path(sys.argv[4])
FS = 48000
META = json.loads((S / 'capture-setup.json').read_text()); TR = {i['name']: i['track'] for i in META['inputs']}
ENV_NOTES = [(3.0, 8.0), (15.0, 17.0), (22.0, 30.0)]
SHIFT = 2.95


def edges(gate_on, gate_off, x, rest, fs):
    """analyze_reference.py's edges, with the sample rate as an argument."""
    out = {}
    seg = x[int(gate_on * fs):int(gate_off * fs)]
    pk = int(np.argmax(seg)); vpk = seg[pk]
    lo, hi = rest + 0.1 * (vpk - rest), rest + 0.9 * (vpk - rest)
    i10 = np.argmax(seg >= lo); i90 = np.argmax(seg >= hi)
    out['attack_10_90_ms'] = 1000 * (i90 - i10) / fs
    out['peak'] = float(vpk); out['peak_at_ms'] = 1000 * pk / fs
    sus = float(np.median(seg[-int(0.2 * fs):])); out['before_release'] = sus
    if vpk - sus > 0.02 * (vpk - rest):
        tgt = vpk - 0.632 * (vpk - sus); after = seg[pk:]
        out['decay_63_ms'] = 1000 * int(np.argmax(after <= tgt)) / fs
    tail = x[int(gate_off * fs):]
    tgt = rest + 0.368 * (sus - rest)
    j = np.argmax(tail <= tgt) if sus > rest + 0.01 * abs(sus) else 0
    out['release_63_ms'] = 1000 * int(j) / fs if (tail <= tgt).any() else None
    out['peak_over_before_release'] = float((vpk - rest) / (sus - rest)) if sus != rest else None
    return out


def shape(gate_on, gate_off, x, rest, fs):
    seg = x[int(gate_on * fs):int(gate_off * fs)]; top = float(np.median(seg[-int(0.2 * fs):]))
    y = (seg - rest) / (top - rest); i0 = int(np.argmax(y > 0.02)); i90 = int(np.argmax(y > 0.9))
    n = max(i90 - i0, 10); d = np.diff(y[i0:i90 + 1])
    first, middle = d[:max(n // 10, 1)].mean(), d[int(0.45 * n):int(0.55 * n) + 1].mean()
    tail = x[int(gate_off * fs):]; z = (tail - rest) / (top - rest)
    j0 = int(np.argmax(z < 0.98)); zz = z[j0:]; good = np.flatnonzero((zz < 0.95) & (zz > 0.05))
    good = good[good < (np.argmax(zz < 0.05) if (zz < 0.05).any() else len(zz))]
    tau = None
    if len(good) > 5:
        tt = good / fs; p = np.polyfit(tt, np.log(zz[good]), 1); tau = -1000 / p[0]
    return dict(attack_onset_ms=1000 * i0 / fs, attack_first_over_middle_slope=float(first / middle) if middle > 0 else None,
                release_delay_ms=1000 * j0 / fs, release_time_constant_ms=tau)


def wav(r, name):
    w = next(w for w in r['waves'] if w['track'] == TR[name]); d = (S / 'media' / (w['sha256'] + '.wav')).read_bytes()
    i = d.find(b'data'); return np.frombuffer(d[i + 8:], '<f4').astype(float)


def last_take(stage):
    found = None
    for p in sorted((S / 'capture-receipts').glob('*.json')):
        r = json.loads(p.read_text())
        if r.get('stage') == stage and r.get('complete'): found = (p.name, r)
    return found


def circuit(path, col, notes, fs=None):
    d = np.loadtxt(path); d = d[np.concatenate([[True], np.diff(d[:, 0]) > 0])]
    fs = fs or 20000; t = np.arange(0, d[-1, 0], 1 / fs)
    return np.interp(t, d[:, 0], d[:, col]), fs


out = dict(reference={}, circuit={})
for st in ('ENV-fast', 'ENV-attack5', 'ENV-decay5'):
    name, r = last_take(st)
    rec = dict(take=name, panel={k: v for k, v in r['panel'].items() if k.startswith('eg')})
    for lab, tr in (('eg1', 'ADAT A 1'), ('eg2', 'ADAT A 2')):
        x = wav(r, tr); rest = float(np.median(x[:int(2.5 * FS)]))
        rec[lab] = [dict(edges(a, b, x, rest, FS), **shape(a, b, x, rest, FS)) for a, b in ENV_NOTES]
    out['reference'][st] = rec

for p in sorted(RUNS.glob('env-*.csv')):
    if 'ngspice-47 done' not in p.with_suffix('.log').read_text(): continue
    x, fs = circuit(p, 1, None); rest = float(np.median(x[:int(0.04 * fs)]))
    out['circuit'][p.stem] = [dict(edges(a - SHIFT, b - SHIFT, x, rest, fs), **shape(a - SHIFT, b - SHIFT, x, rest, fs)) for a, b in ENV_NOTES]

# EG1 at mark 0: the buffer swings down from rest; turned over so that the same code reads it
x, fs = circuit(EG1RUN, 2, None, 200000); x = -x; rest = float(np.median(x[:int(0.04 * fs)]))
out['circuit']['eg1-0'] = [dict(edges(0.05, 4.05, x, rest, fs), **shape(0.05, 4.05, x, rest, fs))]

OUT.write_text(json.dumps(out, indent=1) + '\n')
fmt = lambda v: '-' if v is None else (f'{v:8.2f}' if isinstance(v, float) else str(v))
keys = ('attack_10_90_ms', 'decay_63_ms', 'release_63_ms', 'release_delay_ms', 'release_time_constant_ms', 'attack_first_over_middle_slope', 'peak_over_before_release')
print('name'.ljust(28), ' '.join(k[:14].rjust(14) for k in keys))
for st, rec in out['reference'].items():
    for lab in ('eg1', 'eg2'):
        for i, n in enumerate(rec[lab]): print(f'{st} {lab} {i}'.ljust(28), ' '.join(fmt(n.get(k)).rjust(14) for k in keys))
for st, rec in out['circuit'].items():
    for i, n in enumerate(rec): print(f'{st} {i}'.ljust(28), ' '.join(fmt(n.get(k)).rjust(14) for k in keys))
