"""Three predeclared cases, each gated before the next; never retry or export."""
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parent
REPO = ROOT.parents[2]
CACHE = Path.home() / '.cache/ms20-chain-joined'
BINARY = Path.home() / '.cache/ms20-target-chain-joined/debug/examples/chain_joined'
CASES = ['joined-L3', 'control-L3', 'split-L3']
spec = importlib.util.spec_from_file_location('retained_comparison', REPO / 'docs/work/chain-comparison-evidence/compare.py')
prior = importlib.util.module_from_spec(spec)
spec.loader.exec_module(prior)
spec = importlib.util.spec_from_file_location('meter', REPO / 'scripts/run-chain-note.py')
meter = importlib.util.module_from_spec(spec)
spec.loader.exec_module(meter)


def command(*args):
    return subprocess.run([str(BINARY), *args], cwd=REPO, check=True)


def gate(root, label):
    prior.check(label in CASES, 'unbriefed case')
    prior.check(not (root / 'experiments.json').exists() or not prior.read(root / 'experiments.json').get('stop'), 'study stopped')
    prior.check(not (root / (label + '.json')).exists(), 'never repeat a started case')
    for earlier in CASES[:CASES.index(label)]:
        prior.check(prior.read(root / (earlier + '.json'))['status'] == 'completed', 'prior case incomplete')
        prior.check(prior.read(root / (earlier + '-validation.json'))['passes'] is True, 'prior readiness failed')


def reuse_audit(label):
    fixture = prior.read(ROOT / (label + '-fixture.json'))
    roots = [REPO / 'docs/work/chain-comparison-evidence', prior.OLD]
    candidates = []
    for root in roots:
        for path in sorted(root.glob('*-fixture.json')):
            old = prior.read(path)
            candidates.append({'fixture': str(path), 'sha256': prior.digest(path),
                               'deck_sha256': old['executable_deck_sha256'],
                               'identical': old['executable_deck_sha256'] == fixture['executable_deck_sha256']})
    prior.check(not any(c['identical'] for c in candidates), 'identical retained deck must be validated and reused, not launched')
    prior.save(ROOT / (label + '-reuse-audit.json'), {'prepared_deck_sha256': fixture['executable_deck_sha256'], 'candidates': candidates,
        'result': 'No complete identical retained deck. Prior comparison oscillators use L1 sources; prior long control is L1.'})


def analyse():
    result = {'machine': 'lab-linux', 'window_seconds': [prior.START, prior.END], 'cases': {}}
    for label in CASES:
        if not (ROOT / (label + '.json')).exists():
            continue
        record = prior.read(ROOT / (label + '.json'))
        if record['status'] != 'completed':
            result['cases'][label] = {'record': record}
            continue
        trace, deck, log, provenance = prior.artifact(ROOT, label)
        row = {'provenance': provenance, 'operating_point': prior.operating_point(log),
               'native_validation': prior.read(ROOT / (label + '-validation.json')),
               'key_sources': [l for l in deck.splitlines() if l.startswith('v_note_')]}
        if label != 'control-L3':
            row['cycles'] = {node: prior.cycles(trace, node) for node in prior.RAMPS}
        row['control_voltage_snapshots'] = {str(t): {node: prior.values(trace, node, t) for node in prior.INPUTS} for t in [0., 0.020, 0.070014, prior.START, prior.END, 0.3]}
        result['cases'][label] = row
    if (ROOT / 'comparison.json').exists():
        result['comparison'] = prior.read(ROOT / 'comparison.json')
    prior.save(ROOT / 'results.json', result)


def run(label):
    gate(ROOT, label)
    prior.tool_version()
    prior.check(os.nice(0) == 19, 'requires nice 19')
    subprocess.run(['git', 'ls-files', '--error-unmatch', str(ROOT / 'protocol.md')], cwd=REPO, check=True, stdout=subprocess.DEVNULL)
    subprocess.run(['git', 'diff', '--exit-code', 'HEAD', '--', str(ROOT / 'protocol.md')], cwd=REPO, check=True)
    CACHE.mkdir(exist_ok=True)
    if not (ROOT / 'cache').exists():
        (ROOT / 'cache').symlink_to(CACHE / 'native', target_is_directory=True)
        (CACHE / 'native').mkdir()
    try:
        command('prepare', str(ROOT), label)
        reuse_audit(label)
        meter.run(ROOT, label)
        command('validate', str(ROOT), label)
        if label == CASES[-1]:
            command('compare', str(ROOT))
    except BaseException as error:
        prior.save(ROOT / 'experiments.json', {'stop': {'case': label, 'reason': repr(error)}, 'events': [{'case': label, 'passes': False}]})
        raise
    finally:
        if (ROOT / (label + '-validation.json')).exists():
            analyse()


class Tests(unittest.TestCase):
    def test_runner_rejects_unbriefed_repeated_stopped_and_missing_readiness_cases(self):
        import tempfile
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            with self.assertRaises(ValueError): gate(root, 'fourth')
            prior.save(root / 'joined-L3.json', {'status': 'completed'})
            with self.assertRaises(ValueError): gate(root, 'joined-L3')
            with self.assertRaises(FileNotFoundError): gate(root, 'control-L3')
            prior.save(root / 'joined-L3-validation.json', {'passes': False})
            with self.assertRaises(ValueError): gate(root, 'control-L3')
            prior.save(root / 'joined-L3-validation.json', {'passes': True})
            gate(root, 'control-L3')
            prior.save(root / 'experiments.json', {'stop': {'reason': 'miss'}})
            with self.assertRaises(ValueError): gate(root, 'control-L3')

    def test_tool_gate_rejects_missing_and_wrong_tool(self):
        with patch.object(subprocess, 'run', side_effect=FileNotFoundError('missing tool')):
            with self.assertRaises(FileNotFoundError): prior.tool_version()
        with patch.object(subprocess, 'run', return_value=subprocess.CompletedProcess([], 0, stdout='wrong tool')):
            with self.assertRaises(ValueError): prior.tool_version()


if __name__ == '__main__':
    if sys.argv[1:] == ['test']:
        unittest.main(argv=[sys.argv[0]])
    elif sys.argv[1:] == ['analyse']:
        prior.tool_version()
        analyse()
    elif len(sys.argv) == 3 and sys.argv[1] == 'run':
        run(sys.argv[2])
    else:
        raise SystemExit('usage: run.py run CASE|analyse|test')
