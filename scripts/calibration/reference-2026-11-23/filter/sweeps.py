"""Known-input sweeps: each filter take's response relative to the open take, its corners, slope, resonant peak,
2-pole fit, harmonics at the two drive levels, the high-pass top end, and any tone in the quiet stretches.

Conventions (as 2026-11-06): a take's response R(f) is its transfer function over that of the open take of the same
FILTER TYPE at the same drive level (REV 1: the complex mean of SW-LP10-pk0 and SW-HP00-pk0, the same panel; REV 2:
R2-SW-LP10-pk0). Both are referred to the drive through each take's own B2 copy, so R is a ratio of two calibrated
measurements and its phase is the filter's phase relative to the open setting.

    f3_open      R falls 3 dB below 0 dB (the open path)
    f3_pb        R falls 3 dB below the passband level, measured as R's median over the octave two octaves into the
                 passband from f3_open (when that octave lies in the measured band; otherwise the passband is 0 dB)
    f10_open     R falls 10 dB below the open path (2026-11-06's corner)
    slope        least squares of R in dB against octaves from 2 to 8 times f3 (low-pass) or 1/8 to 1/2 (high-pass),
                 only where R stands 10 dB over the noise floor; at least one octave
    peak         R's maximum (1/48-octave smoothing) and its frequency, re open and re passband
    fit2         a 2-pole low-pass or high-pass G / (1 + j x / Q - x^2) (times -x^2 for high-pass), x = f / fc,
                 fitted to the complex R (magnitude in dB, phase in rad x 8.69) within 1/8 to 8 times f3
    harmonics    k = 2..5 re the output's fundamental at drive frequencies 31.5 Hz to 4 kHz, where 6 dB over noise
The usable band is 25 Hz to 18 kHz (the sweep runs 20 Hz to 20 kHz with 10 ms fades).
"""
import numpy as np
from scipy.optimize import least_squares

import common as C
import ess as E

F_MIN, F_MAX = 25.0, 18000.0
GRID = F_MIN * 2 ** (np.arange(0, int(np.log2(F_MAX / F_MIN) * 48) + 1) / 48)
HARM_F = [31.5, 63, 125, 250, 500, 1000, 2000, 4000]
SNR_MIN = 10.0


def smooth(f, a, grid, width_oct=1 / 48, power=False):
    """Average of a (complex, or |a|^2 if power) over grid*2^(+-width/2); nearest bin where the band is narrower."""
    v = np.abs(a) ** 2 if power else a
    cs = np.concatenate([[0], np.cumsum(v)])
    df = f[1] - f[0]
    out = np.empty(len(grid), dtype=v.dtype)
    for i, g in enumerate(grid):
        lo, hi = g * 2 ** (-width_oct / 2), g * 2 ** (width_oct / 2)
        a0, a1 = int(np.ceil(lo / df)), int(np.floor(hi / df)) + 1
        if a1 <= a0:
            j = int(round(g / df)); out[i] = v[j]
        else:
            out[i] = (cs[a1] - cs[a0]) / (a1 - a0)
    return np.sqrt(out) if power else out


def crossing(grid, rdb, level, side, start):
    """First frequency where rdb falls through `level`, moving from index `start` up (side 'up') or down."""
    rng = range(start, len(grid) - 1) if side == 'up' else range(start, 0, -1)
    for i in rng:
        j = i + 1 if side == 'up' else i - 1
        if rdb[i] >= level > rdb[j]:
            t = (rdb[i] - level) / (rdb[i] - rdb[j])
            return float(np.exp(np.log(grid[i]) + t * (np.log(grid[j]) - np.log(grid[i]))))
    return None


def corners(grid, R, valid, kind):
    """Corners found from R's maximum (the passband or the resonant peak) towards the stopband, so neither the
    high-pass's slow top nor noise at the band edges can be taken for the corner."""
    rdb = C.db(R)
    r = np.where(valid, rdb, -200.0)
    side = 'up' if kind == 'lp' else 'down'
    start = int(np.argmax(r))
    edge_lo, edge_hi = f'below {F_MIN:.0f} Hz', f'above {F_MAX / 1000:.0f} kHz'

    def cross(level):
        if r[start] < level:
            return edge_lo if kind == 'lp' else edge_hi
        c = crossing(grid, r, level, side, start)
        return c if c is not None else (edge_hi if kind == 'lp' else edge_lo)
    out = dict(f3_open=cross(-3.0), f10_open=cross(-10.0))
    f3 = out['f3_open']
    pb = 0.0; pb_src = 'open (0 dB)'
    if isinstance(f3, float):
        lo, hi = (max(F_MIN, f3 / 32), f3 / 8) if kind == 'lp' else (f3 * 8, min(f3 * 32, 8000.0))
        m = (grid >= lo) & (grid <= hi) & valid
        if hi / lo >= 2 and m.sum() >= 24:
            pb = float(np.median(rdb[m])); pb_src = f'median {lo:.0f}-{hi:.0f} Hz'
    out['passband_db'] = round(pb, 2); out['passband_from'] = pb_src
    out['f3_pb'] = cross(pb - 3.0)
    return out


