"""Shared reading of the 2026-11-23 takes for the EG/VCA analysis (read-only).

- latest valid file per stage, by rec23.py run()'s rule: a file is void if a correction row's valid_as starts
  with "none"; the last non-void row for a stage wins
- ES-6 channels to volts with es6-cal.json: volts = (fs - fs_at_0V) * volts_per_fs
- KBD TRIG (ES-6 B1) edges as each event's time zero
"""
import json
from pathlib import Path

import numpy as np
import soundfile as sf

SESSION = Path(__file__).resolve().parents[2]
FS = 48000
CH = dict(main=0, eg1=1, eg2=2, eg1rev=3, eg2rev=4, kbdcv=5, mgtri=6, trig=7, es3copy=8, white=9, pink=10, mgsq=11)
CAL_KEY = dict(eg1='ES-6 A1 EG1 OUT', eg2='ES-6 A2 EG2 OUT', eg1rev='ES-6 A3 EG1 REV OUT', eg2rev='ES-6 A4 EG2 REV OUT',
               kbdcv='ES-6 A5 KBD CV OUT', mgtri='ES-6 A6 MG OUT (tri)', trig='ES-6 B1 KBD TRIG OUT',
               es3copy='ES-6 B2 ES-3 out 3 (timing copy of out 1)', white='ES-6 B3 WHITE', pink='ES-6 B4 PINK',
               mgsq='ES-6 B5 MG square')
CAL = json.loads((SESSION / 'es6-cal.json').read_text())['inputs']
# ES-6 loading of EG2 OUT (notes.md, loading check): meter 5.05 V open, ES-6 5.013 V loaded
LOAD_OPEN_V, LOAD_ES6_V = 5.05, 5.013


def manifest():
    return [json.loads(l) for l in (SESSION / 'manifest.jsonl').read_text().splitlines() if l.strip()]


def takes():
    """stage -> its manifest row (latest valid)."""
    rows = manifest()
    void = {r['file'] for r in rows if r.get('kind') == 'correction' and r.get('valid_as', '').startswith('none')}
    out = {}
    for r in rows:
        if 'stage' in r and r.get('kind') is None and r.get('file') not in void:
            out[r['stage']] = r
    return out


def volts(x, name):
    c = CAL[CAL_KEY[name]]
    return (x - c['fs_at_0V']) * c['volts_per_fs']


def load(row_or_path):
    p = row_or_path['file'] if isinstance(row_or_path, dict) else row_or_path
    x, fs = sf.read(str(SESSION / p), dtype='float32', always_2d=True)
    assert fs == FS
    d = {'main': x[:, 0].astype(np.float64)}
    for k, i in CH.items():
        if k != 'main' and i < x.shape[1]:
            d[k] = volts(x[:, i].astype(np.float64), k)
    return d


def edges(trig, thresh=2.5, hyst=1.0):
    """KBD TRIG edges (s, sub-sample by linear interpolation at `thresh`), with hysteresis against ringing.

    KBD TRIG OUT on the K-2 rests high (about 5.1 V) and goes to 0 V while a key is down, so a falling edge is
    gate ON and a rising edge is gate OFF. Returns (gate_on, gate_off)."""
    hi_b = trig > thresh + hyst
    lo_b = trig < thresh - hyst
    on, off = [], []
    def frac(i):
        # last crossing of `thresh` at or before sample i
        j = i
        while j > 0 and (trig[j] - thresh) * (trig[j - 1] - thresh) > 0:
            j -= 1
        y0, y1 = trig[j - 1], trig[j]
        return ((j - 1) + (thresh - y0) / (y1 - y0)) / FS if y1 != y0 else j / FS
    idx = np.nonzero(hi_b | lo_b)[0]
    s = hi_b[idx]
    ch = np.nonzero(s[1:] != s[:-1])[0] + 1
    for k in ch:
        (off if s[k] else on).append(frac(int(idx[k])))
    return on, off


def unloaded(v):
    """EG2 OUT reading on the ES-6 -> estimate of the unloaded output (x 5.05/5.013)."""
    return v * LOAD_OPEN_V / LOAD_ES6_V
