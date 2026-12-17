"""Bounded observation of one retained deck; never retries a transient."""
import collections
import datetime
import hashlib
import json
import math
import os
from pathlib import Path
import re
import resource
import struct
import subprocess
import sys
import time
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parent
REPO = ROOT.parents[2]
CACHE = Path.home() / '.cache/ms20-joined-startup'
ORIGINAL = Path.home() / '.cache/ms20-chain-joined/native/joined-L3'
SOURCE = Path.home() / '.cache/ms20-sources/ngspice-source/ngspice-47/src'
DECK_HASH = 'cce198e735f4b42dc91ea654972b7c3e5979f3484a512aeb9677403239f6626a'
DEVICES = ('j_mg_q17', 'j_mg_q18', 'j_keyboard_j23')
PARAMETERS = ('vgs', 'vgd', 'id', 'ig', 'is', 'igd', 'gm', 'gds', 'ggs', 'ggd',
              'qgs', 'qgd', 'cqgs', 'cqgd')
OBSERVATIONS = ['all'] + [f'@{d}[{p}]' for d in DEVICES for p in PARAMETERS]


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def digest(path):
    with Path(path).open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def read(path):
    return json.loads(Path(path).read_text())


def save(path, value):
    Path(path).write_text(json.dumps(value, indent=2, allow_nan=False) + '\n')


def original_deck():
    require(digest(ORIGINAL / 'circuit.cir') == DECK_HASH, 'retained deck changed')
    return (ORIGINAL / 'circuit.cir').read_text()


def instrument(deck):
    require(deck.count('.control\n') == 1, 'ambiguous control block')
    return deck.replace('.control\n', '.save ' + ' '.join(OBSERVATIONS) + '\n.control\n')


def unchanged(original, observed):
    require(observed == instrument(original), 'anything beyond the exact allowed save changed')
    strip = lambda s: '\n'.join(l for l in s.splitlines() if not l.startswith('.save '))
    require(strip(original) == strip(observed), 'electrical deck or solver changed')


def tool_version():
    result = subprocess.run([str(REPO / 'scripts/ngspice.sh'), '--version'],
                            capture_output=True, text=True, check=True)
    version = result.stdout + result.stderr
    require('ngspice-47' in version, 'missing or wrong ngspice 47')
    return version.strip()


def raw(path, minimum_end=0.0, wanted=(), keep_all=False):
    """Validate every native value, retaining only summaries unless requested."""
    with Path(path).open('rb') as stream:
        header = bytearray()
        while True:
            line = stream.readline()
            require(bool(line), 'missing binary raw header')
            if line == b'Binary:\n':
                break
            header.extend(line)
        header = header.decode()
        require('Flags: real' in header, 'not real native data')
        count = int(re.search(r'No\. Points:\s*(\d+)', header)[1])
        width = int(re.search(r'No\. Variables:\s*(\d+)', header)[1])
        names = [line.split()[1].lower() for line in header.split('Variables:\n')[1].splitlines()
                 if line.strip()]
        # The native writer wraps voltage/current device asks in v()/i().
        names = [n[2:-1] if re.fullmatch(r'[vi]\(@.+\)', n) else n for n in names]
        require(len(names) == width and len(set(names)) == width, 'invalid variable inventory')
        require(names[0] == 'time' and set(wanted) <= set(names), 'missing native vectors')
        row = struct.Struct('<' + str(width) + 'd')
        require(count >= 2, 'short native trace')
        first = None
        last = None
        tail = collections.deque(maxlen=32)
        all_rows = []
        targets = (0.000528051902811, 0.000568051902811, 0.000578051902811, 0.001, 0.020)
        nearest = {}
        minimum_step = math.inf
        maximum_step = 0.0
        seen = 0
        while data := stream.read(row.size * 4096):
            require(len(data) % row.size == 0, 'truncated native row')
            for values in struct.iter_unpack(row.format, data):
                require(all(math.isfinite(x) for x in values), 'nonfinite native value')
                if first is None:
                    first = values
                    require(values[0] == 0.0, 'missing initial native state')
                if last is not None:
                    dt = values[0] - last[0]
                    require(dt > 0.0, 'nonincreasing native times')
                    minimum_step = min(minimum_step, dt)
                    maximum_step = max(maximum_step, dt)
                for target in targets:
                    if target not in nearest or abs(values[0] - target) < abs(nearest[target][0] - target):
                        nearest[target] = values
                tail.append(values)
                if keep_all:
                    all_rows.append(values)
                last = values
                seen += 1
        require(seen == count, 'native row count mismatch')
        require(last[0] >= minimum_end, 'incomplete native duration')
        require(maximum_step <= 2.0000001e-6, 'unexpected maximum native step')
    mapping = lambda values: dict(zip(names, values))
    return {'points': count, 'variables': width, 'all_values_finite': True,
            'reached_seconds': last[0], 'minimum_step_seconds': minimum_step,
            'maximum_step_seconds': maximum_step, 'initial': mapping(first),
            'final': mapping(last), 'last_32_accepted': [mapping(v) for v in tail],
            'nearest_states': {str(t): mapping(v) for t, v in nearest.items()}}, names, all_rows


