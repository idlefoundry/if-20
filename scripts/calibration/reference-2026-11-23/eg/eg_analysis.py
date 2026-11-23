#!/tmp/ms20ui/venv/bin/python
"""EG1, EG2 and VCA from the 2026-11-23 K-2 MK II takes. Reads the takes, writes results.json beside this file.

    /tmp/ms20ui/venv/bin/python eg_analysis.py

Conventions (as the 2026-11-06 report): attack 10-90 % and to 63 % of the swing from rest to the full level;
decay and release 90-10 % and to 63 % (fallen 63 % of the way, i.e. at 37 % of the swing); exponential fits give
the time constant, the fit's start delay and the rms residual in % of the swing. Time zero for every event is the
KBD TRIG (ES-6 B1) edge, not the program's nominal MIDI time. Levels are ES-6 readings in volts (loaded); EG2
levels also get the unloaded estimate (x 5.05/5.013, the loading check). Nothing here opens audio or MIDI.
"""
import json
import sys
from pathlib import Path

import numpy as np
from scipy.optimize import curve_fit

sys.path.insert(0, str(Path(__file__).resolve().parent))
import egio  # noqa: E402

FS = egio.FS
OUT = Path(__file__).resolve().parent / 'results.json'
T = egio.takes()
_cache = {}


def load(stage):
    if stage not in _cache:
        d = egio.load(T[stage])
        on, off = egio.edges(d['trig'])
        d['on'], d['off'] = on, off
        _cache.clear()
        _cache[stage] = d
    return _cache[stage]


def r(x, n=4):
    if x is None:
        return None
    if isinstance(x, (list, tuple)):
        return [r(v, n) for v in x]
    if not np.isfinite(x):
        return None
    return float(round(float(x), n))


def idx(t):
    return int(round(t * FS))


def med(v, t0, t1):
    return float(np.median(v[max(idx(t0), 0):idx(t1)]))


def cross(v, level, i0, i1, rising):
    """First crossing of `level` in v[i0:i1] (time in s, linear interpolation), or None."""
    seg = v[i0:i1]
    hit = np.nonzero(seg >= level)[0] if rising else np.nonzero(seg <= level)[0]
    if not len(hit):
        return None
    k = int(hit[0]) + i0
    if k == 0:
        return 0.0
    y0, y1 = v[k - 1], v[k]
    return ((k - 1) + ((level - y0) / (y1 - y0) if y1 != y0 else 1.0)) / FS


def decim(i0, i1, n=4000):
    return np.unique(np.linspace(i0, i1 - 1, min(n, max(i1 - i0, 2))).astype(int))


# ---- one rising edge (attack) --------------------------------------------------------------------------------
def attack(v, t_on, t_end, v0, full):
    """Attack from t_on (gate) toward `full`: delay to 1 %, 10/63/90 %, exponential and straight-line fits."""
    sw = full - v0
    i0, i1 = idx(t_on), idx(t_end)
    lv = {p: v0 + p * sw for p in (0.01, 0.1, 0.5, 0.63, 0.9)}
    tc = {p: cross(v, lv[p], i0, i1, True) for p in lv}
    rel = {p: (tc[p] - t_on if tc[p] is not None else None) for p in tc}
    out = dict(start_1pct_s=r(rel[0.01], 6), t10_s=r(rel[0.1], 6), t50_s=r(rel[0.5], 6), t63_s=r(rel[0.63], 6),
               t90_s=r(rel[0.9], 6), t10_90_s=r(rel[0.9] - rel[0.1], 6) if rel[0.9] is not None and rel[0.1] is not None else None,
               level_at_gate_off_V=r(float(v[i1 - 1]), 4), reached_frac_at_gate_off=r((float(v[i1 - 1]) - v0) / sw, 4))
    # fit between 10 % and 90 % (or to gate off when 90 % is not reached)
    if tc[0.1] is not None:
        a = idx(tc[0.1])
        b = idx(tc[0.9]) if tc[0.9] is not None else i1
        if b - a > 8:
            k = decim(a, b)
            t = k / FS - t_on
            y = v[k]
            def f(t, vinf, tau, td):
                return v0 + (vinf - v0) * (1 - np.exp(-np.clip(t - td, 0, None) / tau))
            tau0 = max((rel[0.63] or t[-1]) - (rel[0.01] or 0), 1e-4)
            try:
                p, _ = curve_fit(f, t, y, p0=[full, tau0, rel[0.01] or 0.0],
                                 bounds=([v0 + 0.5 * sw, 1e-5, -10 * tau0], [v0 + 200 * sw, 1e4, t[0]]), maxfev=20000)
                res = y - f(t, *p)
                out.update(exp_fit=dict(vinf_V=r(p[0]), vinf_over_full=r((p[0] - v0) / sw), tau_s=r(p[1], 6), start_s=r(p[2], 6),
                                        rms_resid_pct=r(100 * np.sqrt(np.mean(res ** 2)) / sw, 3),
                                        max_resid_pct=r(100 * np.max(np.abs(res)) / sw, 3)))
            except Exception as e:  # noqa: BLE001
                out.update(exp_fit=dict(error=str(e)))
            c = np.polyfit(t, y, 1)
            res = y - np.polyval(c, t)
            out.update(line_fit=dict(slope_V_per_s=r(c[0], 3), rms_resid_pct=r(100 * np.sqrt(np.mean(res ** 2)) / sw, 3)))
    return out


