#!/usr/bin/env python3
"""Measure the hardware reference's staged takes of 2026-11-06 (the K-2 session's receipts).

    analyze_reference.py SESSION_DIR OUT_DIR

SESSION_DIR holds capture-receipts/, media/ and capture-setup.json as the capture project wrote them.
Writes OUT_DIR/filters.json, oscillators.json, envelopes.json, eg2.json and summary.md. No sample is
rescaled; levels are dBFS at the converter (main audio: 828ES rear Analog IN 1 at +20 dB trim; ES-6
returns not calibrated in volts, so envelope levels are ratios and times only).

Filters: each take is the drawn voice's saw (VCO 1, 8', MIDI 60) through the filter at one mark, held
still. The filter's response at the note's harmonics is the take's harmonic amplitudes over those of
the open take of the same FILTER TYPE (both cutoffs open, peaks 0). A two-pole low- or high-pass is
fitted to the harmonics above the noise floor: the corner frequency, the Q, a flat gain.
"""
import json, math, sys
from pathlib import Path
import numpy as np
from scipy.optimize import least_squares

FS = 48000
SESSION, OUT = Path(sys.argv[1]), Path(sys.argv[2])
OUT.mkdir(parents=True, exist_ok=True)
META = json.loads((SESSION / 'capture-setup.json').read_text())
NAME = {i['track']: i['name'] for i in META['inputs']}
TRACK = {v: k for k, v in NAME.items()}
MAIN, EG1, EG2, EG1R, EG2R, KBD, MG = (TRACK[n] for n in ('K2 Main Audio', 'ADAT A 1', 'ADAT A 2', 'ADAT A 3', 'ADAT A 4', 'ADAT A 5', 'ADAT A 6'))


def receipts():
    out = {}
    for p in sorted((SESSION / 'capture-receipts').glob('*.json')):
        r = json.loads(p.read_text())
        # the two EG2-A-fast takes were made before stages were recorded in receipts: named by their label
        st = r.get('stage') or (r.get('label', '').split()[0] if r.get('label', '').startswith('EG2-') else None)
        if st and r.get('complete'):
            out.setdefault(st, []).append((p.name, r))
    return out


def wav(r, track):
    w = next(w for w in r['waves'] if w['track'] == track)
    d = (SESSION / 'media' / (w['sha256'] + '.wav')).read_bytes()
    i = d.find(b'data')
    return np.frombuffer(d[i + 8:], '<f4').astype(np.float64)


def f0_of(x, guess):
    """The fundamental by the peak of a zero-padded Hann spectrum near a guess, refined parabolically."""
    n = 1 << int(math.ceil(math.log2(len(x) * 16)))
    X = np.abs(np.fft.rfft((x - x.mean()) * np.hanning(len(x)), n))
    fr = np.fft.rfftfreq(n, 1 / FS)
    band = (fr > guess / 1.3) & (fr < guess * 1.3)
    k = np.flatnonzero(band)[np.argmax(X[band])]
    a, b, c = np.log(X[k - 1:k + 2] + 1e-300)
    return fr[k] + 0.5 * (a - c) / (a - 2 * b + c) * (fr[1] - fr[0])


def harmonics(x, f0, nmax=None):
    """Each harmonic's amplitude (peak, in full-scale units) by a least-squares fit of a sine and cosine at k f0."""
    t = np.arange(len(x)) / FS
    w = np.hanning(len(x)); x = (x - x.mean())
    ks = np.arange(1, (nmax or int(20000 / f0)) + 1)
    amps = []
    for k in ks:
        c, s = np.cos(2 * np.pi * k * f0 * t), np.sin(2 * np.pi * k * f0 * t)
        a = 2 * np.dot(x * w, c) / w.sum(); b = 2 * np.dot(x * w, s) / w.sum()
        amps.append(math.hypot(a, b))
    return ks * f0, np.array(amps)


def db(x):
    return 20 * np.log10(np.maximum(x, 1e-30))


def two_pole(f, fc, q, kind):
    s = 1j * f / fc
    h = 1 / (s * s + s / q + 1)
    return np.abs(h * s * s) if kind == 'hp' else np.abs(h)