def operating_path(log):
    if 'transient op finished successfully' in log.lower():
        return 'transient fallback'
    if 'Dynamic gmin stepping completed' in log:
        return 'dynamic gmin stepping'
    return 'see retained log'


def file_hashes(work):
    return {n: digest(work / n) for n in ('circuit.cir', 'ngspice.log', 'plot0.raw')}


def reserve(work, allowance):
    work.mkdir()  # Exclusive creation consumes the allowance, including an interrupted attempt.
    save(work / 'allowance.json', allowance)


def audit_retained():
    original_deck()
    record = read(REPO / 'docs/work/chain-joined-evidence/joined-L3.json')
    for name, key in [('circuit.cir', 'executable_deck_sha256'), ('ngspice.log', 'log_sha256'),
                      ('plot0.raw', 'raw_sha256')]:
        require(digest(ORIGINAL / name) == record[key], 'changed retained ' + name)
    summary, _, _ = raw(ORIGINAL / 'plot0.raw')
    result = {'machine': 'lab-linux', 'new_transients': 0, 'joined': {
        'path': str(ORIGINAL), 'sha256': file_hashes(ORIGINAL), 'record': record,
        'raw': summary, 'operating_path': operating_path((ORIGINAL / 'ngspice.log').read_text())},
        'comparators': {}}
    prior = read(REPO / 'docs/work/chain-comparison-evidence/retained-audit.json')
    for label in ('l1-control', 'whole-L1'):
        p = prior['sources'][label]['provenance']
        work = Path(p['work'])
        for name, key in [('circuit.cir', 'executable_deck_sha256'), ('ngspice.log', 'log_sha256'),
                          ('plot0.raw', 'raw_sha256')]:
            require(digest(work / name) == p['record'][key], 'changed prior ' + label + name)
        state, _, _ = raw(work / 'plot0.raw', minimum_end=p['fixture']['duration_seconds'])
        # Keep just relevant native values in the large-run summaries.
        wanted = ('time', 'v(keyboard_cv)', 'v(keyboard_key_storage)',
                  'v(mg_triangle)', 'v(mg_pulse)', 'v(vco1_cv)')
        for field in ('initial', 'final'):
            state[field] = {k: v for k, v in state[field].items() if k in wanted}
        state['nearest_states'] = {t: {k: v for k, v in s.items() if k in wanted}
                                   for t, s in state['nearest_states'].items()}
        del state['last_32_accepted']
        result['comparators'][label] = {'path': str(work), 'sha256': file_hashes(work),
            'raw': state, 'setup': p['fixture']['setup'], 'solver': p['fixture']['solver'],
            'operating_path': prior['sources'][label]['operating_point']['path'],
            'key_sources': prior['sources'][label]['key_sources']}
    pitch = read(REPO / 'docs/work/block-chain-uniform-study/pitch-actual/run.json')
    result['earlier_pitch_failure'] = pitch
    provenance = ['spicelib/devices/jfet/jfet.c', 'spicelib/devices/jfet/jfetask.c',
                  'spicelib/devices/jfet/jfetload.c', 'spicelib/analysis/dctran.c',
                  'spicelib/analysis/ckttroub.c', 'maths/ni/niiter.c']
    result['read_only_source_sha256'] = {str(SOURCE / n): digest(SOURCE / n) for n in provenance}
    result['documents_sha256'] = {str(p): digest(p) for p in [
        Path.home() / '.cache/ms20-sources/Korg_MS-20_Service_Manual.pdf',
        Path.home() / '.cache/ms20-sources/ngspice-manual.pdf']}
    save(ROOT / 'retained-audit.json', result)