# ---- one falling edge (decay or release) ---------------------------------------------------------------------
def fall(v, t0, t_end, v_start, v_final):
    """Fall from v_start at t0 toward v_final: delay to 2 % down, 90/63/10 % (fraction of swing left), fits."""
    sw = v_start - v_final
    i0, i1 = idx(t0), min(idx(t_end), len(v))
    lv = {p: v_final + p * sw for p in (0.98, 0.9, 0.5, 0.37, 0.1, 0.05)}
    tc = {p: cross(v, lv[p], i0, i1, False) for p in lv}
    rel = {p: (tc[p] - t0 if tc[p] is not None else None) for p in tc}
    out = dict(delay_2pct_s=r(rel[0.98], 6), t90_s=r(rel[0.9], 6), t50_s=r(rel[0.5], 6), t63_s=r(rel[0.37], 6), t10_s=r(rel[0.1], 6),
               t90_10_s=r(rel[0.1] - rel[0.9], 6) if rel[0.1] is not None and rel[0.9] is not None else None,
               level_at_end_V=r(float(v[i1 - 1]), 4), left_frac_at_end=r((float(v[i1 - 1]) - v_final) / sw, 4))

    def fit(pa, pb, name):
        if tc[pa] is None:
            return
        a = idx(tc[pa])
        b = idx(tc[pb]) if tc[pb] is not None else i1
        if b - a < 8:
            return
        k = decim(a, b)
        t = k / FS - t0
        y = v[k]
        def f(t, A, tau):
            return v_final + A * np.exp(-t / tau)
        tau0 = max(rel[0.37] or (t[-1] - t[0]), 1e-4)
        try:
            p, _ = curve_fit(f, t, y, p0=[sw, tau0], bounds=([0.01 * sw, 1e-5], [1e6 * sw, 1e4]), maxfev=20000)
        except Exception as e:  # noqa: BLE001
            out[name] = dict(error=str(e)); return
        res = y - f(t, *p)
        out[name] = dict(tau_s=r(p[1], 6), start_s=r(p[1] * np.log(p[0] / sw), 6),
                         rms_resid_pct=r(100 * np.sqrt(np.mean(res ** 2)) / sw, 3),
                         max_resid_pct=r(100 * np.max(np.abs(res)) / sw, 3),
                         extrapolated=bool(tc[pb] is None))
    fit(0.9, 0.05, 'exp_fit_90_5')     # the whole fall
    fit(0.98, 0.05, 'exp_fit_98_5')    # from 2 % down (the 2026-11-06 convention: delay to 2 % down, then the time constant)
    fit(0.5, 0.05, 'exp_fit_tail_50_5')  # its tail only
    return out


def mark_law(marks, times, floor_mark=0):
    """Implied law: per-mark ratio, log10 slope, and the normalised track fraction (t - t0)/(t10 - t0)."""
    m = np.array([k for k, t in zip(marks, times) if t], float)
    t = np.array([t for t in times if t], float)
    out = dict(ratio_per_mark={f'{int(a)}->{int(b)}': r(tb / ta, 3) for a, b, ta, tb in zip(m[:-1], m[1:], t[:-1], t[1:])})
    sel = m >= 1
    if sel.sum() >= 3:
        c = np.polyfit(m[sel], np.log10(t[sel]), 1)
        res = np.log10(t[sel]) - np.polyval(c, m[sel])
        out['log10_fit_marks_1_10'] = dict(decades_per_mark=r(c[0], 4), t_at_mark0_extrapolated_s=r(10 ** c[1], 5),
                                           rms_resid_decades=r(np.sqrt(np.mean(res ** 2)), 4))
    if len(t) >= 2 and m[0] == floor_mark and m[-1] == 10:
        out['normalised_fraction'] = {str(int(a)): r((b - t[0]) / (t[-1] - t[0]), 4) for a, b in zip(m, t)}
    return out


# ---- reference levels -------------------------------------------------------------------------------------
def full_levels():
    d = load('EG-AR-00')
    on, off = d['on'][0], d['off'][0]
    return {k: med(d[k], off - 0.5, off - 0.01) for k in ('eg1', 'eg2')}, {k: med(d[k], on - 0.5, on - 0.02) for k in ('eg1', 'eg2')}


FULL, REST = full_levels()


