#!/usr/bin/env python3
"""The waveshapers' listening comparison in preview/rt-vco-hi-2: each VCO's saw, VCO 1's triangle and
each pulse from an ideal CV (the converter's table, the core, hi::shapers) beside ngspice's whole
VCO section at the same CV, measured after 1 s.

    listen_shapers.py NGSPICE_DIR RENDER_BINARY OUT_DIR MODEL_COMMIT

NGSPICE_DIR holds the settled references (wrdata, docs/realtime/rt-vco-hi-2/shapers/*.cir, run on the
Windows machine). ngspice's last whole period is made periodic by its exact Fourier series below
20 kHz, two seconds; the model is shaper_render's 48 kHz output for two seconds after 1 s. DC
removed, one gain a pair for a -3 dBFS peak, 10 ms end fades, 16-bit 48 kHz WAVs.
"""
import hashlib, json, os, pathlib, subprocess, sys, wave
import numpy as np

src, render, out, commit = pathlib.Path(sys.argv[1]), sys.argv[2], pathlib.Path(sys.argv[3]), sys.argv[4]
out.mkdir(parents=True, exist_ok=True)
RATE, SECONDS = 48000, 2.0
CV = {1: 1.046053959761812, 3: 4.191404469946773}
# (name, reference, section, sections, C, waveform, ngspice column, model column)
CASES = [('shaper-vco1-c3-saw', 'vco1-2-c3', 'vco1', 2, 3, 'saw', 2, 3),
         ('shaper-vco1-c3-triangle', 'vco1-2-c3', 'vco1', 2, 3, 'triangle', 3, 4),
         ('shaper-vco1-c3-pulse', 'vco1-2-c3', 'vco1', 2, 3, 'pulse', 5, 5),
         ('shaper-vco1-c1-triangle', 'vco1-8-c1', 'vco1', 8, 1, 'triangle', 3, 4),
         ('shaper-vco2-c3-pulse', 'vco2-2-c3', 'vco2', 2, 3, 'pulse', 4, 5)]
renders = os.path.expanduser('~/.cache/ms20-rt-vco-hi-2/renders')
record = {'kind': "The waveshapers from an ideal CV beside ngspice 47's whole VCO section settled from 1 s; a listening derivative",
          'processing': __doc__.split('\n\n', 2)[2].strip(), 'model_commit': commit,
          'model_machine': 'lab-linux' if sys.platform == 'linux' else f'lab-{sys.platform}', 'ngspice_machine': 'Windows (C:\\Spice64)', 'ngspice': 'ngspice-47',
          'sample_rate_hz': RATE, 'bits': 16, 'cases': []}

def write(path, x):
    q = np.round(x * 32767)
    if not np.all(np.isfinite(q)) or np.abs(q).max() > 32767:
        raise SystemExit('clipped or non-finite listening sample')
    with wave.open(str(path), 'wb') as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(RATE)
        w.writeframes(q.astype('<i2').tobytes())

models = {}
for name, ref, section, sections, c, wave_name, col, mcol in CASES:
    d = np.loadtxt(src / f'{ref}.txt'); t = d[:, 0]; v = d[:, 1::2]
    k = np.concatenate([[True], np.diff(t) > 0]); t = t[k]; v = v[k]
    y, r = v[:, col], v[:, 0]
    i = np.where((r[:-1] > 10.5) & (r[1:] <= 10.5))[0]
    cr = t[i] + (t[i + 1] - t[i]) * (r[i] - 10.5) / (r[i] - r[i + 1])
    period = (cr[-1] - cr[0]) / (len(cr) - 1)
    a = cr[-2]
    m = (t > a) & (t < a + period)
    tt = np.concatenate([[a], t[m], [a + period]]); yy = np.interp(tt, t, y)
    t0, t1, y0, y1 = tt[:-1], tt[1:], yy[:-1], yy[1:]
    ok = t1 > t0; t0, t1, y0, y1 = t0[ok], t1[ok], y0[ok], y1[ok]
    b = (y1 - y0) / (t1 - t0)
    top = int(20000 * period)
    ts = np.arange(int(SECONDS * RATE)) / RATE
    ng = np.zeros_like(ts)
    for n in range(1, top + 1):
        w = 2 * np.pi * n / period
        F = lambda tv, yv: np.exp(-1j * w * tv) * (yv / (-1j * w) + b / w ** 2)
        z = (F(t1, y1) - F(t0, y0)).sum() * 2 / period
        ng += (z * np.exp(1j * w * ts)).real
    key = (section, sections, c)
    if key not in models:
        text = pathlib.Path(renders) / f'{name}-model.txt'
        subprocess.run([render, section, str(sections), f'{CV[c]:.15e}', '0', '1.0', str(SECONDS), str(text)],
                       check=True, capture_output=True, text=True)
        models[key] = np.loadtxt(text)
    model = models[key][:, mcol].copy()
    model -= model.mean()
    gain = 10 ** (-3 / 20) / max(np.abs(model).max(), np.abs(ng).max())
    files = {}
    for label, x in (('model', model), ('ngspice', ng)):
        x = x * gain; f = int(0.01 * RATE); ramp = np.linspace(0, 1, f)
        x[:f] *= ramp; x[-f:] *= ramp[::-1]
        path = out / f'{name}-{label}.wav'; write(path, x)
        files[label] = {'file': path.name, 'sha256': hashlib.sha256(path.read_bytes()).hexdigest()}
    record['cases'].append({'case': name, 'waveform': wave_name, 'section': section, 'sections': sections,
                            'cv_v': CV[c], 'ngspice_period_s': period, 'ngspice_harmonics': top, **files})
    print(name, 'written')
(out / 'record-shapers.json').write_text(json.dumps(record, indent=2) + '\n')
