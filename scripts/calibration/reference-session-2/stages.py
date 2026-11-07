#!/usr/bin/env python3
"""The second session at the hardware reference: its stages, for the capture project's staging script.

    stages.py                 the stage list with each take's length, by block, and the session's time
    stages.py --tier 1        only the first tier (the takes that settle the open questions)

The plan, the reasons and the owner's choices are in docs/calibration/reference-session-2-plan.md. The
format is `k2stage.py`'s (session of 2026-11-06): every stage is its departures from HOME, the same home
panel, and the staging script draws the panel mock-up with what moved from the last stage ringed in red.
The owner sets the panel, photographs it and types "go"; nothing is turned during a take. To use it, the
staging script imports STAGES and MODES from here in place of its own, and its menu-letter table gains the
new modes (EGT, EGL, EGH); the three new MIDI clips are added to the capture project first (MODES below).

Marks are printed marks, 0 to 10, as the owner reads them. Stage names: block, what is held, the mark.
"""
import sys

# the session of 2026-11-06's home panel, unchanged (k2stage.py's HOME)
HOME = dict(wave1=1, pw=5, scale1=2, porta=0, wave2=0, pitch=5, scale2=1, tune=5, lvl1=5, lvl2=0, fm_mg=0, fm_eg1=0,
            hp_cut=0, hp_peak=0, hp_mg=0, hp_eg2=0, lp_cut=10, lp_peak=0, lp_mg=0, lp_eg2=0, mg_wave=5, mg_freq=5,
            eg1_delay=0, eg1_attack=0, eg1_release=0, eg2_hold=0, eg2_attack=0, eg2_decay=0, eg2_sustain=10, eg2_release=0,
            volume=10, esp_level=0, esp_low=0, esp_high=0, esp_cv=0, esp_thr=0, sync=0, fm=0, ftype=0)

# capture modes: the existing FMARK, and three new single-note clips at MIDI 60 (beats at 120 bpm, as the others)
MODES = {
    'FMARK': dict(seconds=5, note=(1.0, 4.0), new=False, use='a filter, level or waveform held at one mark (session 1)'),
    'EGT': dict(seconds=20, note=(1.0, 9.0), new=True, use='envelope times at marks 0 to 6: an 8 s note, 11 s after it'),
    'EGL': dict(seconds=60, note=(1.0, 31.0), new=True, use='envelope times at marks 7 to 10: a 30 s note, 29 s after it'),
    'EGH': dict(seconds=30, note=(1.0, 1.1), new=True, use='EG2 HOLD: a 0.1 s note, so the hold sets how long EG2 stays up'),
}

STAGES = {}      # name: (mode, departures from HOME, what to do during the take, tier, block)
DURING_UNPLUG = 'pull the main audio cable out of the interface input 1 before go; plug it back after the chime'


def add(block, tier, name, mode, during=None, **dep):
    for k in dep:
        if k not in HOME:
            raise KeyError(k)
    dep = {k: v for k, v in dep.items() if v != HOME[k]}
    if name in STAGES:
        raise ValueError(f'duplicate stage {name}')
    STAGES[name] = (mode, dep, during, tier, block)


def snake(values, reverse):
    return list(reversed(values)) if reverse else list(values)


M = list(range(11))

# 0. The rig against the first session: the open take, as session 1's F1-HP00-pk0
add('check', 1, 'CHK-open', 'FMARK')

# 1. PEAK at every mark, at three input levels (VCO 1 LEVEL 5, 2 and 0), with LP CUTOFF at 7: separates the PEAK
#    pot's law (a small-signal Q, the same at every level) from the filter's saturation (a peak that falls as the
#    level rises). LEVEL 0 shows where the low-pass starts to oscillate on its own. Then VCO 1 LEVEL at every mark
#    at PEAK 7, which gives the saturation curve itself, and every LEVEL mark with the filters open, the LEVEL
#    pot's own law. Then the high-pass the same way at HP CUTOFF 6, at LEVEL 5 and 2.
# LEVEL 0: PEAK 6 to 10 only; below the onset (the drawn circuit's is between PEAK 7 and 8) the output is silent
for lvl, marks in ((5, M), (2, M[::-1]), (0, range(6, 11))):
    for pk in marks:
        add('peak', 1, f'PK-LP07-L{lvl}-pk{pk:02d}', 'FMARK', lp_cut=7, lp_peak=pk, lvl1=lvl)
for lvl in snake(M, True):
    add('peak', 1, f'PK-LP07-pk7-L{lvl:02d}', 'FMARK', lp_cut=7, lp_peak=7, lvl1=lvl)
for lvl in M:
    add('peak', 1, f'LVL-open-L{lvl:02d}', 'FMARK', lvl1=lvl)
for lvl, rev in ((5, True), (2, False)):
    for pk in snake(M, rev):
        add('peak', 1, f'PK-HP06-L{lvl}-pk{pk:02d}', 'FMARK', hp_cut=6, hp_peak=pk, lvl1=lvl)

# 2. The CUTOFF dials: each filter oscillating on its own (PEAK 10, VCO 1 LEVEL 0), every mark; its pitch is the
#    cutoff, mark by mark, with nothing driving it. The stops are photographed (see the plan).
for m in M:
    add('cutoff', 1, f'CUT-LP{m:02d}-self', 'FMARK', lp_cut=m, lp_peak=10, lvl1=0)
for m in snake(M, True):
    add('cutoff', 1, f'CUT-HP{m:02d}-self', 'FMARK', hp_cut=m, hp_peak=10, lvl1=0)