# ---- 1. EG-AR: attack and release of both EGs at every mark ---------------------------------------------
def eg_ar(stage):
    d = load(stage)
    on, off = d['on'][0], d['off'][0]
    end = len(d['eg1']) / FS
    res = dict(take=T[stage]['file'], gate_on_s=r(on, 5), gate_off_s=r(off, 5), gate_s=r(off - on, 5))
    for k in ('eg1', 'eg2'):
        v = d[k]
        v0 = med(v, on - 0.5, on - 0.02)
        full = FULL[k]
        a = attack(v, on, off, v0, full)
        e = dict(rest_V=r(v0), attack=a)
        if k == 'eg2':
            # EG2's attack ends at its threshold, where DECAY 0 takes over toward SUSTAIN 10. The slope changes there
            # (down at marks 0-3, up at 4-10), so: fit the attack locally (70-90 % of full) as an RC charge, extrapolate
            # it, and take the first point where the trace leaves the extrapolation by 10 mV; the attack's level there
            # is its end (threshold). At mark 0 the attack overshoots into a peak; the raw maximum is reported too.
            tc70 = cross(v, v0 + 0.7 * (full - v0), idx(on), idx(off), True)
            tc90 = cross(v, v0 + 0.9 * (full - v0), idx(on), idx(off), True)
            if tc70 is not None and tc90 is not None and idx(tc90) - idx(tc70) > 8:
                kk = decim(idx(tc70), idx(tc90), 2000)
                tt = kk / FS - tc70
                fl = lambda t, c, A, tau: c - A * np.exp(-t / tau)
                try:
                    pl, _ = curve_fit(fl, tt, v[kk], p0=[2 * full, full, tc90 - tc70 + 1e-3], maxfev=20000)
                    j0, j1 = idx(tc90), min(idx(tc90 + 3 * (tc90 - on) + 0.05), idx(off))
                    sm_w = max(int(0.002 * (tc90 - on) * FS), 3)
                    seg = np.convolve(v[j0:j1], np.ones(sm_w) / sm_w, mode='same')
                    model = fl(np.arange(j0, j1) / FS - tc70, *pl)
                    dev = np.nonzero(np.abs(seg[sm_w:-sm_w] - model[sm_w:-sm_w]) > 0.010)[0]
                    if len(dev):
                        jd = j0 + sm_w + int(dev[0])
                        e['attack_end_V'] = r(float(fl(jd / FS - tc70, *pl)))
                        e['attack_end_V_unloaded'] = r(egio.unloaded(float(fl(jd / FS - tc70, *pl))))
                        e['attack_end_at_s'] = r(jd / FS - on, 6)
                        e['attack_end_over_held'] = r((float(fl(jd / FS - tc70, *pl)) - v0) / (med(v, off - 0.5, off - 0.01) - v0), 4)
                        e['attack_end_slope_change'] = 'down' if seg[sm_w + int(dev[0])] < model[sm_w + int(dev[0])] else 'up'
                except Exception as ex:  # noqa: BLE001
                    e['attack_end_error'] = str(ex)
            if a['t90_s'] is not None and a['t90_s'] < 0.02:
                i_on = idx(on)
                jm = i_on + int(np.argmax(v[i_on:i_on + idx(0.05)]))
                e['raw_peak_V'] = r(float(v[jm]))
                e['raw_peak_at_s'] = r(jm / FS - on, 6)
                e['dip_after_peak_V'] = r(float(v[jm:jm + idx(0.03)].min() - v[jm]), 4)
        held = med(v, off - 0.3, off - 0.005)
        e['held_before_off_V'] = r(held)
        v_after = med(v, end - 0.5, end - 0.05)
        settled = abs(v_after - v0) < 0.003 * (full - v0)
        e['rest_after_V'] = r(v_after)
        e['release_settled_by_take_end'] = bool(settled)
        e['release'] = fall(v, off, end - 0.02, held, v0)
        res[k] = e
    for k, kr in (('eg1', 'eg1rev'), ('eg2', 'eg2rev')):
        res[kr] = rev_fit(d[k], d[kr])
    return res


def rev_fit(eg, rev):
    k = np.arange(0, len(eg), 10)
    c = np.polyfit(eg[k], rev[k], 1)
    res = rev[k] - np.polyval(c, eg[k])
    return dict(slope=r(c[0], 5), intercept_V=r(c[1], 4), rms_resid_mV=r(1000 * np.sqrt(np.mean(res ** 2)), 2),
                max_resid_mV=r(1000 * np.max(np.abs(res)), 1), eg_range_V=r([float(eg.min()), float(eg.max())], 3))


# ---- 2. EG2 DECAY (SUSTAIN 0) ---------------------------------------------------------------------------
def eg2_decay(stage):
    d = load(stage)
    on, off = d['on'][0], d['off'][0]
    v = d['eg2']
    v0 = med(v, on - 0.5, on - 0.02)
    i0 = idx(on)
    pk = i0 + int(np.argmax(v[i0:i0 + idx(0.1)]))
    vp = float(v[pk])
    floor = med(v, off - 0.3, off - 0.005)
    out = dict(take=T[stage]['file'], gate_s=r(off - on, 5), rest_V=r(v0), attack_peak_V=r(vp), attack_peak_V_unloaded=r(egio.unloaded(vp)),
               attack_peak_at_s=r(pk / FS - on, 6), level_before_gate_off_V=r(floor),
               attack=attack(v, on, pk / FS + 1e-4, v0, vp))
    # decay toward the rest level (SUSTAIN 0 = 0 V), timed from the attack's peak; also to 63 % from the gate
    dec = fall(v, pk / FS, off, vp, v0)
    dec['t63_from_gate_s'] = r(dec['t63_s'] + pk / FS - on, 6) if dec['t63_s'] is not None else None
    out['decay'] = dec
    out['eg2rev'] = rev_fit(v, d['eg2rev'])
    return out


# ---- 3. EG2 HOLD under a 0.1 s note ---------------------------------------------------------------------
def eg2_hold(stage):
    d = load(stage)
    on, off = d['on'][0], d['off'][0]
    v = d['eg2']
    v0 = med(v, on - 0.5, on - 0.02)
    i0 = idx(on)
    pk = i0 + int(np.argmax(v[i0:i0 + idx(0.05)]))
    t_f = cross(v, v0 + 0.5 * (FULL['eg2'] - v0), pk, len(v), False)
    out = dict(take=T[stage]['file'], gate_s=r(off - on, 5), eg2_max_V=r(float(v.max())))
    if t_f is None:
        out.update(hold_from_gate_on_s=None, hold_lower_bound_from_gate_on_s=r(len(v) / FS - on, 3),
                   note='EG2 still high at the end of the take')
    else:
        out.update(fall50_from_gate_on_s=r(t_f - on, 6), fall50_from_gate_off_s=r(t_f - off, 6),
                   level_before_fall_V=r(med(v, t_f - 0.05, t_f - 0.01)))
    # EG1 follows the gate, not HOLD
    t1 = cross(d['eg1'], 0.5 * FULL['eg1'], idx(off), len(v), False)
    out['eg1_fall50_from_gate_off_s'] = r(t1 - off, 6) if t1 else None
    return out


