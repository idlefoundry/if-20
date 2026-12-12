from math import sin, cos, pi, hypot, sqrt

def sweep(rows, closed=False):
    n = len(rows[0])
    nrows = len(rows)
    faces = []
    for j in range(nrows if closed else nrows - 1):
        a = j * n
        b = (j + 1) % nrows * n
        for i in range(n):
            l = (i + 1) % n
            faces.append((a + i, a + l, b + l, b + i))
    if not closed:
        faces.extend([tuple(reversed(range(n))), tuple(range(n * (nrows - 1), n * nrows))])
    return ([p for row in rows for p in row], faces)

def lathe(profile, n, closed=False):
    return sweep([[(r * cos(2 * pi * j / n), r * sin(2 * pi * j / n), z) for j in range(n)] for r, z in profile], closed)

def round_rect(w, h, d, b):
    b = max(0.0001, b)
    rows = []
    for t in range(8):
        angle = pi / 2 * (min(t, 3) / 3 - 1 if t < 4 else (t - 4) / 3)
        z = (-d + b if t <= 3 else -b) + b * sin(angle)
        r = max(b * cos(angle), b * 0.001)
        row = []
        for i in range(4):
            for j in range(6):
                a = (i + j / 5) * pi / 2
                row.append(((1 if i in (0, 3) else -1) * (w / 2 - b) + r * cos(a), (1 if i < 2 else -1) * (h / 2 - b) + r * sin(a), z))
        rows.append(row)
    return sweep(rows)

def mesh(sh, args):
    if sh == 'box':
        return round_rect(*args)
    if sh == 'ring':
        ro, ri, d, n, b = args
        return lathe([(ro - b, -d), (ro, -d + b), (ro, -b), (ro - b, 0), (ri + b, 0), (ri, -b), (ri, -d + b), (ri + b, -d)], n, True)
    if sh == 'cyl':
        r, d, n, b = args
        return lathe([(r - b, -d), (r - b * 0.29, -d + b * 0.29), (r, -d + b), (r, -b), (r - b * 0.29, -b * 0.29), (r - b, 0)], n)
    if sh == 'orb':
        r, f = args
        return lathe([(r * cos(a), r * f * sin(a)) for a in [(i / 32 - 0.5) * (pi - 0.002) for i in range(33)]], 64)
    raise KeyError(sh)
