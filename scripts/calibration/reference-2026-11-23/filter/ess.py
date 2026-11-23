"""Exponential-sine-sweep deconvolution (Farina) of a SWEEP take, aligned on its own B2 timing copy.

For each of the take's two sweeps (0.3 V and 2 V p-p) the recorded main audio and B2 are divided, in the frequency
domain, by the ideal ES-3 drive (rec23's own sweep). The result is an impulse response whose linear part sits at
t = 0 and whose k-th harmonic part sits at t = -L ln k (L = 3 s / ln 1000 = 0.434 s). Each part is cut out with a
window and transformed:

    H1(f)     linear response, main FS per drive volt (or B2 volts per volt)
    Hk(f)     k-th harmonic: |Hk(k f)| / |H1(f)| is the k-th harmonic's level re the fundamental for drive at f
              (for an exponential sweep the k-th harmonic is itself an exponential sweep of the same rate, so the
              spectral division needs no further scaling)
    noise     the same windows applied to the deconvolution of the take's own sweep-free stretches (the gaps),
              looped to the sweep segment's length: the estimate's noise floor under identical processing

The filter's response is H1_main / (H1_B2 * g1 / g3): B2 carries ES-3 out 3, EXT SIGNAL IN gets out 1, and the meter
gives both outputs' gains (es3-meter.json). Its phase then holds the filter plus a fixed converter-path difference
(ES-6 against the 828ES's own input), which cancels in any ratio of two takes.
"""
import numpy as np

import common as C

FS = C.FS
PRE = 0.9            # s of recording before the sweep start (harmonic responses sit up to 0.85 s early)
POST = 0.6           # s after the sweep end
NFFT = 1 << 18       # 5.46 s circular buffer for the deconvolution
NSPEC = 1 << 16      # transform length for each windowed part (0.73 Hz bins)
LIN_WIN = (-0.05, 0.6)
KMAX = 5
BAND = (12.0, 20.0, 20000.0, 22000.0)   # raised-cosine band taper of the deconvolution (cancels in every ratio)
N_NOISE = 4


