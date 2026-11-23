"""PW block: VCO 1 pulse duty and harmonics at each PW mark (PW-00..PW-10, MIDI 48), the PWM-ramp take (ES-3 out 2,
0 -> +5 V nominal over 1-9 s into PWM IN, PW knob 0) and a cross-check of PWM IN in V5-pwm-wah (ES-3 triangle,
0.6 Hz, 0.5-3 V, PW knob 3)."""
import numpy as np

from common import (FS, CH, ES3, load, gates, comb_f0, harmonics, whole_periods, pulse_duty_from_harmonics,
                    duty_time_domain, rms, db, volts)

F48 = 129.8
LATENCY = 12397     # samples, ES-3 output to ES-6/828ES input (CAL-1-r2 and CAL-3; CAL-2 12398)


def pw_marks():
    out = {}
    ref = None
    for m in range(11):
        st = f'PW-{m:02d}'
        x, row = load(st)
        (a, b), = gates(x)
        i0, i1 = int((a + 0.4) * FS), int((b - 0.02) * FS)
        s = x[i0:i1, CH['main']].astype(np.float64)
        f = comb_f0(s, F48, span_cents=60)
        seg = whole_periods(s - s.mean(), f)
        amp, _ = harmonics(seg, f, nh=30)
        r = dict(file=row['file'], f0_hz=f, rms_dbfs=db(rms(s)), fund_dbfs=db(amp[0] / np.sqrt(2)),
                 harmonics_db_re_fundamental=[db(v / amp[0]) for v in amp[:12]])
        d, e = pulse_duty_from_harmonics(amp, 30)
        r['duty_narrow_from_harmonics'] = d; r['duty_fit_rms_db'] = e
        r['duty_high_time_domain'] = duty_time_domain(seg)
        # an ideal pulse of duty d from +A to -A has fundamental (4A/pi) sin(pi d); relative to mark 0 that is
        # sin(pi d)/sin(pi d0): the expected fall of the fundamental if only the duty changes
        out[st] = r
    d0 = out['PW-00']['duty_narrow_from_harmonics']; f0db = out['PW-00']['fund_dbfs']
    for st, r in out.items():
        r['fund_db_re_mark0'] = r['fund_dbfs'] - f0db
        r['fund_db_expected_from_duty'] = db(np.sin(np.pi * r['duty_narrow_from_harmonics']) / np.sin(np.pi * d0))
    return out


def ramp_volts(t):
    """ES-3 out 2 at the K-2 input (metered gain/offset), with the ramp's program (rec23.py es3_signal 'ramp'),
    shifted by the output-to-input latency so t is recording time."""
    g = ES3['2']['gain']; o = ES3['2']['offset_volts']
    tt = t - LATENCY / FS
    nom = np.clip((tt - 1.0) / 8.0, 0, 1) * 5.0
    nom = np.where(tt > 10.5, np.clip(1 - (tt - 10.5) / 0.2, 0, 1) * 5.0, nom)
    return g * nom + o


def pwm_ramp():
    x, row = load('PWM-ramp')
    (a, b), = gates(x)
    m = x[:, CH['main']].astype(np.float64)
    rows = []
    for t in np.arange(a + 0.4, min(b, 10.4), 0.25):
        s = m[int(t * FS):int((t + 0.2) * FS)]
        f = comb_f0(s, F48, span_cents=40)
        amp, _ = harmonics(whole_periods(s - s.mean(), f), f, nh=20)
        d, e = pulse_duty_from_harmonics(amp, 20)
        rows.append(dict(t_s=float(t + 0.1), pwm_in_v=float(ramp_volts(t + 0.1)), f0_hz=f, duty_narrow=d, fit_rms_db=e,
                         duty_high_td=duty_time_domain(s), rms_dbfs=db(rms(s))))
    d = np.array([r['duty_narrow'] for r in rows]); v = np.array([r['pwm_in_v'] for r in rows])
    slope = float(np.polyfit(v, d, 1)[0])
    return dict(file=row['file'], frames=rows, duty_mean=float(d.mean()), duty_ptp=float(np.ptp(d)),
                duty_slope_per_volt=slope, b2_ptp_fs=float(np.ptp(x[:, CH['b2']])),
                note='ES-3 out 2 is not recorded on any input (the B2 timing copy carries out 3 = out 1, silent here); '
                     'the ramp\'s timing comes from the metered latency, its level from es3-meter.json')


