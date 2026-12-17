"""D59's read-only audit and four predeclared oscillator cases; no retries."""
import array
import bisect
import hashlib
import json
import math
import mmap
import os
from pathlib import Path
import re
import statistics
import struct
import subprocess
import sys

ROOT = Path(__file__).resolve().parent
REPO = ROOT.parents[2]
# The retained D58 evidence; its cache/ holds the uncommitted rawfiles and decks.
# Point CHAIN_NOTE_EVIDENCE at a copy that has them to rerun the study.
OLD = Path(os.environ.get('CHAIN_NOTE_EVIDENCE', REPO / 'docs/work/chain-note-evidence')).expanduser()
CACHE = Path.home() / '.cache/ms20-chain-comparison-630a20b'
START, END = 0.13001400000000002, 0.185014
DURATION, OFFSET, RATE = 0.3, 0.25e-6, 100000.
INPUTS = ['vco1_cv', 'exp_control']
RAMPS = ['vco1_ramp', 'vco2_ramp']
CASES = ['control-L1', 'whole-L1', 'control-L3', 'whole-L3']


def read(path):
    return json.loads(path.read_text())


def save(path, value):
    path.write_text(json.dumps(value, indent=2, allow_nan=False) + '\n')


def digest(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def check(condition, message):
    if not condition:
        raise ValueError(message)


def raw(path, duration, step, expected):
    """Validate every column, including unselected ones, through the full run."""
    check(all(math.isfinite(v) and v > 0 for v in [duration, step]), 'invalid raw bounds')
    selected = ['time', *['v(' + n + ')' for n in INPUTS + RAMPS +
                ['keyboard_key_storage', 'keyboard_key_hold_gate', 'keyboard_cv']]]
    with path.open('rb') as stream, mmap.mmap(stream.fileno(), 0, access=mmap.ACCESS_READ) as data:
        split = data.find(b'Binary:\n')
        check(split >= 0, 'missing binary header')
        offset = split + len(b'Binary:\n')
        header = data[:split].decode()
        variables = int(re.search(r'No\. Variables:\s*(\d+)', header)[1])
        points = int(re.search(r'No\. Points:\s*(\d+)', header)[1])
        check(points >= 4 and len(data) - offset == 8 * variables * points, 'short raw')
        names = [line.split()[1].lower() for line in header.split('Variables:\n', 1)[1].splitlines() if line.strip()]
        check(len(names) == variables and len(set(names)) == variables and names[0] == 'time', 'invalid raw names')
        check(set(names) == {'time', *['v(' + n + ')' for n in expected]}, 'raw saves differ from written deck')
        chosen = [(name, names.index(name)) for name in selected if name in names]
        result = {name: array.array('d') for name, _ in chosen}
        previous, largest = -1., 0.
        row_format = struct.Struct('<' + str(variables) + 'd')
        for point in range(points):
            row = row_format.unpack_from(data, offset + point * variables * 8)
            check(all(math.isfinite(v) for v in row), 'nonfinite raw column')
            check(row[0] > previous, 'unordered raw time')
            if point:
                largest = max(largest, row[0] - previous)
            else:
                check(row[0] == 0., 'missing initial raw point')
            previous = row[0]
            for name, index in chosen:
                result[name].append(row[index])
        check(previous >= duration - 1e-12 and previous <= duration + 1e-12, 'incomplete raw duration')
        check(largest <= step * (1 + 1e-8), 'excessive native step')
    return result, {'points': points, 'variables': variables, 'all_columns_finite': True,
                    'reached_seconds': previous, 'maximum_step_seconds': largest}


def saved_nodes(deck):
    nodes = set()
    for line in deck.splitlines():
        if line.startswith('.save '):
            for word in line[6:].split():
                check(re.fullmatch(r'v\([a-z0-9_]+\)', word) is not None, 'invalid voltage save')
                nodes.add(word[2:-1])
    check(bool(nodes), 'missing saves')
    return sorted(nodes)


def artifact(root, label):
    fixture, record = read(root / (label + '-fixture.json')), read(root / (label + '.json'))
    work = root / 'cache' / label
    check(record['status'] == 'completed' and record['machine'] == fixture['machine'] == 'lab-linux', 'incomplete or foreign source')
    for file, key in [('circuit.cir', 'executable_deck_sha256'), ('plot0.raw', 'raw_sha256'), ('ngspice.log', 'log_sha256')]:
        check(digest(work / file) == record[key], 'changed source ' + file)
    check(fixture['executable_deck_sha256'] == record['executable_deck_sha256'], 'fixture deck mismatch')
    deck, log = (work / 'circuit.cir').read_text(), (work / 'ngspice.log').read_text()
    nodes = saved_nodes(deck)
    check(fixture['saved_variables'] == len(nodes) + 1, 'fixture saves mismatch')
    check('ngspice-47 done' in log and 'Initial Transient Solution' in log and
          'No. of Data Rows' in log and not re.search(r'(timestep too small|doanalyses:|\bnan\b|singular matrix|error:)', log, re.I), 'invalid retained log')
    trace, summary = raw(work / 'plot0.raw', fixture['duration_seconds'], fixture['maximum_step_seconds'], nodes)
    provenance = {'root': str(root), 'label': label, 'work': str(work.resolve()),
                  'fixture': fixture, 'record': record, 'raw_validation': summary}
    return trace, deck, log, provenance


def values(trace, node, time):
    times, ys = trace['time'], trace['v(' + node + ')']
    check(math.isfinite(time) and times[0] <= time <= times[-1], 'interpolation outside full history')
    k = min(bisect.bisect_right(times, time) - 1, len(times) - 2)
    return ys[k] + (ys[k+1] - ys[k]) * ((time - times[k]) / (times[k+1] - times[k]))


def cycles(trace, node, start=START, end=END):
    times, ys = trace['time'], trace['v(' + node + ')']
    check(len(times) == len(ys) and len(times) >= 4 and
          all(math.isfinite(v) for v in times) and all(math.isfinite(v) for v in ys) and
          all(b > a for a, b in zip(times, times[1:])), 'invalid cycle input')
    check(math.isfinite(start) and math.isfinite(end) and times[0] <= start < end <= times[-1], 'short cycle history')
    a, b = bisect.bisect_left(times, start), bisect.bisect_right(times, end)
    check(b - a >= 4 and max(ys[a:b]) - min(ys[a:b]) >= 0.1, 'short or stopped oscillator')
    level = (min(ys[a:b]) + max(ys[a:b])) / 2
    crossings = [times[k] + (times[k+1] - times[k]) * (level - ys[k]) / (ys[k+1] - ys[k])
                 for k in range(a, b-1) if ys[k] < level <= ys[k+1]]
    periods = [b - a for a, b in zip(crossings, crossings[1:])]
    check(len(periods) >= 5 and all(math.isfinite(p) and p > 0 for p in periods), 'insufficient cycles')
    mean = sum(periods) / len(periods)
    return {'window_seconds': [start, end], 'level_volts': level, 'crossings_seconds': crossings,
            'periods_seconds': periods, 'mean_period_seconds': mean, 'cycles': len(periods),
            'rms_period_spread_ppm': statistics.pstdev(periods) / mean * 1e6,
            'maximum_period_spread_ppm': max(abs(p / mean - 1) for p in periods) * 1e6,
            'maximum_adjacent_change_ppm': max(abs(b / a - 1) for a, b in zip(periods, periods[1:])) * 1e6}


def operating_point(log):
    table = log.split('Initial Transient Solution', 1)[1].split('No. of Data Rows', 1)[0]
    nodes = {}
    for line in table.splitlines():
        words = line.split()
        if len(words) == 2:
            try:
                value = float(words[1])
            except ValueError:
                continue
            check(math.isfinite(value), 'nonfinite operating point')
            nodes[words[0]] = value
    for node in INPUTS:
        check(node in nodes, 'short operating-point table')
    path = 'transient fallback' if 'Transient op finished successfully' in log else (
        'source stepping' if 'Source stepping completed' in log else (
        'gmin stepping' if 'gmin stepping completed' in log else 'direct'))
    return {'path': path, 'printed_node_volts': nodes}


def input_history(trace, label):
    path = CACHE / (label + '-complete-native-inputs.csv')
    names = [n for n in INPUTS + ['keyboard_key_storage', 'keyboard_key_hold_gate', 'keyboard_cv'] if 'v(' + n + ')' in trace]
    with path.open('w') as output:
        output.write(','.join(['time_seconds', *names]) + '\n')
        for k, time in enumerate(trace['time']):
            output.write(','.join(format(v, '.17e') for v in [time, *[trace['v(' + n + ')'][k] for n in names]]) + '\n')
    boundaries = [0., 0.00001, 0.001, 0.020, 0.020010, 0.070014, START, END, 0.3, 0.570014, trace['time'][-1]]
    ranges = []
    for a, b in zip(boundaries, boundaries[1:]):
        begin, end = bisect.bisect_left(trace['time'], a), bisect.bisect_right(trace['time'], b)
        ranges.append({'window_seconds': [a, b], 'extrema_volts': {
            n: [min(trace['v(' + n + ')'][begin:end]), max(trace['v(' + n + ')'][begin:end])] for n in names}})
    return {'complete_native_csv': str(path), 'sha256': digest(path), 'columns': names,
            'samples': len(trace['time']), 'window_seconds': [0., trace['time'][-1]],
            'milestones_volts': {str(t): {n: values(trace, n, t) for n in names} for t in boundaries},
            'native_interval_extrema': ranges}


def replay_points(trace, node, duration=DURATION):
    # Exact port of block_chain::uniform_points_offset; no endpoint substitution.
    times, ys = trace['time'], trace['v(' + node + ')']
    check(times[0] == 0 and times[-1] >= duration and len(times) == len(ys) and len(times) >= 4,
          'short replay history')
    check(all(math.isfinite(v) for v in times) and all(math.isfinite(v) for v in ys) and
          all(b > a for a, b in zip(times, times[1:])), 'nonfinite or unordered replay input')
    cells = duration * RATE
    cells = round(cells) if abs(cells - round(cells)) < 1e-8 else math.ceil(cells)
    centers = [k / RATE + OFFSET for k in range(cells + 1) if k / RATE + OFFSET < duration]
    index, left, result = 0, 0., []
    for k, center in enumerate(centers):
        right = (center + centers[k+1]) / 2 if k+1 < len(centers) else duration
        at, area = left, 0.
        while at < right:
            while index+1 < len(times) and times[index+1] <= at:
                index += 1
            check(index+1 < len(times), 'short integration segment')
            end = min(right, times[index+1])
            def voltage(t):
                return ys[index] + (ys[index+1] - ys[index]) * (t - times[index]) / (times[index+1] - times[index])
            area += 0.5 * (voltage(at) + voltage(end)) * (end - at)
            at = end
        mean = area / (right - left)
        check(math.isfinite(mean), 'nonfinite replay mean')
        result.append((center, mean))
        left = right
    return result


def written_points(deck, node):
    marker = f'v_replay_{node} {node} 0 PWL(\n'
    check(deck.count(marker) == 1, 'missing or duplicate replay')
    body = deck.split(marker, 1)[1].split('+ )\n', 1)[0]
    result = []
    for line in body.splitlines():
        words = line.split()
        check(len(words) == 3 and words[0] == '+', 'malformed written replay')
        t, y = map(float, words[1:])
        check(math.isfinite(t) and math.isfinite(y) and t >= 0 and (not result or t > result[-1][0]), 'invalid replay knot')
        result.append((t, y))
    check(len(result) >= 4, 'short written replay')
    return result


def separation(deck, controls, audios):
    minimum = None
    audio_times = {audio: [p[0] for p in written_points(deck, audio)] for audio in audios}
    for control in controls:
        for t, _ in written_points(deck, control):
            for points in audio_times.values():
                k = bisect.bisect_left(points, t)
                distance = min(abs(t - v) for v in points[max(0, k-1):k+1])
                check(distance > 1e-12, 'D54: control/audio knot collision')
                minimum = distance if minimum is None else min(minimum, distance)
    return minimum


def audit():
    CACHE.mkdir(parents=True, exist_ok=True)
    report = {'machine': 'lab-linux', 'no_new_transient': True, 'window_seconds': [START, END], 'sources': {}}
    traces, decks = {}, {}
    old_reading = read(OLD / 'l1-oscillators-against-whole-L1-oscillators.json')
    for label in ['l1-control', 'l1-oscillators', 'whole-L1', 'note-oscillators']:
        trace, deck, log, provenance = artifact(OLD, label)
        traces[label], decks[label] = trace, deck
        result = {'provenance': provenance, 'operating_point': operating_point(log),
                  'native_initial_volts': {n: v[0] for n, v in trace.items() if n != 'time'},
                  'key_sources': [l for l in deck.splitlines() if l.startswith(('v_note_', 'i_note_'))]}
        if label != 'note-oscillators':
            result['complete_input_history'] = input_history(trace, label)
        if 'v(vco1_ramp)' in trace:
            result['native_cycles'] = {n: cycles(trace, n) for n in RAMPS}
        if label in ['l1-oscillators', 'whole-L1']:
            side = 'first' if label == 'l1-oscillators' else 'second'
            for i, node in enumerate(RAMPS):
                check(abs(result['native_cycles'][node]['mean_period_seconds'] /
                          old_reading['outputs']['oscillators'][side]['periods_seconds'][i] - 1) < 1e-10, 'native period method differs from retained Rust measurement')
        report['sources'][label] = result
    check(report['sources']['l1-control']['key_sources'] == report['sources']['whole-L1']['key_sources'], 'D28 schedules differ')
    report['same_d28_key_schedule'] = True
    report['replay_audit'] = {}
    for node in INPUTS:
        written = written_points(decks['l1-oscillators'], node)
        recomputed = replay_points(traces['l1-control'], node)
        # The terminal cell is different for a 0.3 s diagnostic. All other cells match.
        errors = [abs(a[1] - b[1]) for a, b in zip(written, recomputed[:-1])]
        check(all(a[0] == b[0] for a, b in zip(written, recomputed[:-1])) and len(errors) == len(recomputed)-1 and max(errors) == 0., 'replay construction differs from retained Rust writer')
        report['replay_audit'][node] = {'retained_first_knot': written[0], 'source_native_first_volts': traces['l1-control']['v(' + node + ')'][0],
            'whole_native_first_volts': traces['whole-L1']['v(' + node + ')'][0],
            'matched_nonterminal_cells': len(errors), 'maximum_mean_difference_volts': max(errors)}
    report['cause'] = 'The key schedules agree. The isolated control solves by dynamic gmin; the whole voice reaches a different hold-gate state through transient operating-point fallback. D28 permits this and settles it through the held key. The replay holds the centered first-cell mean before its first 0.25 us knot; it is not a held-key circuit or an asserted common operating point. No startup/replay defect is demonstrated.'
    save(ROOT / 'retained-audit.json', report)


def tool_version(wrapper=REPO / 'scripts/ngspice.sh'):
    result = subprocess.run([str(wrapper), '-v'], capture_output=True, text=True, check=True)
    check('ngspice-47' in result.stdout, 'requires ngspice 47')
    return result.stdout.strip()


def spice_number(value, digits=17):
    return re.sub(r'e([+-])0+(\d+)$', r'e\1\2', format(value, f'.{digits}e')).replace('e+', 'e')


def make_deck(template, trace, rung):
    check(rung in ['L1', 'L3'], 'unbriefed rung')
    prefix, rest = template.split('v_replay_vco1_cv ', 1)
    suffix = '.save ' + rest.split('.save ', 1)[1].split('.control\n', 1)[0]
    solvers = {r['label']: r['options'] for r in read(OLD / 'solvers.json')}
    solver = solvers[rung]
    options = '.options method=gear maxord=2 reltol=' + spice_number(solver['reltol'], 12) + ' trtol=' + spice_number(solver['trtol'], 12)
    prefix, count = re.subn(r'^\.options .*$', options, prefix, flags=re.M)
    check(count == 1, 'missing solver options')
    sources = ''
    for node in INPUTS:
        sources += f'v_replay_{node} {node} 0 PWL(\n'
        sources += ''.join('+ ' + spice_number(t) + ' ' + spice_number(y) + '\n' for t, y in replay_points(trace, node))
        sources += '+ )\n'
    step = spice_number(solver['maximum_step_seconds'], 12)
    deck = prefix + sources + suffix + f'.control\nset filetype=binary\nset noaskquit\ntran {step} {spice_number(DURATION, 12)} 0 {step}\nrusage all\nwrite plot0.raw all\nquit\n.endc\n.end\n'
    check(not re.search(r'(^\.ic\b|\buic\b|^i_note_)', deck, flags=re.I | re.M), 'unbriefed state or phase manipulation')
    separation(deck, INPUTS, [])  # This fixture has no audio replay; D54 is not applicable.
    return deck, solver


def prepare(version):
    check((ROOT / 'protocol.md').is_file() and (ROOT / 'retained-audit.json').is_file(), 'commit audit and protocol first')
    subprocess.run(['git', 'diff', '--exit-code', 'HEAD', '--', str(ROOT / 'protocol.md'), str(ROOT / 'retained-audit.json')], cwd=REPO, check=True)
    _, template, _, original = artifact(OLD, 'l1-oscillators')
    for history in ['control', 'whole']:
        source_label = 'l1-control' if history == 'control' else 'whole-L1'
        trace, _, _, provenance = artifact(OLD, source_label)
        for rung in ['L1', 'L3']:
            label = history + '-' + rung
            check(label in CASES, 'unbriefed case')
            deck, solver = make_deck(template, trace, rung)
            work = ROOT / 'cache' / label
            check(not work.exists() and not (ROOT / (label + '-fixture.json')).exists(), 'never overwrite a prepared case')
            actual = CACHE / label
            actual.mkdir()
            (ROOT / 'cache').mkdir(exist_ok=True)
            work.symlink_to(actual, target_is_directory=True)
            (work / 'circuit.cir').write_text(deck)
            check((work / 'circuit.cir').read_text() == deck, 'written deck changed')
            nodes = saved_nodes(deck)
            fixture = {'machine': 'lab-linux', 'ngspice': version, 'group': 'Oscillators',
                'setup': original['fixture']['setup'], 'solver': solver, 'duration_seconds': DURATION,
                'maximum_step_seconds': solver['maximum_step_seconds'], 'saved_variables': len(nodes)+1,
                'saved_nodes': nodes, 'whole_voice': False, 'control_hz': RATE, 'audio_hz': 1000000,
                'control_offset_seconds': OFFSET, 'has_audio_and_control': False,
                'minimum_written_control_audio_separation_seconds': None,
                'executable_deck_sha256': digest(work / 'circuit.cir'),
                'source': provenance, 'selected_source_nodes': INPUTS, 'history': history,
                'spec': {'start_guard_required': False},
                'source_commit': subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=REPO, text=True).strip(),
                'reuse_audit': 'Retained oscillator decks run 1.570014 s; the old L3 also has mixer_two = 1. None is an identical 0.3 s single-VCO executable deck.'}
            save(ROOT / (label + '-fixture.json'), fixture)


