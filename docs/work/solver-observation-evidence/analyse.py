"""Read the single retained observer trace. This program never runs SPICE."""
import collections
import math
from pathlib import Path
import re
import sys
import unittest

import research


def event(line):
    require = research.require
    require(line.startswith('MS20OBS '), 'missing observation prefix')
    result = {}
    for field in line.strip().split()[1:]:
        require('=' in field, 'malformed observation')
        key, value = field.split('=', 1)
        require(key not in result, 'duplicate observation field')
        if re.match(r'^[+-]?(?:0x|inf|nan)', value, re.I):
            value = float.fromhex(value)
            require(math.isfinite(value), 'nonfinite observation')
        elif re.fullmatch(r'-?\d+', value):
            value = int(value)
        result[key] = value
    require({'kind', 'time', 'delta', 'order', 'mode'} <= result.keys(), 'short observation')
    require(all(isinstance(result[k], (int, float)) for k in ('time', 'delta', 'order', 'mode')),
            'nonnumeric observation context')
    return result


def parse(path):
    attempts, accepted, maps = [], [], {}
    counts = collections.Counter()
    current = None
    last_accepted = None
    iteration = None
    latest_jfet = {}

    def finish():
        if current is not None:
            research.require('coefficients' in current and 'newton_return' in current, 'short attempt')
            attempts.append(current.copy())

    with Path(path).open() as stream:
        for number, line in enumerate(stream, 1):
            position = line.find('MS20OBS ')
            if position < 0:
                continue
            item = event(line[position:])
            item['line'] = number
            kind = item['kind']
            counts[kind] += 1
            if kind == 'accepted':
                last_accepted = item['time']
                accepted.append(last_accepted)
            elif kind == 'attempt-start':
                finish()
                current = {'index': len(attempts), 'start': item, 'last_accepted': last_accepted,
                    'first_flags_by_iteration': [], 'truncation_minima_by_order': {}, 'maximum_iteration': 0}
                iteration = None
                latest_jfet = {}
            elif current is not None:
                if kind == 'attempt-coefficients':
                    current['coefficients'] = item
                elif kind == 'iteration-start':
                    iteration = item['iteration']
                    current['maximum_iteration'] = max(current['maximum_iteration'], iteration)
                    latest_jfet = {}
                elif kind.startswith('jfet-') and kind not in ('jfet-flag',):
                    latest_jfet.setdefault(item['device'], {})[kind] = item
                elif kind.endswith('-flag') or kind in ('node-convergence', 'node-nan'):
                    flags = current['first_flags_by_iteration']
                    if not flags or flags[-1]['iteration'] != iteration:
                        flag = {'iteration': iteration, 'event': item}
                        if kind == 'jfet-flag':
                            flag['jfet'] = latest_jfet.get(item['device'], {}).copy()
                        flags.append(flag)
                elif kind == 'newton-return':
                    current['newton_return'] = item
                elif kind.startswith('reject-'):
                    research.require('rejection' not in current, 'multiple rejection branches')
                    current['rejection'] = item
                elif kind == 'charge-map':
                    for key, value in item.items():
                        if key not in ('kind', 'device', 'time', 'delta', 'order', 'mode', 'line'):
                            maps[value] = {'device': item['device'], 'state': key}
                elif kind == 'charge-truncation':
                    minima = current['truncation_minima_by_order']
                    order = str(item['order'])
                    if order not in minima or item['proposed'] < minima[order]['proposed']:
                        minima[order] = {**item, **maps.get(item['qcap'], {'device': 'unmapped'})}
                elif kind == 'trunc-result':
                    current['truncation_result'] = item
    finish()
    research.require(attempts and accepted, 'missing attempt/accepted history')
    research.require(all(b > a for a, b in zip(accepted, accepted[1:])), 'nonincreasing accepted history')
    return {'source': str(path), 'sha256': research.digest(path), 'counts': dict(counts),
            'accepted_times': accepted, 'attempts': attempts}


def analyse():
    root = research.CACHE / 'logging/one-run'
    identity = research.identity(root)
    research.require(identity['exact_match'], 'logging identity mismatch')
    paths = [root / 'console.log', root / 'ngspice.log']
    paths = [p for p in paths if b'MS20OBS ' in p.read_bytes()]
    research.require(len(paths) == 1, 'missing or split observation streams')
    result = parse(paths[0])
    _, _, native = research.prior.raw(root / 'plot0.raw', keep_all=True)
    research.require(result['accepted_times'] == [row[0] for row in native], 'short/mismatched accepted history')
    research.save(research.HERE / 'observation.json', result)
    print('Attempts:', len(result['attempts']), 'accepted:', len(result['accepted_times']))
    print('Event counts:', result['counts'])
    for attempt in result['attempts']:
        if 'rejection' in attempt:
            reject = attempt['rejection']
            minimum = attempt['truncation_minima_by_order'].get(str(reject['order']), {})
            flag = attempt['first_flags_by_iteration']
            print(attempt['index'], format(reject['time'], '.17g'), reject['kind'],
                  format(reject['delta'], '.9g'), reject.get('proposed'),
                  minimum.get('device'), minimum.get('state'),
                  'first flag:', flag[0]['event'].get('device', flag[0]['event'].get('node')) if flag else None,
                  'iterations:', attempt['maximum_iteration'])


class Tests(unittest.TestCase):
    def test_observation_parser_rejects_nan_inf_short_and_duplicate_fields(self):
        base = 'MS20OBS kind=test time=0x1p-10 delta=0x1p-20 order=2 mode=1'
        self.assertEqual(event(base)['delta'], 2**-20)
        for bad in [base.replace('0x1p-10', 'nan'), base.replace('0x1p-10', 'inf'),
                    base.replace(' order=2', ''), base + ' time=0x1p0']:
            with self.assertRaises(ValueError):
                event(bad)

    def test_trace_parser_rejects_missing_and_truncated_attempts(self):
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'trace'
            with self.assertRaises(FileNotFoundError):
                parse(path)
            path.write_text('')
            with self.assertRaises(ValueError):
                parse(path)
            path.write_text('MS20OBS kind=accepted time=0x0p0 delta=0x1p-20 order=1 mode=1\n'
                'MS20OBS kind=attempt-start time=0x0p0 delta=0x1p-20 order=1 mode=1\n')
            with self.assertRaisesRegex(ValueError, 'short attempt'):
                parse(path)


if __name__ == '__main__':
    if sys.argv[1:] == ['test']:
        unittest.main(argv=[sys.argv[0]], verbosity=2)
    else:
        analyse()
