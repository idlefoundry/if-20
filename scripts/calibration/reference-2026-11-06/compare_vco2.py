#!/usr/bin/env python3
"""VCO 2's waveforms in the circuit against the reference's takes, harmonics 1 to 12 relative to the fundamental.

    compare_vco2.py RUNS_DIR OSCILLATORS.json OUT.json

RUNS_DIR holds `vco2_wave saw|square|pulse` runs (saw.csv, square.csv, pulse.csv: time, vco2_saw,
vco2_comparator, mixed), each the last 10 ms of a 0.6 s transient. The mixer's output is resampled at
2 MHz over whole periods (from the saw's resets) and its harmonics taken by a DFT; the reference's are
oscillators.json's at MIDI 48 (the report's choice for VCO 1). Also the duty cycle of the comparator's
output, and the same shape measures for the reference's notes 36 to 72.
"""
import json, sys
from pathlib import Path
import numpy as np

RUNS, OSC, OUT = Path(sys.argv[1]), json.loads(Path(sys.argv[2]).read_text()), Path(sys.argv[3])
N = 12
out = {}
for w in ('saw', 'square', 'pulse'):
    d = np.loadtxt(RUNS / f'{w}.csv'); d = d[np.concatenate([[True], np.diff(d[:, 0]) > 0])]
    t, saw, comp, mix = d[:, 0], d[:, 1], d[:, 2], d[:, 3]
    s = np.gradient(saw, t); fast = np.abs(s) > 0.3 * np.abs(s).max()
    starts = t[np.flatnonzero(fast[1:] & ~fast[:-1]) + 1]
    T = np.median(np.diff(starts)); a, b = starts[0], starts[0] + T * int((starts[-1] - starts[0]) / T)
    n = int(round((b - a) * 2e6)); u = a + np.arange(n) / 2e6
    x = np.interp(u, t, mix); per = int(round((b - a) / T))
    X = np.abs(np.fft.rfft(x - x.mean())) / n * 2
    amps = X[per * np.arange(1, N + 1)]
    c = np.interp(u, t, comp); duty = float(np.mean(c > 0.5 * (c.max() + c.min())))
    ref = next(o for o in OSC if o['stage'] == f'OSC-VCO2-{w}')
    notes = {n_['key']: n_['harmonics_db_re_fundamental'][:N] for n_ in ref['notes']}
    out[w] = dict(circuit_hz=float(1 / T), circuit_db_re_fundamental=[float(v) for v in 20 * np.log10(amps / amps[0])],
                  circuit_comparator_high_fraction=duty, circuit_mixed_peak_to_peak_volts=float(x.max() - x.min()),
                  reference_db_re_fundamental={str(k): v for k, v in notes.items()})
    print(w, f'{1 / T:.1f} Hz, comparator high {duty:.3f}')
    print('  circuit  ', ' '.join(f'{v:6.1f}' for v in out[w]['circuit_db_re_fundamental'][1:9]))
    for k in (36, 48, 60, 72):
        print(f'  ref {k:3d}  ', ' '.join(f'{v:6.1f}' for v in notes[k][1:9]))
OUT.write_text(json.dumps(out, indent=1) + '\n')
