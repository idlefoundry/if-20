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


if __name__ == '__main__':
    unittest.main()
