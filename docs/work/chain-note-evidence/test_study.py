"""The half-step proof must constrain the existing native time steps."""
import unittest
import study


class HalfStepTests(unittest.TestCase):
    def test_proof_refines_accepted_steps_below_audio_knots_and_rejects_invalid_inputs(self):
        solver = {'maximum_step_seconds': 2e-6}
        proof = study.half_step(solver, 3.293750001631679e-7)
        self.assertEqual(proof['maximum_step_seconds'], 0.25e-6)
        self.assertEqual(study.half_step(solver, 0.8e-6)['maximum_step_seconds'], 0.5e-6)
        self.assertEqual(solver['maximum_step_seconds'], 2e-6)
        for bad in [float('nan'), float('inf'), 0., -1.]:
            for setting in range(3):
                maximum, largest, audio = [2e-6, 0.329375e-6, 1e6]
                if setting == 0:
                    maximum = bad
                elif setting == 1:
                    largest = bad
                else:
                    audio = bad
                with self.assertRaises(ValueError):
                    study.half_step({'maximum_step_seconds': maximum}, largest, audio)
        with self.assertRaises(ValueError):
            study.half_step(solver, 3e-6)
        with self.assertRaises(ValueError):
            study.half_step(solver, 5e-324)


class WholeNoteTests(unittest.TestCase):
    def test_whole_note_scores_required_nodes_and_rejects_missing_nonfinite_or_excess_periods(self):
        readings = {'Control': {'passes': True}, 'Output': {'passes': True},
                    'Oscillators': {'passes': False, 'outputs': {'oscillators': {
                        'comparison': {'period_errors_ppm': [0., 57.]}}}}}
        # An unfiltered mixer diagnostic does not change the required nodes.
        self.assertTrue(all(study.whole_acceptance(readings).values()))
        periods = readings['Oscillators']['outputs']['oscillators']['comparison']
        for bad in [[], [0.], [0., 0., 0.], [float('nan'), 0.],
                    [float('inf'), 0.], [-1., 0.], [58.001, 0.], [False, 0.]]:
            periods['period_errors_ppm'] = bad
            self.assertFalse(study.whole_acceptance(readings)['both_vco_periods'])
        periods['period_errors_ppm'] = [0., 0.]
        for key in ['Control', 'Output']:
            readings[key]['passes'] = False
            self.assertFalse(all(study.whole_acceptance(readings).values()))
            readings[key]['passes'] = True
        del periods['period_errors_ppm']
        with self.assertRaises(KeyError):
            study.whole_acceptance(readings)


if __name__ == '__main__':
    unittest.main()
