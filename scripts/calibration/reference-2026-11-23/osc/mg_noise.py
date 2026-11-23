"""MG (triangle on ES-6 A6, square on B5) and the noise outputs (WHITE on B3, PINK on B4), in volts.

MG FREQ moves in EG-AR-mm (mg_freq = mm), MG WAVE in EG2-decay-mm (mg_wave = mm, MG FREQ 5); every other take holds
the home MG (5, 5) except the voices (V2-lead FREQ 6; V5-pwm-wah FREQ 4, WAVE 3). The noise outputs are recorded in
every take; the first 4 s of each valid take are used (no take touches them)."""
import datetime

import numpy as np
import soundfile as sf

from common import FS, CH, SESSION, valid_takes, volts, welch_psd, db


def read(row, seconds=None):
    path = SESSION / row['file']
    if seconds is None: x, _ = sf.read(str(path), dtype='float32')
    else: x, _ = sf.read(str(path), frames=int(seconds * FS), dtype='float32')
    return x


def mg_metrics(x):
    tri = volts(x, CH['mgtri']); sq = volts(x, CH['mgsq'])
    hi_lvl, lo_lvl = np.percentile(sq, 99), np.percentile(sq, 1)
    thr = (hi_lvl + lo_lvl) / 2
    h = sq > thr
    up = np.where(np.diff(h.astype(np.int8)) == 1)[0]; dn = np.where(np.diff(h.astype(np.int8)) == -1)[0]
    out = dict(square_high_v=float(np.median(sq[h])) if h.any() else None, square_low_v=float(np.median(sq[~h])) if (~h).any() else None)
    if len(up) >= 2:
        n = len(up) - 1; per = (up[-1] - up[0]) / n / FS
        out.update(freq_hz=1 / per, period_s=per, cycles=n)
        a, b = up[0], up[-1]
        t = tri[a:b]; s = h[a:b]
        out['square_duty_high'] = float(s.mean())
        out['tri_max_v'] = float(np.max(t)); out['tri_min_v'] = float(np.min(t))
        out['tri_pp_v'] = out['tri_max_v'] - out['tri_min_v']; out['tri_mean_v'] = float(np.mean(t))
        out['tri_rms_ac_v'] = float(np.std(t))
        # per cycle: time from the triangle's minimum to its maximum, as a fraction of the period (the rise)
        rises = []; lag_max = []
        for i in range(n):
            c = tri[up[i]:up[i + 1]]; L = len(c)
            imin, imax = int(np.argmin(c)), int(np.argmax(c))
            rises.append(((imax - imin) % L) / L); lag_max.append(imax / L)
        out['tri_rise_fraction'] = float(np.median(rises))
        out['tri_max_phase_after_square_rise'] = float(np.median(lag_max))
        # waveshape: harmonics of the folded cycle (dB re fundamental), 2-5
        P = int(round(per * FS)); k = int((b - a) // P) * P
        if k >= P:
            cyc = t[:k].reshape(-1, P).mean(0)
            F = np.abs(np.fft.rfft(cyc - cyc.mean()))
            out['tri_harmonics_db_h2_h5'] = [db(F[j] / F[1]) for j in range(2, 6)]
    else:
        out.update(freq_hz=None, cycles=len(up), note='fewer than two square rising edges in the take: frequency not measurable')
        out['tri_max_v'] = float(np.max(tri)); out['tri_min_v'] = float(np.min(tri))
    return out


def mg():
    vt = valid_takes()
    marks_freq = {}; marks_wave = {}; home = []
    for st, row in vt.items():
        p = row['panel']
        if st.startswith('EG-AR-') and not st.endswith('-end'):
            marks_freq[p['mg_freq']] = dict(mg_metrics(read(row)), stage=st)
        elif st.startswith('EG2-decay-'):
            marks_wave[p['mg_wave']] = dict(mg_metrics(read(row)), stage=st)
        elif p['mg_freq'] == 5 and p['mg_wave'] == 5:
            m = mg_metrics(read(row, 6.0))
            home.append(dict(stage=st, started=row['started'], freq_hz=m.get('freq_hz'), tri_pp_v=m.get('tri_pp_v'),
                             tri_mean_v=m.get('tri_mean_v'), square_high_v=m.get('square_high_v')))
    voices = {st: dict(mg_metrics(read(vt[st])), mg_freq=vt[st]['panel']['mg_freq'], mg_wave=vt[st]['panel']['mg_wave'])
              for st in ('V2-lead', 'V5-pwm-wah')}
    home.sort(key=lambda r: r['started'])
    f = np.array([r['freq_hz'] for r in home if r['freq_hz']])
    t0 = datetime.datetime.fromisoformat(home[0]['started'])
    hrs = np.array([(datetime.datetime.fromisoformat(r['started']) - t0).total_seconds() / 3600 for r in home if r['freq_hz']])
    trend = float(np.polyfit(hrs, f, 1)[0]) if len(f) > 2 else None
    marks_freq = dict(sorted(marks_freq.items())); marks_wave = dict(sorted(marks_wave.items()))
    fr = [marks_freq[m]['freq_hz'] for m in marks_freq if marks_freq[m].get('freq_hz')]
    return dict(freq_by_mark=marks_freq, wave_by_mark=marks_wave, voices=voices,
                home_takes=dict(n=len(f), freq_mean_hz=float(f.mean()), freq_std_hz=float(f.std()), freq_min_hz=float(f.min()),
                                freq_max_hz=float(f.max()), trend_hz_per_hour=trend, hours_spanned=float(hrs.max()),
                                tri_pp_v_mean=float(np.mean([r['tri_pp_v'] for r in home if r['tri_pp_v']])), rows=home),
                octaves_per_mark={f'{a}-{b}': float(np.log2(marks_freq[b]['freq_hz'] / marks_freq[a]['freq_hz']))
                                  for a, b in zip(list(marks_freq)[:-1], list(marks_freq)[1:])
                                  if marks_freq[a].get('freq_hz') and marks_freq[b].get('freq_hz')})


def noise():
    vt = valid_takes()
    acc = {9: None, 10: None}; per = []
    for st, row in sorted(vt.items(), key=lambda kv: kv[1]['started']):
        x = read(row, 4.0)
        r = dict(stage=st, started=row['started'])
        for ch, nm in ((CH['white'], 'white'), (CH['pink'], 'pink')):
            v = volts(x, ch)
            r[f'{nm}_rms_v'] = float(np.std(v)); r[f'{nm}_dc_v'] = float(np.mean(v))
            f, p = welch_psd(v, 8192)
            acc[ch] = p if acc[ch] is None else acc[ch] + p
            s = (f > 100) & (f < 10000)
            r[f'{nm}_slope_db_oct'] = float(np.polyfit(np.log2(f[s]), 10 * np.log10(p[s]), 1)[0])
        per.append(r)
    n = len(per); out = dict(n_takes=n)
    for ch, nm in ((CH['white'], 'white'), (CH['pink'], 'pink')):
        p = acc[ch] / n
        bands = {}
        for fc in (16, 31.5, 63, 125, 250, 500, 1000, 2000, 4000, 8000, 16000):
            s = (f >= fc / np.sqrt(2)) & (f < min(fc * np.sqrt(2), 23900))
            bands[fc] = float(np.sqrt(np.sum(p[s]) * (f[1] - f[0])))
        fits = {}
        for lo, hi in ((20, 200), (100, 10000), (1000, 10000), (5000, 20000)):
            s = (f >= lo) & (f < hi)
            fits[f'{lo}-{hi}'] = float(np.polyfit(np.log2(f[s]), 10 * np.log10(p[s]), 1)[0])
        rr = np.array([q[f'{nm}_rms_v'] for q in per]); dc = np.array([q[f'{nm}_dc_v'] for q in per])
        sl = np.array([q[f'{nm}_slope_db_oct'] for q in per])
        # amplitude distribution on the last take read (kurtosis 3 = Gaussian)
        out[nm] = dict(rms_v_mean=float(rr.mean()), rms_v_std=float(rr.std()), rms_v_min=float(rr.min()), rms_v_max=float(rr.max()),
                       rms_dbv_mean=db(rr.mean()), dc_v_mean=float(dc.mean()), dc_v_std=float(dc.std()),
                       slope_db_oct_100_10k_mean=float(sl.mean()), slope_db_oct_100_10k_std=float(sl.std()),
                       slope_db_oct_of_mean_psd=fits, octave_band_v_rms=bands,
                       psd_v2_per_hz_at={fq: float(p[np.argmin(np.abs(f - fq))]) for fq in (100, 1000, 10000)})
    # PINK as WHITE through a one-pole low-pass: fit |H|^2 = g / (1 + (f/fc)^2) to the ratio of the mean PSDs, 5 Hz-20 kHz
    from scipy.optimize import curve_fit
    s = (f >= 5) & (f <= 20000)
    ratio = (acc[CH['pink']] / acc[CH['white']])[s]
    model = lambda ff, lg, lfc: lg - np.log10(1 + (ff / 10 ** lfc) ** 2)
    (lg, lfc), _ = curve_fit(model, f[s], np.log10(ratio), p0=(2.0, 1.6))
    resid = 10 * (np.log10(ratio) - model(f[s], lg, lfc))
    out['pink_vs_white_one_pole_fit'] = dict(fc_hz=float(10 ** lfc), gain_db_below_fc=float(10 * lg),
                                             max_resid_db_5hz_20khz=float(np.max(np.abs(resid))),
                                             rms_resid_db=float(np.sqrt(np.mean(resid ** 2))))
    x = read(vt['CHK-open'], 4.0)
    for ch, nm in ((CH['white'], 'white'), (CH['pink'], 'pink')):
        v = volts(x, ch); v = v - v.mean()
        out[nm]['kurtosis_CHK-open-r2'] = float(np.mean(v ** 4) / np.mean(v ** 2) ** 2)
        out[nm]['crest_db_CHK-open-r2'] = db(np.max(np.abs(v)) / np.std(v))
    out['per_take'] = per
    return out


def analyse():
    return dict(mg=mg(), noise=noise())


if __name__ == '__main__':
    import json
    from common import rounded
    r = analyse()
    for m, q in r['mg']['freq_by_mark'].items(): print('FREQ', m, rounded({k: v for k, v in q.items()}))
    for m, q in r['mg']['wave_by_mark'].items(): print('WAVE', m, rounded({k: v for k, v in q.items()}))
    print(rounded({k: v for k, v in r['mg']['home_takes'].items() if k != 'rows'}))
    print(rounded(r['mg']['octaves_per_mark'])); print(rounded(r['mg']['voices']))
    print(json.dumps(rounded({k: v for k, v in r['noise'].items() if k != 'per_take'}), indent=1))
