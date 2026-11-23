#!/tmp/ms20ui/venv/bin/python
"""Filter analysis of the 2026-11-23 K-2 MK II session: runs selfosc.py and sweeps.py on the takes, compares them
with 2026-11-06 and with the D87 build's ngspice figures, and writes results.json and curves.npz beside this file.

    /tmp/ms20ui/venv/bin/python analyse.py        (about half a minute; reads takes/, writes only here)
    /usr/bin/python3 plots.py                     (the PNGs, from curves.npz and results.json; needs matplotlib)
"""
import json
from pathlib import Path

import numpy as np

import common as C
import selfosc
import sweeps

OUT = Path(__file__).resolve().parent

# External figures, quoted with their source (not measured here):
NGSPICE_D87_SELFOSC = {   # docs/realtime/fidelity.md, "Self-oscillation (self_oscillation_pitch_matches_ngspice)":
    'source': 'ngspice, Build::REFERENCE_2026_11_06 + Trims::REFERENCE_2026_11_06 (D87), PEAK 10, docs/realtime/fidelity.md',
    'lp': {2: 52.54, 4: 276.6, 6: 1523.0, 8: 8782.0}, 'hp': {2: 48.10, 4: 242.6, 6: 1324.0, 8: 7650.0}}
REF1106_PEAK7_REV1 = {    # docs/calibration/reference-2026-11-06.md, first table (PEAK 7 peak, interpolated between harmonics)
    'source': 'reference-2026-11-06.md, "What the drawn circuit gives": reference columns',
    'lp': {5: 686.0, 6: 1519.0, 7: 3632.0, 8: 8316.0}, 'hp': {5: 576.0, 6: 1305.0, 7: 3215.0, 8: 7768.0}}
REF1106_CENTS_PER_MARK = {'source': 'reference-2026-11-06.md / D86: PEAK 7 peaks, marks 5 to 8', 'lp': 1447, 'hp': 1507,
                          'rev2_lp_6_8': 1423, 'rev2_hp_6_8': 1510, 'circuit_drawn_lp': 1326, 'circuit_drawn_hp': 1332,
                          'circuit_d87_lp': 1439, 'circuit_d87_hp': 1446}
REF1106_HP7_TOP = {'source': 'reference-2026-11-06.md, "Still differs": above 8 kHz at HP 7 (VCO saw drive)',
                   'reference_db': -8.1, 'circuit_small_db': -1.0, 'circuit_driven_db': -1.8}


def cents(a, b):
    return float(1200 * np.log2(b / a))


def ref1106_corners():
    """-10 dB and -3 dB corners of every 2026-11-06 take, from its harmonic responses (filters.json), the first fall
    from the passband side, interpolated on log frequency (2026-11-06's own convention for the corner is -10 dB)."""
    d = json.loads((C.REF1106 / 'filters.json').read_text())
    out = {}
    for t in d['takes']:
        r = np.array(t['response_db']) if t['response_db'] else None
        key = f"{t['filter_type']}|{t['kind']}|{t['mark']}|{t['peak']}"
        if r is None or len(r) < 3:
            out[key] = dict(stage=t['stage'], f10='no usable harmonics', f3=None); continue
        f, g = r[:, 0], r[:, 1]
        if t['kind'] == 'hp':
            f, g = f[::-1], g[::-1]
        res = {}
        for lvl in (-3, -10):
            c = None
            if g[0] < lvl:
                c = 'below first harmonic' if t['kind'] == 'lp' else 'above last harmonic'
            else:
                for i in range(len(g) - 1):
                    if g[i] >= lvl > g[i + 1]:
                        u = (g[i] - lvl) / (g[i] - g[i + 1])
                        c = round(float(np.exp(np.log(f[i]) + u * (np.log(f[i + 1]) - np.log(f[i])))), 1); break
                if c is None:
                    c = 'beyond harmonics'
            res[f'f{-lvl}'] = c
        out[key] = dict(stage=t['stage'], **res)
    rv = json.loads((C.REF1106 / 'rev2_vs_rev1.json').read_text())
    peaks = {}
    for m in rv['marks']:
        for rev in ('REV 1', 'REV 2'):
            p = m[rev]['peak7']
            peaks[f"{rev}|{m['kind']}|{m['mark']}"] = None if p is None else dict(hz=round(p['hz'], 1), height_db=round(p['height_db'], 2), edge=p['edge'])
    return out, peaks