def slope(grid, R, valid, kind, f3):
    if not isinstance(f3, float):
        return None
    lo, hi = (2 * f3, 8 * f3) if kind == 'lp' else (f3 / 8, f3 / 2)
    m = (grid >= max(lo, F_MIN)) & (grid <= min(hi, F_MAX)) & valid
    if m.sum() < 48:
        return None
    x = np.log2(grid[m]); y = C.db(R[m])
    a, b = np.polyfit(x, y, 1)
    return dict(db_per_oct=round(float(a), 2), from_hz=round(float(grid[m][0]), 1), to_hz=round(float(grid[m][-1]), 1),
                rms_resid_db=round(float(np.std(y - (a * x + b))), 2))


def fit2(grid, R, valid, kind, f3, peak_f=None):
    """Low-pass: G / (1 + j x / Q - x^2). High-pass: G (j x)(j x + xz) / (1 + j x / Q - x^2), one zero at DC and
    one free zero (the measured high-pass skirt is first order). x = f / fc. Fitted, bounded, to the complex R
    (magnitude in dB, phase in rad x 8.69) within 1/8 to 8 times the peak (or f3)."""
    centre = peak_f or (f3 if isinstance(f3, float) else None)
    if centre is None:
        return None
    m = (grid >= max(centre / 8, F_MIN)) & (grid <= min(centre * 8, F_MAX)) & valid
    if m.sum() < 48:
        return None
    f = grid[m]; r = R[m]

    def model(p):
        fc, q, g = np.exp(p[0]), np.exp(p[1]), p[2]
        x = f / fc; d = 1 + 1j * x / q - x ** 2
        if kind == 'lp':
            return g / d
        xz = np.exp(p[3])
        return g * (1j * x) * (1j * x + xz) / d

    def res(p):
        h = model(p)
        return np.concatenate([C.db(h) - C.db(r), np.angle(h / r) * 8.686])
    best = None
    lo = [np.log(centre / 30), np.log(0.05), -10.0] + ([np.log(1e-3)] if kind == 'hp' else [])
    hi = [np.log(centre * 30), np.log(50.0), 10.0] + ([np.log(1e3)] if kind == 'hp' else [])
    with np.errstate(all='ignore'):
        for g0 in (1.0, -1.0):
            for q0 in (0.3, 1.0, 3.0):
                for z0 in ((0.3, 1.0) if kind == 'hp' else (None,)):
                    p0 = [np.log(centre), np.log(q0), g0] + ([np.log(z0)] if z0 else [])
                    sol = least_squares(res, p0, bounds=(lo, hi), method='trf')
                    if best is None or sol.cost < best.cost:
                        best = sol
    p = best.x; n = len(f)
    e = best.fun[:n]; ph = best.fun[n:] / 8.686
    out = dict(model='2-pole low-pass' if kind == 'lp' else '2-pole, zeros at DC and fz', fc_hz=round(float(np.exp(p[0])), 2),
               q=round(float(np.exp(p[1])), 3), gain_db=round(float(C.db(p[2])), 2), sign=int(np.sign(p[2])),
               rms_mag_db=round(float(np.sqrt(np.mean(e ** 2))), 2), rms_phase_deg=round(float(np.degrees(np.sqrt(np.mean(ph ** 2)))), 1),
               from_hz=round(float(f[0]), 1), to_hz=round(float(f[-1]), 1))
    if kind == 'hp':
        out['fz_hz'] = round(float(np.exp(p[3]) * np.exp(p[0])), 2)
    out['at_bound'] = bool(np.any(np.isclose(best.x, lo, atol=1e-3)) or np.any(np.isclose(best.x, hi, atol=1e-3)))
    return out