# ---- 4. EG1 DELAY ------------------------------------------------------------------------------------------
def eg1_delay(stage):
    d = load(stage)
    on, off = d['on'][0], d['off'][0]
    v = d['eg1']
    v0 = med(v, on - 0.5, on - 0.02)
    a = attack(v, on, off, v0, FULL['eg1'])
    end = len(v) / FS
    out = dict(take=T[stage]['file'], gate_s=r(off - on, 5), attack=a)
    if a['t50_s'] is None:
        t_late = cross(v, v0 + 0.5 * (FULL['eg1'] - v0), idx(off), len(v), True)
        out['note'] = 'EG1 did not rise during the gate' + (f'; it rose {t_late - off:.3f} s after gate off' if t_late else ' nor after it')
    out['eg2_t50_s'] = r(cross(d['eg2'], 0.5 * FULL['eg2'], idx(on), idx(off), True) - on, 6)
    out['release'] = fall(v, off, end - 0.02, med(v, off - 0.3, off - 0.005), v0) if a['t50_s'] is not None else None
    return out


# ---- 5. VCA and SUSTAIN ----------------------------------------------------------------------------------
ES3 = json.loads((egio.SESSION / 'es3-meter.json').read_text())['outputs']


def lock(x, i0, f=1000.0):
    n = np.arange(len(x)) + i0
    z = np.mean(x * np.exp(-2j * np.pi * f * n / FS))
    return 2 * np.abs(z)


def vca(stage):
    d = load(stage)
    on, off = d['on'][0], d['off'][0]
    m, b, v = d['main'], d['es3copy'], d['eg2']
    end = len(m) / FS
    a0, a1 = idx(on + 2.0), idx(off - 0.05)
    p0, p1 = idx(0.3), idx(on - 0.05)
    q0, q1 = idx(off + 0.3), idx(end - 0.1)
    b_in = lock(b[a0:a1], a0)
    ext_in = b_in * ES3['1']['gain'] / ES3['3']['gain']   # B2 reads out 3; EXT SIGNAL IN gets out 1
    sus = lock(m[a0:a1], a0)
    v0 = med(v, on - 0.5, on - 0.02)
    i_on = idx(on)
    pk = i_on + int(np.argmax(v[i_on:i_on + idx(0.05)]))
    vs = float(np.mean(v[a0:a1]))
    out = dict(take=T[stage]['file'], mark=T[stage]['panel']['eg2_sustain'],
               eg2_sustain_V=r(vs), eg2_sustain_V_unloaded=r(egio.unloaded(vs)),
               eg2_sustain_settle_check_V=r(float(np.mean(v[idx(on + 1.0):idx(on + 2.0)])) - vs, 5),
               eg2_attack_peak_V=r(float(v[pk])), eg2_rest_V=r(v0),
               es3_copy_amp_V=r(b_in, 5), ext_in_amp_V_est=r(ext_in, 5),
               main_amp_fs=float(f'{sus:.6g}'),
               main_gain_db_fs_per_V=r(20 * np.log10(max(sus, 1e-12) / ext_in), 3),
               leak_before_fs=float(f'{lock(m[p0:p1], p0):.4g}'), leak_after_fs=float(f'{lock(m[q0:q1], q0):.4g}'),
               noise_1100Hz_before_fs=float(f'{lock(m[p0:p1], p0, 1100.0):.4g}'),
               noise_1100Hz_sustain_fs=float(f'{lock(m[a0:a1], a0, 1100.0):.4g}'))
    # decay from the attack peak to the sustain level at DECAY 0: its time constant against SUSTAIN
    t_end = on + 2.0
    sw = float(v[pk]) - vs
    if abs(sw) > 0.02:
        k = decim(pk + idx(0.002), idx(t_end))
        t = k / FS - pk / FS
        y = v[k]
        def f(t, A, tau, c):
            return c + A * np.exp(-t / tau)
        try:
            p, _ = curve_fit(f, t, y, p0=[sw, 0.05, vs], maxfev=20000)
            res = y - f(t, *p)
            out['decay0_to_sustain'] = dict(tau_s=r(p[1], 6), A_V=r(p[0], 4), final_V=r(p[2], 4),
                                            rms_resid_mV=r(1000 * np.sqrt(np.mean(res ** 2)), 2))
            # a fast decay plus a slow settling (seen at the high marks as an undershoot, or at 10 as a creep up)
            def f2(t, A1, t1, A2, t2, c):
                return c + A1 * np.exp(-t / t1) + A2 * np.exp(-t / t2)
            try:
                p2, _ = curve_fit(f2, t, y, p0=[sw, 0.02, -0.02, 0.15, vs],
                                  bounds=([-10, 5e-4, -10, 0.05, -1], [10, 0.08, 10, 3.0, 6]), maxfev=40000)
                res2 = y - f2(t, *p2)
                out['decay0_to_sustain']['two_exp'] = dict(tau_fast_s=r(p2[1], 6), A_fast_V=r(p2[0], 4), tau_slow_s=r(p2[3], 6),
                                                           A_slow_V=r(p2[2], 4), final_V=r(p2[4], 4),
                                                           rms_resid_mV=r(1000 * np.sqrt(np.mean(res2 ** 2)), 2))
            except Exception as e:  # noqa: BLE001
                out['decay0_to_sustain']['two_exp'] = dict(error=str(e))
        except Exception as e:  # noqa: BLE001
            out['decay0_to_sustain'] = dict(error=str(e))
    out['eg2rev'] = rev_fit(v, d['eg2rev'])
    out['eg2rev_rest_V'] = r(med(d['eg2rev'], on - 0.5, on - 0.02))
    out['eg2rev_during_sustain_V'] = r(float(np.mean(d['eg2rev'][a0:a1])))
    out['eg2rev_rest_over_sustain_V'] = r(out['eg2rev_rest_V'] / vs, 4) if vs > 0.1 else None
    # REV against (EG2 - SUSTAIN level) in each phase: release (gate off, 0-20 ms) and the DECAY 0 fall (peak + 3 ms
    # to peak + 60 ms); the rest and release follow -1.08, the decay does not when SUSTAIN > 0
    rv = d['eg2rev']
    def slope(i0, i1):
        x = v[i0:i1] - vs
        if np.ptp(x) < 0.05:
            return None
        c = np.polyfit(x, rv[i0:i1], 1)
        return dict(slope=r(c[0], 4), intercept_V=r(c[1], 4))
    out['eg2rev_vs_eg2_minus_sustain'] = dict(release=slope(idx(off), idx(off + 0.02)),
                                              attack=slope(i_on + idx(0.0075), pk - idx(0.0005)),
                                              decay=slope(pk + idx(0.003), pk + idx(0.06)))
    # continuous gain against EG2 volts through the decay from the peak (2 ms lock-in windows, 0.5 ms hop)
    w, hop = idx(0.002), idx(0.0005)
    pts = []
    for i in range(i_on - idx(0.01), idx(on + 1.0), hop):
        pts.append((float(np.mean(v[i:i + w])), lock(m[i:i + w], i)))
    out['_curve'] = pts
    return out


