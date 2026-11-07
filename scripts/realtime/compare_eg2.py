#!/usr/bin/env python3
"""The engine's EG2 (crates/ms20/examples/eg2_notes.rs) against ngspice's (ms20-lab's eg2_times
through run_eg2.sh): ngspice's columns interpolated at the engine's samples, the largest and rms
differences, and the largest in each part of the diagnostic pattern.

    compare_eg2.py ENGINE.csv NGSPICE.csv
"""
import sys, numpy as np
a = np.loadtxt(sys.argv[1]); b = np.loadtxt(sys.argv[2])
b = b[np.concatenate([[True], np.diff(b[:, 0]) > 0])]
t = a[:, 0]
for i, n in ((1, 'eg2_vca'), (2, 'eg2_reverse')):
    nb = np.interp(t, b[:, 0], b[:, i]); d = a[:, i] - nb
    k = np.argmax(np.abs(d))
    print(f"{n}: largest difference {d[k]:+.4e} V at {t[k]:.5f} s (engine {a[k,i]:.6f}, ngspice {nb[k]:.6f}); rms {np.sqrt(np.mean(d**2)):.3e} V; range {nb.min():.3f} to {nb.max():.3f} V")
    for lo, hi in ((0, 5), (5, 11), (11, 17), (17, 20), (20, 36)):
        m = (t >= lo) & (t < hi)
        print(f"   {lo}-{hi} s: max |d| {np.max(np.abs(d[m])):.3e} V")
