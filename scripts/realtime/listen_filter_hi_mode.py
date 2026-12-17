#!/usr/bin/env python3
"""The REV 1 filters' qualities beside ngspice (examples/listen_filter_hi_mode.rs's files) as
16-bit 48 kHz WAVs and a record, for preview/rt-filter-hi-mode.

    listen_filter_hi_mode.py IN_DIR OUT_DIR MODEL_COMMIT

lp7-peak7: SIGNAL OUT over 0.25 to 0.45 s, fifty whole periods of the drive repeated to three
seconds. eg2-sweep: SIGNAL OUT over 0.05 to 0.35 s once, the sweep itself. lp6-peak10: LP OUT
oscillating by itself, 0.4 to 2.4 s once. switch-peak7 and switch-peak10: SIGNAL OUT, the
high-pass alone swept through HI's threshold by EG2 over 0.02 to 0.98 s once; HI's path changing
rate and held at twice and at four times (fed the drive at 48 kHz, as the plug-in is). ngspice's samples are interpolated linearly at 1 MHz
and resampled to 48 kHz by scipy's resample_poly; the models' are their own 48 kHz output, the
decimators' delay removed. DC removed, 10 ms end fades, one gain shared by each case's three.
"""
import hashlib, json, pathlib, sys, wave
import numpy as np
from scipy.signal import resample_poly

src, out, commit = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]), sys.argv[3]
out.mkdir(parents=True, exist_ok=True)
F0 = 259.8415
LABELS = ('ngspice', 'higher', 'hi')
SWITCH = ('ngspice', 'hi', 'twice', 'four')
record = {'kind': 'The REV 1 filters and VCA at the higher quality (four times) and HI (twice) '
                  'beside ngspice 47; a listening derivative',
          'machine': 'lab-linux' if sys.platform == 'linux' else f'lab-{sys.platform}', 'model_commit': commit, 'ngspice': 'ngspice-47',
          'sample_rate_hz': 48000, 'bits': 16, 'cases': []}


def model(name, label):
    lines = (src / f'{name}-{label}.txt').read_text().splitlines()
    delay = float(lines[0].split('delay')[1].split()[0])
    y = np.array([float(v) for v in lines[1:]])
    return (np.arange(len(y)) + 1) / 48000 - delay / 48000, y


def ngspice(name, t0, t1):
    d = np.loadtxt(src / f'{name}-ngspice.txt')
    d = d[np.concatenate([[True], np.diff(d[:, 0]) > 0])]
    fine = np.arange(t0, t1, 1 / 1e6)
    x = np.interp(fine, d[:, 0], d[:, 1])
    n = len(x) // 125 * 6
    return t0 + np.arange(n) / 48000, resample_poly(x, 6, 125)[:n]


def window(t, y, t0, t1):
    k = (t >= t0 - 0.001) & (t < t1 + 0.001)
    return np.interp(np.arange(round((t1 - t0) * 48000)) / 48000 + t0, t[k], y[k])


def pitch(x):
    """The pitch of the rising zero crossings of x - mean, Hz."""
    x = x - x.mean()
    i = np.nonzero((x[:-1] < 0) & (x[1:] >= 0))[0]
    c = i + (-x[i]) / (x[i + 1] - x[i])
    return (len(c) - 1) / (c[-1] - c[0]) * 48000


rms = lambda x: float(np.sqrt(np.mean(x ** 2)))

for name, (t0, t1), loop in [('lp7-peak7', (0.25, 0.45), True),
                             ('eg2-sweep', (0.05, 0.35), False),
                             ('lp6-peak10', (0.4, 2.4), False),
                             ('switch-peak7', (0.02, 0.98), False),
                             ('switch-peak10', (0.02, 0.98), False)]:
    labels = SWITCH if name.startswith('switch') else LABELS
    if loop:
        t1 = t0 + 50 / F0
    tn, yn = ngspice(name, t0 - 0.002, t1 + 0.002)
    raw = {'ngspice': window(tn, yn, t0, t1)}
    for label in labels[1:]:
        raw[label] = window(*model(name, label), t0, t1)
    sig = {}
    for label, x in raw.items():
        x = x - x.mean()
        if loop:
            x = np.tile(x, int(np.ceil(3 * 48000 / len(x))))[: 3 * 48000]
        sig[label] = x
    gain = 10 ** (-3 / 20) / max(np.abs(x).max() for x in sig.values())
    case = {'name': name, 'window_s': [t0, t1], 'looped_to_3_s': loop, 'shared_gain': float(gain),
            'files': [], 'against_ngspice': {}}
    for label in labels[1:]:
        a, b = raw[label] - raw[label].mean(), raw['ngspice'] - raw['ngspice'].mean()
        if name == 'lp6-peak10':
            case['against_ngspice'][label] = {
                'cents': 1200 * np.log2(pitch(a) / pitch(b)),
                'level_db': 20 * np.log10(rms(a) / rms(b))}
        elif name.startswith('switch'):
            w = lambda x: np.array([rms(x[i:i + 480]) for i in range(0, len(x) - 479, 480)])
            case['against_ngspice'][label] = {
                'largest_10_ms_level_difference_db': float(np.abs(20 * np.log10(w(a) / w(b))).max()),
                'peak': float(np.abs(a).max()), 'ngspice_peak': float(np.abs(b).max())}
        else:
            case['against_ngspice'][label] = {
                'difference_db_under_signal': 20 * np.log10(rms(a - b) / rms(b))}
    for label in labels:
        x = sig[label] * gain
        f = int(0.01 * 48000)
        ramp = np.linspace(0, 1, f)
        x[:f] *= ramp
        x[-f:] *= ramp[::-1]
        pcm = np.round(np.clip(x, -1, 1) * 32767).astype('<i2')
        path = out / f'{name}-{label}.wav'
        with wave.open(str(path), 'wb') as w:
            w.setnchannels(1); w.setsampwidth(2); w.setframerate(48000); w.writeframes(pcm.tobytes())
        case['files'].append({'name': path.name,
                              'sha256': hashlib.sha256(path.read_bytes()).hexdigest(),
                              'source_sha256': hashlib.sha256((src / f'{name}-{label}.txt').read_bytes()).hexdigest()})
    record['cases'].append(case)
(out / 'record.json').write_text(json.dumps(record, indent=2) + '\n')
print(json.dumps({c['name']: c['against_ngspice'] for c in record['cases']}, indent=1))
