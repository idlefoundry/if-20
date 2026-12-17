"""Offline bias inference from D65's retained complete save inventory; no simulator."""
import hashlib
import importlib.util
import json
import math
from pathlib import Path
import sys
import unittest

REPO = Path(__file__).resolve().parents[3]
KEYS = ('v(eg2_shared)', 'v(eg2_env)', 'v(eg2_decay_source)',
        'v(x_eg2_ic22.g2)', 'v(x_eg2_ic22.g3)')


def infer(state, threshold=1.5):
    if not math.isfinite(threshold) or threshold <= 0 or any(
            k not in state or not math.isfinite(state[k]) for k in KEYS):
        raise ValueError('missing or nonfinite cutoff bias')
    shared, env, decay, gate2, gate3 = (state[k] for k in KEYS)
    vgs2 = gate2 - min(shared, decay)
    vgs3 = gate3 - min(shared, env)
    return {'mn2_effective_vgs_volts': vgs2, 'mn3_effective_vgs_volts': vgs3,
            'both_biases_below_card_threshold': vgs2 <= threshold and vgs3 <= threshold,
            'threshold_volts': threshold}


def analyse():
    source = REPO/'docs/work/joined-startup-evidence/audit.py'
    spec = importlib.util.spec_from_file_location('retained_audit', source)
    audit = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(audit)
    cache = Path.home()/'.cache/ms20-joined-startup/one-diagnostic'
    provenance = json.loads((REPO/'docs/work/joined-startup-evidence/diagnostic.json').read_text())
    for name, expected in provenance['sha256'].items():
        if hashlib.sha256((cache/name).read_bytes()).hexdigest() != expected:
            raise ValueError('changed retained source ' + name)
    deck = (cache/'circuit.cir').read_text()
    if '.model CD4007_N NMOS (LEVEL=1 VTO=1.5e0 KP=3.6e-4 LAMBDA=1e-2 TOX=100n TNOM=25)' not in deck or '.temp 25' not in deck:
        raise ValueError('card or temperature changed')
    summary, names, rows = audit.raw(cache/'plot0.raw', wanted=KEYS, keep_all=True)
    states = [dict(zip(names,row)) for row in rows]
    selected = []
    for target in [560e-6,568e-6,577.36e-6,577.52e-6,578.046439194340e-6,summary['reached_seconds']]:
        state = min(states,key=lambda s:abs(s['time']-target))
        selected.append({'time_seconds':state['time'], 'accepted_voltages':{k:state[k] for k in KEYS}, **infer(state)})
    off = [s['time'] for s in states if s['time']>=560e-6 and infer(s)['both_biases_below_card_threshold']]
    result = {'method':'Bias inference for the unchanged LEVEL=1 card at TEMP=TNOM=25 C, GAMMA default 0 and VTO 1.5 V; effective NMOS source is the lower-potential channel terminal.',
              'limitation':'These are accepted node biases, not saved MOS1 device-region flags or rejected iterates. This supports the cutoff hypothesis but does not measure capacitance or establish a correction.',
              'machine':'lab-linux','new_simulations':0,'raw_sha256':provenance['sha256']['plot0.raw'],
              'raw_points':summary['points'],'raw_variables':summary['variables'],
              'both_off_accepted_samples_after_560us':len(off),'first_both_off_seconds':min(off),
              'last_both_off_seconds':max(off),'selected_states':selected}
    print(json.dumps(result,indent=2,allow_nan=False))


class CutoffTests(unittest.TestCase):
    def test_effective_source_uses_both_nmos_channel_orientations(self):
        state=dict(zip(KEYS,[4.6,0.53,4.93,6.02,-0.006]))
        self.assertTrue(infer(state)['both_biases_below_card_threshold'])
        state['v(x_eg2_ic22.g2)']=15.
        self.assertFalse(infer(state)['both_biases_below_card_threshold'])
        state=dict(zip(KEYS,[0.1,0.53,0.2,1.7,1.4]))
        self.assertFalse(infer(state)['both_biases_below_card_threshold'])

    def test_cutoff_inference_rejects_missing_nan_infinity_and_bad_threshold(self):
        state=dict(zip(KEYS,[4.6,0.53,4.93,6.02,-0.006]))
        for key in KEYS:
            for bad in [float('nan'),float('inf')]:
                with self.assertRaises(ValueError): infer({**state,key:bad})
        with self.assertRaises(ValueError): infer({})
        for bad in [0.,-1.,float('nan'),float('inf')]:
            with self.assertRaises(ValueError): infer(state,bad)


if __name__=='__main__':
    if sys.argv[1:]==['test']:
        unittest.main(argv=[sys.argv[0]])
    elif not sys.argv[1:]:
        analyse()
    else:
        raise SystemExit('usage: accepted_cutoff.py [test]')
