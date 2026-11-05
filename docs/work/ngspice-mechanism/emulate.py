"""Replays ngspice 47's breakpoint arithmetic for a deck's PWL sources, without ngspice.

Emulates, in IEEE double (Python floats): INPevaluate (spicelib/parser/inpeval.c) for every knot
time, VSRCaccept's PWL branch (spicelib/devices/vsrc/vsrcacct.c:175-224), CKTsetBreak
(spicelib/analysis/cktsetbk.c) and the XSPICE build's breakpoint handling in DCtran
(spicelib/analysis/dctran.c:375-377, 488-512, 570-597), with delmin = 1e-11 * tmax
(traninit.c:36) and minBreak = 10 * delmin (dctran.c:163). Only breakpoint times are followed: the
sources act only when the accepted time reaches a breakpoint. Reports every accepted breakpoint
whose next breakpoint is closer than 1e-12 s, the step that DCtran then tries (0.1 times that
gap), and whether that step is at most 8 * delmin (two Newton failures then end the run with
"Timestep too small" at delmin / 8, dctran.c:733, 899-913).

    python3 -I emulate.py DECK TMAX [--strtod] [--minbreak X] [--stop T]
                          [--offset NAME SECONDS] [--same-grid NAME LIKE]

--offset moves every knot of source NAME after the first by SECONDS, as if the replay had been
written on a shifted grid (formatted with %.17e and parsed again); --same-grid gives source NAME
the knot times of source LIKE. Both test cures on the real decks without rewriting them.
"""
import bisect, math, struct, sys


def ulps_apart(a, b):
    ia = struct.unpack('<q', struct.pack('<d', a))[0]
    ib = struct.unpack('<q', struct.pack('<d', b))[0]
    if ia < 0: ia = -(1 << 63) - ia
    if ib < 0: ib = -(1 << 63) - ib
    return abs(ia - ib)


def almost_equal(a, b, n):
    return a == b or ulps_apart(a, b) <= n


def inpevaluate(tok):
    """inpeval.c:21-201 for a plain number with an exponent and no scale suffix; C evaluates
    `10 * mantis + *here - '0'` left to right, adding the character code before subtracting 48."""
    s = tok; sign = 1.0
    if s[0] == '+': s = s[1:]
    elif s[0] == '-': s = s[1:]; sign = -1.0
    mant = 0.0; e1 = 0; i = 0
    while i < len(s) and s[i].isdigit():
        mant = (10 * mant + float(ord(s[i]))) - 48.0; i += 1
    if i < len(s) and s[i] == '.':
        i += 1
        while i < len(s) and s[i].isdigit():
            mant = (10 * mant + float(ord(s[i]))) - 48.0; e1 -= 1; i += 1
    e2 = 0; es = 1
    if i < len(s) and s[i] in 'eEdD':
        i += 1
        if s[i] == '+': i += 1
        elif s[i] == '-': i += 1; es = -1
        while i < len(s) and s[i].isdigit():
            e2 = 10 * e2 + ord(s[i]) - 48; i += 1
    assert i == len(s), tok
    return sign * mant * math.pow(10.0, float(e1 + es * e2))


def read_pwl(deck, parse):
    srcs = []; cur = None; final = None
    with open(deck) as f:
        for line in f:
            if 'PWL(' in line and not line.startswith('+'):
                cur = (line.split()[0], []); srcs.append(cur); continue
            if cur is not None:
                if line.startswith('+ )'): cur = None; continue
                tok = line.split()
                cur[1].append(parse(tok[1]))
            elif line.startswith('tran '):
                final = parse(line.split()[2])
    return srcs, final


class Ckt:
    def __init__(self, final, minbreak, delmin):
        self.breaks = [0.0, final]; self.minb = minbreak; self.delmin = delmin
        self.time = 0.0

    def set_break(self, t):  # cktsetbk.c:21-101
        b = self.breaks; mb = self.minb
        if almost_equal(t, self.time, 3): return
        if self.time > t: raise RuntimeError('breakpoint in the past')
        for i in range(len(b)):
            if b[i] > t:
                if b[i] - t <= mb: b[i] = t; return
                if i > 0 and t - b[i - 1] <= mb: return
                b.insert(i, t); return
        if t - b[-1] <= mb: return
        b.append(t)

    def clr_break(self):  # cktclrbk.c
        if len(self.breaks) > 2: self.breaks.pop(0)
        else: self.breaks[0] = self.breaks[1]


def main():
    a = sys.argv[1:]
    deck, tmax = a[0], float(a[1])
    parse = float if '--strtod' in a else inpevaluate
    delmin = 1e-11 * tmax
    minb = float(a[a.index('--minbreak') + 1]) if '--minbreak' in a else 10 * delmin
    srcs, final = read_pwl(deck, parse)
    names = [n for n, _ in srcs]
    for k, opt in enumerate(a):
        if opt == '--offset':
            kn = srcs[names.index(a[k + 1])][1]; dt = float(a[k + 2])
            kn[1:] = [parse(f'{x + dt:.17e}') for x in kn[1:]]
        if opt == '--same-grid':
            srcs[names.index(a[k + 1])][1][:] = srcs[names.index(a[k + 2])][1]
    if '--stop' in a: final = float(a[a.index('--stop') + 1])
    ck = Ckt(final, minb, delmin)
    bt = [0.0] * len(srcs); found = 0
    print(f'{deck}: {len(srcs)} sources, tmax {tmax}, delmin {delmin:.3g}, minbreak {minb:.3g}')
    while True:
        T = ck.time
        for s, (name, kn) in enumerate(srcs):  # VSRCaccept, PWL, no TD, no R
            if T >= bt[s]:
                if T > kn[-1]: bt[s] = final; continue
                atime = T + ck.minb
                j = bisect.bisect_right(kn, atime)
                if j < len(kn):
                    bt[s] = T + kn[j] - T
                    ck.set_break(bt[s]); bt[s] -= ck.minb
        if T > ck.breaks[0]: ck.clr_break()
        if almost_equal(T, final, 100): print('completes'); return
        b = ck.breaks
        if almost_equal(T, b[0], 100) or b[0] - T <= delmin:
            gap = b[1] - b[0]
            if gap < 1e-12:
                step = 0.1 * gap
                fatal = step / 8 <= delmin
                print(f'at {T!r}: next breakpoint {gap:.3e} s ({ulps_apart(b[0], b[1])} ulp) later,'
                      f' step {step:.3e} s{"  -> collapse" if fatal else ""}')
                found += 1
                if fatal or found > 20: return
        while (b[0] <= T + ck.minb or almost_equal(b[0], T, 100)) and b[0] < final:
            ck.clr_break()
        nxt = T + (b[0] - T)
        if any(x < nxt - 1e-12 for x in bt): print(f'warning: a source would act between {T!r} and {nxt!r}')
        ck.time = nxt


main()
