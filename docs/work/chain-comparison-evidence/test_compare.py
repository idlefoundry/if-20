"""Fail-closed checks for D59, without launching any transient."""
import array
import math
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import compare as study  # noqa: E402


def linear():
    return {'time': [0., 0.1, 0.2, 0.3], 'v(vco1_cv)': [0., 0.1, 0.2, 0.3],
            'v(exp_control)': [1., 1.1, 1.2, 1.3]}


def synthetic_template():
    """A small deck with the retained template's layout, for clones without the cache."""
    def replay(node, values):
        return f'v_replay_{node} {node} 0 PWL(\n' + ''.join(f'+ {i * 0.1} {v}\n' for i, v in enumerate(values)) + '+ )\n'
    return ('MS-20 synthetic oscillator template\n.temp 25\n'
            '.options method=gear maxord=2 reltol=1e-3 trtol=7\n'
            'r_vco1_ramp vco1_cv vco1_ramp 1k\nc_vco1_ramp vco1_ramp 0 1n\n'
            'r_vco2_ramp exp_control vco2_ramp 1k\nc_vco2_ramp vco2_ramp 0 1n\n'
            + replay('vco1_cv', [0, 0.1, 0.2, 0.3]) + replay('exp_control', [1, 1.1, 1.2, 1.3])
            + '.save v(vco1_cv) v(exp_control) v(vco1_ramp) v(vco2_ramp)\n'
            '.control\nset filetype=binary\ntran 1u 0.3\nwrite plot0.raw all\nquit\n.endc\n.end\n')


