"""Shared helpers for the filter analysis of the 2026-11-23 K-2 MK II session (read-only on the session data).

Loads the manifest with rec23.run()'s validity rule, reads a take's channels, calibrates the ES-6 returns, and
rebuilds the ES-3 drive exactly as rec23.es3_signal() defines it. Nothing here opens an audio or MIDI device.
"""
import json
import sys
from pathlib import Path

import numpy as np
import soundfile as sf

HERE = Path(__file__).resolve().parent
SESSION = HERE.parent.parent                      # session-2026-11-23/
sys.path.insert(0, str(SESSION))
import stages23 as S  # noqa: E402  (pure data: the take list)

FS = 48000
TAKES = SESSION / 'takes'
MANIFEST = SESSION / 'manifest.jsonl'
DOCS = Path('/private/tmp/claude-501/-Users-idlewile-Code-MS20-Reference-2026-11-06/'
            '3d27db9c-7f49-4ac5-be54-225245ccfd07/scratchpad/ms20docs/docs')
REF1106 = DOCS / 'calibration' / 'reference-2026-11-06'

CH = dict(main=0, eg1=1, eg2=2, eg1r=3, eg2r=4, kbd=5, mgtri=6, trig=7, b2=8, white=9, pink=10, mgsq=11)
CH_NAME = {8: 'ES-6 B2 ES-3 out 3 (timing copy of out 1)'}


def valid_files():
    """stage -> file, by rec23.run()'s rule: a file is void if a correction's valid_as starts with 'none';
    the last non-void row for a stage wins. Superseded-but-not-void files (valid_as other text) also lose
    to a later row of the same stage, as they come earlier in the manifest."""
    rows = [json.loads(l) for l in MANIFEST.open()]
    void = {r['file'] for r in rows if r.get('kind') == 'correction' and r.get('valid_as', '').startswith('none')}
    out = {}
    for r in rows:
        if 'stage' in r and r.get('file') not in void:
            out[r['stage']] = r
    return out


def read_take(row):
    x, fs = sf.read(str(SESSION / row['file']), dtype='float32', always_2d=True)
    assert fs == FS and x.shape[1] == 12, (row['file'], fs, x.shape)
    return x


def es6_volts(x, ch):
    cal = json.loads((SESSION / 'es6-cal.json').read_text())['inputs']
    name = CH_NAME[ch]
    c = cal[name]
    return (x[:, ch].astype(np.float64) - c['fs_at_0V']) * c['volts_per_fs']


def es3_gain(out):
    return json.loads((SESSION / 'es3-meter.json').read_text())['outputs'][str(out)]['gain']


def ess(seconds, f1=20.0, f2=20000.0, amp=1.0):
    """Identical to rec23.ess (copied so that this module never imports sounddevice)."""
    t = np.arange(int(seconds * FS)) / FS
    L = seconds / np.log(f2 / f1)
    x = amp * np.sin(2 * np.pi * f1 * L * (np.exp(t / L) - 1))
    n = int(0.01 * FS); w = np.ones_like(x); w[:n] = np.linspace(0, 1, n); w[-n:] = np.linspace(1, 0, n)
    return x * w


# rec23.es3_signal('sweeps'): two 3 s sweeps, 0.3 V p-p from 0.5 s and 2 V p-p from 4.5 s, nominal ES-3 volts
SWEEPS = [dict(level='0.3Vpp', t0=0.5, vpp=0.3), dict(level='2Vpp', t0=4.5, vpp=2.0)]
SWEEP_S = 3.0
SWEEP_L = SWEEP_S / np.log(20000.0 / 20.0)


def check_against_rec23():
    """Optional: confirm the copy above equals rec23.es3_signal('sweeps') (imports rec23, which imports
    sounddevice but opens nothing)."""
    import rec23  # noqa
    ref = rec23.es3_signal('sweeps', 9.0)[:, rec23.ES3_OUT[1]].astype(np.float64) * rec23.ES3_FS_VOLTS
    mine = ideal_drive(9.0)
    return float(np.max(np.abs(ref - mine)))


def ideal_drive(seconds=9.0):
    """ES-3 out 1 (EXT SIGNAL IN) nominal volts for the SWEEP program, as float32 like rec23 writes it."""
    out = np.zeros(int(seconds * FS), np.float32)
    for s in SWEEPS:
        x = ess(SWEEP_S, amp=(s['vpp'] / 2) / 10.0); i = int(s['t0'] * FS)
        out[i:i + len(x)] = x
    return out.astype(np.float64) * 10.0


def db(x, floor=1e-15):
    return 20 * np.log10(np.maximum(np.abs(x), floor))


def panel(stage):
    st = S.STAGES[stage]
    return dict(S.HOME, **st['dep'])
