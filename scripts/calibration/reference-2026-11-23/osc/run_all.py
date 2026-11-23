#!/tmp/ms20ui/venv/bin/python
"""Run the oscillator / keyboard / mixer / MG / noise / voice analysis and write results.json beside this file.

    run_all.py                 every module (about 10 minutes on the Mac)
    run_all.py pw porta        only those modules; the others' sections are kept from the existing results.json

Modules: vco, pw, porta, mix, mg_noise, voices. Reads the session's takes only; writes only results.json.
"""
import datetime
import json
import sys
import time

from common import HERE, rounded, valid_takes, corrections
import vco, pw, porta, mix, mg_noise, voices

MODULES = dict(vco=vco, pw=pw, porta=porta, mix=mix, mg_noise=mg_noise, voices=voices)


def main(names):
    out_path = HERE / 'results.json'
    res = json.loads(out_path.read_text()) if out_path.exists() else {}
    for n in names:
        t = time.time()
        res[n] = rounded(MODULES[n].analyse(), 6)
        print(f'{n}: {time.time() - t:.0f} s', flush=True)
    vt = valid_takes()
    res['meta'] = dict(
        written=datetime.datetime.now().astimezone().isoformat(timespec='seconds'),
        rule='valid take per stage: the last manifest row whose file no correction marks void (valid_as starting "none")',
        corrections=[dict(file=c['file'], valid_as=c['valid_as']) for c in corrections()],
        conventions=dict(
            volts='ES-6 channels via es6-cal.json: (fs - fs_at_0V) * volts_per_fs; loaded readings (ES-6 loads EG2 OUT by 0.7 %, notes.md)',
            main_audio='dBFS of the 828ES Analog 1 input at +20 dB trim; not voltage-calibrated',
            cents_re_et_a440='cents from 12-TET with A4 = 440 Hz (the 2026-11-06 report\'s "cents from equal temperament")',
            cents_re_et_anchored_60='cents from 12-TET anchored at the same take\'s MIDI 60',
            harmonics='least-squares amplitudes at exact multiples of the comb-fitted f0, dB re the fundamental',
            duty_narrow='duty of an ideal pulse fitted to the harmonic magnitudes (narrow part, 0-0.5); duty_high_time_domain is the share above the midpoint as recorded'),
        stages_used=sorted(set(vt) & {s for m in ('VCO', 'RING', 'SYNC', 'FMSW', 'CHK', 'PW', 'PORTA', 'KBD', 'MIX', 'V') for s in vt if s.startswith(m)}),
        files={s: vt[s]['file'] for s in vt if s.split('-')[0] in ('VCO1', 'VCO2', 'RING', 'SYNC', 'FMSW', 'CHK', 'PW', 'PWM', 'PORTA', 'KBD', 'MIX',
                                                                     'V1', 'V2', 'V3', 'V4', 'V5', 'V6')})
    out_path.write_text(json.dumps(res, indent=1) + '\n')
    print('wrote', out_path)


if __name__ == '__main__':
    a = sys.argv[1:] or list(MODULES)
    bad = [n for n in a if n not in MODULES]
    if bad: sys.exit(f'unknown modules {bad}; choose from {list(MODULES)}')
    main(a)