def vca_law(rows):
    """Steady gain against EG2 volts: linear-with-offset and exponential fits; continuous curve from transients."""
    V = np.array([x['eg2_sustain_V'] for x in rows])
    A = np.array([x['main_amp_fs'] for x in rows])
    ref = A[np.argmax(V)]
    rel_db = 20 * np.log10(np.maximum(A, 1e-12) / ref)
    out = dict(points=[dict(mark=x['mark'], eg2_V=x['eg2_sustain_V'], rel_db=r(db, 2), amp_over_top=r(a / ref, 5))
                       for x, db, a in zip(rows, rel_db, A)])
    hi = V > 1.0
    c = np.polyfit(V[hi], A[hi], 1)
    out['linear_fit_above_1V'] = dict(zero_crossing_V=r(-c[1] / c[0], 4), slope_fs_per_V=r(c[0], 5),
                                      max_resid_pct_of_top=r(100 * np.max(np.abs(A[hi] - np.polyval(c, V[hi]))) / ref, 3),
                                      predicted_vs_measured_below_1V={str(x['mark']): [r(np.polyval(c, x['eg2_sustain_V']) / ref, 5), r(x['main_amp_fs'] / ref, 5)]
                                                                      for x in rows if x['eg2_sustain_V'] <= 1.0})
    ok = (V > 0.05)
    ce = np.polyfit(V[ok], rel_db[ok], 1)
    out['exponential_fit_dB_linear_in_V'] = dict(db_per_V=r(ce[0], 3), rms_resid_db=r(np.sqrt(np.mean((rel_db[ok] - np.polyval(ce, V[ok])) ** 2)), 2))
    # power law A ~ V^n over the marks above 0.05 V
    cp = np.polyfit(np.log(V[ok]), np.log(A[ok]), 1)
    out['power_fit'] = dict(exponent=r(cp[0], 3), rms_resid_db=r(20 / np.log(10) * np.sqrt(np.mean((np.log(A[ok]) - np.polyval(cp, np.log(V[ok]))) ** 2)), 2))
    # continuous curve: all transient points, binned by EG2 volts
    pts = np.array([p for x in rows for p in x['_curve']])
    bins = np.arange(-0.05, 5.15, 0.1)
    curve = []
    for lo, hi_ in zip(bins[:-1], bins[1:]):
        s = (pts[:, 0] >= lo) & (pts[:, 0] < hi_)
        if s.sum() >= 3:
            curve.append(dict(eg2_V=r(float(np.median(pts[s, 0])), 3), amp_over_top=r(float(np.median(pts[s, 1])) / ref, 5),
                              spread=r(float(np.std(pts[s, 1])) / ref, 5), n=int(s.sum())))
    out['transient_curve'] = curve
    o = np.argsort(V)
    out['local_slope_amp_over_top_per_V'] = {f'{rows[i]["mark"]}->{rows[j]["mark"]}': r((A[j] - A[i]) / ref / (V[j] - V[i]), 4)
                                             for i, j in zip(o[:-1], o[1:])}
    hi2 = V > 1.3
    cq = np.polyfit(V[hi2], A[hi2] / ref, 2)
    out['quadratic_fit_above_1.3V'] = dict(coef_amp_over_top=[r(c, 5) for c in cq],
                                           max_resid_pct=r(100 * np.max(np.abs(A[hi2] / ref - np.polyval(cq, V[hi2]))), 3))
    leak = np.array([[x['leak_before_fs'], x['leak_after_fs']] for x in rows])
    out['gate_off_leak_db_rel_top'] = dict(median=r(20 * np.log10(np.median(leak) / ref), 2), min=r(20 * np.log10(leak.min() / ref), 2),
                                           max=r(20 * np.log10(leak.max() / ref), 2),
                                           noise_1100Hz_db_rel_top=r(20 * np.log10(np.median([x['noise_1100Hz_before_fs'] for x in rows]) / ref), 2))
    return out