class ComparisonTests(unittest.TestCase):
    def test_selecting_controls_preserves_whole_voice_provenance_and_rechecks_hashes(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            work = root / 'cache/whole'
            work.mkdir(parents=True)
            (work / 'circuit.cir').write_text('.save v(vco1_cv) v(exp_control)\n')
            header = b'No. Variables: 3\nNo. Points: 4\nVariables:\n0 time time\n1 v(vco1_cv) voltage\n2 v(exp_control) voltage\nBinary:\n'
            (work / 'plot0.raw').write_bytes(header + array.array('d', [0., 4., 0., 1., 4., 0., 2., 4., 0., 3., 4., 0.]).tobytes())
            (work / 'ngspice.log').write_text('Initial Transient Solution\nvco1_cv 4\nexp_control 0\nNo. of Data Rows : 4\nngspice-47 done\n')
            record = {'status': 'completed', 'machine': 'lab-linux'}
            for name, key in [('circuit.cir', 'executable_deck_sha256'), ('plot0.raw', 'raw_sha256'), ('ngspice.log', 'log_sha256')]:
                record[key] = study.digest(work / name)
            fixture = {'group': 'Output', 'whole_voice': True, 'machine': 'lab-linux',
                       'duration_seconds': 3., 'maximum_step_seconds': 1.,
                       'saved_variables': 3, 'executable_deck_sha256': record['executable_deck_sha256']}
            study.save(root / 'whole.json', record)
            study.save(root / 'whole-fixture.json', fixture)
            trace, _, _, provenance = study.artifact(root, 'whole')
            self.assertIn('v(vco1_cv)', trace)
            self.assertEqual(provenance['fixture'], fixture)
            self.assertEqual(provenance['fixture']['group'], 'Output')
            self.assertIs(provenance['fixture']['whole_voice'], True)
            (work / 'circuit.cir').write_text('.save v(vco1_cv)\n')
            with self.assertRaises(ValueError):
                study.artifact(root, 'whole')

    def test_full_raw_validation_rejects_nan_in_unselected_columns_short_missing_and_bad_time(self):
        header = b'No. Variables: 2\nNo. Points: 4\nVariables:\n0 time time\n1 v(unselected) voltage\nBinary:\n'
        valid = [0., 1., 1., 2., 2., 3., 3., 4.]
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'plot.raw'
            with self.assertRaises(FileNotFoundError):
                study.raw(path, 3., 1., ['unselected'])
            def write(values):
                path.write_bytes(header + array.array('d', values).tobytes())
            write(valid)
            self.assertEqual(study.raw(path, 3., 1., ['unselected'])[1]['points'], 4)
            for index, value in [(1, math.nan), (4, 1.), (4, 2.5), (0, 0.01)]:
                bad = valid.copy()
                bad[index] = value
                write(bad)
                with self.subTest(index=index), self.assertRaises(ValueError):
                    study.raw(path, 3., 1., ['unselected'])
            write(valid[:-1])
            with self.assertRaises(ValueError):
                study.raw(path, 3., 1., ['unselected'])
            write(valid)
            for duration, step, nodes in [(4., 1., ['unselected']), (3., math.nan, ['unselected']), (3., 1., ['missing'])]:
                with self.assertRaises(ValueError):
                    study.raw(path, duration, step, nodes)

    def test_centered_replay_preserves_first_cell_mean_and_rejects_invalid_history(self):
        trace = linear()
        points = study.replay_points(trace, 'vco1_cv')
        self.assertEqual(len(points), 30000)
        self.assertEqual(points[0][0], 0.25e-6)
        self.assertAlmostEqual(points[0][1], 2.625e-6, places=17)
        self.assertAlmostEqual(points[10][1], points[10][0], places=16)
        self.assertAlmostEqual(points[-1][1], (points[-2][0] + points[-1][0] + 0.6) / 4, places=15)
        for mutation in ['nan', 'short', 'time', 'missing']:
            bad = linear()
            if mutation == 'nan':
                bad['v(vco1_cv)'][1] = math.nan
            elif mutation == 'short':
                bad['v(vco1_cv)'].pop()
            elif mutation == 'time':
                bad['time'][-1] = 0.2
            else:
                del bad['v(vco1_cv)']
            with self.subTest(mutation=mutation), self.assertRaises((ValueError, KeyError)):
                study.replay_points(bad, 'vco1_cv')

    def test_written_decks_hold_circuit_load_panel_and_inputs_fixed_across_solvers(self):
        retained = study.OLD / 'cache/l1-oscillators/circuit.cir'
        template = retained.read_text() if retained.is_file() else synthetic_template()
        decks = [study.make_deck(template, linear(), rung)[0] for rung in ['L1', 'L3']]
        def physical(deck):
            return '\n'.join(line for line in deck.split('v_replay_vco1_cv ', 1)[0].splitlines()
                             if not line.startswith('.options '))
        self.assertEqual(physical(decks[0]), physical(template))
        self.assertEqual(physical(decks[0]), physical(decks[1]))
        for node in study.INPUTS:
            self.assertEqual(study.written_points(decks[0], node), study.written_points(decks[1], node))
        for deck in decks:
            self.assertNotIn('uic', deck.lower())
            self.assertNotIn('.ic ', deck.lower())
            self.assertEqual(study.saved_nodes(deck), study.saved_nodes(template))
        with self.assertRaises(ValueError):
            study.make_deck(template, linear(), 'L3q')

    def test_written_replay_separation_rejects_d54_collision_nan_and_short_input(self):
        def source(name, times):
            return f'v_replay_{name} {name} 0 PWL(\n' + ''.join(f'+ {t} 1\n' for t in times) + '+ )\n'
        audio = source('mixed', [0, 1e-6, 2e-6, 3e-6])
        control = source('eg2_vca', [0.25e-6, 1.25e-6, 2.25e-6, 3.25e-6])
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'circuit.cir'
            path.write_text(audio + control)
            self.assertAlmostEqual(study.separation(path.read_text(), ['eg2_vca'], ['mixed']), 0.25e-6)
        for times in [[0, 1.25e-6, 2.25e-6, 3.25e-6], [math.nan, 1e-6, 2e-6, 3e-6], [0.25e-6, 1.25e-6]]:
            with self.assertRaises(ValueError):
                study.separation(audio + source('eg2_vca', times), ['eg2_vca'], ['mixed'])

    def test_cycle_sequences_reject_nan_short_missing_and_stopped_input(self):
        trace = {'time': [k * 1e-5 for k in range(30001)]}
        trace['v(vco1_ramp)'] = [math.sin(2 * math.pi * 500 * t) for t in trace['time']]
        reading = study.cycles(trace, 'vco1_ramp')
        self.assertGreaterEqual(reading['cycles'], 26)
        self.assertAlmostEqual(reading['mean_period_seconds'], 0.002, places=12)
        for mutation in ['nan', 'short', 'missing', 'stopped']:
            bad = {k: v.copy() for k, v in trace.items()}
            if mutation == 'nan':
                bad['v(vco1_ramp)'][10] = math.nan
            elif mutation == 'short':
                bad['time'].pop()
            elif mutation == 'missing':
                del bad['v(vco1_ramp)']
            else:
                bad['v(vco1_ramp)'] = [0.] * len(bad['time'])
            with self.subTest(mutation=mutation), self.assertRaises((ValueError, KeyError)):
                study.cycles(bad, 'vco1_ramp')

    def test_tool_gate_rejects_missing_wrapper_or_wrong_ngspice_version(self):
        with self.assertRaises(FileNotFoundError):
            study.tool_version(Path('/missing-d59-wrapper'))
        with patch.object(study.subprocess, 'run') as command:
            command.return_value.stdout = 'ngspice-46'
            with self.assertRaises(ValueError):
                study.tool_version()

    def test_every_command_including_read_only_modes_requires_the_tool_before_cache_access(self):
        with patch.object(study.sys, 'platform', 'linux'), \
             patch.object(study.os, 'nice', return_value=19), \
             patch.object(study, 'tool_version', side_effect=FileNotFoundError('ngspice')), \
             patch.object(study, 'artifact') as cache:
            for command in [['audit'], ['analyse'], ['prepare'], ['run', 'control-L1']]:
                with self.subTest(command=command), self.assertRaises(FileNotFoundError):
                    study.execute(command)
            cache.assert_not_called()

    def test_diagnostics_refuse_fifth_case_repeated_or_failed_predecessor(self):
        with patch.object(study.subprocess, 'run') as command:
            with self.assertRaises(ValueError):
                study.run_case('control-L5')
            with tempfile.TemporaryDirectory() as directory, patch.object(study, 'ROOT', Path(directory)):
                study.save(study.ROOT / 'control-L1.json', {'status': 'collapsed'})
                with self.assertRaises(ValueError):
                    study.run_case('control-L1')
                with self.assertRaises(ValueError):
                    study.run_case('whole-L1')
            command.assert_not_called()


if __name__ == '__main__':
    unittest.main()
