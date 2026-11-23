"""Self-oscillation of the filters: frequency, level, harmonics, stability and start-up, from the main audio.

Takes: SELF-LPmm / SELF-HPmm (REV 1) and R2-SELF-LPmm (REV 2), PEAK 10, VCO 1 LEVEL 0, MIDI 60 from 1 s to 4 s
(EG2 SUSTAIN 10 opens the VCA). Mark 6 has no SELF take in REV 1: SW-LP06-pk10 and SW-HP06-pk10 stand in, measured
in their quiet stretches (gate held, no drive).

    frequency   coarse peak of a zero-padded Hann spectrum, refined by counting interpolated zero crossings of the
                signal band-passed around it (robust to slow drift); also per 0.25 s for the spread
    level       rms of the band-passed fundamental and of the whole signal, dBFS on the main input (trim +20 dB,
                not voltage-calibrated; the same scale in every take of the session)
    harmonics   energy at k f0 (k = 2..10, below 21 kHz) re the fundamental, from the Hann spectrum
    audible rise  from the KBD TRIG edge (ES-6 B1) to 90 % of the steady fundamental envelope. The filter oscillates
                whether or not a key is down; this is the VCA opening (EG2) seen through a 4-period smoother, not
                the filter's own start-up
Anything at or above 21.8 kHz (the 828ES's passband edge) is flagged: the converter cannot tell f from 48 kHz - f.
"""
import numpy as np
from scipy.signal import butter, sosfiltfilt, hilbert

import common as C

FS = C.FS
NYQ_EDGE = 21800.0


def _bandpass(x, f0, rel=0.25):
    lo, hi = max(f0 * (1 - rel), 5.0), min(f0 * (1 + rel), FS / 2 * 0.999)
    if hi <= lo * 1.05:
        lo = hi / 1.2
    sos = butter(4, [lo, hi], btype='band', fs=FS, output='sos')
    return sosfiltfilt(sos, x)


def _zc_freq(y):
    s = np.signbit(y)
    i = np.nonzero(s[:-1] & ~s[1:])[0]          # rising crossings
    if len(i) < 3:
        return None
    t = i + y[i] / (y[i] - y[i + 1])
    return (len(t) - 1) / ((t[-1] - t[0]) / FS)