def harmonics(d, Rdb_at):
    """k-th harmonic re the output fundamental (main), drive at each HARM_F, with noise check."""
    f = d['f']; out = {}
    for fd in HARM_F:
        h1 = smooth(f, d['main'][1], np.array([fd]), 1 / 6, power=True)[0]
        row = {}
        for k in range(2, E.KMAX + 1):
            if k * fd > F_MAX:
                continue
            hk = smooth(f, d['main'][k], np.array([k * fd]), 1 / 6, power=True)[0]
            nk = smooth(f, d['noise_main'][k], np.array([k * fd]), 1 / 6, power=True)[0]
            row[k] = round(float(C.db(hk / h1)), 1) if C.db(hk / nk) >= 6 else f'< {C.db(nk / h1):.0f}'
        pw = [10 ** (v / 10) for v in row.values() if isinstance(v, float)]
        out[str(fd)] = dict(k=row, thd_db=round(float(10 * np.log10(sum(pw))), 1) if pw else None,
                            response_db_at_f=round(float(Rdb_at(fd)), 1))
    return out


def take_panel(row):
    p = row['panel']
    kind = 'lp' if '-LP' in row['stage'] else 'hp'
    return kind, p['ftype'] + 1, p[f'{kind}_cut'], p[f'{kind}_peak']


