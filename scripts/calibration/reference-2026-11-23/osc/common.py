"""Shared helpers for the oscillator / keyboard / mixer / MG / noise analysis of the 2026-11-23 session.

Reads only: the session's manifest.jsonl, es6-cal.json, es3-meter.json, stages23.py and the WAVs in takes/.
Never imports rec23.py's recording functions (the hardware is live); the one helper copied from it (pitch by
harmonic sum) is reimplemented here as `harmonic_sum_f0` so nothing touching sounddevice or MIDI is loaded.
"""
import json
import sys
from functools import lru_cache
from pathlib import Path

import numpy as np
import soundfile as sf

HERE = Path(__file__).resolve().parent
SESSION = HERE.parents[1]
TAKES = SESSION / 'takes'
FS = 48000
sys.path.append(str(SESSION))   # appended, so this folder's modules win over the session's porta.py etc.
import stages23 as S  # noqa: E402  (pure data: the stage list, programs and home panel)

# channel index in every take WAV
CH = dict(main=0, eg1=1, eg2=2, eg1rev=3, eg2rev=4, kbd=5, mgtri=6, trig=7, b2=8, white=9, pink=10, mgsq=11)
CAL_KEY = {1: 'ES-6 A1 EG1 OUT', 2: 'ES-6 A2 EG2 OUT', 3: 'ES-6 A3 EG1 REV OUT', 4: 'ES-6 A4 EG2 REV OUT',
           5: 'ES-6 A5 KBD CV OUT', 6: 'ES-6 A6 MG OUT (tri)', 7: 'ES-6 B1 KBD TRIG OUT',
           8: 'ES-6 B2 ES-3 out 3 (timing copy of out 1)', 9: 'ES-6 B3 WHITE', 10: 'ES-6 B4 PINK', 11: 'ES-6 B5 MG square'}
CAL = json.loads((SESSION / 'es6-cal.json').read_text())['inputs']
ES3 = json.loads((SESSION / 'es3-meter.json').read_text())['outputs']

# VCO 1 at 8' MIDI 60 measured 2026-11-06 (report): used only as a rough starting point for searches
F60_ROUGH = 259.84


def manifest_rows():
    return [json.loads(l) for l in (SESSION / 'manifest.jsonl').open()]


@lru_cache(None)
def valid_takes():
    """{stage: manifest row} with rec23.py run()'s rule: a file is void if a correction row's valid_as starts with
    'none'; of the remaining rows for a stage the last wins. A correction that marks a file superseded (not void)
    leaves the later retake as the last row anyway."""
    rows = manifest_rows()
    void = {r['file'] for r in rows if r.get('kind') == 'correction' and r.get('valid_as', '').startswith('none')}
    out = {}
    for r in rows:
        if r.get('kind') is None and 'stage' in r and r['file'] not in void:
            out[r['stage']] = r
    return out


def corrections():
    return [r for r in manifest_rows() if r.get('kind') == 'correction']


@lru_cache(maxsize=8)
def _read(path):
    x, fs = sf.read(str(path), dtype='float32')
    assert fs == FS, (path, fs)
    return x


def load(stage):
    """(data float32 frames x 12, manifest row) for the stage's valid take."""
    r = valid_takes()[stage]
    return _read(SESSION / r['file']), r


def volts(x, ch):
    """ES-6 channel to volts with es6-cal.json (loaded reading: ES-6 loads outputs ~0.7 %, notes.md)."""
    k = CAL[CAL_KEY[ch]]
    return (x[:, ch].astype(np.float64) - k['fs_at_0V']) * k['volts_per_fs']


def gates(x, thresh=2.5):
    """Key-down intervals (s) from KBD TRIG OUT (B1): it sits at about +5.1 V with no key and drops to 0 V while a
    key is held (measured in every take)."""
    g = volts(x, CH['trig']) < thresh
    d = np.diff(np.r_[0, g.astype(np.int8), 0])
    on = np.where(d == 1)[0]; off = np.where(d == -1)[0]
    return [(a / FS, b / FS) for a, b in zip(on, off)]


