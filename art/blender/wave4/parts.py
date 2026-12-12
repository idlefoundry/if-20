"""Mechanical bill of materials, panel coordinates +Y down. Z values are top surfaces."""
import json, math, random, sys
from math import sin, cos, pi, radians, atan2, hypot
from pathlib import Path
C = 'cream'
B = 'blue'
R = 'red'
T = 'teal'
G = 'gold'
D = 'dark'
K = 'black'
S = 'steel'
O = 'ochre'
N = 'night'
W = 'wood'
X = 'chrome'

def start(i, spec):
    global I, A, ww, hh, panel, ink, trim, edge, kn, hot, parts, art, group, unit
    I = i
    A = spec
    ww = A['width']
    hh = A['height']
    panel, ink, trim, edge, kn, hot = [(N, C, G, 'bronze', G, 'amber'), ('ivory', N, X, B, R, 'amber'), (C, N, B, D, B, 'amber'), (C, N, B, D, B, 'amber'), (N, C, G, 'bronze', G, 'amber'), ('ebonite', C, G, 'bronze', 'ebonite', 'amber'), ('alloy', K, S, D, 'ebonite', 'amber'), ('gun', C, S, D, 'gun', 'aqua'), (C, N, B, D, B, 'amber')][i]
    parts = []
    art = []
    A['motion'] = {}
    group = 'Frame'
    random.seed(73)
    unit = ww / 1360

def put(shape, m, x, y, z, *args, rot=0, printable=False):
    parts.append((shape, m, x, y, z, args, rot, printable, group))

def box(x, y, z, w, h, d, m, bevel=1, rot=0, inked=False):
    assert min(w, h, d) > 0, (x, y, w, h, d)
    put('box', m, x, y, z, w, h, d, min(bevel, 0.485 * min(w, h, d)), rot=rot, printable=inked)

def cyl(x, y, z, r, d, m, n=64, b=0.45, inked=False):
    put('cyl', m, x, y, z, r, d, n, min(b, d * 0.46, r * 0.38), printable=inked)

def ring(x, y, z, outer, inner, d, m, n=80, b=0.3, inked=False):
    assert outer > inner > 0
    put('ring', m, x, y, z, outer, inner, d, n, min(b, d * 0.43, (outer - inner) * 0.42), printable=inked)

def bead(x, y, z, r, m, f=1):
    put('orb', m, x, y, z, r, f)

def rod(a, b, r, m):
    put('rod', m, *a, *b, r)

def beam(a, b, z, w, h, m):
    x, y = a
    u, v = b
    box((x + u) / 2, (y + v) / 2, z, hypot(x - u, y - v), w, h, m, min(w, h) * 0.32, atan2(v - y, u - x))

def at(x, y, r, t):
    return (x + r * sin(t), y - r * cos(t))

def label(x, y, txt, sz, maxw=0, col=None, style='normal', angle=0):
    if txt:
        art.append(('t', x, y, str(txt), sz, maxw or sz * 0.79 * len(str(txt)), col or ink, style, angle, group))

def rule(points, th=0.75, col=None):
    art.append(('l', points, th, col or ink, group))

def screw(x, y, z=0, r=4):
    cyl(x, y, z + r * 0.16, r * 1.22, r * 0.28, K, 32)
    cyl(x, y, z + r * 0.37, r, r * 0.56, G if I in (0, 4, 5) else S, 32, r * 0.17)
    box(x, y, z + r * 0.398, r * 1.68, r * 0.31, r * 0.09, K, r * 0.04, random.uniform(-1.45, 1.45))

def plate(a, b, c, d, m=None, z=0, bolts=True, frame=None):
    x = (a + c) / 2
    y = (b + d) / 2
    w = c - a
    h = d - b
    u = unit
    for dz, extra, dep, mat in [(-2.4, 4, 6, K), (-0.9, 1.7, 5, frame or trim), (0, 0, 4, m or panel)]:
        box(x, y, z + dz * u, w + extra * u, h + extra * u, dep * u, mat, 2 * u, inked=not dz)
    if I == 8:
        for xx in [a - 1.6, c + 1.6]:
            box(xx, y, 3.2, 3.5, h + 4.5, 9, D, 1.1)
        for yy in [b - 1.6, d + 1.6]:
            box(x, yy, 3.2, w + 4.5, 3.5, 9, D, 1.1)
    if bolts:
        for xx in [a + 8 * u, c - 8 * u]:
            for yy in [b + 8 * u, d - 8 * u]:
                screw(xx, yy, z, 3.3 * u)

def dial(x, y, r, angle=0, material=None, selector=False, numbers=False, ends=None):
    a = radians(angle)
    metal = I in (0, 4, 5)
    m = material or kn
    for z, rr, dd, material in [(0.08, 1.05, 0.16, K), (0.18, 1, 0.14, trim), (0.27, 0.945, 0.16, D), (0.89, 0.824, 0.68, m), (0.956, 0.77, 0.14, m)]:
        cyl(x, y, r * z, r * rr, r * dd, material, 72, r * 0.042)
    for j in range(40 if metal else 32):
        q = a + j * 2 * pi / (40 if metal else 32)
        box(*at(x, y, r * 0.825, q), r * 0.848, r * 0.075, r * 0.069, r * 0.54, m if I != 7 else S, r * 0.029, q)
    ring(x, y, r * 0.96, r * 0.792, r * 0.701, r * 0.07, trim if I != 6 else K)
    cyl(x, y, r * 0.97, r * 0.69, r * 0.065, 'satin' if m == G else m, b=r * 0.024)
    if metal:
        for f in [0.48, 0.52, 0.61, 0.655]:
            ring(x, y, r * 0.976, r * f, r * (f - 0.013), r * 0.014, 'bronze', 64)
    if I == 8:
        ring(x, y, 0.24 * r, 1.01 * r, 0.945 * r, 0.076 * r, C)
        ring(x, y, 0.985 * r, 0.743 * r, 0.697 * r, 0.066 * r, D)
    if I == 6:
        ring(x, y, 0.23 * r, 1.018 * r, 0.964 * r, 0.09 * r, X)
        ring(x, y, 0.984 * r, 0.721 * r, 0.679 * r, 0.036 * r, S)
    if selector or I == 6:
        box(x, y, r * 1.15, r * 0.38, r * 1.64, r * 0.31, D if m in (G, O) else m, r * 0.115, a)
    z = r * (1.17 if selector or I == 6 else 1.01)
    box(*at(x, y, r * 0.52, a), z, r * 0.185, r * 0.76, r * 0.065, K, r * 0.027, a)
    box(*at(x, y, r * 0.535, a), z + r * 0.019, r * 0.095, r * 0.681, r * 0.032, C, r * 0.014, a)
    cyl(x, y, z, r * 0.12, r * 0.053, trim, 36)
    for j in range(31):
        theta = radians(-150 + 10 * j)
        major = not j % 5
        rule([at(x, y, r * 1.095, theta), at(x, y, r * (1.31 if major else 1.21), theta)], r * (0.053 if major else 0.029))
    if numbers:
        for t, s in zip([-146, 0, 146], ends or ('0', '5', '10')):
            label(*at(x, y, r * (1.71 if len(s) > 3 else 1.51), radians(t)), s, r * 0.34)

