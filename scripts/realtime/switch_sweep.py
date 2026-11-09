#!/usr/bin/env python3
"""HI's change of rate measured from `filters_hi_switch sweep`'s files.

    switch_sweep.py OUT.csv EVENTS.csv

For each stretch at one rate: HI's difference from HI held at that rate and at the other, dB
under the held path's level. For each change: the largest second difference of HI's output
within 1 ms after it, over the largest in the 10 ms before (above 1, the change jumps more than
the signal does), and the same for the held path at the new rate over the same span.
"""
import sys
import numpy as np

d = np.genfromtxt(sys.argv[1], delimiter=',', names=True)
ev = np.genfromtxt(sys.argv[2], delimiter=',', names=True, ndmin=1)
t, h, a, b, r = d['time_s'], d['hi'], d['held_twice'], d['held_four'], d['hi_at_four']
rms = lambda x: float(np.sqrt(np.mean(x ** 2)))
db = lambda x, y: 20 * np.log10(rms(x) / rms(y))
edges = np.flatnonzero(np.diff(r)) + 1
bounds = [0, *edges, len(t)]
for i0, i1 in zip(bounds[:-1], bounds[1:]):
    k = slice(i0 + 480, i1)
    if i1 - i0 <= 960:
        continue
    same, other = (b, a) if r[i0] else (a, b)
    print(f'{t[i0]:.3f} to {t[i1 - 1]:.3f} s at {"four" if r[i0] else "twice"}: '
          f'level {rms(h[k]):.3e}; from held at this rate {db(h[k] - same[k], same[k]):+.1f} dB, '
          f'at the other {db(h[k] - other[k], other[k]):+.1f} dB')
d2 = lambda x: np.abs(np.diff(x, 2))
for i in edges:
    after, before = slice(i - 1, i + 48), slice(i - 480, i - 1)
    held = b if r[i] else a
    print(f'change at {t[i]:.4f} s to {"four" if r[i] else "twice"}: second difference after '
          f'over before {d2(h)[after].max() / d2(h)[before].max():.3f} (the held path '
          f'{d2(held)[after].max() / d2(held)[before].max():.3f})')