# ---------------------------------------------------------------- filters
FLOOR_DB = -32.0
def filters(R):
    seg = lambda x: x[int(1.4 * FS):int(3.9 * FS)]          # the 5 s takes: the note from 1 s to 4 s
    seg30 = lambda x: x[int(8 * FS):int(10.5 * FS)]         # the 30 s take: the same 2.5 s length (pitch drift smears longer windows)
    noise = lambda x: x[int(0.1 * FS):int(0.9 * FS)]
    open_take = {0: 'F1-HP00-pk0', 1: 'F2-LP10-pk0'}
    ref = {}
    for ft, st in open_take.items():
        name, r = R[st][-1]; x = seg(wav(r, MAIN))
        f0 = f0_of(x, 260.0); fr, a = harmonics(x, f0)
        ref[ft] = dict(take=name, f0=f0, freq=fr, amp=a)
    out = []
    for st, rs in R.items():
        if not (st.startswith('F1-') or st.startswith('F2-')) or st == 'F1-LP-sweep': continue
        name, r = rs[-1]; panel = r['panel']; ft = panel['ftype']
        xfull = wav(r, MAIN); x = seg(xfull) if r['mode'] == 'FMARK' else seg30(xfull)
        f0 = ref[ft]['f0']; fr, a = harmonics(x, f0)
        nf = harmonics(noise(xfull)[:len(x)] if len(noise(xfull)) >= len(x) else np.resize(noise(xfull), len(x)), f0)[1]
        H = a / ref[ft]['amp']
        # above the noise, and above the floor where the response stops falling (about -40 dB at every
        # harmonic with the low-pass shut: signal reaching the output around the filter)
        ok = (a > 4 * np.maximum(nf, 1e-7)) & (ref[ft]['amp'] > 1e-5) & (db(H) > FLOOR_DB)
        kind = 'lp' if '-LP' in st else 'hp'
        mark = panel[f'{kind}_cut']; peak = panel[f'{kind}_peak']
        rec = dict(stage=st, take=name, filter_type=['REV 1', 'REV 2'][ft], kind=kind, mark=mark, peak=peak,
                   rms_dbfs=float(db(x.std() * math.sqrt(2))), harmonics_used=int(ok.sum()),
                   response_db=[[float(f), float(h)] for f, h, o in zip(fr, db(H), ok) if o])
        if ok.sum() >= 3:
            ff, hh = fr[ok], db(H[ok])
            def res(p):
                fc, q, g = math.exp(p[0]), math.exp(p[1]), p[2]
                return db(two_pole(ff, fc, q, kind)) + g - hh
            best = None
            for fc0 in np.geomspace(20, 30000, 25):
                for q0 in (0.5, 0.707, 1.5, 4):
                    s = least_squares(res, [math.log(fc0), math.log(q0), 0.0],
                                      bounds=([math.log(5), math.log(0.3), -6], [math.log(80000), math.log(60), 6]))
                    if best is None or s.cost < best.cost: best = s
            fc, q, g = math.exp(best.x[0]), math.exp(best.x[1]), best.x[2]
            rec.update(fit_fc_hz=fc, fit_q=q, fit_gain_db=g, fit_rms_error_db=float(math.sqrt(2 * best.cost / ok.sum())),
                       fit_within_measured_band=bool(ff.min() / 1.5 < fc < ff.max() * 1.5))
        out.append(rec)
    out.sort(key=lambda r: (r['filter_type'], r['kind'], r['peak'], r['mark']))
    return dict(open_takes={['REV 1', 'REV 2'][k]: dict(take=v['take'], f0_hz=v['f0']) for k, v in ref.items()}, takes=out)


# ---------------------------------------------------------------- oscillators
NOTES = [(36, 3.0), (48, 9.0), (60, 15.0), (72, 21.0)]   # MIDI key, note-on (s); each held 3 s
def oscillators(R):
    out = []
    for st in ('OSC-VCO1-tri', 'OSC-VCO1-saw', 'OSC-VCO1-pulse-square', 'OSC-VCO2-saw', 'OSC-VCO2-square', 'OSC-VCO2-pulse'):
        name, r = R[st][-1]; x = wav(r, MAIN); kbd = wav(r, KBD)
        notes = []
        for key, on in NOTES:
            s = x[int((on + 0.4) * FS):int((on + 2.9) * FS)]
            et = 440 * 2 ** ((key - 69) / 12); f0 = f0_of(s, et); fr, a = harmonics(s, f0, nmax=min(40, int(20000 / f0)))
            notes.append(dict(key=key, f0_hz=f0, cents_from_equal_temperament=1200 * math.log2(f0 / et),
                              rms_dbfs=float(db(s.std() * math.sqrt(2))),
                              harmonics_db_re_fundamental=[float(v) for v in db(a / a[0])],
                              kbd_cv_fs=float(np.median(kbd[int((on + 0.4) * FS):int((on + 2.9) * FS)]))))
        c = [n['cents_from_equal_temperament'] for n in notes]
        out.append(dict(stage=st, take=name, notes=notes,
                        octave_cents=[1200 * math.log2(notes[i + 1]['f0_hz'] / notes[i]['f0_hz']) for i in range(3)],
                        kbd_cv_fs_per_octave=[notes[i + 1]['kbd_cv_fs'] - notes[i]['kbd_cv_fs'] for i in range(3)]))
    return out


