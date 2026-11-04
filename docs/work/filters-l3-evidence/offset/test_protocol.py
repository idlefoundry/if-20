"""Check the brief's stopping and continuation rules without launching ngspice."""
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import run as driver
import study


class ProtocolTests(unittest.TestCase):
    def test_three_distinct_misses_stop_duplicates_do_not_count_and_a_pass_resets(self):
        with tempfile.TemporaryDirectory() as directory, patch.object(driver, 'ROOT', Path(directory)):
            driver.event('first', False)
            driver.event('first', False)
            self.assertEqual(driver.state()['consecutive_unexplained_failures'], 1)
            driver.event('second', False)
            driver.event('pass', True)
            self.assertEqual(driver.state()['consecutive_unexplained_failures'], 0)
            driver.event('third', False)
            driver.event('fourth', False)
            with self.assertRaisesRegex(RuntimeError, 'three experiments'):
                driver.event('fifth', False)
            with self.assertRaisesRegex(RuntimeError, 'three experiments'):
                driver.event('later pass', True)
            with patch.object(study, 'command') as command:
                with self.assertRaisesRegex(RuntimeError, 'stop'):
                    study.case('L3e', 'L3e')
                command.assert_not_called()
            state = json.loads((Path(directory) / 'experiments.json').read_text())
            self.assertEqual(state['consecutive_unexplained_failures'], 3)
            self.assertEqual(len(state['events']), 6)

    def test_one_collapsed_rung_does_not_abort_the_prescribed_ladder(self):
        calls = []

        def case(label, rung, control=100000, audio=1000000):
            calls.append(label)
            if label == 'L3':
                raise study.NumericalFailure('retained collapse')
            return label

        summary = {}
        with patch.object(study, 'case', side_effect=case), \
             patch.object(study, 'compare', return_value={'passes': True}), \
             patch.object(study, 'read', return_value={'status': 'completed', 'solver': {}}), \
             patch.object(driver, 'state', return_value={'consecutive_unexplained_failures': 0}), \
             patch.object(driver.meter, 'save'):
            study.continuation(summary)
        self.assertIn('retained collapse', summary['rungs']['L3']['error'])
        self.assertGreater(calls.index('L3h'), calls.index('L3'))
        self.assertIn('L5', calls)
        self.assertIn('L6', calls)
        self.assertNotIn('L3q', calls)  # The complete cure is reused.
        self.assertEqual(summary['status'], 'complete')
        self.assertEqual(summary['chosen_rung'], 'L1')


if __name__ == '__main__':
    unittest.main()