# ---- 6. KBD-hold: EGs under the note-priority program -----------------------------------------------------
def kbd_hold():
    d = load('KBD-hold')
    out = dict(take=T['KBD-hold']['file'], gate_on_s=r(d['on'], 4), gate_off_s=r(d['off'], 4), events=[])
    for t in sorted(d['on'] + d['off']):
        out['events'].append(dict(t=r(t, 4), kind='on' if t in d['on'] else 'off',
                                  eg1_before_V=r(med(d['eg1'], t - 0.01, t - 0.001)), eg2_before_V=r(med(d['eg2'], t - 0.01, t - 0.001)),
                                  eg1_after_50ms_V=r(med(d['eg1'], t + 0.045, t + 0.05)), eg2_after_50ms_V=r(med(d['eg2'], t + 0.045, t + 0.05))))
    # the second key (MIDI 60 at 2.5 s while 48 is held) and the legato 60->64 at 11.5 s: any dip in EG1/EG2?
    for name, t0 in (('second_key_2.5s', 2.5), ('lift_60_4.5s', 4.5), ('legato_64_11.5s', 11.5), ('lift_60_12s', 12.0)):
        sl = slice(idx(t0 - 0.05), idx(t0 + 0.2))
        out[name] = dict(eg1_min_V=r(float(d['eg1'][sl].min())), eg2_min_V=r(float(d['eg2'][sl].min())),
                         kbdcv_before_V=r(med(d['kbdcv'], t0 - 0.05, t0 - 0.0)), kbdcv_after_V=r(med(d['kbdcv'], t0 + 0.1, t0 + 0.2)))
    return out


# ---- 7. mark-0 repeats: every take with EG1 0/0/0 and EG2 attack 0 -----------------------------------------
def mark0_repeats():
    rows = []
    for st, row in T.items():
        p = row['panel']
        if row.get('block') not in ('eg', 'known', 'porta', 'end', 'vco', 'pw', 'mix', 'fself'):
            continue
        if not (p['eg1_delay'] == 0 and p['eg1_attack'] == 0 and p['eg1_release'] == 0 and p['eg2_attack'] == 0):
            continue
        notes = row['program']['notes']
        if not isinstance(notes, list) or len(notes) != 1:
            continue
        d = egio.load(row)
        on, off = egio.edges(d['trig'])
        if len(on) != 1 or len(off) != 1 or off[0] - on[0] < 0.09:
            continue
        on, off = on[0], off[0]
        v1 = d['eg1']
        v0 = med(v1, on - 0.3, on - 0.02)
        held = med(v1, off - 0.05, off - 0.005)
        a = attack(v1, on, min(off, on + 0.05), v0, held)
        rl = fall(v1, off, min(off + 0.2, len(v1) / FS), held, v0)
        v2 = d['eg2']
        e2 = cross(v2, 0.5 * FULL['eg2'], idx(on), idx(off), True)
        x = dict(stage=st, gate_s=r(off - on, 3), eg1_held_V=r(held), eg1_t10_90_ms=r(1000 * a['t10_90_s'], 3) if a['t10_90_s'] else None,
                 eg1_start_ms=r(1000 * a['start_1pct_s'], 3) if a['start_1pct_s'] else None,
                 eg1_rel_t63_ms=r(1000 * rl['t63_s'], 3) if rl['t63_s'] else None,
                 eg1_rel_delay2_ms=r(1000 * rl['delay_2pct_s'], 3) if rl['delay_2pct_s'] else None,
                 eg1_rel_tail_tau_ms=r(1000 * rl['exp_fit_tail_50_5']['tau_s'], 3) if 'exp_fit_tail_50_5' in rl else None,
                 eg2_t50_ms=r(1000 * (e2 - on), 3) if e2 else None)
        if p['eg2_sustain'] == 10 and p['eg2_decay'] == 0 and p['eg2_hold'] == 0:
            h2 = med(v2, off - 0.05, off - 0.005)
            a2 = attack(v2, on, min(off, on + 0.012), med(v2, on - 0.3, on - 0.02), h2)
            x['eg2_start_ms'] = r(1000 * a2['start_1pct_s'], 3) if a2['start_1pct_s'] else None
            if p['eg2_release'] == 0:
                r2 = fall(v2, off, min(off + 0.1, len(v2) / FS), h2, med(v2, on - 0.3, on - 0.02))
                x['eg2_rel_t63_ms'] = r(1000 * r2['t63_s'], 3) if r2['t63_s'] else None
                x['eg2_rel_delay2_ms'] = r(1000 * r2['delay_2pct_s'], 3) if r2['delay_2pct_s'] else None
                x['eg2_rel_tau_ms'] = r(1000 * r2['exp_fit_tail_50_5']['tau_s'], 3) if 'exp_fit_tail_50_5' in r2 else None
            x['eg2_held_V'] = r(h2)
        rows.append(x)
    keys = sorted({k for x in rows for k in x if k != 'stage'})
    stats = {}
    for k in keys:
        a = np.array([x[k] for x in rows if x.get(k) is not None], float)
        if len(a):
            stats[k] = dict(n=int(len(a)), median=r(np.median(a), 4), min=r(a.min(), 4), max=r(a.max(), 4), std=r(a.std(), 4))
    # EG1's release start (delay to 2 % down) grouped by gate length: it depends on how long the gate was held
    groups = {}
    for x in rows:
        g = '<0.2 s' if x['gate_s'] < 0.2 else ('2.5-5 s' if x['gate_s'] < 5.5 else '7.5-26 s')
        groups.setdefault(g, []).append(x['eg1_rel_delay2_ms'])
    stats['eg1_rel_delay2_ms_by_gate'] = {g: dict(n=len(v), median=r(np.median(v), 3), min=r(min(v), 3), max=r(max(v), 3)) for g, v in groups.items()}
    return dict(takes=rows, stats=stats)