# ---------------------------------------------------------------- envelopes (ES-6, DC-coupled, uncalibrated in volts)
def edges(gate_on, gate_off, x, rest, top):
    """Times on one envelope segment: 10-90 % rise from gate on; after the peak, the time to fall 63 % of the way
    from the peak to where it settles before gate off (decay); after gate off, the time constant to rest (release)."""
    out = {}
    seg = x[int(gate_on * FS):int(gate_off * FS)]
    pk = int(np.argmax(seg)); vpk = seg[pk]
    lo, hi = rest + 0.1 * (vpk - rest), rest + 0.9 * (vpk - rest)
    i10 = np.argmax(seg >= lo); i90 = np.argmax(seg >= hi)
    out['attack_10_90_ms'] = 1000 * (i90 - i10) / FS
    out['peak_fs'] = float(vpk); out['peak_at_ms'] = 1000 * pk / FS
    sus = float(np.median(seg[-int(0.2 * FS):])); out['before_release_fs'] = sus
    if vpk - sus > 0.02 * (vpk - rest):
        tgt = vpk - 0.632 * (vpk - sus); after = seg[pk:]
        out['decay_63_ms'] = 1000 * int(np.argmax(after <= tgt)) / FS
    tail = x[int(gate_off * FS):]
    tgt = rest + 0.368 * (sus - rest)
    j = np.argmax(tail <= tgt) if sus > rest + 0.01 else 0
    out['release_63_ms'] = 1000 * int(j) / FS if (tail <= tgt).any() else None
    out['level_at_end_fs'] = float(tail[-FS // 10:].mean())
    return out


ENV_NOTES = [(3.0, 8.0), (15.0, 17.0), (22.0, 30.0)]      # ENV clip: 6-16, 30-34, 44-60 beats
def envelopes(R):
    out = []
    for st in ('ENV-fast', 'ENV-attack5', 'ENV-decay5'):
        name, r = R[st][-1]; rec = dict(stage=st, take=name, panel={k: r['panel'][k] for k in r['panel'] if k.startswith('eg')})
        for lab, tr in (('eg1', EG1), ('eg2', EG2), ('eg1_rev', EG1R), ('eg2_rev', EG2R)):
            x = wav(r, tr); rest = float(np.median(x[:int(2.5 * FS)]))
            if lab.endswith('rev'):
                rec[lab] = dict(rest_fs=rest, min_fs=float(x.min()))
                continue
            rec[lab] = dict(rest_fs=rest, notes=[edges(a, b, x, rest, None) for a, b in ENV_NOTES])
        a = wav(r, EG1); b = wav(r, EG1R); m = np.abs(a - a.mean()) > 0.02
        rec['eg1_rev_vs_eg1_slope'] = float(np.polyfit(a[m][::50], b[m][::50], 1)[0]) if m.any() else None
        a = wav(r, EG2); b = wav(r, EG2R); m = np.abs(a - a.mean()) > 0.02
        rec['eg2_rev_vs_eg2_slope'] = float(np.polyfit(a[m][::50], b[m][::50], 1)[0]) if m.any() else None
        out.append(rec)
    return out


# ---------------------------------------------------------------- the EG2 diagnostic
# EG2 clip (beats at 120 bpm, 0.5 s a beat): notes at 6 (10 beats), 401/25 (4), 511/25 (4), 711/25 (6),
# 40 (1/5), 1006/25 (1/5), 46 (4); then the tail to 120 beats (60 s)
EG2_NOTES = [(6, 10), (401 / 25, 4), (511 / 25, 4), (711 / 25, 6), (40, 1 / 5), (1006 / 25, 1 / 5), (46, 4)]
def eg2(R):
    out = []
    for st in ('EG2-A-fast', 'EG2-B-history', 'EG2-C-hold'):
        for name, r in R.get(st, []):
            x = wav(r, EG2); xr = wav(r, EG2R); rest = float(np.median(x[:int(2.5 * FS)]))
            notes = []
            for pos, dur in EG2_NOTES:
                on, off = pos / 2, (pos + dur) / 2
                i0 = int(on * FS)
                notes.append(dict(on_s=on, off_s=off, gap_before_ms=None,
                                  level_at_on_fs=float(x[i0 - 48:i0].mean()), peak_fs=float(x[i0:int((off + 0.5) * FS)].max()),
                                  level_at_off_fs=float(x[int(off * FS) - 48:int(off * FS)].mean()),
                                  ms_above_90pct=float(1000 * np.sum(x[i0:int((off + 1.0) * FS)] > rest + 0.9 * (x.max() - rest)) / FS)))
            for i in range(1, len(notes)): notes[i]['gap_before_ms'] = 1000 * (notes[i]['on_s'] - notes[i - 1]['off_s'])
            m = np.abs(x - rest) > 0.02
            slope = float(np.polyfit(x[m][::50], xr[m][::50], 1)[0]) if m.any() else None
            end = x[-FS // 2:].mean()
            out.append(dict(stage=st, take=name, rest_fs=rest, peak_fs=float(x.max()), notes=notes, rev_vs_eg2_slope=slope,
                            level_last_half_second_fs=float(end), still_moving_at_end=bool(abs(end - rest) > 0.0005),
                            panel={k: r['panel'][k] for k in r['panel'] if k.startswith('eg2')} if 'panel' in r else None))
    return out


R = receipts()
F = filters(R); (OUT / 'filters.json').write_text(json.dumps(F, indent=1) + '\n')
O = oscillators(R); (OUT / 'oscillators.json').write_text(json.dumps(O, indent=1) + '\n')
E = envelopes(R); (OUT / 'envelopes.json').write_text(json.dumps(E, indent=1) + '\n')
G = eg2(R); (OUT / 'eg2.json').write_text(json.dumps(G, indent=1) + '\n')
print('filters', len(F['takes']), 'oscillators', len(O), 'envelopes', len(E), 'eg2', len(G))
