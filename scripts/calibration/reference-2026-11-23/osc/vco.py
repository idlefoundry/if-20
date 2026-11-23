"""VCO block: pitch per SCALE note, tracking, KBD CV law, scales, VCO2 detune, waveform metrics, ring, sync, FM switch,
VCO 1 NOISE, the open take (CHK-open-r2 / CHK-open-end) and its 2026-11-06 counterpart.

    vco.py            prints a summary; run_all.py collects analyse() into results.json
"""
import json
from pathlib import Path

import numpy as np
import soundfile as sf

from common import (FS, F60_ROUGH, SESSION, CH, load, volts, gates, notes_of, comb_f0, harmonics, whole_periods,
                    pulse_duty_from_harmonics, duty_time_domain, fold_period, rms, db, cents, et, welch_psd,
                    valid_takes, manifest_rows, _read)

SCALE_TAKES = {  # stage: (vco, wave, footage multiplier re 8')
    'VCO1-tri-32': (1, 'tri', 0.25), 'VCO1-tri-4': (1, 'tri', 2), 'VCO1-saw-32': (1, 'saw', 0.25),
    'VCO1-saw-8': (1, 'saw', 1), 'VCO1-saw-4': (1, 'saw', 2), 'VCO1-pulse-8': (1, 'pulse', 1),
    'VCO2-saw-8': (2, 'saw', 1), 'VCO2-saw-4': (2, 'saw', 2), 'VCO2-saw-2': (2, 'saw', 4),
    'VCO2-square-8': (2, 'square', 1), 'VCO2-pulse-8': (2, 'pulse', 1),
}
VCO2_ROUGH = 2 ** (-36 / 1200)    # notes.md: VCO2 about 36 cents flat at PITCH centre (search start only)
NH = 20
PRIOR_DOCS = Path('/private/tmp/claude-501/-Users-idlewile-Code-MS20-Reference-2026-11-06/'
                  '3d27db9c-7f49-4ac5-be54-225245ccfd07/scratchpad/ms20docs/docs/calibration/reference-2026-11-06')
PROJECT = SESSION.parent       # the 2026-11-06 capture project (receipts, media, tracks)


def note_windows(x, notes, settle=0.4, tail=0.02):
    """Pair the program's notes with the key-down intervals seen on KBD TRIG; window = gate on + settle .. off - tail."""
    gs = gates(x)
    out = []
    for (k, t0, t1), (a, b) in zip(notes, gs):
        out.append((k, a, b, int((a + settle) * FS), int((b - tail) * FS)))
    return out


def measure_note(x, k, i0, i1, f_guess, nh=NH, span=120):
    m = x[i0:i1, CH['main']].astype(np.float64)
    f = comb_f0(m, f_guess, span_cents=span)
    seg = whole_periods(m - m.mean(), f)
    amp, ph = harmonics(seg, f, nh=nh)
    kv = float(np.median(volts(x, CH['kbd'])[i0:i1]))
    return dict(midi=k, f0_hz=f, cents_re_et_a440=cents(f, et(k)), kbd_cv_v=kv,
                rms_dbfs=db(rms(m)), peak_dbfs=db(np.max(np.abs(m))),
                harmonics_db_re_fundamental=[db(a / amp[0]) for a in amp], fund_dbfs=db(amp[0] / np.sqrt(2))), seg, f, amp


def tracking(rows):
    """Cents vs ET anchored at the take's own MIDI 60, octave sizes and a straight-line fit of cents per octave."""
    by = {r['midi']: r for r in rows}
    f60 = by[60]['f0_hz']
    for r in rows:
        r['cents_re_et_anchored_60'] = cents(r['f0_hz'], f60 * 2 ** ((r['midi'] - 60) / 12))
    ks = sorted(by)
    octs = {f'{a}-{b}': cents(by[b]['f0_hz'], by[a]['f0_hz']) * 12 / (b - a) for a, b in zip(ks, ks[1:])}
    def fit(sel):
        kk = np.array([k for k in ks if k in sel]); c = np.array([1200 * np.log2(by[k]['f0_hz']) for k in kk])
        p = np.polyfit(kk / 12, c, 1); return float(p[0])
    return dict(octave_cents_per_12_semitones=octs, fit_cents_per_octave_24_88=fit(ks),
                fit_cents_per_octave_36_84=fit([36, 48, 60, 72, 84]), stretch_cents_per_octave_36_84=fit([36, 48, 60, 72, 84]) - 1200)