def dial_law(so, kind, rev):
    pts = {}
    for k, d in so.items():
        if d['kind'] == kind and d['rev'] == rev and d['oscillating'] and not d['near_nyquist']:
            pts[d['mark']] = d['f0_hz']
    marks = sorted(pts)
    steps = {f'{a}-{b}': round(cents(pts[a], pts[b]) / (b - a), 0) for a, b in zip(marks[:-1], marks[1:])}
    law = dict(f0_by_mark=pts, cents_per_mark_steps=steps)
    for a, b in ((5, 8), (2, 8), (6, 8), (4, 8)):
        if a in pts and b in pts:
            law[f'cents_per_mark_{a}_{b}'] = round(cents(pts[a], pts[b]) / (b - a), 0)
    m = np.array([x for x in marks if 2 <= x <= 8]); y = np.log2([pts[x] for x in m])
    if len(m) >= 3:
        a, b = np.polyfit(m, y, 1)
        law['fit_2_8'] = dict(cents_per_mark=round(float(a * 1200), 1), hz_at_mark5=round(float(2 ** (a * 5 + b)), 1),
                              resid_cents={int(x): round(float((yy - (a * x + b)) * 1200), 0) for x, yy in zip(m, y)})
    return law


def saw_equivalent(open_db_fs_per_volt):
    v = C.valid_files(); row = v['CHK-open']
    x = C.read_take(row); m = x[int(1.5 * C.FS):int(3.8 * C.FS), 0].astype(np.float64); m -= m.mean()
    n = len(m); P = np.abs(np.fft.rfft(m * np.hanning(n))) ** 2; f = np.fft.rfftfreq(n, 1 / C.FS)
    i0 = int(np.argmax(np.where((f > 200) & (f < 320), P, 0))); f0 = f[i0]
    tot = float(np.sqrt(np.mean(m ** 2)))
    g = 10 ** (open_db_fs_per_volt / 20)

    def harm_vpp(k):
        mm = (f > k * f0 - 6) & (f < k * f0 + 6)
        e = P[mm].sum() / P.sum() * tot ** 2          # this harmonic's share of the total power
        return round(float(np.sqrt(e) * 2 * np.sqrt(2) / g), 4)
    return dict(take=row['stage'], file=row['file'], f0_hz=round(float(f0), 2), main_rms_dbfs=round(C.db(tot), 2),
                note='EXT-IN-equivalent volts p-p of each saw harmonic through the open path (REV 1, 0.3 V p-p mid-band gain); '
                     'valid as a drive comparison only if the VCO and EXT SIGNAL IN reach the filters at the same point',
                harmonic_vpp={k: harm_vpp(k) for k in (1, 2, 3, 4, 5, 6, 8, 12, 14, 30, 32)})


