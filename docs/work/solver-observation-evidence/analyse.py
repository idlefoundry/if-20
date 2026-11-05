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
        if key == 'previous-limit' and value == 'inf' and result.get('kind') == 'charge-truncation':
            # CKTtrunc explicitly initialises timetemp = HUGE (positive infinity).
            # This is its unbounded sentinel, not a measured electrical value.
            value = 'unbounded (CKTtrunc HUGE sentinel)'
        elif re.match(r'^[+-]?(?:0x|inf|nan)', value, re.I):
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
                    'first_flags_by_iteration': [], 'truncation_minima_by_order': {},
                    'other_type_flags': [], 'maximum_iteration': 0}
                iteration = None
                previous_noncon = 0
                latest_jfet = {}
            elif current is not None:
                if kind == 'attempt-coefficients':
                    current['coefficients'] = item
                elif kind == 'iteration-start':
                    iteration = item['iteration']
                    current['maximum_iteration'] = max(current['maximum_iteration'], iteration)
                    latest_jfet = {}
                    previous_noncon = 0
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
                elif kind == 'load-type':
                    if item['type'] == 'Mos1' and item['noncon'] > previous_noncon:
                        current['other_type_flags'].append({'iteration': iteration,
                            'event': item, 'previous_noncon': previous_noncon})
                    previous_noncon = item['noncon']
                elif kind == 'device-convergence-type':
                    current['other_type_flags'].append({'iteration': iteration, 'event': item})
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
                elif kind == 'trunc-type':
                    minimum = current['truncation_minima_by_order'].get(str(item['order']))
                    if minimum is not None and 'device_type' not in minimum:
                        minimum['device_type'] = item['type']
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
    research.save(research.CACHE / 'observation.json', result)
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
    summarise(result)


def summarise(result=None):
    if result is None:
        result = research.read(research.CACHE / 'observation.json')
    attempts = result['attempts']
    rejected = [a for a in attempts if 'rejection' in a]
    first_newton = next(a for a in rejected if a['rejection']['kind'] == 'reject-newton')
    maximum_step = max(a['start']['delta'] for a in attempts)
    departure = next(a for a in reversed(attempts[:first_newton['index']])
                     if a['start']['delta'] == maximum_step)
    history = []
    for a in rejected:
        rejection = a['rejection']
        history.append({'attempt': a['index'], 'last_accepted': a['last_accepted'],
            'rejection': rejection, 'iterations': a['maximum_iteration'],
            'controlling_charge': a['truncation_minima_by_order'].get(str(rejection['order']))})
    selected = {}
    for a in [rejected[0], departure, attempts[764], attempts[818], first_newton, attempts[839], attempts[-1]]:
        context = dict(a)
        flags = context['first_flags_by_iteration']
        context['first_flag_inventory'] = dict(collections.Counter(
            f['event'].get('device', f['event'].get('node')) for f in flags))
        context['first_flags_by_iteration'] = flags[:5] + flags[-2:] if len(flags) > 7 else flags
        other = context['other_type_flags']
        context['other_type_flag_count'] = len(other)
        context['other_type_flags'] = other[:2] + other[-1:] if len(other) > 3 else other
        selected[str(a['index'])] = context
    q17 = {'flag_count': 0, 'predictions': 0, 'maximum_gate_error_over_threshold': 0.0,
           'maximum_drain_error_over_threshold': 0.0}
    excerpt_lines = set()

    def lines(value):
        if isinstance(value, dict):
            if 'line' in value:
                excerpt_lines.add(value['line'])
            for child in value.values():
                lines(child)
        elif isinstance(value, list):
            for child in value:
                lines(child)

    lines(selected)
    excerpt = []
    for number, line in enumerate(Path(result['source']).open(), 1):
        if number in excerpt_lines:
            excerpt.append(str(number) + ': ' + line)
        if first_newton['start']['line'] <= number <= first_newton['newton_return']['line']:
            if 'device=j_mg_q17 ' in line:
                if 'kind=jfet-flag ' in line:
                    q17['flag_count'] += 1
                elif 'kind=jfet-predictions ' in line:
                    item = event(line[line.index('MS20OBS '):])
                    q17['predictions'] += 1
                    for key, predicted, evaluated, tolerance in [
                        ('gate', 'cghat', 'cg', 'gate-tol'), ('drain', 'cdhat', 'cd', 'drain-tol')]:
                        metric = 'maximum_' + key + '_error_over_threshold'
                        q17[metric] = max(q17[metric], abs(item[predicted] - item[evaluated]) / item[tolerance])
    compact = {'status': 'matched incomplete collapse; initiating rejection path established, underlying correction unproved',
        'trace': {'path': result['source'], 'sha256': result['sha256']},
        'full_derived_history': {'path': str(research.CACHE / 'observation.json'),
                                 'sha256': research.digest(research.CACHE / 'observation.json')},
        'counts': result['counts'], 'accepted_points': len(result['accepted_times']),
        'attempts': len(attempts), 'main_rejections': len(rejected),
        'first_rejection_attempt': rejected[0]['index'], 'final_maximum_step_attempt': departure['index'],
        'first_newton_rejection_attempt': first_newton['index'],
        'q17_during_first_newton_failure': q17, 'selected_context': selected, 'rejection_history': history,
        'limitation': 'MOS1 individual limiter flags, predicted currents, thresholds and instance/charge maps were not logged. Generic MOS1 type/last-device records cannot identify every internal MOS1 flag.'}
    research.save(research.HERE / 'observation.json', compact)
    (research.HERE / 'trace-excerpts.log').write_text(''.join(excerpt))
    print('Final maximum-step attempt:', departure['index'], 'first Newton rejection:', first_newton['index'])
    print('Q17 during first Newton failure:', q17)


