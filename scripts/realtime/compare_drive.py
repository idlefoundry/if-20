#!/usr/bin/env python3
"""The engine's filter drive (crates/ms20/examples/filters_drive.rs) against ngspice's (ms20-lab's
filter_drive through run_drive.sh): each column's harmonics 1 to 20 of the drive's f0, over the last
0.2 s resampled at 400 kHz with a Hann window, as dB differences; and the rms of the difference.

    compare_drive.py ENGINE.csv NGSPICE.csv PERIOD.txt
"""
import sys, math, numpy as np
FS = 400000
def load(p):
    d = np.loadtxt(p); d = d[np.concatenate([[True], np.diff(d[:, 0]) > 0])]
    t1 = d[-1, 0]; t0 = t1 - 0.2 + 1e-4
    t = np.arange(t0, t1 - 1e-4, 1 / FS)
    return {n: np.interp(t, d[:, 0], d[:, i]) for i, n in ((1, 'mixed'), (2, 'lp_out'), (3, 'signal_output'))}
period = np.loadtxt(sys.argv[3])[-1, 0]; F0 = 1 / period
K = np.arange(1, 21)
def harm(x):
    t = np.arange(len(x)) / FS; w = np.hanning(len(x)); x = x - x.mean()
    return np.array([math.hypot(2*np.dot(x*w, np.cos(2*np.pi*k*F0*t))/w.sum(), 2*np.dot(x*w, np.sin(2*np.pi*k*F0*t))/w.sum()) for k in K])
a, b = load(sys.argv[1]), load(sys.argv[2])
for n in ('mixed', 'lp_out', 'signal_output'):
    ha, hb = harm(a[n]), harm(b[n])
    db = 20*np.log10(ha/hb)
    print(f"{n}: h1 engine {ha[0]:.6f} ngspice {hb[0]:.6f}; harmonics 1-20 dB difference: max |{np.max(np.abs(db)):.3f}| ; " + " ".join(f"{x:+.3f}" for x in db[:10]))
    print(f"   rms of difference {np.sqrt(np.mean((a[n]-b[n])**2)):.3e} V, signal rms {np.sqrt(np.mean(b[n]**2)):.3e} V; mean engine {a[n].mean():.6f} ngspice {b[n].mean():.6f}")