def once():
    protocol = ROOT / 'protocol.md'
    committed = subprocess.run(['git', 'show', 'HEAD:docs/work/joined-startup-evidence/protocol.md'],
                               cwd=REPO, capture_output=True, check=True).stdout
    require(committed == protocol.read_bytes(), 'protocol must be committed before native work')
    require((ROOT / 'retained-audit.json').is_file(), 'retained audit must precede native work')
    tool = tool_version()
    require(os.getpriority(os.PRIO_PROCESS, 0) == 19, 'run at nice 19')
    deck = original_deck()
    observed = instrument(deck)
    unchanged(deck, observed)
    work = CACHE / 'one-diagnostic'
    reserve(work, {'status': 'consumed; no retry authorised',
         'protocol_sha256': digest(protocol), 'source_commit': subprocess.check_output(
             ['git', 'rev-parse', 'HEAD'], cwd=REPO, text=True).strip()})
    (work / 'circuit.cir').write_text(observed)
    command = [str(REPO / 'scripts/ngspice.sh'), '-b', '-o', 'ngspice.log', 'circuit.cir']
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    started = time.monotonic()
    stamp = datetime.datetime.now(datetime.timezone.utc).isoformat()
    with (work / 'console.log').open('w') as output:
        process = subprocess.run(command, cwd=work, stdout=output, stderr=subprocess.STDOUT)
    wall = time.monotonic() - started
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    log = (work / 'ngspice.log').read_text()
    record = {'machine': 'lab-linux', 'tool': tool, 'command': command, 'start_utc': stamp,
              'returncode': process.returncode, 'wall_seconds': wall,
              'child_user_cpu_seconds': after.ru_utime - before.ru_utime,
              'child_system_cpu_seconds': after.ru_stime - before.ru_stime,
              'cpu_basis': 'RUSAGE_CHILDREN difference for the sole wrapper invocation',
              'sha256': file_hashes(work), 'protocol_sha256': digest(protocol),
              'runner_sha256': digest(__file__), 'original_deck_sha256': DECK_HASH,
              'allowance': read(work / 'allowance.json'),
              'status': 'collapsed' if 'Timestep too small' in log else 'requires completeness audit',
              'operating_path': operating_path(log),
              'counters': dict(re.findall(r'^([^\n=]+?)\s*=\s*([^\n]+)$', log, re.M))}
    save(ROOT / 'diagnostic.json', record)
    print(json.dumps({k: record[k] for k in ('status', 'returncode', 'wall_seconds')}))


