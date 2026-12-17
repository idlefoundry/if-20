#!/usr/bin/env python3
"""The pitch path's listening comparison in preview/rt-vco-hi-2: each VCO's ramp from an ideal CV
(the keyboard's KBD CV OUT at a C) through its converter's table and its full core, beside ngspice's
whole VCO section at the same CV, at steady state.

    listen_pitch.py NGSPICE_DIR RENDER_BINARY OUT_DIR MODEL_COMMIT

NGSPICE_DIR holds full_a.txt, full_b.txt and full_c.txt (wrdata of the ramp from 0.55 to 0.6 s;
docs/realtime/rt-vco-hi-2/linux-section-steady.txt). ngspice's last whole period is made
periodic by its exact Fourier series below 20 kHz, two seconds; the model is pitch_render's 48 kHz
output for two seconds after 50 ms. The ramp node (not the saw output), DC removed, one gain a
pair for a -3 dBFS peak, 10 ms end fades, 16-bit 48 kHz WAVs.
"""
import hashlib, json, pathlib, subprocess, sys, wave
import numpy as np

src, render, out, commit = pathlib.Path(sys.argv[1]), sys.argv[2], pathlib.Path(sys.argv[3]), sys.argv[4]
out.mkdir(parents=True, exist_ok=True)
RATE, SECONDS = 48000, 2.0
CASES = [('path-vco1-8ft-c1', 'full_c', 'vco1', 2, 1.046053959761812),
         ('path-vco1-32ft-c3', 'full_b', 'vco1', 8, 4.191404469946773),
         ('path-vco2-4ft-c3', 'full_a', 'vco2', 2, 4.191404469946773)]
record = {'kind': "The pitch path from an ideal CV (converter table into the full core) beside ngspice 47's whole VCO section at steady state; a listening derivative",
          'processing': __doc__.split('\n\n', 2)[2].strip(), 'model_commit': commit,
          'model_machine': 'lab-linux' if sys.platform == 'linux' else f'lab-{sys.platform}', 'ngspice_machine': 'lab-linux', 'ngspice': 'ngspice-47',
          'sample_rate_hz': RATE, 'bits': 16, 'cases': []}

def write(path, x):
    q = np.round(x * 32767)
    if not np.all(np.isfinite(q)) or np.abs(q).max() > 32767:
        raise SystemExit('clipped or non-finite listening sample')
    with wave.open(str(path), 'wb') as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(RATE)
        w.writeframes(q.astype('<i2').tobytes())

for name, run, section, sections, cv in CASES:
    d = np.loadtxt(src / f'{run}.txt'); t, y = d[:, 0], d[:, 1]
    i = np.where((y[:-1] > 10.5) & (y[1:] <= 10.5))[0]
    c = t[i] + (t[i + 1] - t[i]) * (y[i] - 10.5) / (y[i] - y[i + 1])
    period = (c[-1] - c[0]) / (len(c) - 1)
    a = c[-2]
    k = (t > a) & (t < a + period)
    tt = np.concatenate([[a], t[k], [a + period]]); yy = np.interp(tt, t, y)
    t0, t1, y0, y1 = tt[:-1], tt[1:], yy[:-1], yy[1:]
    m = t1 > t0; t0, t1, y0, y1 = t0[m], t1[m], y0[m], y1[m]
    b = (y1 - y0) / (t1 - t0)
    top = int(20000 * period)
    ts = np.arange(int(SECONDS * RATE)) / RATE
    ng = np.zeros_like(ts)
    for n in range(1, top + 1):
        w = 2 * np.pi * n / period
        F = lambda tv, yv: np.exp(-1j * w * tv) * (yv / (-1j * w) + b / w ** 2)
        z = (F(t1, y1) - F(t0, y0)).sum() * 2 / period
        ng += (z * np.exp(1j * w * ts)).real
    text = out / f'{name}-model.txt'
    p = subprocess.run([render, section, str(sections), f'{cv:.15e}', str(text), str(SECONDS)], check=True, capture_output=True, text=True)
    model_period = float(p.stderr.split(',')[1].split()[0])
    model = np.loadtxt(text)[2400:]; text.unlink()
    model = model - model.mean()
    gain = 10 ** (-3 / 20) / max(np.abs(model).max(), np.abs(ng).max())
    files = {}
    for label, x in (('model', model), ('ngspice', ng)):
        x = x * gain; f = int(0.01 * RATE); ramp = np.linspace(0, 1, f)
        x[:f] *= ramp; x[-f:] *= ramp[::-1]
        path = out / f'{name}-{label}.wav'; write(path, x)
        files[label] = {'file': path.name, 'sha256': hashlib.sha256(path.read_bytes()).hexdigest()}
    cents = 1200 * np.log2(period / model_period)
    record['cases'].append({'case': name, 'section': section, 'sections': sections, 'cv_v': cv,
                            'ngspice_period_s': period, 'model_period_s': model_period,
                            'model_minus_ngspice_cents': round(cents, 5), 'ngspice_harmonics': top, **files})
    print(f'{name}: model against ngspice {cents:+.5f} cents')
(out / 'record-path.json').write_text(json.dumps(record, indent=2) + '\n')
