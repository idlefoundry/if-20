"""Counts the dyadic knot times (k * 2^-20 s up to 0.3 s, written with %.17e as the dyadic grid
wrote them) that ngspice's INPevaluate, as emulated in emulate.py, reads inexactly, and how many
of those have some other decimal string, among %.14e to %.23e, %.17f to %.25f and repr, that it
reads exactly.

    python3 -I knot_reading.py
"""
import os

src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'emulate.py')).read()
ns = {}
exec(compile(src.replace('\nmain()\n', '\n'), 'emulate.py', 'exec'), ns)
ev = ns['inpevaluate']


def candidates(x):
    for d in range(14, 24): yield f'{x:.{d}e}'
    for d in range(17, 26): yield f'{x:.{d}f}'
    yield repr(x)


n = bad = alt = 0
for k in range(314573):
    x = k * 2.0 ** -20; n += 1
    if ev(f'{x:.17e}') != x:
        bad += 1
        alt += any(ev(c) == x for c in candidates(x))
print(f'knots {n}, read inexactly as written {bad} ({100 * bad / n:.1f} %), '
      f'of those with an exactly read alternative {alt}')