def run(verbose=True):
    import selfosc as SO
    v = C.valid_files()
    names = [n for n in C.S.run_order() if n.startswith(('SW-', 'R2-SW-'))]
    raw = {}
    for n in names:
        if verbose: print('deconvolving', n, flush=True)
        x = C.read_take(v[n])
        raw[n] = E.analyse_take(x)
        lat = raw[n]['0.3Vpp']['latency']
        a, b = E.quiet_stretches(len(x), lat)[1]
        raw[n]['_gap'] = SO.measure(x[:, 0], a / C.FS, b / C.FS)
    f = raw[names[0]]['0.3Vpp']['f']
    opens = {1: ['SW-LP10-pk0', 'SW-HP00-pk0'], 2: ['R2-SW-LP10-pk0']}
    results, curves = {}, {}
    open_H = {}
    for rev, ns in opens.items():
        for lv in ('0.3Vpp', '2Vpp'):
            open_H[(rev, lv)] = smooth(f, np.mean([raw[n][lv]['H'] for n in ns], axis=0), GRID)
    # the open path itself (main FS per volt), and the two REV 1 open takes' agreement
    open_info = {}
    for rev, ns in opens.items():
        for lv in ('0.3Vpp', '2Vpp'):
            Hs = open_H[(rev, lv)]; hdb = C.db(Hs)
            mid = float(np.median(hdb[(GRID > 300) & (GRID < 3000)]))
            info = dict(midband_db_fs_per_volt=round(mid, 2),
                        f3_low_hz=crossing(GRID[::-1], hdb[::-1] - mid, -3.0, 'up', int(np.argmin(abs(GRID[::-1] - 1000)))),
                        f3_high_hz=crossing(GRID, hdb - mid, -3.0, 'up', int(np.argmin(abs(GRID - 1000)))),
                        db_at={str(q): round(float(np.interp(np.log(q), np.log(GRID), hdb) - mid), 2)
                               for q in (25, 31.5, 50, 100, 5000, 8000, 10000, 12000, 16000, 18000)})
            if len(ns) == 2:
                d = C.db(smooth(f, raw[ns[0]][lv]['H'], GRID) / smooth(f, raw[ns[1]][lv]['H'], GRID))
                info['repeat_' + ' vs '.join(ns)] = dict(max_abs_db=round(float(np.max(np.abs(d))), 3),
                                                         rms_db=round(float(np.sqrt(np.mean(d ** 2))), 3))
            open_info[f'REV {rev} {lv}'] = info
            curves[f'open|REV{rev}|{lv}|Hdb'] = hdb
    comp = C.db(open_H[(1, '2Vpp')] / open_H[(1, '0.3Vpp')])
    open_info['REV 1 2Vpp']['vs_0.3Vpp_midband_db'] = round(float(np.median(comp[(GRID > 300) & (GRID < 3000)])), 2)
    comp2 = C.db(open_H[(2, '2Vpp')] / open_H[(2, '0.3Vpp')])
    open_info['REV 2 2Vpp']['vs_0.3Vpp_midband_db'] = round(float(np.median(comp2[(GRID > 300) & (GRID < 3000)])), 2)

    for n in names:
        row = v[n]; kind, rev, mark, peak = take_panel(row)
        osc = bool(raw[n]['_gap']['oscillating'])
        tr = dict(take=n, file=row['file'], kind=kind, rev=rev, mark=mark, peak=peak, self_oscillating_in_quiet_stretch=osc,
                  note='the filter oscillates on its own here: the sweep response is not a linear response' if osc else None,
                  latency_samples=round(raw[n]['0.3Vpp']['latency'], 3), b2_gain_vs_nominal=round(raw[n]['0.3Vpp']['b2_gain'], 5),
                  quiet_stretch_tone=raw[n]['_gap'], levels={})
        for lv in ('0.3Vpp', '2Vpp'):
            d = raw[n][lv]
            H = smooth(f, d['H'], GRID)
            R = H / open_H[(rev, lv)]
            snr = C.db(smooth(f, d['main'][1], GRID, 1 / 6, power=True) / smooth(f, d['noise_main'][1], GRID, 1 / 6, power=True))
            valid = snr >= SNR_MIN
            rdb = C.db(R)
            c = corners(GRID, R, valid, kind)
            fpk = None
            vr = np.where(valid, rdb, -np.inf)
            ipk = int(np.argmax(vr))
            pk = dict(hz=round(float(GRID[ipk]), 1), re_open_db=round(float(rdb[ipk]), 2),
                      re_passband_db=round(float(rdb[ipk] - c['passband_db']), 2), at_band_edge=bool(ipk in (0, len(GRID) - 1)))
            if peak > 0 and not pk['at_band_edge']:
                fpk = pk['hz']
            if peak > 0:
                # the -3 dB beyond the peak, re passband
                side = 'up' if kind == 'lp' else 'down'
                cc = crossing(GRID, np.nan_to_num(np.where(valid, rdb, np.nan), nan=-200.0), c['passband_db'] - 3.0, side, ipk)
                c['f3_pb_beyond_peak'] = cc
            lvl = dict(corners=c, slope=slope(GRID, R, valid, kind, c['f3_pb'] if isinstance(c['f3_pb'], float) else None),
                       peak=pk, fit2=fit2(GRID, R, valid, kind, c['f3_pb'] if isinstance(c['f3_pb'], float) else None, fpk),
                       valid_band_hz=[round(float(GRID[valid][0]), 1), round(float(GRID[valid][-1]), 1)] if valid.any() else None,
                       valid_fraction=round(float(valid.mean()), 3), min_valid_re_open_db=round(float(np.min(rdb[valid])), 1) if valid.any() else None)
            lvl['harmonics'] = harmonics(d, lambda q: np.interp(np.log(q), np.log(GRID), rdb))
            if kind == 'hp':
                def band(a, b):
                    m = (GRID >= a) & (GRID <= b) & valid
                    return round(float(np.mean(rdb[m])), 2) if m.any() else None
                lvl['hp_top'] = {'2.5-5k': band(2500, 5000), '5-8k': band(5000, 8000), '8-12k': band(8000, 12000),
                                 '12-16k': band(12000, 16000), '16-18k': band(16000, 18000)}
            tr['levels'][lv] = lvl
            key = f'{n}|{lv}'
            curves[key + '|Rdb'] = rdb.astype(np.float32)
            curves[key + '|Rdeg'] = np.degrees(np.angle(R)).astype(np.float32)
            curves[key + '|valid'] = valid
            curves[key + '|Habsdb'] = C.db(H).astype(np.float32)
            thd = []
            for fd in GRID:
                if fd * 2 > F_MAX:
                    thd.append(np.nan); continue
                h1 = abs(np.interp(fd, f, np.abs(d['main'][1])))
                pw = 0.0
                for k in range(2, E.KMAX + 1):
                    if k * fd <= F_MAX:
                        pw += np.interp(k * fd, f, np.abs(d['main'][k])) ** 2
                thd.append(10 * np.log10(pw / h1 ** 2 + 1e-30))
            curves[key + '|thd'] = np.array(thd, np.float32)
        # compression: 2 V over 0.3 V, absolute (same take), at the 0.3 V peak and over the passband
        H03 = smooth(f, raw[n]['0.3Vpp']['H'], GRID); H2 = smooth(f, raw[n]['2Vpp']['H'], GRID)
        dd = C.db(H2 / H03)
        i03 = int(np.argmin(abs(GRID - tr['levels']['0.3Vpp']['peak']['hz'])))
        tr['2V_over_0.3V_db'] = dict(at_small_signal_peak=round(float(dd[i03]), 2),
                                     midband_300_3k=round(float(np.median(dd[(GRID > 300) & (GRID < 3000)])), 2),
                                     peak_height_re_open_change=round(tr['levels']['2Vpp']['peak']['re_open_db'] - tr['levels']['0.3Vpp']['peak']['re_open_db'], 2),
                                     peak_freq_ratio_cents=round(1200 * np.log2(tr['levels']['2Vpp']['peak']['hz'] / tr['levels']['0.3Vpp']['peak']['hz']), 1))
        results[n] = tr
    curves['grid_hz'] = GRID
    return dict(open_path=open_info, takes=results), curves


if __name__ == '__main__':
    import json
    r, c = run()
    print(json.dumps(r['open_path'], indent=1))
