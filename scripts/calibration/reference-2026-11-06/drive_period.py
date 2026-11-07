#!/usr/bin/env python3
"""One period of the circuit's VCO 1 saw at the mixer's output, at the takes' pitch, for filter_drive.

    drive_period.py MIX_SAW.csv F0_HZ OUT.txt

MIX_SAW.csv is `vco1_pw 0 saw` run through scripts/ngspice.sh (columns: time, vco1_saw, pulse_drive,
mixed; VCO 1 LEVEL at 0.5, the takes' mark 5). The bench's VCO runs near 500 Hz; the takes' note is
259.84 Hz. The last whole period is taken from the start of its reset (where `mixed` first moves
faster than a tenth of its fastest slope); its first 50 us (the reset and the settling after it, about
17 us) are kept at their own timing, the ramp after them stretched to fill the longer period and
resampled at 256 points; the volts are the circuit's. Writes "time volts" lines from 0 to the period,
the last equal to the first (a repeating PWL), and prints the peak-to-peak and the reset's length.
"""
import sys
import numpy as np

d = np.loadtxt(sys.argv[1]); f0 = float(sys.argv[2])
d = d[np.concatenate([[True], np.diff(d[:, 0]) > 0])]   # wrdata repeats a time at a breakpoint
t, m = d[:, 0], d[:, 3]
s = np.gradient(m, t)
fast = np.abs(s) > 0.1 * np.abs(s).max()
# resets: runs of fast samples; a period runs from one reset's start to the next
starts = np.flatnonzero(fast[1:] & ~fast[:-1]) + 1
if len(starts) < 3:
    sys.exit('fewer than two whole periods in the bench')
a, b = starts[-3], starts[-2]
tp, mp, fp = t[a:b + 1] - t[a], m[a:b + 1], fast[a:b + 1]
end_reset = int(np.flatnonzero(tp >= 50e-6)[0])  # the reset and its settling, kept as they are
reset_t, reset_v = tp[:end_reset + 1], mp[:end_reset + 1]
ramp_t, ramp_v = tp[end_reset:], mp[end_reset:]
period = 1 / f0
r0 = reset_t[-1]
u = np.linspace(0, 1, 257)[1:]
ramp_new_t = r0 + u * (period - r0)
ramp_new_v = np.interp(r0 + u * (ramp_t[-1] - r0), ramp_t, ramp_v)
T = np.concatenate([reset_t, ramp_new_t]); V = np.concatenate([reset_v, ramp_new_v])
V[-1] = V[0]; T[-1] = period
keep = np.concatenate([[True], np.diff(T) > 1e-9])
T, V = T[keep], V[keep]
with open(sys.argv[3], 'w') as f:
    for x, y in zip(T, V):
        f.write(f'{x:.12e} {y:.9e}\n')
print(f'bench period {1e3 * (t[b] - t[a]):.4f} ms; reset {1e6 * r0:.2f} us; peak-to-peak {V.max() - V.min():.4f} V; '
      f'mean {np.trapezoid(V, T) / period:+.4f} V; {len(T)} knots')