def run_case(label):
    check(label in CASES, 'unbriefed diagnostic case')
    index = CASES.index(label)
    for previous in CASES[:index]:
        check(read(ROOT / (previous + '.json'))['status'] == 'completed', 'prior diagnostic failed or is incomplete')
    check(not (ROOT / (label + '.json')).exists(), 'never repeat a started case')
    fixture = read(ROOT / (label + '-fixture.json'))
    check(fixture['source_commit'] == subprocess.check_output(['git', 'rev-parse', fixture['source_commit']], cwd=REPO, text=True).strip(), 'missing protocol commit')
    result = subprocess.run([sys.executable, str(REPO / 'scripts/run-chain-note.py'), str(ROOT), label], cwd=REPO, check=False)
    record = read(ROOT / (label + '.json'))
    if result.returncode != 0 or record['status'] != 'completed':
        save(ROOT / 'experiments.json', {'stop': {'reason': label + ' failed; no further diagnostic cases'},
            'consecutive_unexplained_failures': 1, 'events': [{'experiment': label, 'passes': False}]})
        raise RuntimeError('diagnostic failed; stop')


def analyse():
    result = {'machine': 'lab-linux', 'window_seconds': [START, END], 'cases': {}, 'pairs': {}}
    for label in CASES:
        trace, _, log, provenance = artifact(ROOT, label)
        result['cases'][label] = {'provenance': provenance, 'operating_point': operating_point(log),
            'initial_volts': {n: v[0] for n, v in trace.items() if n != 'time'},
            'native_cycles': {n: cycles(trace, n) for n in RAMPS},
            'start_guard': read(ROOT / (label + '-validation.json'))}
    for rung in ['L1', 'L3']:
        result['pairs'][rung] = {n: {'signed_period_change_ppm': (result['cases']['whole-' + rung]['native_cycles'][n]['mean_period_seconds'] /
            result['cases']['control-' + rung]['native_cycles'][n]['mean_period_seconds'] - 1) * 1e6} for n in RAMPS}
    save(ROOT / 'results.json', result)


def execute(arguments):
    check((len(arguments) == 1 and arguments[0] in ['audit', 'prepare', 'analyse']) or
          (len(arguments) == 2 and arguments[0] == 'run'), 'usage: compare.py audit|prepare|analyse|run CASE')
    check(sys.platform == 'linux' and os.nice(0) == 19, 'run on a Linux workstation at nice 19')
    # Even cached/read-only command entry points fail closed on a missing tool.
    # This is only the wrapper's version query, never a transient diagnostic.
    version = tool_version()
    if arguments[0] == 'run':
        run_case(arguments[1])
    elif arguments[0] == 'prepare':
        prepare(version)
    else:
        globals()[arguments[0]]()


if __name__ == '__main__':
    execute(sys.argv[1:])