def latency(b2_volts, drive):
    """Latency (samples, fractional) of the B2 copy against the ideal drive, by cross-correlation; and B2's gain."""
    n = 1 << int(np.ceil(np.log2(len(drive) * 2)))
    X = np.fft.rfft(drive, n); Y = np.fft.rfft(b2_volts - np.median(b2_volts), n)
    r = np.fft.irfft(Y * np.conj(X), n)
    i = int(np.argmax(r[:n // 2]))
    a, b, c = r[i - 1], r[i], r[i + 1]
    return i + 0.5 * (a - c) / (a - 2 * b + c), float(b / np.dot(drive, drive))


def _windows():
    taus = [0.0] + [-C.SWEEP_L * np.log(k) for k in range(2, KMAX + 1)]
    w = {1: LIN_WIN}
    for k in range(2, KMAX + 1):
        t = taus[k - 1]; prev = taus[k - 2]
        w[k] = (t - 0.02, t + min(0.8 * (prev - t), 0.2))
    return w


WINDOWS = _windows()


def _taper(f):
    a, b, c, d = BAND
    w = np.zeros_like(f)
    m = (f > a) & (f < b); w[m] = 0.5 - 0.5 * np.cos(np.pi * (f[m] - a) / (b - a))
    w[(f >= b) & (f <= c)] = 1.0
    m = (f > c) & (f < d); w[m] = 0.5 + 0.5 * np.cos(np.pi * (f[m] - c) / (d - c))
    return w


def _cut(h, t0, t1, fade_in=0.004, fade_out=0.03):
    """Circular cut of h from t0 to t1 seconds (t may be negative) with half-Hann fades."""
    i0, i1 = int(round(t0 * FS)), int(round(t1 * FS))
    idx = np.arange(i0, i1)
    seg = h[idx % len(h)].copy()
    a, b = int(fade_in * FS), int(fade_out * FS)
    seg[:a] *= 0.5 - 0.5 * np.cos(np.pi * np.arange(a) / a)
    seg[-b:] *= 0.5 + 0.5 * np.cos(np.pi * np.arange(b) / b)
    return idx, seg


def _spectrum(idx, seg, shift=0.0):
    """Transform a cut, each sample at its time index minus `shift` samples (phase referred to that time)."""
    buf = np.zeros(NSPEC)
    buf[(idx - int(round(shift))) % NSPEC] = seg
    return np.fft.rfft(buf)


def _segment(sig, s0, n, lat):
    pre, post = int(PRE * FS), int(POST * FS)
    li = int(np.floor(lat))
    a, b = s0 + li - pre, s0 + li + n + post
    y = np.zeros(b - a)
    lo, hi = max(a, 0), min(b, len(sig))
    y[lo - a:hi - a] = sig[lo:hi] - np.median(sig[lo:hi])   # zero-padded where the take starts after PRE
    return y


def _deconvolve(y, x):
    X = np.fft.rfft(x, NFFT); Y = np.fft.rfft(y, NFFT)
    f = np.fft.rfftfreq(NFFT, 1 / FS)
    p = np.abs(X) ** 2
    return np.fft.irfft(Y * np.conj(X) / (p + 1e-9 * p.max()) * _taper(f), NFFT)


def _parts(h, frac=0.0):
    f = np.fft.rfftfreq(NSPEC, 1 / FS)
    out = {}
    for k, (t0, t1) in WINDOWS.items():
        idx, seg = _cut(h, t0, t1)
        if k == 1:
            out[1] = _spectrum(idx, seg) * np.exp(2j * np.pi * f * frac / FS)
        else:   # phase referred to the harmonic's own arrival (t = -L ln k); only magnitudes are used
            out[k] = _spectrum(idx, seg, shift=-C.SWEEP_L * np.log(k) * FS)
    return out


def quiet_stretches(n_samples, lat):
    """Sample ranges of a SWEEP take with neither sweep nor gate click in them (recording time)."""
    l = lat / FS
    spans = [(0.35, 0.5 + l - 0.03), (3.5 + l + 0.15, 4.5 + l - 0.03), (7.5 + l + 0.15, 8.7)]
    return [(int(a * FS), min(int(b * FS), n_samples)) for a, b in spans if b > a]


def noise_floor(sig, x, lat, seed=0):
    """rms over N_NOISE realisations of each window's spectrum when the sweep segment holds only the take's own
    quiet stretches (looped at random offsets)."""
    q = np.concatenate([sig[a:b] - np.median(sig[a:b]) for a, b in quiet_stretches(len(sig), lat)])
    rng = np.random.default_rng(seed)
    acc = None
    for _ in range(N_NOISE):
        y = np.zeros(len(x)); i = 0
        while i < len(y):
            o = rng.integers(len(q)); piece = np.roll(q, -o)[:len(y) - i]; y[i:i + len(piece)] = piece; i += len(piece)
        p = _parts(_deconvolve(y, x))
        p2 = {k: np.abs(v) ** 2 for k, v in p.items()}
        acc = p2 if acc is None else {k: acc[k] + p2[k] for k in acc}
    return {k: np.sqrt(v / N_NOISE) for k, v in acc.items()}


def analyse_take(x, with_noise=True):
    """Both sweeps of one take: level -> dict(f, main, b2 (window spectra), H (filter, main FS per volt at EXT IN),
    noise_main (noise floor of main's window spectra), latency, b2_gain)."""
    b2 = C.es6_volts(x, C.CH['b2'])
    drive = C.ideal_drive(len(x) / FS)
    lat, gain = latency(b2, drive)
    main = x[:, C.CH['main']].astype(np.float64)
    g = C.es3_gain(1) / C.es3_gain(3)
    f = np.fft.rfftfreq(NSPEC, 1 / FS)
    frac = lat - np.floor(lat)
    res = {}
    for s in C.SWEEPS:
        s0, n = int(s['t0'] * FS), int(C.SWEEP_S * FS)
        xs = np.zeros(int(PRE * FS) + n + int(POST * FS)); xs[int(PRE * FS):int(PRE * FS) + n] = drive[s0:s0 + n]
        pm = _parts(_deconvolve(_segment(main, s0, n, lat), xs), frac)
        pb = _parts(_deconvolve(_segment(b2, s0, n, lat), xs), frac)
        d = dict(f=f, main=pm, b2=pb, H=pm[1] / (pb[1] * g), latency=lat, b2_gain=gain)
        if with_noise:
            d['noise_main'] = noise_floor(main, xs, lat)
        res[s['level']] = d
    return res