def v5_pwm_check():
    """V5: VCO 1 pulse (PW 3) and VCO 2 saw (LEVEL 4) both at MIDI 48, filters swept by the MG. Least squares on both
    harmonic series in 0.4 s windows, then VCO 1's harmonic ratios folded on the ES-3 triangle's phase: a dependence
    on the phase says PWM IN acts. The filters colour the ratios, so they are not turned into a duty."""
    x, row = load('V5-pwm-wah')
    m = x[:, CH['main']].astype(np.float64)
    (a, b), = gates(x)
    # the two VCOs' frequencies from their own takes (PW-03: VCO 1 pulse at MIDI 48; VCO2-saw-8 at MIDI 48)
    pw = load('PW-03')[0]; (pa, pb), = gates(pw)
    f1 = comb_f0(pw[int((pa + 0.4) * FS):int((pb - 0.02) * FS), 0].astype(np.float64), F48, span_cents=40)
    v2 = load('VCO2-saw-8')[0]; g2 = gates(v2)[2]
    f2 = comb_f0(v2[int((g2[0] + 0.4) * FS):int((g2[1] - 0.02) * FS), 0].astype(np.float64), F48 * 2 ** (-36 / 1200), span_cents=60)
    ts = np.arange(a + 0.5, b - 0.45, 0.02); R = []
    for t in ts:
        s = m[int(t * FS):int((t + 0.4) * FS)]; tt = np.arange(len(s)) / FS
        cols = [np.ones_like(tt)]
        for f in (f1, f2):
            for h in range(1, 7): cols += [np.cos(2 * np.pi * h * f * tt), np.sin(2 * np.pi * h * f * tt)]
        c, *_ = np.linalg.lstsq(np.stack(cols, 1), s, rcond=None); amp = np.hypot(c[1:13:2], c[2:13:2])
        R.append(amp / amp[0])
    R = np.array(R); tc = ts + 0.2 - LATENCY / FS
    ph = (0.6 * tc) % 1.0
    vin = ES3['2']['gain'] * (0.5 + 2.5 * (1 - np.abs(2 * ph - 1))) + ES3['2']['offset_volts']
    bins = []
    for lo in np.arange(0, 1, 0.1):
        s = (ph >= lo) & (ph < lo + 0.1)
        bins.append(dict(phase=float(lo + 0.05), pwm_in_v=float(vin[s].mean()),
                         h2_db=db(np.mean(R[s, 1])), h3_db=db(np.mean(R[s, 2])), h4_db=db(np.mean(R[s, 3]))))
    h3 = np.array([q['h3_db'] for q in bins])
    sq = volts(x, CH['mgsq']) > 2.5; e = np.where(np.diff(sq.astype(int)) == 1)[0]
    return dict(file=row['file'], f1_hz=f1, f2_hz=f2, mg_hz=float(FS / np.mean(np.diff(e))) if len(e) > 2 else None,
                folded_on_triangle_phase=bins, h3_swing_db=float(np.ptp(h3)))


def analyse():
    return dict(marks=pw_marks(), pwm_ramp=pwm_ramp(), v5_pwm_check=v5_pwm_check())


if __name__ == '__main__':
    import json
    from common import rounded
    r = analyse()
    for st, q in r['marks'].items():
        print(st, round(q['duty_narrow_from_harmonics'] * 100, 2), round(q['duty_high_time_domain'] * 100, 1), round(q['fund_db_re_mark0'], 2),
              round(q['fund_db_expected_from_duty'], 2), round(q['duty_fit_rms_db'], 2), round(q['rms_dbfs'], 2))
    print(json.dumps(rounded({k: v for k, v in r['pwm_ramp'].items() if k != 'frames'}), indent=1))
    print(json.dumps(rounded(r['v5_pwm_check']), indent=1))