def analyse():
    record = read(ROOT / 'diagnostic.json')
    work = CACHE / 'one-diagnostic'
    require(file_hashes(work) == record['sha256'], 'diagnostic artifacts changed')
    unchanged(original_deck(), (work / 'circuit.cir').read_text())
    wanted = [o.lower() for o in OBSERVATIONS[1:]]
    summary, names, rows = raw(work / 'plot0.raw', wanted=wanted, keep_all=True)
    old, old_names, old_rows = raw(ORIGINAL / 'plot0.raw', keep_all=True)
    same_times = len(rows) == len(old_rows) and all(a[0] == b[0] for a, b in zip(rows, old_rows))
    common = {n: names.index(n) for n in old_names}
    comparison = {'same_accepted_times': same_times}
    if same_times:
        comparison['maximum_absolute_difference'] = {
            n: max(abs(a[i] - b[j]) for a, b in zip(rows, old_rows))
            for j, (n, i) in enumerate(common.items())}
    else:
        comparison['original_points'] = old['points']
        comparison['original_end_seconds'] = old['reached_seconds']
    result = {'status': record['status'], 'complete_0_3_seconds': summary['reached_seconds'] >= 0.3,
              'raw': summary, 'observer_comparison': comparison, 'event_checks': {}}
    # Determine junction/channel regions from the internal voltages used by the model.
    for device in DEVICES:
        threshold = -2.21 if device == 'j_keyboard_j23' else -1.0
        gi = names.index(f'@{device}[vgs]')
        di = names.index(f'@{device}[vgd]')
        region = lambda r: ('normal' if r[gi] >= r[di] else 'inverse') + ':' + (
            'cutoff' if max(r[gi], r[di]) <= threshold else
            'linear' if min(r[gi], r[di]) >= threshold else 'saturation')
        transitions = []
        for a, b in zip(rows, rows[1:]):
            if region(a) != region(b):
                transitions.append({'from_seconds': a[0], 'to_seconds': b[0],
                                    'before': region(a), 'after': region(b)})
        local = [r for r in rows if r[0] >= rows[-1][0] - 50e-6]
        result['event_checks'][device] = {'initial_region': region(rows[0]),
            'final_region': region(rows[-1]), 'region_transitions': transitions,
            'last_50_us_ranges': {p: [min(r[names.index(f'@{device}[{p}]')] for r in local),
                                      max(r[names.index(f'@{device}[{p}]')] for r in local)]
                                  for p in PARAMETERS}}
        for boundary in (0.0, 1.0):
            result['event_checks'][device][f'junction_crossings_at_{boundary}_V'] = {
                p: [[a[0], b[0]] for a, b in zip(rows, rows[1:])
                    if (a[names.index(f'@{device}[{p}]')] - boundary) *
                       (b[names.index(f'@{device}[{p}]')] - boundary) < 0]
                for p in ('vgs', 'vgd')}
    for node in ('mg_schmitt_plus', 'mg_square_drive', 'mg_inverted_square',
                 'keyboard_key_detect', 'keyboard_key_edge_collector', 'keyboard_key_hold_gate'):
        i = names.index(f'v({node})')
        result['event_checks'][node] = {'zero_crossing_intervals': [
            [a[0], b[0]] for a, b in zip(rows, rows[1:]) if a[i] * b[i] < 0.0],
            'last_50_us_range': [min(r[i] for r in rows if r[0] >= rows[-1][0] - 50e-6),
                                max(r[i] for r in rows if r[0] >= rows[-1][0] - 50e-6)]}
    # Deep-cutoff Q17: ggd = gmin + a0*Cgd. Infer the scale of the Gear
    # charge products, not any unrecorded rejected iterate or integration order.
    precision = []
    for r in rows[-32:]:
        at = lambda p: r[names.index(f'@j_mg_q17[{p}]')]
        cap = 6.3686733e-12 / math.sqrt(1 - at('vgd') / 2.0)
        a0 = (at('ggd') - 1e-12) / cap
        product = a0 * at('qgd')
        precision.append({'seconds': r[0], 'Cgd_F': cap, 'a0_per_second': a0,
                          'a0_times_Qgd_A': product, 'product_ulp_A': math.ulp(product),
                          'saved_charge_current_A': at('cqgd')})
    result['cutoff_charge_arithmetic'] = {'basis':
        'jfetload.c:415-427,455-459; niinteg.c:43-67. ggd includes a0*Cgd. '
        'The ulp of one charge product is an arithmetic scale, not an error bound.',
        'last_32_accepted': precision}
    # Retain the diagnostic quantities in git; the full 431-column raw stays in CACHE.
    selected = lambda n: n in old_names or n.startswith('@') or n.startswith('v(mg_') or (
        n.startswith('v(keyboard_') and not re.fullmatch(r'v\(keyboard_key\d+\)', n))
    for field in ('initial', 'final'):
        summary[field] = {n: v for n, v in summary[field].items() if selected(n)}
    summary['last_32_accepted'] = [{n: v for n, v in s.items() if selected(n)}
                                   for s in summary['last_32_accepted']]
    summary['nearest_states'] = {t: {n: v for n, v in s.items() if selected(n)}
                                  for t, s in summary['nearest_states'].items()}
    save(ROOT / 'observation.json', result)
    print(json.dumps({'complete': result['complete_0_3_seconds'], 'points': summary['points'],
                      'end': summary['reached_seconds'], 'observer_comparison': comparison}))


