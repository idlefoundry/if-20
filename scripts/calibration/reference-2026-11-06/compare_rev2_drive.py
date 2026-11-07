#!/usr/bin/env python3
"""The KLM-307 filters (REV 2) at the takes' drive against the reference's REV 2 PEAK 7 takes.

    compare_rev2_drive.py RUNS_DIR FILTERS.json OUT.json

RUNS_DIR holds run_drive.sh's `--rev2` runs named KINDMARK-vrVR-dDRIVE (KIND lp or hp, MARK 6 or 8, VR the
PEAK trims VR1 and VR2 as fractions, DRIVE the drive's scale) and open-dDRIVE. Each run's signal output is
fitted at the takes' harmonics as compare_drive.py does, over the open run at the same drive; the takes'
responses are analyze_reference.py's (REV 2).
"""
import json, re, sys
from pathlib import Path
import numpy as np

sys.argv, argv = sys.argv[:1] + [sys.argv[1], sys.argv[2], '/dev/null'], sys.argv
RUNS, FILT, OUT = Path(argv[1]), json.loads(Path(argv[2]).read_text()), Path(argv[3])
F0 = FILT['open_takes']['REV 2']['f0_hz']; FS = 400000; STOP = 0.45
K = np.arange(1, int(20000 / F0) + 1)


def response(p):
    d = np.loadtxt(p); d = d[np.concatenate([[True], np.diff(d[:, 0]) > 0])]
    if d[-1, 0] < STOP - 1e-6:
        raise ValueError(f'{p.name} ends at {d[-1, 0]} s')
    t = np.arange(d[-1, 0] - 0.2, d[-1, 0], 1 / FS); x = np.interp(t, d[:, 0], d[:, 3]); x = x - x.mean()
    w = np.hanning(len(x)); tt = np.arange(len(x)) / FS
    return np.array([abs(2 * np.dot(x * w, np.exp(-2j * np.pi * k * F0 * tt)) / w.sum()) for k in K])


take = {(t['kind'], t['mark']): t for t in FILT['takes'] if t['filter_type'] == 'REV 2' and t['peak'] == 7}
opens = {d: response(RUNS / f'open-d{d}.csv') for d in ('1', '0.01') if (RUNS / f'open-d{d}.csv').exists()}
out = []
for p in sorted(RUNS.glob('*-vr*-d*.csv')):
    m = re.fullmatch(r'(lp|hp)(\d+)-vr([0-9.]+)-d([0-9.]+)', p.stem)
    if not m: continue
    kind, mark, vr, d = m[1], int(m[2]), float(m[3]), m[4]
    H = 20 * np.log10(response(p) / opens[d]); t = take[(kind, mark)]
    fr = np.array([f for f, _ in t['response_db']]); hh = np.array([h for _, h in t['response_db']])
    idx = np.rint(fr / F0).astype(int) - 1
    out.append(dict(kind=kind, mark=mark, vr=vr, drive=float(d), max_db=float(H.max()), max_at_hz=float(K[np.argmax(H)] * F0),
                    reference_max_db=float(hh.max()), reference_at_hz=float(fr[np.argmax(hh)]),
                    rms_difference_db=float(np.sqrt(np.mean((H[idx] - hh) ** 2)))))
OUT.write_text(json.dumps(dict(f0_hz=F0, runs=out), indent=1) + '\n')
for r in sorted(out, key=lambda r: (r['kind'], r['mark'], r['drive'], r['vr'])):
    print(f"{r['kind']} {r['mark']} drive {r['drive']:<4} VR {r['vr']:<4} | peak {r['max_db']:5.1f} dB at {r['max_at_hz']:6.0f} Hz"
          f" | reference {r['reference_max_db']:5.1f} dB at {r['reference_at_hz']:6.0f} Hz | rms {r['rms_difference_db']:4.1f} dB")
