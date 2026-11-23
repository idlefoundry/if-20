"""Voice patches V1-V6: per note of each phrase, the KBD CV (and the MIDI note it implies), the main audio's pitch
(harmonic sum, rec23.py's method), rms and peak level, and spectral centroid. Reference only."""
import numpy as np

from common import FS, CH, load, volts, gates, notes_of, harmonic_sum_f0, rms, db, cents, et

VOICES = ['V1-bass', 'V2-lead', 'V3-sync', 'V4-ring', 'V5-pwm-wah', 'V6-noise-perc']


def centroid(s):
    F = np.abs(np.fft.rfft(s * np.hanning(len(s)))) ** 2; f = np.fft.rfftfreq(len(s), 1 / FS)
    return float(np.sum(f * F) / np.sum(F))


def voice(st):
    x, row = load(st)
    m = x[:, CH['main']].astype(np.float64); kv = volts(x, CH['kbd'])
    gs = gates(x)
    prog = sorted(notes_of(st), key=lambda n: n[1])
    off = gs[0][0] - prog[0][1]           # MIDI-to-recording offset from the first key-down
    rows = []
    for j, (k, t0, t1) in enumerate(prog):
        a = t0 + off
        b = min(t1, prog[j + 1][1]) + off if j + 1 < len(prog) else t1 + off   # legato: up to the next note
        i0, i1 = int(a * FS), int(min(b + 0.3, len(m) / FS) * FS)
        s = m[i0:i1]
        core = m[int((a + min(0.1, (b - a) / 3)) * FS):int(b * FS)]
        v = float(np.median(kv[int((a + 0.6 * (b - a)) * FS):int(b * FS)]))
        n = 60 + 12 * np.log2(v / 1.998)
        r = dict(midi=k, t_on_s=float(a), t_off_s=float(b), kbd_cv_v=v, midi_from_cv=float(n), rms_dbfs=db(rms(s)),
                 peak_dbfs=db(np.max(np.abs(s))), centroid_hz=centroid(core) if len(core) > 512 else None)
        if len(core) > 2048 and st != 'V6-noise-perc':
            f = harmonic_sum_f0(core, fmin=20)
            c = cents(f, et(k))
            r['f0_hz'] = f; r['f0_cents_re_et_of_note'] = c
            r['f0_cents_re_et_nearest_octave'] = float(c - 1200 * round(c / 1200))
        rows.append(r)
    whole = m[int(gs[0][0] * FS):]
    return dict(file=row['file'], departures=row['departures'], n_gates=len(gs), n_program_notes=len(notes_of(st)),
                rms_dbfs=db(rms(whole)), peak_dbfs=db(np.max(np.abs(m))), centroid_hz=centroid(whole), notes=rows)


def analyse():
    return {st: voice(st) for st in VOICES}


if __name__ == '__main__':
    from common import rounded
    r = analyse()
    for st, q in r.items():
        print(st, q['n_gates'], q['n_program_notes'], rounded(q['rms_dbfs']), rounded(q['peak_dbfs']), rounded(q['centroid_hz']))
        for n in q['notes'][:8]: print('   ', rounded(n))