def slide(x, y, w, h, t=0.66, vertical=False):
    if vertical:
        w, h = (h, w)
    for z, k, m in [(1, 1, K), (2, 0.92, trim), (2.2, 0.78, K)]:
        box(x, y, z, w * k, h * k, 2.3, m, 0.94)
    l = min(w, h)
    w1, h1 = (w * 0.7, h * 0.34) if vertical else (w * 0.34, h * 0.7)
    a = x if vertical else x + (t - 0.5) * w * 0.43
    b = y + (t - 0.5) * h * 0.43 if vertical else y
    box(a, b, l * 0.42 + 2, w1, h1, l * 0.44, G if I in [0, 4, 5] else R, l * 0.075)
    for j in range(-2, 3):
        box(a + (0 if vertical else j * w1 * 0.144), b + (j * h1 * 0.144 if vertical else 0), l * 0.47 + 2, w1 * (0.83 if vertical else 0.06), h1 * (0.06 if vertical else 0.83), l * 0.07, C if not j else edge, l * 0.02)

def jack(x, y, r, out=False):
    cyl(x, y, r * 0.18, r * 1.1, r * 0.28, K, 48)
    ring(x, y, r * 0.42, r * 1.02, r * 0.55, r * 0.38, G if out else S, 6, r * 0.061)
    ring(x, y, r * 0.215, r * 1.093, r * 0.99, r * 0.075, (O if I in (6, 7, 8) else G) if out else X)
    ring(x, y, r * 0.51, r * 0.8, r * 0.55, r * 0.16, edge, 48)
    ring(x, y, r * 0.7, r * 0.711, r * 0.492, r * 0.39, X, 56, r * 0.061)
    ring(x, y, r * 0.64, r * 0.5, r * 0.45, r * 0.57, 'bronze', 48)
    cyl(x, y, r * 0.204, r * 0.51, r * 0.11, 'hole', 48)

def lamp(x, y, r, m='amber'):
    cyl(x, y, r * 0.12, r * 1.28, r * 0.26, K, 48)
    ring(x, y, r * 0.35, r * 1.15, r * 0.78, r * 0.32, trim if I not in (2, 3, 8) else X, 48)
    ring(x, y, r * 0.4, r * 0.88, r * 0.73, r * 0.28, 'bronze', 48)
    bead(x, y, r * 0.35, r * 0.755, 'ebonite', 0.65)
    ring(x, y, r * 0.55, r * 0.775, r * 0.712, r * 0.078, X, 48)

def window(x, y, w, h, txt, live=False, style='matrix'):
    for z, k, m in [(1, 1, K), (1.67, 0.962, trim), (1.78, 0.9, 'screen')]:
        box(x, y, z, w - (1 - k) * h * 1.65, h * k, 2.35, m, 0.98, inked=m == 'screen')
    if txt and group == 'Frame':
        label(x, y, txt, h * 0.53, w * 0.87, hot, style)
    if live and group == 'Frame':
        for j in range(-10, 11):
            cyl(x + w * j * 0.042, y, 2.03, h * 0.029, 0.3, D, 16)
        for j in [-3, -1, 1, 3]:
            bead(x + w * j * 0.113, y, 2.5, min(h * 0.175, 4.2), hot, 0.41)

def key(x, y, w, h, txt):
    m = N if I in (0, 1, 4) else 'ebonite' if I == 5 else D
    box(x, y, 1, w, h, 2.2, K, 1)
    box(x, y, 2, w * 0.965, h * 0.93, 2, trim, 0.85)
    box(x, y, 5, w * 0.916, h * 0.84, 4, m, 1.42, inked=True)
    label(x, y, txt, h * 0.436, w * 0.817, K if m in (G, O) else C)

def toggle(x, y, s, guard=False):
    cyl(x, y, 2 * s, 9 * s, 3 * s, K, 48)
    cyl(x, y, 4 * s, 8 * s, 2 * s, S, 6)
    ring(x, y, 5 * s, 6 * s, 3 * s, 3 * s, X)
    rod((x, y, 4 * s), (x, y - 7 * s, 19 * s), 2.5 * s, X)
    bead(x, y - 7 * s, 19 * s, 3.6 * s, S if I != 5 else G)
    if I == 6:
        ring(x, y, 6 * s, 7.05 * s, 3.5 * s, 2.75 * s, X)
        rod((x, y - 4 * s, 11 * s), (x, y - 9 * s, 23 * s), 4.3 * s, 'ebonite')
        bead(x, y - 9 * s, 23 * s, 4.3 * s, S)
    if I == 5:
        ring(x, y, 6 * s, 6.1 * s, 4.1 * s, 2 * s, G)
        rod((x, y - 4 * s, 12 * s), (x, y - 6 * s, 16.5 * s), 3.05 * s, 'ebonite')
    if guard:
        for a in [-12, 12]:
            box(x + a * s, y, 13 * s, 4 * s, 32 * s, 14 * s, O, 1 * s)
            for b in [-11, 11]:
                screw(x + a * s, y + b * s, 13 * s, 1.6 * s)