class Tests(unittest.TestCase):
    def test_observation_parser_rejects_nan_inf_short_and_duplicate_fields(self):
        base = 'MS20OBS kind=test time=0x1p-10 delta=0x1p-20 order=2 mode=1'
        self.assertEqual(event(base)['delta'], 2**-20)
        for bad in [base.replace('0x1p-10', 'nan'), base.replace('0x1p-10', 'inf'),
                    base.replace(' order=2', ''), base + ' time=0x1p0']:
            with self.assertRaises(ValueError):
                event(bad)

    def test_only_source_defined_unbounded_truncation_sentinel_is_symbolic(self):
        base = 'MS20OBS kind=charge-truncation time=0x1p-10 delta=0x1p-20 order=2 mode=1'
        self.assertEqual(event(base + ' previous-limit=inf')['previous-limit'],
                         'unbounded (CKTtrunc HUGE sentinel)')
        for bad in [base + ' previous-limit=nan', base + ' previous-limit=-inf',
                    base + ' proposed=inf', base.replace('charge-truncation', 'other') + ' previous-limit=inf']:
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

    def test_retained_path_is_truncation_then_eg2_newton_failure_before_q17_tail(self):
        result = research.read(research.HERE / 'observation.json')
        context = result['selected_context']
        first = context[str(result['final_maximum_step_attempt'])]
        charge = first['truncation_minima_by_order']['2']
        self.assertEqual(first['newton_return']['code'], 0)
        self.assertEqual(charge['device'], 'c.x_eg2_ic23_c.cout')
        self.assertEqual(charge['device_type'], 'Capacitor')
        self.assertEqual(math.sqrt(charge['tol'] / max(1e-12, charge['factor'] * abs(charge['difference']))),
                         first['rejection']['proposed'])
        self.assertLessEqual(first['rejection']['proposed'], .9 * first['rejection']['delta'])
        failure = context[str(result['first_newton_rejection_attempt'])]
        self.assertEqual(failure['newton_return']['code'], 103)
        self.assertEqual(failure['maximum_iteration'], 101)
        self.assertEqual(failure['first_flags_by_iteration'][1]['event']['device'], 'd.x_eg2_ic22.dp9lo')
        self.assertEqual(failure['first_flags_by_iteration'][1]['event']['limiter'], 1)
        self.assertEqual(failure['first_flags_by_iteration'][3]['event']['node'], 'eg2_shared')
        q17 = result['q17_during_first_newton_failure']
        self.assertEqual(q17['predictions'], 101)
        self.assertEqual(q17['flag_count'], 0)
        self.assertLess(q17['maximum_gate_error_over_threshold'], 1)
        self.assertLess(q17['maximum_drain_error_over_threshold'], 1)
        self.assertEqual(result['attempts'], 862)
        self.assertEqual(result['main_rejections'], 183)
        self.assertEqual(result['accepted_points'], 680)
        self.assertIn('MOS1', result['limitation'])


if __name__ == '__main__':
    if sys.argv[1:] == ['test']:
        unittest.main(argv=[sys.argv[0]], verbosity=2)
    elif sys.argv[1:] == ['summarise']:
        summarise()
    else:
        analyse()