# 2b. FILTER TYPE REV 2 (the KLM-307 filters, D95): PEAK at every mark at LP 7 at LEVEL 5, and each LP CUTOFF
#     mark oscillating on its own, so its PEAK trims and dial can be fitted as REV 1's
for pk in M:
    add('rev2', 2, f'R2-PK-LP07-L5-pk{pk:02d}', 'FMARK', lp_cut=7, lp_peak=pk, ftype=1)
for m in snake(M, True):
    add('rev2', 2, f'R2-CUT-LP{m:02d}-self', 'FMARK', lp_cut=m, lp_peak=10, lvl1=0, ftype=1)

# 3. PW at every mark: VCO 1 PULSE
for m in M:
    add('pw', 1, f'PW-{m:02d}', 'FMARK', wave1=2, pw=m)

# 4. The envelopes' times at every mark, from the ES-6. Two knobs of one kind move together (EG1 ATTACK with
#    EG2 ATTACK; EG1 RELEASE with EG2 RELEASE): two separate circuits read on separate inputs in one take.
eg = lambda m: 'EGT' if m <= 6 else 'EGL'
for m in M:
    add('eg', 1, f'EG-attack-{m:02d}', eg(m), eg1_attack=m, eg2_attack=m)
for m in snake(M, True):
    add('eg', 1, f'EG-release-{m:02d}', eg(m), eg1_release=m, eg2_release=m)
for m in M:
    add('eg', 1, f'EG2-decay-{m:02d}', eg(m), eg2_decay=m, eg2_sustain=0)
for m in snake(M, True):
    add('eg', 2, f'EG2-sustain-{m:02d}', 'FMARK', eg2_sustain=m)
for m in M:
    add('eg', 2, f'EG2-hold-{m:02d}', 'EGH', eg2_hold=m)
for m in snake(M, True):
    add('eg', 2, f'EG1-delay-{m:02d}', eg(m), eg1_delay=m)
# EG1 at mark 0 again, last, to see whether it moves over the session
add('eg', 1, 'EG-zero-repeat', 'EGT')

# 5. The low-pass shut: the floor at LP 0 to 2 again, then with nothing in the mixer (VCO 1 LEVEL 0), then with
#    the main audio input unplugged at the interface (the recording chain's own floor while the note plays)
for m in (2, 1, 0):
    add('leak', 1, f'LEAK-LP{m:02d}', 'FMARK', lp_cut=m)
add('leak', 1, 'LEAK-LP00-L0', 'FMARK', lp_cut=0, lvl1=0)
add('leak', 1, 'LEAK-LP00-unplugged', 'FMARK', DURING_UNPLUG, lp_cut=0)

# 6. The high-pass's top end from HP 7 up: again at LEVEL 5, then at LEVEL 2 (a top end that comes back at the
#    lower level is the filter saturating), with the open take at LEVEL 2 for its reference
for m in (6, 7, 8, 9, 10):
    add('hp-top', 1, f'HPTOP-HP{m:02d}-L5', 'FMARK', hp_cut=m)
for m in (10, 9, 8, 7, 6):
    add('hp-top', 1, f'HPTOP-HP{m:02d}-L2', 'FMARK', hp_cut=m, lvl1=2)
add('hp-top', 1, 'HPTOP-open-L2', 'FMARK', lvl1=2)

# 7. The takes of 2026-11-06 that looked misset, again: HP 4 at PEAK 0 in both FILTER TYPEs, LP 10 as a 5 s take
#    (the first session's was the 22 s take), and the PEAK 7 takes with the peak on the fundamental at LEVEL 2
add('retake', 1, 'RE-F1-HP04-pk0', 'FMARK', hp_cut=4)
add('retake', 1, 'RE-F2-HP04-pk0', 'FMARK', hp_cut=4, ftype=1)
add('retake', 1, 'RE-F2-open', 'FMARK', ftype=1)
add('retake', 1, 'RE-F1-LP10-pk0', 'FMARK')
for m in (3, 4, 5):
    add('retake', 2, f'RE-F1-LP{m:02d}-pk7-L2', 'FMARK', lp_cut=m, lp_peak=7, lvl1=2)
for m in (5, 4, 3):
    add('retake', 2, f'RE-F1-HP{m:02d}-pk7-L2', 'FMARK', hp_cut=m, hp_peak=7, lvl1=2)

SETTING_SECONDS = 30      # set the panel from the picture, photograph it, type go (the first session's pace)


def summary(tier=None):
    blocks, total = {}, 0
    for name, (mode, dep, during, t, block) in STAGES.items():
        if tier and t > tier: continue
        s = MODES[mode]['seconds'] + SETTING_SECONDS
        b = blocks.setdefault(block, [0, 0]); b[0] += 1; b[1] += s; total += s
    return blocks, total


if __name__ == '__main__':
    tier = int(sys.argv[2]) if sys.argv[1:2] == ['--tier'] else None
    blocks, total = summary(tier)
    for name, (mode, dep, during, t, block) in STAGES.items():
        if tier and t > tier: continue
        print(f'{name:24s} {mode:5s} tier {t}  ' + ', '.join(f'{k} {v}' for k, v in dep.items()) + (f'  [{during}]' if during else ''))
    print()
    for b, (n, s) in blocks.items():
        print(f'{b:8s} {n:4d} takes  {s / 60:5.1f} min')
    print(f'{"total":8s} {sum(n for n, _ in blocks.values()):4d} takes  {total / 60:5.1f} min (with {SETTING_SECONDS} s to set each)')