def gear(x, y, r, z, n=28, m=G):
    # Each wheel uses the same pitch and tooth height in world space.
    pitch = r * 0.956
    tooth = pitch / n
    ring(x, y, z, pitch - 1.25 * tooth, r * 0.712, r * 0.22, m)
    for j in range(n):
        a = 2 * pi * j / n
        box(*at(x, y, pitch - 0.2 * tooth, a), z, 2.54 * tooth, 2.4 * tooth, r * 0.22, m, 0.28 * tooth, a)
    for j in range(6):
        a = pi * j / 3
        beam((x, y), at(x, y, 0.77 * r, a), z - 0.03 * r, 0.104 * r, 0.155 * r, m)
    cyl(x, y, z + 0.052 * r, 0.291 * r, r * 0.36, m)
    cyl(x, y, z + 0.072 * r, 0.209 * r, r * 0.11, N)
    screw(x, y, z + 0.075 * r, 0.131 * r)

def instrument(x, y, r, angle=20, title=''):
    cyl(x, y, 1.2, r, 2.8, K)
    ring(x, y, 5.1, r * 0.965, r * 0.812, 5, G if I in (0, 4, 5) else X)
    cyl(x, y, 2.4, r * 0.826, 1.69, 'ivory', inked=True)
    for f in (0.922, 0.942):
        ring(x, y, 5.29, r * f, r * f - 0.42, 0.54, 'bronze' if I in (0, 4, 5) else D)
    ring(x, y, 4, r * 0.852, r * 0.801, 2.4, K)
    for j in range(41):
        t = radians(-63 + j * 3.15)
        rule([at(x, y + r * 0.27, r * (0.797 if j % 5 else 0.708), t), at(x, y + r * 0.27, r * 0.882, t)], 0.019 * r, R if j >= 33 else K)
        if j % 10 == 0:
            label(*at(x, y + r * 0.27, r * 0.566, t), str(j // 10), r * 0.151, 0, K)
    cyl(x, y + r * 0.27, 3.68, r * 0.095, 1, K)
    if title:
        label(x, y + r * 0.52, title, r * 0.14, r * 0.97, K)

def emblem(x, y, w, h, text):
    box(x, y, 2, w, h, 4, K, 1.95)
    box(x, y, 3, w - 2, h - 2, 3, G if I in (0, 4, 5) else B, 1.4, inked=True)
    label(x, y, text, h * 0.53, w * 0.815, K if I in (0, 4, 5) else C, 'serif' if I in [0, 4, 5] else 'italic')
    for a in [-1, 1]:
        screw(x + a * (w * 0.5 - h * 0.26), y, 3, h * 0.095)

def orbits(x, y, r, begin, end):
    n = 168
    ring(x, y, 3, r, r * 0.956, 5, G, 256, 0.65, True)
    for f in [0.996, 0.986, 0.961, 0.957]:
        ring(x, y, 3.4, r * f, r * f - 0.72, 1.1, 'bronze', 256)
    for j in range(n):
        a = 2 * pi * j / n
        rule([at(x, y, r * 0.962, a), at(x, y, r * (0.968 if j % 7 else 0.977), a)], 0.63, K)
        if j % 7 == 0:
            label(*at(x, y, r * 0.98, a), f'{j * 360 // n:03}', r * 0.021, r * 0.058, K, 'normal', j * 360 / n)
        if begin <= j <= end:
            box(*at(x, y, r * 0.948, a), 2.1, r * 0.017, r * 0.023, 3, 'bronze', 0.64, a)

def title(x, y, w, l, j=0, size=16):
    col = [B, R, 'mustard', T][j % 4] if I in (2, 3, 8) else G if I in (4, 5) else O if I == 7 else N
    label(x, y, l, size, w, col, 'italic' if I in (2, 3, 8) else 'normal')
    for side in [-1, 1]:
        beam((x + side * w * 0.38, y + size * 0.67), (x + side * w * 0.48, y + size * 0.67), 1.17, 1.8, 1.6, col)

def link(x1, y1, x2, y2, m):
    for w, z, c in [(7, 1, D), (4, 2, m)]:
        beam((x1, y1), (x2, y2), z, w, 2, c)
    for x, y in [(x1, y1), (x2, y2)]:
        cyl(x, y, 3.2, 5.4, 5, D)
        cyl(x, y, 4, 3.6, 1.2, m)

def ifcase():
    if I == 4:
        plate(12, 12, 756, 542)
        plate(768, 12, 1293, 542)
        emblem(117, 47, 176, 30, 'BRASS ORRERY')
        label(117, 75, 'IF-20   •   IDLE FOUNDRY', 10)
        orbits(408, 280, 258, 0, 167)
        for x, y, w, t in [(82, 95, 105, 'PERFORMANCE'), (77, 282, 105, 'ENVELOPE 1'), (408, 150, 50, 'MIXER'), (705, 36, 78, 'MOD GEN'), (226, 241, 78, 'PITCH MOD'), (408, 422, 89, 'ENVELOPE 2'), (335, 273, 82, 'HIGH PASS'), (481, 273, 80, 'LOW PASS'), (685, 463, 105, 'STEREO MIX • L/R')]:
            label(x, y, t, 9.6, w, G)
        for x in [144, 669]:
            for y in (40, 523):
                screw(x, y, 1, 4)
        label(1029, 40, 'PATCH FIELD', 21, 0, G, 'serif')
        for x, t, m in [(1152, 'INPUT', X), (1216, 'OUTPUT', G)]:
            ring(x, 40, 1.8, 5.4, 3.4, 2, m, 40)
            label(x + 28, 40, t, 8.6, 40, m if m == G else C)
        for y, l in [(78, 'VOICE CONTROL INPUTS'), (144, 'TRIGGER   /   KEYBOARD'), (206, 'MODULATION SOURCE'), (267, 'SAMPLE & HOLD   /   MODULATION VCA'), (347, 'EXTERNAL SIGNAL PROCESSOR')]:
            label(1029, y, l, 9, 270, G)
            for x in [795, 1162]:
                rule([(x, y), (x + 104, y)], 0.7, G)
        label(937, 501, 'HOST SIDECHAIN NORMALS TO SIGNAL IN', 10)
        for x in [682, 723]:
            screw(x, 503, 0, 5)
    if I == 5:
        plate(11, 10, 814, 111, W)
        emblem(133, 72, 224, 28, 'IF-20  /  EXCHANGE SWITCHBOARD')
        label(416, 295, 'NORMALLED AUDIO     →', 8.3, 128, G, 'serif')
        for x in [333, 492]:
            cyl(x, 45, 16, 9, 18, G)
            rod((x, 45, 15), (x, 33, 53), 3, G)
        for j in range(33):
            box(412, 23 + j * 1.32, 49 + 21 * sin(j * pi / 32), 196, 2.8, 6, 'jade' if j < 31 else G, 0.73)
        for x in (315, 509):
            rod((x, 21, 53), (x, 68, 53), 3.1, G)
            for y in (23, 65):
                bead(x, y, 54, 4, G)
            cyl(x, 45, 68, 6, 17, G)
            cyl(x, 45, 69, 4, 3, 'ivory')
        for x in [159, 672]:
            for j in range(-7, 8):
                v = x + j * 11
                box(v, 30, 0.58, 6, 22, 1.7, G, 1)
                box(v, 30, 0.85, 4.7, 20, 1.4, K, 0.65)
                for y in (23, 30, 37):
                    box(v, y, 1.3, 4.55, 0.85, 1, 'bronze', 0.3)
        for x in (29, 796):
            for y in (282, 307):
                cyl(x, y, 4, 7, 6, G)
                cyl(x, y, 24, 4.8, 21, 'bronze')
                bead(x, y, 24, 4.8, G)
            rod((x, 282, 24), (x, 307, 24), 4.1, G)
            rod((x, 286, 24), (x, 303, 24), 4.7, 'ebonite')
        for x in (315, 509):
            box(x, 44, 58, 4, 44, 14, G, 1.6)
        rod((320, 67, 47), (504, 67, 47), 2.7, 'amber')
        for x in (321, 503):
            cyl(x, 67, 51, 3, 5, G)
        for a, b, c, d in [(11, 121, 307, 320), (316, 121, 652, 320), (661, 121, 814, 320), (11, 331, 814, 416), (11, 426, 565, 687), (575, 426, 814, 687)]:
            plate(a, b, c, d, 'ebonite')
        for x, y, l in [(63, 135, 'VCO 1'), (226, 135, 'VCO 2'), (341, 135, 'MIX'), (441, 135, 'HIGH PASS'), (581, 135, 'LOW PASS'), (696, 135, 'VCA'), (770, 135, 'OUTPUT'), (113, 343, 'MODULATION GENERATOR'), (301, 343, 'ENVELOPE 1   /   PITCH'), (565, 343, 'ENVELOPE 2   /   FILTER • VCA'), (691, 444, 'EXTERNAL SIGNAL PROCESSOR'), (286, 444, 'OPERATOR   •   PLUGBOARD')]:
            label(x, y, l, 8, 126, G, 'serif')
        for y, l in [(185, 'GAIN CV'), (254, 'SIGNAL OUT')]:
            label(699, y, l, 8, 52)
            label(699, y + 12, 'AT PLUGBOARD', 6, 57)
        for y in (507, 563, 619):
            for x1, x2 in [(28, 546)] + ([(591, 792)] if y < 568 else []):
                beam((x1, y), (x2, y), 1.2, 1, 1.8, G)
                for x in (x1, x2):
                    screw(x, y, 1, 1.85)
        for x in range(13):
            lamp(96 + 32 * x, 675, 4.6, 'amber' if x in (0, 3, 8, 9) else 'bronze')
        for x in range(8):
            lamp(683 + 15 * (x % 4), 286 + 16 * (x // 4), 4, 'ruby' if x in (1, 6) else 'bronze')
    if I == 6:
        plate(23, 8, 1280, 50)
        emblem(91, 28, 117, 30, 'IF-20')
        label(291, 29, 'IDLE FOUNDRY   /   ELECTRONIC AUDIO SYNTHESIZER', 10, 248)
        for a, b, c, d, l in [(28, 59, 265, 364, 'OSCILLATORS'), (273, 59, 350, 364, 'MIXER'), (358, 59, 473, 364, 'HIGH-PASS'), (481, 59, 596, 364, 'LOW-PASS'), (604, 59, 776, 364, 'VOICE VCA   /   OUTPUT'), (785, 59, 1275, 364, 'PITCH   •   CV / MOD      •      TRIGGER'), (28, 375, 168, 548, 'TUNE   /   GLIDE'), (176, 375, 290, 548, 'MG'), (298, 375, 476, 548, 'EG 1'), (484, 375, 776, 548, 'EG 2'), (785, 375, 1275, 548, 'EXTERNAL SIGNAL PROCESSOR')]:
            plate(a, b, c, d, bolts=b > 300)
            label((a + c) / 2, b + 14, l, 11, c - a - 19)
        for x, l in [(78, 'VCO 1'), (200, 'VCO 2')]:
            label(x, 95, l, 13)
        for x1, x2 in [(55, 246), (287, 337), (373, 460), (497, 581), (617, 759)]:
            rule([(x1, 107), (x2, 107), (x2 - 6, 104), (x2, 107), (x2 - 6, 110)], 1.18, N)
        for x, t in [(638, 'VOICE VCA'), (724, 'OUTPUT')]:
            label(x, 293, t, 9.7, 68, N)
        for x in (640, 727):
            rule([(x - 29, 304), (x + 29, 304)], 1.29, N)
        for x, l in [(875, 'S & H'), (1020, 'NOISE'), (1180, 'MOD VCA')]:
            label(x, 288, l, 11)
        for x in [13, ww - 13]:
            for a, b in [(34, 337), (400, 521), (622, 869)]:
                for y in (a, b):
                    cyl(x, y, 24, 7, 29, S)
                rod((x, a, 24), (x, b, 24), 5.7, X)
        for j in range(13):
            box(474 + j * 27, 29, 2, 16, 6, 3, D, 1)
        label(1032, 29, 'ЛАБОРАТОРИЯ     •     СЕРИЯ  20     /     02', 13, 302)
    if I == 7:
        plate(13, 11, 1286, 109)
        emblem(109, 57, 139, 46, 'IF-20')
        label(422, 49, 'DEEP-SPACE FREIGHTER', 25, 418, C)
        label(422, 76, 'ANALOG SIGNAL SERVICE UNIT     /     DECK  07', 11, 366, O)
        box(1058, 59, 1.5, 389, 72, 6, K, 3)
        for x in (869, 1247):
            box(x, 59, 9, 11, 75, 11, S, 2)
            for y in (30, 88):
                screw(x, y, 9, 3.3)
        for y in (27, 91):
            box(1058, y, 8, 374, 7, 11, 'gun', 1.75)
        window(1058, 59, 358, 49, '')
        window(715, 57, 119, 46, '')
        box(468, 96, 1.35, 595, 5.6, 3.8, K, 1.3)
        for j in range(15):
            x = 189 + j * 39.7
            box(x, 96, 1.9, 34, 2.5, 1.5, 'amber' if j in (0, 4, 9, 14) else O, 0.7)
        for v in (-1, 1):
            beam((757, 96 + v * 5.2), (765, 96), 2.4, 2.25, 1.6, O)
        for j in range(16):
            x = 667 + j * 6.35
            for k in range(4):
                box(x, 69 - 7.6 * k, 2.66, 4.6, 4.5, 1.4, D, 0.5)
        for x in (840, 1256):
            box(x, 282, 5, 6, 296, 9, 'gun', 1.8)
        for y in (194, 266, 339):
            box(1048, y, 3.5, 395, 3.2, 5, S, 0.7)
            for x in (856, 1240):
                screw(x, y, 3.55, 2.4)
        for x, m, t in [(928, X, 'INPUT'), (1024, O, 'OUTPUT')]:
            ring(x, 419, 2, 5.3, 3.1, 3, m)
            label(x + 34, 419, t, 9, 53, C)
        label(1168, 419, 'JACK MATRIX    /   37', 10, 143, O)
        for a, b, c, d, l in [(46, 120, 312, 291, 'OSCILLATORS'), (321, 120, 411, 291, 'MIXER'), (420, 120, 549, 291, 'HIGH PASS'), (558, 120, 685, 291, 'LOW PASS'), (694, 120, 826, 291, 'VOICE VCA / OUT'), (46, 301, 166, 442, 'PERFORMANCE'), (175, 301, 296, 442, 'MOD GENERATOR'), (305, 301, 478, 442, 'PITCH MODULATION'), (487, 301, 655, 442, 'ENVELOPE 1'), (664, 301, 826, 442, 'ENVELOPE 2'), (836, 120, 1260, 442, 'PATCH FIELD'), (46, 453, 1260, 528, '')]:
            plate(a, b, c, d, D if a == 836 else panel)
            if l:
                label((a + c) / 2 - (17 if l == 'ENVELOPE 2' else -65 if l == 'OSCILLATORS' else 0), b + (10 if l == 'OSCILLATORS' else 13), l, 10, c - a - 24, O)
        label(89, 479, 'EXT SIGNAL', 8, 61)
        label(89, 494, 'PROCESSOR', 8, 61)
        for x in [25, 1277]:
            for y in (190, 366, 482):
                box(x, y, 2, 19, 85, 8, O, 2)
                for j in range(-3, 4):
                    box(x, y + 11 * j, 2.25, 18, 5, 0.61, K, 0.25, 0.42)
    if I == 8:
        plate(10, 8, 1391, 46)
        label(196, 28, 'IF-20    /    LIGNE CLAIRE   •   EXPLORER', 15, 328, N, 'italic')
        label(1220, 28, 'NORMAL AUDIO PATH     →', 12)
        for j in range(5):
            x = 584 + j * 53
            box(x, 26, 2.8, 44, 15, 4.5, D, 1.5, -0.22)
            box(x, 26, 4.4, 41, 12, 2.3, [R, O, C, B, T][j], 1.1, -0.22)
        for j, (a, b, c, d, l) in enumerate([(10, 56, 251, 338, 'OSCILLATORS'), (260, 56, 367, 338, 'MIXER'), (376, 56, 520, 338, 'HIGH PASS'), (529, 56, 673, 338, 'LOW PASS'), (682, 56, 782, 338, 'VCA / OUT'), (10, 347, 202, 516, 'ENVELOPE 1'), (211, 347, 337, 516, 'MOD GENERATOR'), (346, 347, 486, 516, 'GLOBAL'), (495, 347, 782, 516, 'ENVELOPE 2'), (792, 56, 1391, 338, 'PATCH FIELD'), (792, 347, 1391, 516, 'EXTERNAL SIGNAL PROCESSOR')]):
            plate(a, b, c, d, B if j == 9 else C)
            if j == 9:
                label(1091, 74, l, 15, 225, C, 'italic')
                for y, v in [(97, 'AUDIO   /   CONTROL'), (158, 'PITCH   /   GATE'), (216, 'ENVELOPES   /   MODULATION'), (274, 'NOISE   /   S&H   /   VCA')]:
                    label(904, y, v, 8.5, 183, C, 'italic')
                    beam((1008, y), (1368, y), 1.1, 1.35, 2, D)
                    beam((1010, y - 1.2), (1368, y - 1.2), 2.1, 1.75, 3, O)
            else:
                title((a + c) / 2, b + 16, c - a - 25, l, j, 13)
            if j < 5:
                m = [O, R, B, B, T][j]
                link(a + 16, 91, c - 16, 91, m)
                if j != 0:
                    for t in (-1, 1):
                        beam((c - 28, 91 + t * 7), (c - 16, 91), 4.6, 3.4, 3, m)
                else:
                    label(129, 102, 'VCO 1', 8.4, 43, N, 'italic')
                    label(129, 191, 'VCO 2', 8.4, 43, N, 'italic')
        for x, y in [(106, 395), (638, 395)]:
            for a, b in zip([(-66, 6), (-35, -10), (12, -5)], [(-35, -10), (12, -5), (66, 6)]):
                link(x + a[0], y + a[1], x + b[0], y + b[1], R)
            for a, b in [(-66, 6), (-35, -10), (12, -5), (66, 6)]:
                lamp(x + a, y + b, 3.3)
        instrument(275, 394, 18, 20)
        label(312, 281, 'VCO 1 + 2', 10, 73)
        link(291, 294, 311, 312, R)
        link(333, 294, 311, 312, R)
    top, base = {4: (554, 598), 5: (0, 707), 6: (555, 596), 7: (541, 582), 8: (529, 575)}[I]
    if top:
        plate(11, top, ww - 11, base - 6, N if I in (4, 8) else D, bolts=False)
    a, b = {4: (193, 980), 5: (242, 580), 6: (391, 929), 7: (347, 922), 8: (419, 1007)}[I]
    for u, v in [(21, a - 5), (a + 4, b - 5), (b + 4, ww - 21)]:
        if I == 4:
            continue
        plate(u, base + 3, v, hh - 10)
    if I == 4:
        plate(18, base + 4, ww - 18, hh - 10)
        for x in [192, 486, 976]:
            lo = 724
            beam((x, lo), (x, 819), 2, 2, 3, G)
            for y in [lo, 819]:
                screw(x, y, 2, 3)
        for x, t, w in [(101, 'DRIVE', 118), (329, 'VOICE ALLOCATION', 229), (728, 'STEREO MATRIX', 240), (1120, 'OUTPUT LEVEL', 203)]:
            emblem(x, 727, w, 23, t)
        for y in [707, 831]:
            for x, u in [(34, 393), (924, 1275)]:
                beam((x, y), (u, y), 1, 1.25, 2, G)
        for x in [217, 1096]:
            box(x, 854, 2, 351, 23, 4, G, 2)
            box(x, 854, 3, 347, 19, 3, W, 2)
            for xx in (x - 160, x + 160):
                screw(xx, 854, 3, 4)
            for j in range(-4, 5):
                box(x + j * 22, 854, 3.7, 13, 4, 2, 'bronze', 1, 0.25)
    if I == 5:
        for x, t, w in [(127, 'VOICES', 86), (412, 'STEREO', 94), (698, 'DRIVE  /  OUTPUT', 147)]:
            emblem(x, 721, w, 13, t)
        for x, y, u in [(22, 205, 294), (328, 205, 639), (329, 276, 508), (28, 390, 795), (40, 783, 224), (592, 783, 782)]:
            beam((x, y), (u, y), 1, 1.28, 2, G)
            for p in (x, u):
                screw(p, y, 1, 1.85)
    if I == 8:
        for x, u, m in [(42, 392, O), (449, 980, B), (1039, 1352, T)]:
            box((x + u) / 2, 660, 0.25, u - x - 10, 42, 2.45, 'ivory', 1.2)
            link(x, 690, u, 690, m)
            for xx in (x if x == 42 else x + 10, u - 10):
                screw(xx, 660, 0.27, 2.6)
        for y in (826, 877):
            box(706, y, 3.1, 523, 4, 6, D, 1.3)
            box(706, y, 3.4, 517, 1.95, 2, T, 0.9)
        for xx in (446, 966):
            box(xx, 851.5, 3.1, 4, 54, 6, D, 1.3)
        for xx in (213, 1199):
            for j in range(-6, 7):
                x = xx + j * 13
                box(x, 855, 1.5, 6, 24, 3, N, 1.15, -0.22)
                box(x + 1, 855, 3, 3.7, 22, 2.7, B, 0.9, -0.22)
    if I == 6:
        for x, u in [(44, 370), (425, 896), (952, 1253)]:
            beam((x, 715), (u, 715), 1.5, 1.9, 2.2, D)
            for v in (x, u):
                screw(v, 715, 1.4, 2.8)
        for x, l in [(989, 'PRE-FILTER'), (1150, 'HOST OUTPUT')]:
            label(x + 21, 738, l, 11, 100, N)
        for j in range(6):
            box(1175 + j * 13, 673, 1.4, 7, 21, 2, D, 1)
        box(690, 236, 1.35, 148, 52, 3, K, 2)
        box(690, 236, 2.12, 146, 50, 3, S, 2)
        for j in range(11):
            x = 625 + 13 * j
            box(x, 236, 2.35, 8.4, 39, 1.8, K, 0.86)
            box(x + 3, 236, 4.65, 3.7, 39, 3, X, 1.24)
        for x in (620, 760):
            for y in (215, 257):
                screw(x, y, 2.2, 1.5)
    if I == 7:
        for x, t in [(181, 'VOICE ALLOCATION'), (639, 'STEREO PLACEMENT'), (1100, 'DRIVE   /   LEVEL')]:
            label(x, 609, t, 13, 215, O)
        for x, u in [(41, 322), (374, 894), (952, 1257)]:
            for y in (629, 706):
                box((x + u) / 2, y, 3, u - x, 6, 5, K, 1.5)
                box((x + u) / 2, y, 4.8, u - x - 5, 3.8, 3, S, 1)
                for v in (x, u):
                    screw(v, y, 4.5, 3.5)
        for x, u in [(64, 304), (967, 1238)]:
            for v in (x, u):
                cyl(v, 859, 4, 11, 6, K)
                cyl(v, 859, 20, 8, 19, S)
                bead(v, 859, 20, 7.7, S)
            rod((x, 859, 20), (u, 859, 20), 6.9, S)
            rod((x + 32, 859, 20), (u - 32, 859, 20), 8.3, 'ebonite')
            for v in (x + 30, u - 30):
                rod((v - 3, 859, 20), (v + 3, 859, 20), 8.5, O)
    if I in (6, 8):
        for x, l in [(180, 'VOICING'), (661, 'STEREO'), (1122, 'LINE OUTPUT')]:
            title(x, base + 27, 183, l, 1, 15)
    for c in A['controls']:
        if c['surface'] == 'output' and c['kind'] == 'button' and (c['id'].split('.')[-1] in ['prio_last', 'mode_poly', 'st_scatter', 'pl_even', 'auto_gain']):
            x, y = (c['x'], c['y'])
            k = c['id'].split('.')[-1]
            label(x + {'st_scatter': 30, 'pl_even': 27}.get(k, 0), y - (19 if I == 5 else 31), {'prio_last': 'NOTE PRIORITY', 'mode_poly': 'VOICE MODE', 'st_scatter': 'STEREO MODE', 'pl_even': 'PLACEMENT', 'auto_gain': 'AUTO GAIN'}[k], 7 if I == 5 else 10)

def control(c):
    global group
    group = c['id']
    x, y, w, h, t, l, o = (c[k] for k in ('x', 'y', 'w', 'h', 'kind', 'label', 'surface'))
    k = group.split('.')[-1]
    s = unit
    if t in ('lamp', 'drop'):
        lamp(x, y, 6.7 * s)
        if I >= 4:
            l = {'on': 'POWER', 'mg': 'CYCLE', 'eg': 'EG TRIG', 'peak': 'PEAK', 'esptrig': 'TRIG'}[k]
            if I == 4 and k == 'eg':
                l = ''
            if I == 4 and k == 'mg':
                l = ''
            if I == 7 and k == 'eg':
                l = 'GATE'
            if I == 6 and k in ('mg', 'eg') or (I == 8 and k == 'mg'):
                l = ''
            label(x, y + 16 * s, l, 8.9 * s, 49 * s, C if I == 5 else ink)
    elif t == 'scope':
        window(x, y, w or (474 if I != 7 else 493), h or 39, '', True)
        if I >= 4:
            label(x, y - (h or 39) * 0.5 - 10 * s, 'STEREO FIELD', 9 * s, 149 * s)
    elif t in ('screen', 'display'):
        window(x, y, (w or 50 * s) * 0.96, (h or 25 * s) * 0.92, '')
    elif t == 'button' and k == 'trig_sw':
        cyl(x, y, 2, 12 * s, 3, X)
        cyl(x, y, 7, 9.5 * s, 6, R, b=2 * s)
        label(x, y + 22 * s, 'TRIG SW' if I not in (5, 6) else 'MANUAL TRIGGER', 9.6 * s, 61 * s, C if I == 8 else ink)
    elif t in ('jack', 'port'):
        if t == 'port':
            jack(x, y, 7)
            return
        r = [0, 0, 0, 0, 13, 8.8, 10.3, 10.9, 11.2][I]
        if I == 4 and k == 'ext_in':
            r = 9
        jack(x, y, r, c['out'])
        if I == 8:
            sign = 1 if c['out'] else -1
            u = x + 23
            t = 5 * sign
            col = C if y < 340 else D
            for v in [-1, 1]:
                beam((u - t * 0.14, y + v * 3.3), (u + t, y), 1.23, 1.63, 2, col)
            beam((u - t * 1.17, y), (u + t, y), 1.28, 1.55, 2.1, col)
        dy = r + 8.8 * s
        if I == 4 and k == 'ext_in':
            dy = 17
        if I == 6:
            if 330 < y < 360:
                dy = 16.7
            x += 3 if k in ('hp_cv', 'lp_cv', 'mg_tri', 'eg1_out', 'eg2_out', 'init_gain') else -2 if k == 'ext_in' else 0
            l = {'hzv_in': 'HZ/V IN', 'voct_in': 'V/OCT IN', 'lp_cv': 'CUTOFF CV', 'hp_cv': 'CUTOFF CV', 'vca_cv': 'CV IN', 'mg_tri': 'TRI / SAW OUT', 'mg_sq': 'SQUARE OUT', 'trigsw_out': 'SW OUT', 'kbd_cv': 'CV OUT', 'esp_cvout': 'F-V CV OUT', 'sh_clock': 'CLOCK', 'ext_in': 'EXT SIG IN', 'eg1_rev': 'REV OUT', 'eg2_rev': 'REV OUT'}.get(k, l.removeprefix('ESP '))
        if I == 4 and k == 'init_gain':
            dy = 17
        if I == 5:
            lamp(x, y - 15, 3.35, 'amber' if k in ('trig_out', 'ext_in', 'esp_in', 'white', 'kbd_cv', 'eg1_trig', 'vca_out', 'mg_sq', 'esp_amp') else 'ruby' if k in ('sh_in', 'lp_cv', 'trigsw_out') else 'bronze')
            dy = 17
            if k in ('esp_in', 'esp_cvout'):
                x += 4.2
            box(x, y + dy, 1.51, 59, 12.6, 2, G, 1)
            box(x, y + dy, 1.85, 56, 10.1, 1.3, 'ivory', 0.8, inked=True)
            for u in [-26.5, 26.5]:
                screw(x + u, y + dy, 1.88, 0.86)
        label(x, y + dy, l, 7.4 if I == 5 else 9.6, 49 if I == 5 else 41 if I == 7 and y < 450 else 56 if I == 7 else (37 if k in ('eg2_out', 'init_gain') else 41 if k in ('ext_in', 'hp_cv', 'lp_cv', 'mg_tri', 'eg1_out') else 48) if I == 6 else 61 if I == 4 else 50 if I == 8 and x < 854 and (y < 340) else 62, K if I == 5 else C if I == 8 and y < 340 else ink)
    elif t in ('switch', 'toggle'):
        l = {'ftype': 'REV 1 / 2', 'fm': 'FM 1 → 2', 'sync': 'SYNC 1 → 2', 'retrigger': 'RETRIGGER'}[k]
        if I in (7, 8) and k in ('sync', 'fm'):
            l = k.upper()
        label(x, y + (25 if I != 8 else 23) * s, l, 9.5 * s, (31 if I == 7 and k in ('sync', 'fm') else 39 if I == 8 and k != 'ftype' else 65) * s)
    elif t == 'button':
        key(x, y, w * 0.935, h * 0.906, l)
    else:
        assert t in ('knob', 'selector')
        sel = t == 'selector' and k != 'voices'
        mat = kn
        r = {4: 15.4, 5: 10.5, 6: 16.9, 7: 16.0, 8: 19.4}[I]
        if o == 'output':
            r = {4: 16.6, 5: 10.4, 6: 17, 7: 18, 8: 19.5}[I]
        elif k in ('hp_cut', 'lp_cut', 'wave1', 'wave2', 'volume'):
            r *= 1.19
        if I == 4 and k in ('scale1', 'scale2', 'fm_eg1', 'lvl1', 'lvl2'):
            r = 14
        if I == 5 and k in ('pitch', 'scale2', 'esp_cv', 'esp_thr'):
            r = 9.4
        if I == 8 and k in ('wave1', 'wave2', 'volume', 'mg_freq', 'hp_cut', 'lp_cut'):
            mat = R
        if I == 8 and k in ('fm_mg', 'fm_eg1'):
            r = 14.4
        if I in (4, 5, 7) and k in ('wave1', 'wave2', 'scale1', 'scale2', 'volume'):
            mat = 'ebonite'
        if o != 'output' and I == 6:
            l = next((q['label'] for q in REFLABELS if q['id'] == group), l)
        if k in ('fm_eg1', 'fm_mg'):
            l = 'EG1 / EXT' if k == 'fm_eg1' else 'MG / T.EXT'
        if k.startswith('eg'):
            l = k.split('_')[-1].upper()
        if k.startswith('scale'):
            l = 'SCALE'
        if k.startswith('wave'):
            l = 'WAVEFORM'
        if I == 7 and k in ('fm_eg1', 'fm_mg'):
            l = 'EG1 DEPTH' if k == 'fm_eg1' else 'MG DEPTH'
        if k == 'ftype':
            l = 'REV 1 / 2'
        if I in (6, 7, 8) and k.startswith('scale'):
            l = 'RANGE'
        if I == 5 and k in ('wave1', 'wave2'):
            l = 'WAVE  ' + k[-1]
        if I == 5 and k in ('scale2', 'pitch'):
            l = 'SCALE' if k == 'scale2' else 'PITCH'
        if I == 4 and k.startswith('scale'):
            l = 'SCALE'
        if I == 4 and k in ('wave1', 'wave2'):
            label(x, y + 31, 'VCO ' + k[-1] + '  /  WAVE', 9.2, 83, G)
            l = ''
        if I == 4 and k in ('hp_cut', 'lp_cut'):
            r = 18
        if I == 7 and k in ('eg2_attack', 'eg2_hold', 'eg2_release'):
            r = 13.5
        if I == 7 and k in ('wave1', 'wave2'):
            r = 17.8
        if I == 8 and k in ('wave1', 'wave2'):
            r = 20.8
        label(x, y + r * 1.32 + (7 if I != 5 else 6), l, 7.2 if I == 5 else 9.4, 37 if I == 5 and k in ('scale2', 'pitch') else 51 if I == 5 else 52 if I == 4 else 43 if I == 8 and k in ('eg2_sustain', 'eg2_release') else 46 if I == 7 and k in ('fm_eg1', 'fm_mg', 'porta', 'mg_wave', 'lvl1', 'lvl2') else (39 if k in ('eg2_hold', 'eg1_delay') else 43 if x < 290 or 305 < x < 410 or k in ('lp_cut', 'lp_mg', 'volume') else 48) if I == 6 else 56)
        if sel and o != 'output':
            vals = ['32′', '16′', '8′', '4′'] if k == 'scale1' else ['16′', '8′', '4′', '2′'] if k == 'scale2' else ['TRI', 'SAW', 'PUL', 'NS'] if k == 'wave1' else ['SAW', 'SQR', 'PUL', 'RNG']
            vals = [v.replace('NOISE', 'NS').replace('PULSE', 'PUL').replace('SQUARE', 'SQR').replace('RING', 'RNG') for v in c.get('detents') or vals]
            for j, v in enumerate(vals):
                label(*at(x, y, r * (1.82 if I == 4 else 1.86 if I in (5, 6) else 1.74 if I in (7, 8) else 1.55), radians(-57 + j * 38)), v, 5.55 if I == 5 else 7.2, r * 0.91)
        A['motion'][group] = [r, mat, sel]
        dial(x, y, r, 0, mat, sel, numbers=o == 'output')

def build(i, source='.'):
    global group, REFLABELS
    read = lambda idx: json.loads(Path(source, f'scene{idx}.json').read_text(encoding='utf-8'))
    assert 4 <= i <= 8
    start(i, read(i))
    REFLABELS = read(8)['controls'] if i == 6 else []
    m = W if i in [0, 1, 4, 5] else 'gun' if i in [6, 7] else B
    box(ww / 2, hh / 2, -6, ww - 1, hh - 1, 55 * unit, m, 8 * unit)
    box(ww / 2, hh / 2, -4, ww - 9 * unit, hh - 9 * unit, 9 * unit, edge, 4 * unit)
    box(ww / 2, hh / 2, -3.8, ww - 14 * unit, hh - 14 * unit, 7 * unit, m, 3 * unit)
    ifcase()
    for c in A['controls']:
        n = len(parts)
        control(c)
        if group in A['motion']:
            del parts[n + 3:]
        if c['kind'] in ('switch', 'toggle') or group.endswith('trig_sw'):
            del parts[n:]
            continue
        assert len(parts) > n, c
        c['element'] = f'{group}__{n:05d}'
        c['pos_px'] = [round(c[k] * 3840 / ww, 2) for k in ('x', 'y')]
    assert all((0 < q[1] < ww and 0 < q[2] < hh for q in art if q[0] == 't'))
    return (A, parts, art)
