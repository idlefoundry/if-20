#!/usr/bin/env python3
"""The legato line's listening comparison in preview/rt-vco-hi-2: VCO 1's ramp through the whole
pitch path (converter table, full core) on one key sequence at portamento 0.3, its CV either the
keyboard solved at device level (keyboard_play; within 0.06 mV of ngspice on this line once the
start has decayed, the hold's releases within 5 us) or the real-time path's own portamento (a
first-order step, no hold logic).

    listen_legato.py MODEL_TXT DEVICE_TXT SEQUENCE_TXT OUT_DIR MODEL_COMMIT DEVICE_COMMIT

Both are legato_render's 48 kHz output (VCO 1's line), from rest with IC5's output at 0 V. The
ramp node, DC removed, one gain for the pair for a -3 dBFS peak, 10 ms end fades, 16-bit 48 kHz
WAVs. The pitch of each from its ramp's falls through 10.5 V; per segment of the sequence, the
largest difference in cents after its first 2 ms and, where the device's pitch moves, when each
is halfway (in cents) from the device's pitch at the segment's start to its pitch at the end.
"""
import hashlib, json, pathlib, sys, wave
import numpy as np

mpath, dpath, spath, out, commit, device_commit = sys.argv[1:7]
out = pathlib.Path(out); out.mkdir(parents=True, exist_ok=True)
RATE = 48000
seq = open(spath).read().split()
events = [(float(e.split(':')[0]), int(e.split(':')[1])) for e in seq[:-1]]

def ramp(p):
    return np.array(open(p).read().split('\n')[0].split(), float)

def pitch(x):
    i = np.where((x[:-1] > 10.5) & (x[1:] <= 10.5))[0]
    c = (i + (x[i] - 10.5) / (x[i] - x[i + 1])) / RATE
    return 0.5 * (c[1:] + c[:-1]), 1.0 / np.diff(c)

def write(path, x):
    q = np.round(x * 32767)
    if not np.all(np.isfinite(q)) or np.abs(q).max() > 32767:
        raise SystemExit('clipped or non-finite listening sample')
    with wave.open(str(path), 'wb') as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(RATE)
        w.writeframes(q.astype('<i2').tobytes())

model, device = ramp(mpath), ramp(dpath)
if len(model) != len(device) or len(model) < RATE:
    raise SystemExit('short or unequal renders')
tm, fm = pitch(model); td, fd = pitch(device)
segments = []
for (a, key), b in zip(events, [e[0] for e in events[1:]] + [len(model) / RATE]):
    k = (td > a + 2e-3) & (td < b)
    fmi = np.interp(td[k], tm, fm)
    cents = 1200 * np.log2(fmi / fd[k])
    if not k.any():
        continue
    def half(t, f, f0, f1):
        w = (t > a) & (t < b)
        c = 1200 * np.log2(f[w] / f0) / (1200 * np.log2(f1 / f0))
        return float(t[w][np.argmax(c >= 0.5)] - a) if (c >= 0.5).any() else float('nan')
    w = (td > a) & (td < b)
    f0, f1 = np.interp(a, td, fd), fd[w][-1]
    moved = abs(1200 * np.log2(f1 / f0)) > 10
    segments.append({'from_s': a, 'key': key, 'largest_model_minus_device_cents': round(float(np.abs(cents).max()), 2),
                     'halfway_device_s': round(half(td, fd, f0, f1), 5) if moved else None,
                     'halfway_model_s': round(half(tm, fm, f0, f1), 5) if moved else None})
    hd, hm = segments[-1]['halfway_device_s'], segments[-1]['halfway_model_s']
    lag = f"; halfway after {hd*1e3:6.1f} ms (device) and {hm*1e3:6.1f} ms (model)" if moved else ''
    print(f"from {a:5.3f} s, key {key:3d}: largest difference {segments[-1]['largest_model_minus_device_cents']:8.2f} cents{lag}")
gain = 10 ** (-3 / 20) / max(np.abs(model - model.mean()).max(), np.abs(device - device.mean()).max())
files = {}
for label, x in (('model', model), ('device', device)):
    x = (x - x.mean()) * gain; f = int(0.01 * RATE); r = np.linspace(0, 1, f)
    x[:f] *= r; x[-f:] *= r[::-1]
    path = out / f'legato-{label}.wav'; write(path, x)
    files[label] = {'file': path.name, 'sha256': hashlib.sha256(path.read_bytes()).hexdigest()}
record = {'kind': "A legato line through the whole pitch path: the keyboard at device level (validated against ngspice on this line) beside the real-time path's first-order portamento; a listening derivative",
          'processing': __doc__.split('\n\n', 2)[2].strip(), 'model_commit': commit, 'device_run': f'keyboard_play at {device_commit}', 'machine': 'lab-linux' if sys.platform == 'linux' else f'lab-{sys.platform}',
          'portamento': 0.3, 'sequence': ' '.join(seq), 'sample_rate_hz': RATE, 'bits': 16,
          'segments': segments, **files}
(out / 'record-legato.json').write_text(json.dumps(record, indent=2) + '\n')
