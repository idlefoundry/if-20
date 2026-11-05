"""Validation errors must retain completed child resource counters."""
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
from unittest import mock

REPO = Path(__file__).resolve().parents[3]
spec = importlib.util.spec_from_file_location('chain_runner', REPO / 'scripts/run-chain-note.py')
runner = importlib.util.module_from_spec(spec)
spec.loader.exec_module(runner)


class MeterFailureTests(unittest.TestCase):
    def test_missing_raw_retains_child_cpu_wall_and_failure_instead_of_running_state(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / 'fixture-fixture.json').write_text(json.dumps({'executable_deck_sha256': 'test'}))

            def missing_raw(label):
                (root / (label + '.json')).write_text(json.dumps({'case': label, 'status': 'running'}))
                raise FileNotFoundError('plot0.raw')

            with mock.patch.object(runner.meter, 'run', side_effect=missing_raw):
                with self.assertRaises(FileNotFoundError):
                    runner.run(root, 'fixture')
            record = json.loads((root / 'fixture.json').read_text())
            self.assertEqual(record['status'], 'invalid')
            self.assertGreaterEqual(record['child_user_cpu_seconds'], 0)
            self.assertGreaterEqual(record['child_system_cpu_seconds'], 0)
            self.assertGreaterEqual(record['wall_seconds'], 0)
            self.assertIn('plot0.raw', record['validation_exception'])
            self.assertFalse(record['artifact_presence']['plot0.raw'])
            (root / 'experiments.json').write_text(json.dumps({
                'consecutive_unexplained_failures': 1, 'events': [],
                'stop': {'reason': 'required period budget exceeded'}}))
            with mock.patch.object(runner.meter, 'run') as launch:
                with self.assertRaisesRegex(RuntimeError, 'study stopped'):
                    runner.run(root, 'another-case')
                launch.assert_not_called()


if __name__ == '__main__':
    unittest.main()