def main():
    res = dict(source='session-2026-11-23 takes, analysis/eg/eg_analysis.py', full_levels_V=dict((k, r(v)) for k, v in FULL.items()),
               rest_levels_V=dict((k, r(v)) for k, v in REST.items()))
    res['eg2_full_unloaded_V'] = r(egio.unloaded(FULL['eg2']))
    res['loading'] = dict(meter_open_V=egio.LOAD_OPEN_V, es6_loaded_V=egio.LOAD_ES6_V,
                          factor=r(egio.LOAD_OPEN_V / egio.LOAD_ES6_V, 5))
    # loading-check file: EG levels while the 300 s note was held
    import soundfile as sf  # noqa: F401
    k = egio.load('takes/meter/K-load.wav')
    on, off = egio.edges(k['trig'])
    t0 = (on[0] if on else 0) + 5
    t1 = (off[0] if off else len(k['eg2']) / FS) - 1
    # 1 s medians; the lead was out of ES-6 A2 for a stretch in the middle (reads 0 V there)
    sec = np.array([np.median(k['eg2'][i * FS:(i + 1) * FS]) for i in range(int(t0), int(t1))])
    plugged = sec > 1.0
    edges_ = np.nonzero(np.diff(plugged.astype(int)))[0]
    segs, start = [], 0
    for e in list(edges_) + [len(sec) - 1]:
        segs.append((int(t0) + int(start), int(t0) + int(e) + 1, bool(plugged[start])))
        start = e + 1
    res['loading']['K_load_wav'] = dict(
        segments=[dict(from_s=a, to_s=b, lead_in_es6=p, eg2_median_V=r(float(np.median(sec[a - int(t0):b - int(t0)])), 4),
                       eg2_spread_mV=r(1000 * float(np.ptp(sec[a - int(t0):b - int(t0)])), 2)) for a, b, p in segs],
        eg1_median_V=r(float(np.median(k['eg1'][idx(t0):idx(t1)]))), gate_on=r(on, 3), gate_off=r(off, 3),
        note='panel as EG-AR-05-end; EG2 SUSTAIN 10, note held 300 s')

    print('EG-AR ...', flush=True)
    res['ar'] = {st: eg_ar(st) for st in [f'EG-AR-{m:02d}' for m in range(11)] + ['EG-AR-05-end']}
    print('decay ...', flush=True)
    res['decay'] = {st: eg2_decay(st) for st in [f'EG2-decay-{m:02d}' for m in range(11)]}
    print('hold ...', flush=True)
    res['hold'] = {st: eg2_hold(st) for st in [f'EG2-hold-{m:02d}' for m in range(11)]}
    print('delay ...', flush=True)
    res['delay'] = {st: eg1_delay(st) for st in [f'EG1-delay-{m:02d}' for m in range(1, 11)]}
    print('vca ...', flush=True)
    rows = [vca(f'VCA-sus-{m:02d}') for m in range(11)]
    res['vca_law'] = vca_law(rows)
    for x in rows:
        x.pop('_curve')
    res['vca'] = {f'VCA-sus-{x["mark"]:02d}': x for x in rows}
    print('kbd-hold, mark-0 repeats ...', flush=True)
    res['kbd_hold'] = kbd_hold()
    res['mark0_repeats'] = mark0_repeats()

    # ---- tables per control and their laws
    M = list(range(11))
    def g(dct, *path):
        for p in path:
            if dct is None:
                return None
            dct = dct.get(p)
        return dct
    ar = res['ar']
    tab = {}
    for eg in ('eg1', 'eg2'):
        tab[f'{eg}_attack_10_90_s'] = [g(ar[f'EG-AR-{m:02d}'], eg, 'attack', 't10_90_s') for m in M]
        tab[f'{eg}_attack_63_s'] = [g(ar[f'EG-AR-{m:02d}'], eg, 'attack', 't63_s') for m in M]
        tab[f'{eg}_release_90_10_s'] = [g(ar[f'EG-AR-{m:02d}'], eg, 'release', 't90_10_s') for m in M]
        tab[f'{eg}_release_63_s'] = [g(ar[f'EG-AR-{m:02d}'], eg, 'release', 't63_s') for m in M]
        tab[f'{eg}_release_tau_s'] = [g(ar[f'EG-AR-{m:02d}'], eg, 'release', 'exp_fit_90_5', 'tau_s') for m in M]
    dc = res['decay']
    tab['eg2_decay_90_10_s'] = [g(dc[f'EG2-decay-{m:02d}'], 'decay', 't90_10_s') for m in M]
    tab['eg2_decay_63_s'] = [g(dc[f'EG2-decay-{m:02d}'], 'decay', 't63_s') for m in M]
    tab['eg2_decay_tau_s'] = [g(dc[f'EG2-decay-{m:02d}'], 'decay', 'exp_fit_90_5', 'tau_s') for m in M]
    h0 = res['hold']['EG2-hold-00'].get('fall50_from_gate_on_s')
    tab['eg2_hold_fall50_from_on_s'] = [res['hold'][f'EG2-hold-{m:02d}'].get('fall50_from_gate_on_s') for m in M]
    tab['eg2_hold_excess_s'] = [(x - h0 if x is not None else None) for x in tab['eg2_hold_fall50_from_on_s']]
    d0 = ar['EG-AR-00']['eg1']['attack']['t50_s']
    tab['eg1_delay_t50_from_on_s'] = [d0] + [g(res['delay'][f'EG1-delay-{m:02d}'], 'attack', 't50_s') for m in M[1:]]
    tab['eg1_delay_excess_s'] = [(x - d0 if x is not None else None) for x in tab['eg1_delay_t50_from_on_s']]
    tab['eg2_sustain_V'] = [res['vca'][f'VCA-sus-{m:02d}']['eg2_sustain_V'] for m in M]
    top = tab['eg2_sustain_V'][10]
    tab['eg2_sustain_frac_of_sus10'] = [r(x / top, 4) for x in tab['eg2_sustain_V']]
    tab['eg2_decay0_tau_to_sustain_s'] = [g(res['vca'][f'VCA-sus-{m:02d}'], 'decay0_to_sustain', 'tau_s') for m in M]
    tab['eg2_decay0_tau_fast_2exp_s'] = [g(res['vca'][f'VCA-sus-{m:02d}'], 'decay0_to_sustain', 'two_exp', 'tau_fast_s') for m in M]
    tab['eg2_decay0_tau_slow_2exp_s'] = [g(res['vca'][f'VCA-sus-{m:02d}'], 'decay0_to_sustain', 'two_exp', 'tau_slow_s') for m in M]
    tab['eg2_decay0_A_slow_2exp_V'] = [g(res['vca'][f'VCA-sus-{m:02d}'], 'decay0_to_sustain', 'two_exp', 'A_slow_V') for m in M]
    res['tables_by_mark'] = {k: [r(x, 6) for x in v] for k, v in tab.items()}
    laws = {}
    for k, v in tab.items():
        if k.startswith('eg2_sustain') or k.endswith('excess_s'):
            continue
        laws[k] = mark_law(M, v)
    for k in ('eg2_hold_excess_s', 'eg1_delay_excess_s'):
        laws[k] = mark_law(M[1:], tab[k][1:], floor_mark=1)
    # one law for every time knob? the median normalised fraction over six time controls (HOLD lacks marks 9-10), and the spread
    tk = ['eg1_attack_63_s', 'eg1_release_tau_s', 'eg1_delay_t50_from_on_s', 'eg2_attack_63_s', 'eg2_decay_tau_s', 'eg2_release_tau_s']
    nf = np.array([[laws[k]['normalised_fraction'][str(m)] for m in M] for k in tk])
    laws['time_knobs_common'] = dict(controls=tk, median_normalised_fraction=[r(x, 4) for x in np.median(nf, 0)],
                                     min=[r(x, 4) for x in nf.min(0)], max=[r(x, 4) for x in nf.max(0)],
                                     delay_over_eg1_attack_tau=[r(tab['eg1_delay_excess_s'][m] / R_tau, 3) if m else None
                                                                for m, R_tau in zip(M, [g(ar[f'EG-AR-{m:02d}'], 'eg1', 'attack', 'exp_fit', 'tau_s') for m in M])],
                                     hold_over_eg1_delay=[r(tab['eg2_hold_fall50_from_on_s'][m] / tab['eg1_delay_excess_s'][m], 3)
                                                          if m and tab['eg2_hold_fall50_from_on_s'][m] else None for m in M])
    # sustain law: linear in mark?
    sv = np.array(tab['eg2_sustain_V'])
    c = np.polyfit(M, sv, 1)
    laws['eg2_sustain_V'] = dict(linear_fit_V_per_mark=r(c[0], 4), intercept_V=r(c[1], 4),
                                 max_resid_V=r(float(np.max(np.abs(sv - np.polyval(c, M)))), 4),
                                 resid_by_mark=[r(x, 4) for x in sv - np.polyval(c, M)])
    # DECAY 0's fall to SUSTAIN: time constant against the sustain fraction x, as a linear pot (P) fed through a top
    # resistor (rho*P) in series with the decay path: tau = tau0 + P*C * x*((1-x) + rho)   (marks 0-8; 9 and 10 settle
    # with a second, slow component and are left out)
    x = np.array(tab['eg2_sustain_frac_of_sus10'], float)
    tf = np.array(tab['eg2_decay0_tau_fast_2exp_s'], float)
    fpot = lambda x, t0, a, rho: t0 + a * x * ((1 - x) + rho)
    pp, _ = curve_fit(fpot, x[:9], tf[:9], p0=[0.007, 0.1, 0.1])
    laws['eg2_decay0_tau_vs_sustain_pot_model'] = dict(model='tau = tau0 + PC * x * ((1 - x) + rho), x = SUSTAIN level / SUSTAIN-10 level, marks 0-8',
                                                       tau0_s=r(pp[0], 5), PC_s=r(pp[1], 5), rho=r(pp[2], 4),
                                                       resid_ms=[r(1000 * v, 2) for v in tf[:9] - fpot(x[:9], *pp)],
                                                       predicted_mark9_10_s=[r(fpot(x[9], *pp), 5), r(fpot(x[10], *pp), 5)],
                                                       measured_mark9_10_s=[r(tf[9], 5), r(tf[10], 5)])
    res['laws'] = laws

    # ---- repeatability EG-AR-05 vs -end
    a, b = ar['EG-AR-05'], ar['EG-AR-05-end']
    rep = {}
    for eg in ('eg1', 'eg2'):
        for ph, keys in (('attack', ('t10_90_s', 't63_s')), ('release', ('t90_10_s', 't63_s'))):
            for kk in keys:
                x, y = a[eg][ph][kk], b[eg][ph][kk]
                rep[f'{eg}_{ph}_{kk}'] = dict(start=x, end=y, diff_s=r(y - x, 5) if x and y else None,
                                              diff_pct=r(100 * (y - x) / x, 2) if x and y else None)
        rep[f'{eg}_held_V'] = dict(start=a[eg]['held_before_off_V'], end=b[eg]['held_before_off_V'],
                                   diff_pct=r(100 * (b[eg]['held_before_off_V'] - a[eg]['held_before_off_V']) / a[eg]['held_before_off_V'], 3))
    res['repeat_EG-AR-05'] = rep
    OUT.write_text(json.dumps(res, indent=1))
    print('wrote', OUT)


if __name__ == '__main__':
    main()
