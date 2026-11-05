"""Writes the synthetic decks: two replays written as the block chain writes them (each knot the
double nearest k / 1e6 or k / 1e5 s, or k * 2^-20 and k * 2^-17 s, printed with %.17e), held from 0 s and dense only from
LO to HI, driving a 2SK94 follower and a diode; Gear order 2, reltol 1e-4, trtol 1.

    python3 -I make_decks.py   (writes the decks beside this script)
"""
import math, os

HERE = os.path.dirname(os.path.abspath(__file__))
TMAX = 5e-7
LO, HI = 0.1249, 0.1256
STOP = 0.1256


def audio(t): return 0.3 * math.sin(2 * math.pi * 551 * t)
def control(t): return -0.5 + 0.2 * math.sin(2 * math.pi * 7 * t)


def pwl(name, node, step_us, f, offset=0.0, dyadic=0, lo=LO, hi=HI):
    """Knots every step_us microseconds, or every 2^-dyadic s when dyadic is given."""
    lines = [f'{name} {node} 0 PWL(', f'+ {0.0:.17e} {f(lo):.17e}']
    step = 2.0 ** -dyadic if dyadic else step_us / 1e6
    k0, k1 = math.ceil(lo / step), math.floor(hi / step)
    for k in range(k0, k1 + 1):
        t = (k * step if dyadic else k * step_us / 1e6) + offset
        lines.append(f'+ {t:.17e} {f(t):.17e}')
    lines.append('+ )')
    return lines


def deck(title, options='', control_offset=0.0, control_us=10, dyadic=False):
    # The dyadic deck's window holds the real dyadic run's collapse (0.18029 s, D52).
    lo, hi, stop = (0.1802, 0.1804, 0.1804) if dyadic else (LO, HI, STOP)
    w = dict(lo=lo, hi=hi)
    out = [title,
           '.options method=gear maxord=2 reltol=1e-4 trtol=1' + options,
           '.model J2SK94 NJF (VTO=-4.2e-1 BETA=1.35e-2 LAMBDA=5e-3 CGS=1.111283566e-11 '
           'CGD=8.27463514e-12 PB=1e0 IS=1e-14 RD=1e0 RS=1e0 TNOM=25)',
           '.model D1S1555 D (IS=2e-9 N=1.8e0 RS=1e0 CJO=4e-12 TT=5e-9 TNOM=25)',
           'vp vp 0 15', 'vn vn 0 -15',
           'r_a audio a 1e4', 'c_a a 0 1e-9',
           'j_q4 vp a s J2SK94', 'r_s s vn 1e4', 'c_s s 0 1e-10',
           'r_b control b 1e4', 'd_b b s D1S1555', 'c_b b 0 1e-9',
           'r_c control2 s 1e5']
    out += pwl('v_audio', 'audio', 1, audio, dyadic=20 if dyadic else 0, **w)
    out += pwl('v_control', 'control', control_us, control, control_offset, 17 if dyadic else 0, **w)
    out += pwl('v_control2', 'control2', control_us, control, control_offset, 17 if dyadic else 0, **w)
    out += ['.control', 'set noaskquit', f'tran {TMAX:.12e} {stop:.12e} 0 {TMAX:.12e}',
            'rusage all', 'quit', '.endc', '.end']
    return '\n'.join(out) + '\n'


decks = {
    'decimal.cir': deck('Synthetic replays on the decimal grid'),
    'minbreak.cir': deck('Synthetic replays on the decimal grid, minbreak 1e-12', ' minbreak=1e-12'),
    'minbreak-large.cir': deck('Synthetic replays on the decimal grid, minbreak 3e-6', ' minbreak=3e-6'),
    'offset.cir': deck('Synthetic replays, control knots offset by half an audio interval',
                       control_offset=0.5e-6),
    'samegrid.cir': deck('Synthetic replays, control knots on the audio grid', control_us=1),
    'dyadic.cir': deck('Synthetic replays on the dyadic grid', dyadic=True),
}
for name, text in decks.items():
    with open(os.path.join(HERE, name), 'w') as f:
        f.write(text)