def measure(sig, t0, t1, trig=None, gate_on=None):
    """Self-oscillation in sig[t0:t1] (seconds)."""
    seg = sig[int(t0 * FS):int(t1 * FS)].astype(np.float64)
    seg = seg - seg.mean()
    n = len(seg); w = np.hanning(n)
    nf = 1 << int(np.ceil(np.log2(n * 8)))
    S = np.abs(np.fft.rfft(seg * w, nf)); f = np.fft.rfftfreq(nf, 1 / FS)
    m = f > 8.0
    i = int(np.argmax(np.where(m, S, 0)))
    f_coarse = float(f[i])
    total_rms = float(np.sqrt(np.mean(seg ** 2)))
    fund = _bandpass(seg, f_coarse)
    fund_rms = float(np.sqrt(np.mean(fund[n // 20:-n // 20] ** 2)))
    f0 = _zc_freq(fund[n // 20:-n // 20]) or f_coarse
    # spread over 0.25 s pieces
    q = int(0.25 * FS); pieces = []
    for a in range(n // 20, n - n // 20 - q, q):
        fz = _zc_freq(fund[a:a + q])
        if fz: pieces.append(fz)
    spread = float(1200 * np.log2(max(pieces) / min(pieces))) if len(pieces) > 1 else None
    drift = float(1200 * np.log2(pieces[-1] / pieces[0])) if len(pieces) > 1 else None
    # harmonics from a plain (unpadded) Hann spectrum: band energy around k f0
    P = np.abs(np.fft.rfft(seg * w)) ** 2; fp = np.fft.rfftfreq(n, 1 / FS)

    def band(fc):
        bw = max(0.02 * fc, 6.0)
        mm = (fp > fc - bw) & (fp < fc + bw)
        return float(P[mm].sum())
    p1 = band(f0)
    harm = {}
    for k in range(2, 11):
        if k * f0 < 21000:
            harm[k] = round(10 * np.log10(max(band(k * f0), 1e-30) / p1), 1)
    thd = 10 * np.log10(max(sum(10 ** (v / 10) for v in harm.values()), 1e-30)) if harm else None
    res = dict(window_s=[t0, t1], f0_hz=round(float(f0), 3), f_coarse_hz=round(f_coarse, 2),
               fund_rms_dbfs=round(C.db(fund_rms), 2), total_rms_dbfs=round(C.db(total_rms), 2),
               fund_peak_fs=round(float(np.max(np.abs(fund))), 4),
               harmonics_db_re_fund=harm, thd_db=None if thd is None else round(thd, 1),
               spread_cents=None if spread is None else round(spread, 2), drift_cents=None if drift is None else round(drift, 2),
               near_nyquist=bool(f0 >= NYQ_EDGE), alias_alternative_hz=round(FS - f0, 1) if f0 >= NYQ_EDGE else None)
    res['oscillating'] = bool(res['fund_rms_dbfs'] > -40 and res['fund_rms_dbfs'] - C.db(np.sqrt(max(total_rms ** 2 - fund_rms ** 2, 1e-30))) > -6)
    # start-up: KBD TRIG edge to 90 % of the steady envelope
    if gate_on is not None and res['oscillating']:
        a = int(max(gate_on - 0.2, 0) * FS); b = int(t1 * FS)
        y = _bandpass(sig[a:b].astype(np.float64) - np.mean(sig[a:b]), f0)
        env = np.abs(hilbert(y))
        k = max(int(FS / f0 * 4), 64); env = np.convolve(env, np.ones(k) / k, mode='same')
        steady = np.median(env[int((t0 - gate_on + 0.2) * FS):])
        j0 = int(0.2 * FS)
        above = np.nonzero(env[j0:] >= 0.9 * steady)[0]
        res['audible_rise_ms'] = round(above[0] / FS * 1000, 1) if len(above) else None
    return res


def gate_on_time(x):
    trig = x[:, C.CH['trig']].astype(np.float64)
    thr = 0.5 * (np.percentile(trig, 99) + np.percentile(trig, 1))
    up = np.nonzero((trig[:-1] < thr) & (trig[1:] >= thr))[0]
    dn = np.nonzero((trig[:-1] >= thr) & (trig[1:] < thr))[0]
    # KBD TRIG may be active-low: take whichever edge comes first after 0.1 s
    cands = [e for e in list(up) + list(dn) if e > 0.1 * FS]
    return min(cands) / FS if cands else None


def run():
    v = C.valid_files()
    out = {}
    for st in sorted(v):
        if 'SELF' not in st:
            continue
        x = C.read_take(v[st]); p = v[st]['panel']
        kind = 'lp' if 'LP' in st else 'hp'
        g = gate_on_time(x)
        r = measure(x[:, 0], 1.5, 3.8, gate_on=g)
        r.update(take=st, file=v[st]['file'], kind=kind, rev=p['ftype'] + 1, mark=p[f'{kind}_cut'], peak=p[f'{kind}_peak'],
                 gate_on_s=None if g is None else round(g, 4))
        out[st] = r
    # mark 6 stand-ins: quiet stretches of the PEAK 10 sweep takes
    import ess as E
    for st in ('SW-LP06-pk10', 'SW-HP06-pk10'):
        x = C.read_take(v[st]); p = v[st]['panel']; kind = 'lp' if 'LP' in st else 'hp'
        lat, _ = E.latency(C.es6_volts(x, C.CH['b2']), C.ideal_drive(len(x) / FS))
        a, b = E.quiet_stretches(len(x), lat)[1]
        r = measure(x[:, 0], a / FS, b / FS)
        r.update(take=st, file=v[st]['file'], kind=kind, rev=p['ftype'] + 1, mark=p[f'{kind}_cut'], peak=p[f'{kind}_peak'],
                 note='quiet stretch between the two sweeps (gate held, no drive)')
        out[st + ' (gap)'] = r
    return out


if __name__ == '__main__':
    import json
    r = run()
    for k, d in r.items():
        print(f"{k:22s} {d['f0_hz']:10.2f} Hz  fund {d['fund_rms_dbfs']:6.1f}  total {d['total_rms_dbfs']:6.1f}  thd {d['thd_db']}  "
              f"spread {d['spread_cents']}  start {d.get('audible_rise_ms')}  osc {d['oscillating']}")