class Checks(unittest.TestCase):
    def test_consumed_allowance_cannot_be_reserved_twice(self):
        import tempfile
        with tempfile.TemporaryDirectory() as directory:
            work = Path(directory) / 'one'
            reserve(work, {'status': 'consumed'})
            with self.assertRaises(FileExistsError):
                reserve(work, {'status': 'retry'})
            self.assertEqual(read(work / 'allowance.json')['status'], 'consumed')

    def test_observation_preserves_original_states_and_remains_incomplete(self):
        result = read(ROOT / 'observation.json')
        self.assertFalse(result['complete_0_3_seconds'])
        self.assertTrue(result['observer_comparison']['same_accepted_times'])
        self.assertTrue(all(x == 0 for x in
            result['observer_comparison']['maximum_absolute_difference'].values()))
        self.assertEqual(result['raw']['points'], 680)
        for device in DEVICES:
            self.assertFalse(any(t['to_seconds'] > result['raw']['reached_seconds'] - 50e-6
                for t in result['event_checks'][device]['region_transitions']))
        self.assertEqual(result['event_checks']['j_mg_q17']['final_region'], 'inverse:cutoff')
        self.assertFalse(result['event_checks']['mg_schmitt_plus']['zero_crossing_intervals'])

    def test_cutoff_charge_products_reach_a_picamp_arithmetic_floor(self):
        result = read(ROOT / 'observation.json')
        tail = result['cutoff_charge_arithmetic']['last_32_accepted']
        self.assertGreaterEqual(tail[-1]['product_ulp_A'], 1e-12)
        self.assertEqual(tail[-1]['saved_charge_current_A'], 0.0)
        self.assertGreater(abs(tail[-2]['saved_charge_current_A']), 1e-12)
        self.assertTrue(all(s['@j_mg_q17[gm]'] == 0.0 and s['@j_mg_q17[gds]'] == 0.0
                            for s in result['raw']['last_32_accepted']))

    def test_original_and_observed_artifact_hashes_match_their_records(self):
        recorded = read(ROOT / 'retained-audit.json')['joined']['sha256']
        self.assertEqual(file_hashes(ORIGINAL), recorded)
        observed = read(ROOT / 'diagnostic.json')
        self.assertEqual(file_hashes(CACHE / 'one-diagnostic'), observed['sha256'])
        old_log = (ORIGINAL / 'ngspice.log').read_text()
        for counter in ('Total iterations', 'Transient iterations', 'Circuit Equations',
                        'Accepted timepoints', 'Rejected timepoints',
                        'Transient iterations for the last time point'):
            self.assertEqual(observed['counters'][counter],
                re.search(r'^' + counter + r'\s*=\s*([^\n]+)', old_log, re.M)[1])

    def test_logged_initialization_path_is_not_inferred_from_exit_status(self):
        self.assertEqual(operating_path((ORIGINAL / 'ngspice.log').read_text()), 'transient fallback')

    def test_electrical_deck_and_solver_are_byte_identical_except_exact_saves(self):
        deck = original_deck()
        unchanged(deck, instrument(deck))
        for old, new in [('3.000000000000e-1', '3.000000000000e-2'),
                         ('reltol=1.000000000000e-4', 'reltol=1e-5'),
                         ('RD=1e0', 'RD=2e0'), ('20m 5', '21m 5'),
                         ('mg_shape_top mg_gate17', 'mg_rate_feed mg_gate17'),
                         ('.temp 25', '.temp 26')]:
            require(old in deck, 'invalid mutation fixture')
            with self.subTest(old=old), self.assertRaises(ValueError):
                unchanged(deck, instrument(deck).replace(old, new))
        with self.assertRaises(ValueError):
            unchanged(deck, instrument(deck).replace('.control\n', '.control\nset ngdebug\n'))

    def test_native_parser_rejects_nan_short_missing_and_incomplete_data(self):
        import tempfile
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'plot.raw'
            header = b'Flags: real\nNo. Variables: 2\nNo. Points: 2\nVariables:\n0 time time\n1 v(x) voltage\nBinary:\n'
            good = struct.pack('<4d', 0, 1, 1e-6, 2)
            path.write_bytes(header + good)
            raw(path, minimum_end=1e-6, wanted=['v(x)'])
            for body in (good[:-1], struct.pack('<4d', 0, 1, 1e-6, math.nan),
                         struct.pack('<4d', 0, 1, 0, 2)):
                path.write_bytes(header + body)
                with self.assertRaises(ValueError):
                    raw(path)
            path.write_bytes(header + good)
            for kwargs in ({'minimum_end': 0.3}, {'wanted': ['v(absent)']}):
                with self.assertRaises(ValueError):
                    raw(path, **kwargs)

    def test_tool_gate_rejects_missing_and_wrong_tool(self):
        with mock.patch('subprocess.run', side_effect=FileNotFoundError), self.assertRaises(FileNotFoundError):
            tool_version()
        with mock.patch('subprocess.run', return_value=subprocess.CompletedProcess([], 0, 'ngspice-46', '')):
            with self.assertRaises(ValueError):
                tool_version()

    def test_retained_partial_trace_never_passes_completion(self):
        with self.assertRaises(ValueError):
            raw(ORIGINAL / 'plot0.raw', minimum_end=0.3)

    def test_instrumented_native_vectors_include_every_requested_device_state(self):
        raw(CACHE / 'one-diagnostic/plot0.raw', wanted=OBSERVATIONS[1:])


if __name__ == '__main__':
    commands = {'retained': audit_retained, 'run-once': once, 'analyse': analyse}
    if sys.argv[1:] == ['test']:
        unittest.main(argv=[sys.argv[0]], verbosity=2)
    elif len(sys.argv) == 2 and sys.argv[1] in commands:
        commands[sys.argv[1]]()
    else:
        raise SystemExit('Use retained, test, run-once or analyse; no implicit transient.')