def main():
    so = selfosc.run()
    sw, curves = sweeps.run()
    corners1106, peaks1106 = ref1106_corners()
    T = sw['takes']

    laws = {'REV 1 LP': dial_law(so, 'lp', 1), 'REV 1 HP': dial_law(so, 'hp', 1), 'REV 2 LP': dial_law(so, 'lp', 2)}
    # REV 2 against REV 1 (LP), per mark
    r1 = laws['REV 1 LP']['f0_by_mark']; r2 = laws['REV 2 LP']['f0_by_mark']
    rev2_vs_rev1 = {m: round(cents(r1[m], r2[m]), 0) for m in sorted(set(r1) & set(r2))}
    # against the D87 build (ngspice)
    vs_ngspice = {}
    for kind, lab in (('lp', 'REV 1 LP'), ('hp', 'REV 1 HP')):
        vs_ngspice[kind] = {m: dict(k2_hz=laws[lab]['f0_by_mark'].get(m), ngspice_hz=f,
                                    ngspice_minus_k2_cents=round(cents(laws[lab]['f0_by_mark'][m], f), 0) if m in laws[lab]['f0_by_mark'] else None)
                            for m, f in NGSPICE_D87_SELFOSC[kind].items()}
    # against 2026-11-06's PEAK 7 peaks (REV 1, marks 5-8; REV 2 even marks)
    vs_1106_peak = {}
    for kind, lab in (('lp', 'REV 1 LP'), ('hp', 'REV 1 HP')):
        vs_1106_peak[kind] = {m: dict(selfosc_hz=laws[lab]['f0_by_mark'].get(m), peak7_1106_hz=f,
                                      peak7_1106_minus_selfosc_cents=round(cents(laws[lab]['f0_by_mark'][m], f), 0) if m in laws[lab]['f0_by_mark'] else None)
                              for m, f in REF1106_PEAK7_REV1[kind].items()}

    # sweep cross-checks per take: this session's PEAK 7 peak and PEAK 0 corners vs self-osc and vs 2026-11-06
    cross = []
    for n, t in T.items():
        lv = t['levels']['0.3Vpp']; kind, rev, mark, pk = t['kind'], t['rev'], t['mark'], t['peak']
        so_key = [k for k, d in so.items() if d['kind'] == kind and d['rev'] == rev and d['mark'] == mark and d['oscillating']]
        f_so = so[so_key[0]]['f0_hz'] if so_key else None
        row = dict(take=n, kind=kind, rev=rev, mark=mark, peak=pk, selfosc_hz=f_so, selfosc_take=so_key[0] if so_key else None)
        c = lv['corners']
        row['f3_pb'] = c['f3_pb']; row['f10_open'] = c['f10_open']
        if pk == 7 and not lv['peak']['at_band_edge']:
            row['peak_hz'] = lv['peak']['hz']; row['peak_re_pb_db'] = lv['peak']['re_passband_db']
            if f_so: row['peak_minus_selfosc_cents'] = round(cents(f_so, lv['peak']['hz']), 0)
            p6 = peaks1106.get(f"REV {rev}|{kind}|{mark}")
            if p6 and not p6['edge']:
                row['peak7_1106_hz'] = p6['hz']; row['peak7_1106_height_db'] = p6['height_db']
                row['peak_1106_minus_now_cents'] = round(cents(lv['peak']['hz'], p6['hz']), 0)
        if pk == 0:
            if f_so and isinstance(c['f3_pb'], float): row['f3pb_minus_selfosc_cents'] = round(cents(f_so, c['f3_pb']), 0)
            k6 = corners1106.get(f"REV {rev}|{kind}|{mark}|0")
            if k6:
                row['f10_1106'] = k6.get('f10'); row['f3_1106'] = k6.get('f3')
                if isinstance(k6.get('f10'), float) and isinstance(c['f10_open'], float):
                    row['f10_1106_minus_now_cents'] = round(cents(c['f10_open'], k6['f10']), 0)
        cross.append(row)

    # output level at the resonant peak (main dBFS rms of the sine there) against the self-oscillation's level
    peak_vs_selfosc = []
    for n, t in T.items():
        if t['peak'] != 7 or t['self_oscillating_in_quiet_stretch']:
            continue
        so_key = [k for k, d in so.items() if d['kind'] == t['kind'] and d['rev'] == t['rev'] and d['mark'] == t['mark'] and d['oscillating'] and not d['near_nyquist']]
        row = dict(take=n, selfosc_fund_dbfs=so[so_key[0]]['fund_rms_dbfs'] if so_key else None)
        for lv, vpp in (('0.3Vpp', 0.3), ('2Vpp', 2.0)):
            pk = t['levels'][lv]['peak']
            if pk['at_band_edge']:
                continue
            i = int(np.argmin(abs(curves['grid_hz'] - pk['hz'])))
            out = 20 * np.log10(vpp / (2 * np.sqrt(2))) + float(curves[f'{n}|{lv}|Habsdb'][i])
            row[f'peak_out_dbfs_{lv}'] = round(out, 2)
            if row['selfosc_fund_dbfs'] is not None:
                row[f'peak_out_minus_selfosc_db_{lv}'] = round(out - row['selfosc_fund_dbfs'], 2)
        peak_vs_selfosc.append(row)

    # the 2026-11-06 drive (VCO 1 saw, LEVEL 5, MIDI 60) expressed as EXT SIGNAL IN volts through the open path:
    # CHK-open-r2 is that panel and program again on this rig (same main input and trim)
    saw = saw_equivalent(sw['open_path']['REV 1 0.3Vpp']['midband_db_fs_per_volt'])

    # PEAK law at CUTOFF 6 (REV 1): peak height, fitted Q, and the quiet-stretch tone, PEAK 0 to 10, both levels;
    # 1/Q against the mark extrapolated to 0 estimates where the filter starts to oscillate by itself
    peak_law = {}
    for kind, K in (('lp', 'LP'), ('hp', 'HP')):
        rows = {}
        for pk in range(11):
            n = f'SW-{K}06-pk{pk}'
            t = T[n]
            rows[pk] = dict(take=n, oscillates_alone=t['self_oscillating_in_quiet_stretch'],
                            alone_tone=dict(hz=t['quiet_stretch_tone']['f0_hz'], fund_dbfs=t['quiet_stretch_tone']['fund_rms_dbfs']) if t['self_oscillating_in_quiet_stretch'] else None,
                            **{f'{lv}': dict(peak_hz=t['levels'][lv]['peak']['hz'], peak_re_passband_db=t['levels'][lv]['peak']['re_passband_db'],
                                             fit_q=(t['levels'][lv]['fit2'] or {}).get('q'), fit_fc_hz=(t['levels'][lv]['fit2'] or {}).get('fc_hz'))
                               for lv in ('0.3Vpp', '2Vpp')})
        use = [pk for pk in range(3, 11) if not rows[pk]['oscillates_alone'] and rows[pk]['0.3Vpp']['fit_q']]
        m = np.array(use); iq = np.array([1 / rows[pk]['0.3Vpp']['fit_q'] for pk in use])
        a, b = np.polyfit(m, iq, 1)
        first_osc = min([pk for pk in rows if rows[pk]['oscillates_alone']], default=None)
        peak_law[K] = dict(marks=rows, inv_q_fit=dict(marks_used=use, per_mark=round(float(a), 4), at_0=round(float(b), 3),
                                                      zero_at_mark=round(float(-b / a), 2)),
                           first_peak_mark_oscillating_alone=first_osc)

    res = dict(
        about='Filter measurements, K-2 MK II session 2026-11-23 (analysis/filter/analyse.py). Frequencies in Hz; '
              'levels in dB; main audio in dBFS (trim +20 dB, not voltage-calibrated); responses re the open take of '
              'the same FILTER TYPE at the same drive level unless named otherwise.',
        selfosc=so, dial_law=laws, rev2_minus_rev1_selfosc_cents=rev2_vs_rev1,
        selfosc_vs_ngspice_d87=dict(source=NGSPICE_D87_SELFOSC['source'], **vs_ngspice),
        selfosc_vs_1106_peak7=dict(source=REF1106_PEAK7_REV1['source'], **vs_1106_peak),
        ref1106_cents_per_mark=REF1106_CENTS_PER_MARK, ref1106_hp7_top=REF1106_HP7_TOP,
        ref1106_corners_from_filters_json=corners1106, ref1106_peak7_from_rev2_vs_rev1_json=peaks1106,
        sweeps=sw, cross_checks=cross, peak_output_vs_selfosc=peak_vs_selfosc, peak_law_cutoff6=peak_law, saw_drive_equivalent=saw)
    (OUT / 'results.json').write_text(json.dumps(res, indent=1, default=lambda o: o.item() if hasattr(o, 'item') else str(o)))
    np.savez_compressed(OUT / 'curves.npz', **{k.replace('|', '__'): v for k, v in curves.items()})
    print('wrote', OUT / 'results.json', 'and curves.npz')


if __name__ == '__main__':
    main()
