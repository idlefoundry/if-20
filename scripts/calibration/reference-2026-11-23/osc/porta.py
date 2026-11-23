"""Portamento (PORTA-00..10) on KBD CV OUT (ES-6 A5, volts), and the keyboard's hold / priority logic (KBD-hold).

PORTA program: MIDI 48 from 0.5 s, 72 at 3 s, 48 at 9 s, off at 15 s (legato: the key change is one MIDI instant).
Each glide: start at the CV's departure, 5-90 % time, and an exponential fit v = b + (a-b) exp(-(t-t0)/tau) over the
10-95 % part, with its worst residual as a fraction of the step (small = a simple RC lag). The audio pitch during the
glide is checked against the CV for one mark (f = Hz/V law from the steady notes).
"""
import numpy as np

from common import FS, CH, load, volts, gates, comb_f0, db, cents


def glide(v, t_change, a, b, fs=FS):
    """v: CV in volts; t_change: nominal key change (s); a, b: settled start and end volts."""
    step = b - a; sgn = np.sign(step)
    i = int((t_change - 0.05) * fs)
    seg = v[i:i + int(6.0 * fs)]
    frac = (seg - a) / step
    def first(p):
        j = np.where(frac >= p)[0]; return (i + int(j[0])) / fs if len(j) else None
    t01, t05, t10, t50, t63, t90, t95 = (first(p) for p in (0.01, 0.05, 0.10, 0.5, 0.632, 0.90, 0.95))
    out = dict(start_v=float(a), end_v=float(b), t_1pct_s=t01, t5_90_ms=(t90 - t05) * 1000 if t90 and t05 else None,
               t10_90_ms=(t90 - t10) * 1000 if t90 and t10 else None, t0_to_63_ms=(t63 - t01) * 1000 if t63 and t01 else None,
               t0_to_50_ms=(t50 - t01) * 1000 if t50 and t01 else None)
    # exponential fit over 10..95 %: log of the remaining distance is linear in time
    if t10 and t95 and (t95 - t10) * fs > 8:
        j0, j1 = int(t10 * fs), int(t95 * fs)
        tt = np.arange(j0, j1) / fs; rem = (b - v[j0:j1]) / step
        ok = rem > 0.02
        p = np.polyfit(tt[ok], np.log(rem[ok]), 1)
        tau = -1 / p[0]
        model = b - step * np.exp(np.polyval(p, tt))
        out['tau_ms'] = float(tau * 1000)
        out['exp_fit_max_resid_pct_of_step'] = float(np.max(np.abs(model - v[j0:j1])) / abs(step) * 100)
        out['t5_90_over_tau'] = out['t5_90_ms'] / out['tau_ms'] if out['t5_90_ms'] else None
    return out


def porta_marks():
    out = {}
    for m in range(11):
        st = f'PORTA-{m:02d}'
        x, row = load(st); v = volts(x, CH['kbd'])
        lo1 = float(np.median(v[int(2.4 * FS):int(2.95 * FS)]))
        hi = float(np.median(v[int(8.4 * FS):int(8.95 * FS)]))
        lo2 = float(np.median(v[int(14.4 * FS):int(14.95 * FS)]))
        gs = gates(x)
        up = glide(v, 3.0, lo1, hi); dn = glide(v, 9.0, hi, lo2)
        out[st] = dict(file=row['file'], up_48_72=up, down_72_48=dn, settled_v={'48': lo1, '72': hi, '48_end': lo2},
                       gates_s=[[float(a), float(b)] for a, b in gs],
                       retrigger_gap_ms=[float((gs[i + 1][0] - gs[i][1]) * 1000) for i in range(len(gs) - 1)])
    return out


def audio_vs_cv(stage='PORTA-07'):
    """Audio pitch in 20 ms frames through the upward glide against the pitch the CV predicts (Hz/V: f = k V,
    k from the settled notes)."""
    x, row = load(stage); v = volts(x, CH['kbd']); m = x[:, CH['main']].astype(np.float64)
    f48 = comb_f0(m[int(2.0 * FS):int(2.95 * FS)], 129.8, span_cents=40)
    k = f48 / np.median(v[int(2.0 * FS):int(2.95 * FS)])
    rows = []
    for t in np.arange(3.02, 4.5, 0.06):
        s = m[int(t * FS):int((t + 0.03) * FS)]
        vc = float(np.mean(v[int(t * FS):int((t + 0.03) * FS)]))
        f = comb_f0(s, k * vc, span_cents=150, hmax=12)
        rows.append(dict(t_s=float(t + 0.015), cv_v=vc, f_audio_hz=f, f_pred_hz=k * vc, cents_audio_minus_pred=cents(f, k * vc)))
    c = np.array([r['cents_audio_minus_pred'] for r in rows])
    return dict(stage=stage, hz_per_volt=float(k), frames=rows, median_abs_cents=float(np.median(np.abs(c))), max_abs_cents=float(np.max(np.abs(c))))


def kbd_hold():
    """KBD-hold: 48 held 0.5-6.5 s; 60 added 2.5-4.5 s; 72 tapped 8.5-9.0 s; legato 60 (11.0-12.0) then 64 (11.5-13.0).
    EG1 and EG2 RELEASE 5. Reports the CV (and the MIDI note it corresponds to), the gate edges, and EG levels."""
    x, row = load('KBD-hold'); v = volts(x, CH['kbd']); eg1 = volts(x, CH['eg1']); eg2 = volts(x, CH['eg2'])
    def note_of(vv): return 60 + 12 * np.log2(vv / 1.998)
    probe = [0.4, 1.5, 2.4, 3.5, 4.4, 5.5, 6.4, 7.5, 8.4, 8.75, 9.5, 10.9, 11.25, 11.75, 12.5, 13.5, 17.5]
    samples = [dict(t_s=t, cv_v=float(np.median(v[int((t - 0.05) * FS):int((t + 0.05) * FS)])),
                    note=float(note_of(np.median(v[int((t - 0.05) * FS):int((t + 0.05) * FS)]))),
                    eg1_v=float(eg1[int(t * FS)]), eg2_v=float(eg2[int(t * FS)])) for t in probe]
    gs = gates(x)
    # CV change instants (steps > 0.1 V within 5 ms)
    dv = v[int(0.005 * FS):] - v[:-int(0.005 * FS)]
    idx = np.where(np.abs(dv) > 0.1)[0]
    changes = []
    for i in idx:
        if not changes or i / FS - changes[-1] > 0.05: changes.append(i / FS)
    return dict(file=row['file'], gates_s=[[float(a), float(b)] for a, b in gs], cv_change_times_s=[float(c) for c in changes],
                samples=samples)


def analyse():
    return dict(marks=porta_marks(), audio_vs_cv=audio_vs_cv(), kbd_hold=kbd_hold())


if __name__ == '__main__':
    import json
    from common import rounded
    r = analyse()
    for st, q in r['marks'].items():
        print(st, {k: rounded(q['up_48_72'].get(k)) for k in ('t5_90_ms', 'tau_ms', 'exp_fit_max_resid_pct_of_step', 't5_90_over_tau')},
              {k: rounded(q['down_72_48'].get(k)) for k in ('t5_90_ms', 'tau_ms', 'exp_fit_max_resid_pct_of_step')}, rounded(q['retrigger_gap_ms']))
    print(json.dumps(rounded({k: v for k, v in r['audio_vs_cv'].items() if k != 'frames'}), indent=0))
    print(json.dumps(rounded(r['kbd_hold']), indent=0))
