#!/usr/bin/env python3
"""VCO 1's core beside ngspice: the listening comparison in preview/rt-vco-hi-2.

    listen_vco_core.py NGSPICE_DIR RENDER_BINARY OUT_DIR MODEL_COMMIT NGSPICE_MACHINE

NGSPICE_DIR holds `examples/vco_core_decks.rs`'s cases.txt and the wrdata outputs of its decks
(vco1-2: C-1 at 8', vco1-5: C-4 at 8', vco1-6: C-4 at 4'). ngspice's last whole period is made
periodic by its exact Fourier series (the piecewise-linear cycle integrated segment by segment),
harmonics below 20 kHz, two seconds. The model is `vco_core_render`'s 48 kHz output for two
seconds after 50 ms. Both are the ramp node (not the saw output). DC removed, one gain a pair for a
-3 dBFS peak, 10 ms end fades, 16-bit 48 kHz WAVs.
"""
import hashlib, json, pathlib, subprocess, sys, wave
import numpy as np

src, render, out, commit, machine = (pathlib.Path(sys.argv[1]), sys.argv[2], pathlib.Path(sys.argv[3]),
                                     sys.argv[4], sys.argv[5])
out.mkdir(parents=True, exist_ok=True)
cases = {l.split()[0]: l.split()[1:] for l in (src / 'cases.txt').read_text().splitlines()}
RATE, SECONDS = 48000, 2.0
record = {'kind': "VCO 1's real-time core (HI, the reset as an event) beside ngspice 47's reset subtotal; a listening derivative",
          'boundary': 'the ramp node of Q2, Q3, Q4, D4, R16, R17, C2 and the declared ESR, an ideal current drawn from it; not the saw output',
          'processing': __doc__.split('\n\n', 2)[2].strip(),
          'model_commit': commit, 'model_machine': 'lab-linux' if sys.platform == 'linux' else f'lab-{sys.platform}', 'ngspice_machine': machine,
          'ngspice': 'ngspice-47', 'sample_rate_hz': RATE, 'bits': 16, 'cases': []}

def coefficients(t, y, a, period, top):
    k = (t > a) & (t < a + period)
    tt = np.concatenate([[a], t[k], [a + period]]); yy = np.interp(tt, t, y)
    t0, t1, y0, y1 = tt[:-1], tt[1:], yy[:-1], yy[1:]
    m = t1 > t0; t0, t1, y0, y1 = t0[m], t1[m], y0[m], y1[m]
    b = (y1 - y0) / (t1 - t0)
    out = []
    for n in range(1, top + 1):
        w = 2 * np.pi * n / period
        F = lambda tv, yv: np.exp(-1j * w * tv) * (yv / (-1j * w) + b / w ** 2)
        out.append((F(t1, y1) - F(t0, y0)).sum() * 2 / period)
    return out

def write(path, x):
    q = np.round(x * 32767)
    if not np.all(np.isfinite(q)) or np.abs(q).max() > 32767:
        raise SystemExit('clipped or non-finite listening sample')
    with wave.open(str(path), 'wb') as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(RATE)
        w.writeframes(q.astype('<i2').tobytes())

for name, case in [('c1-8ft', 'vco1-2'), ('c4-8ft', 'vco1-5'), ('c4-4ft', 'vco1-6')]:
    hz, current, model_period = (float(v) for v in cases[case])
    d = np.loadtxt(src / f'{case}.txt'); t, y = d[:, 0], d[:, 1]
    i = np.where((y[:-1] > 10.5) & (y[1:] <= 10.5))[0]
    c = t[i] + (t[i + 1] - t[i]) * (y[i] - 10.5) / (y[i] - y[i + 1])
    period = (c[-1] - c[-9]) / 8
    top = int(20000 * period)
    cs = coefficients(t, y, c[-2], period, top)
    tt = np.arange(int(SECONDS * RATE)) / RATE
    ng = sum((z * np.exp(2j * np.pi * (n + 1) * tt / period)).real for n, z in enumerate(cs))
    text = out / f'{name}-model.txt'
    subprocess.run([render, f'{current:.12e}', str(text), str(SECONDS)], check=True, capture_output=True)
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
    record['cases'].append({'case': name, 'target_hz': hz, 'current_a': current, 'ngspice_period_s': period,
                            'model_period_s': model_period, 'model_minus_ngspice_cents': round(cents, 5),
                            'ngspice_harmonics': top, 'gain': gain, **files})
    print(f'{name}: {hz:.3f} Hz, model against ngspice {cents:+.5f} cents')
(out / 'record.json').write_text(json.dumps(record, indent=2) + '\n')
