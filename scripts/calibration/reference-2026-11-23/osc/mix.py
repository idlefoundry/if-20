"""Mixer: VCO 1 LEVEL (MIX-L1-mm, mark 5 = CHK-open-r2) and VCO 2 LEVEL (MIX-L2-mm, VCO 1 LEVEL 0) laws with open
filters, MIDI 60 from 1 s to 4 s, and MIX-both-5. Level = fundamental amplitude by least squares (immune to the
floor) and rms; dB re mark 10. Harmonic shape against mark 5 shows whether anything saturates at the top marks."""
import numpy as np

from common import FS, CH, load, gates, comb_f0, harmonics, whole_periods, rms, db

F60 = 259.84


def level(stage, f_guess):
    x, row = load(stage)
    gs = gates(x)
    (a, b) = gs[0]
    s = x[int((a + 0.4) * FS):int((b - 0.02) * FS), CH['main']].astype(np.float64)
    pre = x[int(0.1 * FS):int((a - 0.05) * FS), CH['main']].astype(np.float64)
    f = comb_f0(s, f_guess, span_cents=40)
    amp, _ = harmonics(whole_periods(s - s.mean(), f), f, nh=10)
    return dict(file=row['file'], f0_hz=f, fund_dbfs=db(amp[0] / np.sqrt(2)), rms_dbfs=db(rms(s)), floor_rms_dbfs=db(rms(pre)),
                peak_dbfs=db(np.max(np.abs(s))), harmonics_db_re_fundamental=[db(v / amp[0]) for v in amp])


def law(prefix, f_guess, mark5_stage=None):
    out = {}
    for m in range(11):
        st = f'{prefix}-{m:02d}'
        if m == 5 and mark5_stage: out[m] = dict(level(mark5_stage, f_guess), stage=mark5_stage)
        else: out[m] = dict(level(st, f_guess), stage=st)
    ref = out[10]['fund_dbfs']; ref_r = out[10]['rms_dbfs']; h5 = out[5]['harmonics_db_re_fundamental']
    for m, r in out.items():
        r['fund_db_re_mark10'] = r['fund_dbfs'] - ref
        r['rms_db_re_mark10'] = r['rms_dbfs'] - ref_r
        r['amplitude_fraction_of_mark10'] = 10 ** (r['fund_db_re_mark10'] / 20)
        r['harm_shape_vs_mark5_db_h2_h6'] = [a - b for a, b in zip(r['harmonics_db_re_fundamental'][1:6], h5[1:6])]
    return out


def analyse():
    l1 = law('MIX-L1', F60, mark5_stage='CHK-open')
    l2 = law('MIX-L2', F60 * 2 ** (-36.7 / 1200))
    both = level('MIX-both-5', F60)
    x, row = load('MIX-both-5'); (a, b) = gates(x)[0]
    s = x[int((a + 0.4) * FS):int((b - 0.02) * FS), 0].astype(np.float64)
    both['rms_db_re_sum_of_powers_L1_5_L2_5'] = db(rms(s)) - 10 * np.log10(10 ** (l1[5]['rms_dbfs'] / 10) + 10 ** (l2[5]['rms_dbfs'] / 10))
    both['vco2_re_vco1_at_level5_fund_db'] = l2[5]['fund_dbfs'] - l1[5]['fund_dbfs']
    return dict(vco1_level=l1, vco2_level=l2, both_5=both,
                vco2_minus_vco1_fund_db_per_mark={m: l2[m]['fund_dbfs'] - l1[m]['fund_dbfs'] for m in range(11)})


if __name__ == '__main__':
    from common import rounded
    r = analyse()
    for k in ('vco1_level', 'vco2_level'):
        for m, q in r[k].items():
            print(k, m, q['stage'], rounded(q['fund_db_re_mark10']), rounded(q['rms_db_re_mark10']), rounded(q['amplitude_fraction_of_mark10']),
                  rounded(q['floor_rms_dbfs']), rounded(q['harm_shape_vs_mark5_db_h2_h6']))
    print(rounded(r['both_5'])); print(rounded(r['vco2_minus_vco1_fund_db_per_mark']))