def wave_metrics(wave, seg, f, amp):
    h = np.arange(1, len(amp) + 1); L = 20 * np.log10(amp / amp[0])
    out = {}
    if wave == 'saw':
        out['dev_from_ideal_saw_db_h2_h10'] = [float(L[i] + 20 * np.log10(h[i])) for i in range(1, min(10, len(amp)))]
        fp = fold_period(seg, f, 960)
        # the reset: the largest one-bin step of the folded period; its 10-90 % duration in microseconds
        d = np.diff(np.r_[fp, fp[0]]); j = int(np.argmax(np.abs(d)))
        out['reset_direction'] = 'falling' if d[j] < 0 else 'rising'
    if wave == 'tri':
        fp = fold_period(seg, f, 960)
        imax, imin = int(np.argmax(fp)), int(np.argmin(fp))
        rise = ((imax - imin) % 960) / 960
        out['rise_fraction_of_period'] = float(rise)
        out['even_harmonics_db'] = [float(L[i]) for i in (1, 3, 5) if i < len(L)]
        out['odd_vs_ideal_tri_db_h3_h5_h7'] = [float(L[i] + 40 * np.log10(h[i])) for i in (2, 4, 6) if i < len(L)]
    if wave in ('pulse', 'square'):
        hmax = int(min(len(amp), max(8, 6000 // f)))
        d, e = pulse_duty_from_harmonics(amp, hmax)
        out['duty_narrow_from_harmonics'] = d; out['duty_fit_rms_db'] = e
        out['duty_high_time_domain'] = duty_time_domain(seg)
        out['narrow_width_us'] = d / f * 1e6
    return out


def scale_takes():
    res = {}
    for st, (vco, wave, mult) in SCALE_TAKES.items():
        x, row = load(st)
        rows = []
        for k, a, b, i0, i1 in note_windows(x, notes_of(st)):
            fg = F60_ROUGH * 2 ** ((k - 60) / 12) * mult * (VCO2_ROUGH if vco == 2 else 1)
            r, seg, f, amp = measure_note(x, k, i0, i1, fg)
            r.update(wave_metrics(wave, seg, f, amp))
            rows.append(r)
        res[st] = dict(file=row['file'], vco=vco, wave=wave, footage_re_8=mult, notes=rows, tracking=tracking(rows),
                       hz_per_volt=hz_per_volt_fit(rows))
        if wave == 'pulse':
            res[st]['duty_vs_freq_fit_48_88'] = duty_fit(rows)
    return res


def hz_per_volt_fit(rows):
    """The VCO against its own CV: f = k V + c over every note (least squares weighted to relative error), with the
    worst residual in cents. KBD CV OUT is what the VCO is driven by (Hz/V), so this separates the VCO's law from
    the keyboard's."""
    V = np.array([r['kbd_cv_v'] for r in rows]); f = np.array([r['f0_hz'] for r in rows])
    w = 1 / f
    A = np.stack([V * w, w], 1); (k, c), *_ = np.linalg.lstsq(A, f * w, rcond=None)
    res = 1200 * np.log2(f / (k * V + c))
    ratio = f / V
    return dict(k_hz_per_v=float(k), c_hz=float(c), max_resid_cents=float(np.max(np.abs(res))),
                resid_cents={r['midi']: float(x) for r, x in zip(rows, res)},
                f_over_v={r['midi']: float(q) for r, q in zip(rows, ratio)})


def duty_fit(rows):
    """Narrow duty against frequency, MIDI 48-88: d = d0 + f * t0 (a fixed time t0 added to the narrow part)."""
    sel = [r for r in rows if r['midi'] >= 48]
    f = np.array([r['f0_hz'] for r in sel]); d = np.array([r['duty_narrow_from_harmonics'] for r in sel])
    p = np.polyfit(f, d, 1)
    return dict(d0=float(p[1]), t0_us=float(p[0] * 1e6), max_resid=float(np.max(np.abs(np.polyval(p, f) - d))))


def superseded_tri32():
    """VCO1-tri-32.wav (superseded: old program 36..96; notes 36..84 good per the correction row) as a repeat."""
    rows = [r for r in manifest_rows() if r.get('file') == 'takes/VCO1-tri-32.wav' and r.get('kind') is None]
    if not rows: return None
    r = rows[-1]; x = _read(SESSION / r['file'])
    out = []
    for k, a, b, i0, i1 in note_windows(x, [tuple(n) for n in r['program']['notes']]):
        if k > 84: continue
        rr, *_ = measure_note(x, k, i0, i1, F60_ROUGH * 2 ** ((k - 60) / 12) * 0.25)
        out.append(dict(midi=k, f0_hz=rr['f0_hz']))
    return dict(file=r['file'], notes=out)


def kbd_cv_law(scale):
    """KBD CV OUT volts per note from every SCALE take (median), Hz/V check: V = V60 * 2^((n-60)/12)."""
    per = {}
    for st, d in scale.items():
        for r in d['notes']: per.setdefault(r['midi'], []).append(r['kbd_cv_v'])
    ks = sorted(per); v = {k: float(np.median(per[k])) for k in ks}
    spread = {k: float(np.ptp(per[k]) * 1000) for k in ks}
    kk = np.array(ks); lv = np.log2([v[k] for k in ks])
    p = np.polyfit((kk - 60) / 12, lv, 1)
    # against the nominal Hz/V law, 1 V at MIDI 48 (0.25 V at 24, 2 V at 60, 8 V at 84): V = g * nominal + o
    nom = 2.0 ** ((kk - 48) / 12); meas = np.array([v[k] for k in ks])
    g, o = np.polyfit(nom, meas, 1)
    return dict(volts_per_note=v, spread_mv_across_takes=spread,
                vs_nominal_1v_at_48=dict(gain=float(g), offset_mv=float(o * 1000),
                                         resid_mv={k: float((m - (g * n + o)) * 1000) for k, n, m in zip(ks, nom, meas)},
                                         error_mv={k: float((m - n) * 1000) for k, n, m in zip(ks, nom, meas)}),
                doubling_per_octave_fit=float(2 ** p[0]), v_at_60_fit=float(2 ** p[1]),
                cents_dev_from_exact_doubling={k: float(1200 * (np.log2(v[k] / v[60]) - (k - 60) / 12)) for k in ks},
                vco1_8ft_hz_per_volt={r['midi']: r['f0_hz'] / r['kbd_cv_v'] for r in scale['VCO1-saw-8']['notes']})


def scale_ratios(scale):
    def f(st): return {r['midi']: r['f0_hz'] for r in scale[st]['notes']}
    v18, v28 = f('VCO1-saw-8'), f('VCO2-saw-8')
    out = {}
    for st, mult in (('VCO1-saw-32', 0.25), ('VCO1-saw-4', 2), ('VCO1-tri-32', 0.25), ('VCO1-tri-4', 2), ('VCO1-pulse-8', 1)):
        g = f(st); out[st + '_vs_VCO1-saw-8_cents'] = {k: cents(g[k], v18[k] * mult) for k in g}
    for st, mult in (('VCO2-saw-4', 2), ('VCO2-saw-2', 4), ('VCO2-square-8', 1), ('VCO2-pulse-8', 1)):
        g = f(st); out[st + '_vs_VCO2-saw-8_cents'] = {k: cents(g[k], v28[k] * mult) for k in g}
    out['VCO2-saw-8_vs_VCO1-saw-8_cents'] = {k: cents(v28[k], v18[k]) for k in v18}
    return out


def relative_levels(scale):
    """Each wave's rms against VCO 1 saw 8' at the same note (dB), as 2026-11-06 compared them at LEVEL 5."""
    ref = {r['midi']: r['rms_dbfs'] for r in scale['VCO1-saw-8']['notes']}
    out = {}
    for st in ('VCO1-tri-4', 'VCO1-pulse-8', 'VCO2-saw-8', 'VCO2-square-8', 'VCO2-pulse-8'):
        g = {r['midi']: r['rms_dbfs'] for r in scale[st]['notes']}
        out[st] = {k: g[k] - ref[k] for k in (48, 60, 72)}
    return out


def ring_sync_fm(scale):
    """Spectral components at each note. RING: VCO2 fundamental f2 and its harmonics with sidebands at k*f1;
    f1 from VCO1-saw-8 at the same note; f2 found as the strongest line not on f1's harmonic grid."""
    f1s = {r['midi']: r['f0_hz'] for r in scale['VCO1-saw-8']['notes']}
    f2home = {r['midi']: r['f0_hz'] for r in scale['VCO2-saw-8']['notes']}
    out = {}
    for st in ('RING-p2', 'RING-p5', 'RING-p5-vco1pulse', 'SYNC-p3', 'FMSW-p3'):
        x, row = load(st)
        rows = []
        for k, a, b, i0, i1 in note_windows(x, notes_of(st), settle=0.2):
            m = x[i0:i1, 0].astype(np.float64); m -= m.mean()
            N = len(m); nf = 8 * N
            F = np.abs(np.fft.rfft(m * np.hanning(N), nf)); fr = np.fft.rfftfreq(nf, 1 / FS)
            f1 = f1s[k]
            def line(fq, bw=None):
                bw = bw or max(3.0, 0.004 * fq)
                s = (fr > fq - bw) & (fr < fq + bw)
                return float(F[s].max()) if s.any() else 0.0
            r = dict(midi=k, f1_vco1_hz=f1, rms_dbfs=db(rms(m)))
            if st.startswith('RING') or st.startswith('FMSW'):
                # strongest peak above 30 Hz that is not within 1 % of a harmonic of f1 (FMSW: VCO2 alone, strongest peak)
                s = fr > 30
                cand = np.where(s)[0]
                order = cand[np.argsort(F[cand])[::-1]]
                f2 = None
                for i in order[:200]:
                    q = fr[i] / f1
                    if st.startswith('FMSW') or abs(q - round(q)) > 0.03:
                        f2 = float(fr[i]); break
                # refine f2 with the comb over its own harmonic series where it is a pure tone (FMSW)
                if st.startswith('FMSW'):
                    f2 = comb_f0(m, f2, span_cents=30)
                    amp, _ = harmonics(whole_periods(m, f2), f2, nh=12)
                    r['harmonics_db_re_fundamental'] = [db(v / amp[0]) for v in amp]
                    r['harmonics_db_re_vco2_saw_ideal'] = [db(v / amp[0]) + 20 * np.log10(i + 1) for i, v in enumerate(amp)]
                r['f2_vco2_hz'] = f2
                r['f2_cents_re_vco2_pitch_centre'] = cents(f2, f2home[k])
                r['f2_ratio_re_vco2_pitch_centre'] = f2 / f2home[k]
                if st.startswith('RING'):
                    ref = line(f2)
                    comp = {}
                    for h2 in (1, 3):
                        for kk in range(-4, 5):
                            fq = h2 * f2 + kk * f1
                            if 20 < abs(fq) < 20000:
                                comp[f'{h2}f2{kk:+d}f1'] = db(line(abs(fq)) / ref)
                    comp['f1'] = db(line(f1) / ref); comp['2f2'] = db(line(2 * f2) / ref)
                    r['components_db_re_f2'] = comp
            if st.startswith('SYNC'):
                f = comb_f0(m, f1, span_cents=30)
                amp, _ = harmonics(whole_periods(m, f), f, nh=20)
                r['f0_hz'] = f; r['f0_cents_re_vco1'] = cents(f, f1)
                L = [db(v / amp.max()) for v in amp]
                r['harmonics_db_re_strongest'] = L
                r['strongest_harmonic'] = int(np.argmax(amp) + 1)
            rows.append(r)
        out[st] = dict(file=row['file'], notes=rows)
    # the ring's VCO1 WAVE independence: line-by-line difference of RING-p5 and RING-p5-vco1pulse
    a = out['RING-p5']['notes']; b = out['RING-p5-vco1pulse']['notes']
    diff = []
    for ra, rb in zip(a, b):
        d = [abs(ra['components_db_re_f2'][c] - rb['components_db_re_f2'][c]) for c in ra['components_db_re_f2']
             if ra['components_db_re_f2'][c] > -50]
        diff.append(dict(midi=ra['midi'], max_abs_diff_db_components_above_minus50=max(d), rms_diff_db=ra['rms_dbfs'] - rb['rms_dbfs']))
    out['ring_vco1_wave_independence'] = diff
    return out


def noise_wave():
    x, row = load('VCO1-noise')
    (k, a, b, i0, i1), = note_windows(x, notes_of('VCO1-noise'))
    m = x[i0:i1, 0].astype(np.float64)
    f, p = welch_psd(m, 4096)
    bands = {}
    for fc in (63, 125, 250, 500, 1000, 2000, 4000, 8000, 16000):
        s = (f >= fc / np.sqrt(2)) & (f < fc * np.sqrt(2)); bands[fc] = float(10 * np.log10(np.sum(p[s]) * (f[1] - f[0])))
    s = (f > 100) & (f < 10000)
    slope = np.polyfit(np.log2(f[s]), 10 * np.log10(p[s]), 1)[0]
    ref = load('CHK-open')[0]
    (k2, a2, b2, j0, j1), = note_windows(ref, notes_of('CHK-open'))
    return dict(file=row['file'], rms_dbfs=db(rms(m)), rms_re_saw_8_chk_open_db=db(rms(m)) - db(rms(ref[j0:j1, 0])),
                octave_band_dbfs=bands, slope_db_per_octave_100_10k=float(slope))


def open_take(stage, x=None, row=None):
    if x is None: x, row = load(stage)
    (k, a, b, i0, i1), = note_windows(x, [(60, 1.0, 4.0)])
    r, seg, f, amp = measure_note(x, k, i0, i1, F60_ROUGH)
    r.update(wave_metrics('saw', seg, f, amp))
    r['file'] = row['file'] if row else None
    r['gate_s'] = [a, b]
    return r


def prior_open_take():
    """2026-11-06 F1-HP00-pk0 (the home panel at MIDI 60, the open take CHK-open repeats): main audio from the
    capture project's media (track 'K2 Main Audio'), KBD CV from ADAT A 5. Measured with this file's code."""
    rec = None
    for p in sorted((PROJECT / 'capture-receipts').glob('*.json')):
        j = json.loads(p.read_text())
        if j.get('label', '').startswith('F1-HP00-pk0'): rec = (p, j)
    if rec is None: return None
    p, j = rec
    tracks = {}
    for t in (PROJECT / 'tracks').glob('*.toml'):
        for line in t.read_text().splitlines():
            if line.startswith('name'): tracks[t.stem] = line.split('=', 1)[1].strip().strip('"')
    media = {m['track']: m['path'] for m in j['result']['recorded']['media']}
    main = [tid for tid, nm in tracks.items() if nm == 'K2 Main Audio'][0]
    a5 = [tid for tid, nm in tracks.items() if nm == 'ADAT A 5'][0]
    xm, fs = sf.read(str(PROJECT / media[main]), dtype='float32'); kv, _ = sf.read(str(PROJECT / media[a5]), dtype='float32')
    xm = xm if xm.ndim == 1 else xm[:, 0]; kv = kv if kv.ndim == 1 else kv[:, 0]
    # gate: the 2026-11-06 program FMARK, MIDI 60 from 1 s to 4 s; window 1.4..3.98 s as here
    i0, i1 = int(1.4 * FS), int(3.98 * FS)
    m = xm[i0:i1].astype(np.float64)
    f = comb_f0(m, F60_ROUGH, span_cents=60)
    seg = whole_periods(m - m.mean(), f); amp, _ = harmonics(seg, f, nh=NH)
    return dict(receipt=p.name, media=media[main], f0_hz=f, cents_re_et_a440=cents(f, et(60)), rms_dbfs=db(rms(m)),
                peak_dbfs=db(np.max(np.abs(m))), harmonics_db_re_fundamental=[db(v / amp[0]) for v in amp],
                kbd_cv_fs=float(np.median(kv[i0:i1])), window_s=[1.4, 3.98])


def prior_oscillators():
    p = PRIOR_DOCS / 'oscillators.json'
    if not p.exists(): return None
    j = json.loads(p.read_text())
    return {d['stage']: {n['key']: dict(f0_hz=n['f0_hz'], cents=n['cents_from_equal_temperament'],
                                        h=n['harmonics_db_re_fundamental'][:10], rms_dbfs=n['rms_dbfs']) for n in d['notes']}
            for d in j}


def compare_prior(scale, prior):
    if not prior: return None
    pairs = {'OSC-VCO1-tri': None, 'OSC-VCO1-saw': 'VCO1-saw-8', 'OSC-VCO1-pulse-square': 'VCO1-pulse-8',
             'OSC-VCO2-saw': 'VCO2-saw-8', 'OSC-VCO2-square': 'VCO2-square-8', 'OSC-VCO2-pulse': 'VCO2-pulse-8'}
    out = {}
    for old, new in pairs.items():
        if old not in prior or new is None: continue
        g = {r['midi']: r for r in scale[new]['notes']}
        out[f'{new}_vs_{old}'] = {k: dict(pitch_cents=cents(g[k]['f0_hz'], prior[old][k]['f0_hz']),
                                          harm_diff_db_h2_h10=[a - b for a, b in zip(g[k]['harmonics_db_re_fundamental'][1:10], prior[old][k]['h'][1:10])])
                                  for k in (36, 48, 60, 72) if k in g and k in prior[old]}
    # triangle: 2026-11-06 took it at 8'; this session at 32' and 4'. Compare harmonics at equal pitch:
    # 8' MIDI 48 (129.8 Hz) = 32' MIDI 72; 8' MIDI 72 = 4' MIDI 60 ... 4' MIDI 48 = 8' MIDI 60
    if 'OSC-VCO1-tri' in prior:
        t32 = {r['midi']: r for r in scale['VCO1-tri-32']['notes']}; t4 = {r['midi']: r for r in scale['VCO1-tri-4']['notes']}
        eq = {36: ('32', 60), 48: ('32', 72), 60: ('4', 48), 72: ('4', 60)}
        out['VCO1-tri_equal_pitch_vs_OSC-VCO1-tri'] = {
            k: dict(this=f"VCO1-tri-{sc} MIDI {n}",
                    harm_diff_db_h2_h10=[a - b for a, b in zip((t32 if sc == '32' else t4)[n]['harmonics_db_re_fundamental'][1:10], prior['OSC-VCO1-tri'][k]['h'][1:10])],
                    prior_h2_h5=prior['OSC-VCO1-tri'][k]['h'][1:5], this_h2_h5=(t32 if sc == '32' else t4)[n]['harmonics_db_re_fundamental'][1:5])
            for k, (sc, n) in eq.items()}
    return out


def analyse():
    scale = scale_takes()
    res = dict(scale=scale, kbd_cv=kbd_cv_law(scale), scale_ratios=scale_ratios(scale),
               relative_levels_db_re_vco1_saw8=relative_levels(scale), superseded_tri32_repeat=superseded_tri32())
    if res['superseded_tri32_repeat']:
        new = {r['midi']: r['f0_hz'] for r in scale['VCO1-tri-32']['notes']}
        res['superseded_tri32_repeat']['cents_retake_vs_first'] = {r['midi']: cents(new[r['midi']], r['f0_hz'])
                                                                   for r in res['superseded_tri32_repeat']['notes'] if r['midi'] in new}
    res['ring_sync_fm'] = ring_sync_fm(scale)
    res['vco1_noise'] = noise_wave()
    o1, o2 = open_take('CHK-open'), open_take('CHK-open-end')
    prior_open = prior_open_take()
    res['open'] = {'CHK-open-r2': o1, 'CHK-open-end': o2,
                   'drift_end_minus_r2': dict(pitch_cents=cents(o2['f0_hz'], o1['f0_hz']), rms_db=o2['rms_dbfs'] - o1['rms_dbfs'],
                                              harm_diff_db_h2_h10=[a - b for a, b in zip(o2['harmonics_db_re_fundamental'][1:10], o1['harmonics_db_re_fundamental'][1:10])]),
                   '2026-11-06 F1-HP00-pk0': prior_open}
    if prior_open:
        res['open']['r2_minus_2026-11-06'] = dict(pitch_cents=cents(o1['f0_hz'], prior_open['f0_hz']), rms_db=o1['rms_dbfs'] - prior_open['rms_dbfs'],
                                                  harm_diff_db_h2_h10=[a - b for a, b in zip(o1['harmonics_db_re_fundamental'][1:10], prior_open['harmonics_db_re_fundamental'][1:10])])
    prior = prior_oscillators()
    res['vs_2026_11_06_oscillators_json'] = compare_prior(scale, prior)
    res['prior_oscillators_json_found'] = prior is not None
    return res


if __name__ == '__main__':
    from common import rounded
    r = analyse()
    print(json.dumps(rounded({k: v for k, v in r.items() if k != 'scale'}, 5), indent=1)[:6000])
