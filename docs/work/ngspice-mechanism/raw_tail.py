"""Prints the last N accepted times of an ngspice binary raw file with their steps in units of
the last place, to compare a collapse's endpoint with emulate.py's prediction.

    python3 -I raw_tail.py RAW N
"""
import math, struct, sys

path, n = sys.argv[1], int(sys.argv[2])
with open(path, 'rb') as f:
    b = f.read()
head = b[:b.index(b'Binary:\n')].decode()
nv = int(head.split('No. Variables:')[1].split()[0])
i = b.index(b'Binary:\n') + 8
rows = (len(b) - i) // (8 * nv)
ts = [struct.unpack_from('<d', b, i + 8 * nv * k)[0] for k in range(rows - n - 1, rows)]
for a, t in zip(ts, ts[1:]):
    print(f'{t!r:24} step {t - a:.4e} s = {(t - a) / math.ulp(t):.4g} ulp')