def notes_of(stage):
    p = S.PROGRAMS[S.STAGES[stage]['prog']]
    return S.PHRASES[stage] if p['notes'] == 'phrase' else p['notes']


def db(v):
    return float(20 * np.log10(max(float(v), 1e-15)))


def cents(a, b):
    return float(1200 * np.log2(a / b))


def et(midi):
    """12-TET frequency, A4 = 440 Hz."""
    return 440.0 * 2 ** ((midi - 69) / 12)


# ---- spectral tools --------------------------------------------------------------------------------------------
def dtft(x, freqs, w=None):
    """Complex DTFT of x (optionally windowed by w) at arbitrary frequencies (Hz)."""
    n = np.arange(len(x))
    xw = x * (w if w is not None else 1.0)
    return np.array([np.dot(xw, np.exp(-2j * np.pi * f * n / FS)) for f in np.atleast_1d(freqs)])


def harmonic_sum_f0(m, fmin=5.0, fmax=8000.0):
    """rec23.py pitch(): fundamental by harmonic sum (log spectrum at f, 2f, 3f, 4f), refined on its own peak."""
    n = 16 * len(m); F = np.abs(np.fft.rfft(m * np.hanning(len(m)), n)) + 1e-12; df = FS / n
    L = np.log(F); cand = np.arange(int(fmin / df), int(fmax / df))
    score = sum(L[np.minimum(cand * h, len(L) - 1)] for h in (1, 2, 3, 4))
    i = cand[np.argmax(score)]; w = max(2, int(0.02 * i))
    i = i - w + int(np.argmax(F[i - w:i + w + 1]))
    a, b, c = np.log(F[i - 1:i + 2]); return float((i + 0.5 * (a - c) / (a - 2 * b + c)) * df)


def comb_f0(x, f_guess, span_cents=60.0, fmax=9000.0, hmax=40):
    """Fundamental by maximising the summed harmonic power sum_h |X(h f)|^2 (Hann window) around f_guess.
    Harmonics up to fmax (and hmax); precision is about 1/(T*H)."""
    x = np.asarray(x, np.float64); x = x - x.mean()
    w = np.hanning(len(x)); n = np.arange(len(x))
    H = int(max(1, min(hmax, fmax // f_guess)))

    def score(f):
        hs = f * np.arange(1, H + 1)
        E = np.exp(-2j * np.pi * np.outer(hs, n) / FS)
        return float(np.sum(np.abs(E @ (x * w)) ** 2))
    # coarse grid then golden-section refinement
    grid = f_guess * 2 ** (np.linspace(-span_cents, span_cents, 121) / 1200)
    sc = [score(f) for f in grid]
    i = int(np.argmax(sc)); lo, hi = grid[max(i - 1, 0)], grid[min(i + 1, len(grid) - 1)]
    g = (np.sqrt(5) - 1) / 2
    a, b = lo, hi; c = b - g * (b - a); d = a + g * (b - a); fc, fd = score(c), score(d)
    for _ in range(40):
        if fc > fd: b, d, fd = d, c, fc; c = b - g * (b - a); fc = score(c)
        else: a, c, fc = c, d, fd; d = a + g * (b - a); fd = score(d)
    return float((a + b) / 2)


def harmonics(x, f0, nh=40, fmax=20000.0):
    """Least-squares amplitudes (and phases) of harmonics 1..nh of f0 (with DC) over the whole segment.
    Returns (amp array, phase array); amp[0] is the fundamental."""
    x = np.asarray(x, np.float64)
    t = np.arange(len(x)) / FS
    hs = [h for h in range(1, nh + 1) if h * f0 < min(fmax, FS / 2 * 0.95)]
    cols = [np.ones_like(t)]
    for h in hs:
        cols += [np.cos(2 * np.pi * h * f0 * t), np.sin(2 * np.pi * h * f0 * t)]
    A = np.stack(cols, 1)
    coef, *_ = np.linalg.lstsq(A, x, rcond=None)
    a = coef[1::2]; b = coef[2::2]
    return np.hypot(a, b), np.arctan2(-b, a)


def whole_periods(x, f0):
    """Trim x to the largest whole number of periods of f0."""
    n = int(np.floor(len(x) * f0 / FS) * FS / f0)
    return x[:max(n, 1)]


def pulse_duty_from_harmonics(amp, hmax=None):
    """Duty d (0 < d <= 0.5, the narrow part) of an ideal pulse fitting the harmonic magnitudes amp[0..]:
    |c_h| proportional to |sin(pi h d)| / h. Fit in dB with a free gain over harmonics 1..hmax (default all given);
    harmonics more than 50 dB under the strongest are given less weight (their nulls are not resolved)."""
    amp = np.asarray(amp[:hmax] if hmax else amp, float)
    h = np.arange(1, len(amp) + 1)
    L = 20 * np.log10(amp + 1e-15)
    wts = np.where(L > L.max() - 50, 1.0, 0.2)
    best = None
    for d in np.linspace(0.002, 0.5, 4981):
        M = 20 * np.log10(np.abs(np.sin(np.pi * h * d)) / h + 1e-9)
        g = np.sum(wts * (L - M)) / wts.sum()
        e = np.sum(wts * np.minimum((L - M - g) ** 2, 400))
        if best is None or e < best[0]: best = (e, d)
    # refine
    d0 = best[1]
    for d in np.linspace(max(0.001, d0 - 2e-4), min(0.5, d0 + 2e-4), 81):
        M = 20 * np.log10(np.abs(np.sin(np.pi * h * d)) / h + 1e-9)
        g = np.sum(wts * (L - M)) / wts.sum()
        e = np.sum(wts * np.minimum((L - M - g) ** 2, 400))
        if e < best[0]: best = (e, d)
    return float(best[1]), float(np.sqrt(best[0] / wts.sum()))


def duty_time_domain(x):
    """Fraction of time above the midpoint between the 5th and 95th percentiles (the high part's share)."""
    lo, hi = np.percentile(x, 5), np.percentile(x, 95)
    return float(np.mean(x > (lo + hi) / 2))


def fold_period(x, f0, nbins=480):
    """Average waveform over one period of f0 (phase-folded), nbins points starting at phase 0 of the first sample."""
    t = np.arange(len(x)) / FS
    ph = (t * f0) % 1.0
    idx = np.minimum((ph * nbins).astype(int), nbins - 1)
    s = np.bincount(idx, weights=x, minlength=nbins); c = np.bincount(idx, minlength=nbins)
    return s / np.maximum(c, 1)


def rms(x):
    x = np.asarray(x, np.float64)
    return float(np.sqrt(np.mean((x - x.mean()) ** 2)))


def welch_psd(x, nper=8192):
    from scipy.signal import welch
    f, p = welch(np.asarray(x, np.float64) - np.mean(x), fs=FS, nperseg=nper, window='hann', scaling='density')
    return f, p


def rounded(o, nd=4):
    """Round floats in nested structures for JSON output (significant digits kept sensible)."""
    if isinstance(o, dict): return {k: rounded(v, nd) for k, v in o.items()}
    if isinstance(o, (list, tuple)): return [rounded(v, nd) for v in o]
    if isinstance(o, (np.floating, float)):
        v = float(o)
        if not np.isfinite(v): return None
        if v == 0: return 0.0
        mag = int(np.floor(np.log10(abs(v))))
        return round(v, max(nd - 1 - mag, 0) if abs(v) < 1e4 else 1)
    if isinstance(o, (np.integer,)): return int(o)
    if isinstance(o, np.ndarray): return rounded(o.tolist(), nd)
    return o
