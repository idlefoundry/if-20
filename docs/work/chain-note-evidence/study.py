"""The chain-note brief's fixed studies. Never retry a recorded failure."""
import hashlib
import json
import math
import os
from pathlib import Path
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parent
REPO = ROOT.parents[2]
EXAMPLE = Path.home() / '.cache/ms20-target-chain-note/debug/examples/chain_note'
OLD = Path('/home/idlewile/.t3/worktrees/ms20-circuit/t3-ea8c8df4/docs/work/filters-l3-evidence/offset')
STUDY = Path('/home/idlewile/Code/ms20-circuit-w-block-chain/docs/work/block-chain-uniform-study')


def read(path):
    return json.loads(path.read_text())


def save(path, value):
    path.write_text(json.dumps(value, indent=2, allow_nan=False) + '\n')


def command(args, log):
    args = [str(a) for a in args]
    with (ROOT / 'commands.jsonl').open('a') as journal:
        journal.write(json.dumps({'utc': time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime()), 'argv': args}) + '\n')
    with (ROOT / log).open('a') as output:
        subprocess.run(args, cwd=REPO, stdout=output, stderr=subprocess.STDOUT, check=True)


def case(label, group, setup, solver, sources, duration=0.3, control=100000, audio=1000000, **extra):
    ledger = ROOT / 'experiments.json'
    if ledger.exists() and read(ledger).get('stop'):
        raise RuntimeError('the study has a recorded stop; no further cases')
    spec = dict(group=group, setup=setup, solver=solver, duration_seconds=duration,
                control_hz=control, audio_hz=audio, sources=sources, **extra)
    spec_path = ROOT / f'{label}-spec.json'
    if spec_path.exists() and read(spec_path) != spec:
        raise ValueError('prepared specification changed')
    save(spec_path, spec)
    if not (ROOT / f'{label}-fixture.json').exists():
        command([EXAMPLE, 'prepare', ROOT, label, spec_path], 'preparation.log')
    path = ROOT / f'{label}.json'
    if not path.exists():
        print(f'Running {label}', flush=True)
        command([sys.executable, REPO / 'scripts/run-chain-note.py', ROOT, label], f'{label}-runner.log')
    if read(path)['status'] != 'completed':
        raise RuntimeError(f'{label}: recorded collapse; no dependent runs')
    command([EXAMPLE, 'validate', ROOT, label], 'validation.log')
    return {'kind': 'artifact', 'root': str(ROOT), 'label': label}


def comparison(group, first, second, other=ROOT, ledger=True):
    command([EXAMPLE, 'compare', group.lower(), ROOT, first, other, second], 'comparisons.log')
    result = read(ROOT / f'{first}-against-{second}-{group.lower()}.json')
    print(f'{first}-against-{second}-{group}: {result["passes"]}', flush=True)
    if not ledger:
        return result
    path = ROOT / 'experiments.json'
    state = read(path) if path.exists() else {'consecutive_unexplained_failures': 0, 'events': []}
    name = f'{first}-against-{second}-{group}'
    if not any(e['experiment'] == name for e in state['events']):
        state['events'].append({'experiment': name, 'passes': result['passes']})
        state['consecutive_unexplained_failures'] = 0 if result['passes'] else state['consecutive_unexplained_failures'] + 1
        save(path, state)
    if state['consecutive_unexplained_failures'] >= 3:
        raise RuntimeError('three unexplained failures; stop')
    return result


def half_step(solver, largest_accepted_step, audio_hz=1000000):
    """Refine below both the knot spacing and the existing accepted steps."""
    if any(not math.isfinite(v) or v <= 0 for v in
           [solver['maximum_step_seconds'], largest_accepted_step, audio_hz]):
        raise ValueError('nonfinite or nonpositive proof input')
    if not 0 < largest_accepted_step <= solver['maximum_step_seconds'] * (1 + 1e-8):
        raise ValueError('invalid native maximum step')
    half = solver.copy()
    half['maximum_step_seconds'] = min(solver['maximum_step_seconds'] / 2, 0.5 / audio_hz)
    while half['maximum_step_seconds'] >= largest_accepted_step:
        half['maximum_step_seconds'] /= 2
    if half['maximum_step_seconds'] <= 0:
        raise ValueError('unrepresentable proof step')
    return half


def whole_acceptance(comparisons):
    """Score the brief's nodes; retain the mixer spectrum as a diagnostic."""
    periods = comparisons['Oscillators']['outputs']['oscillators']['comparison']['period_errors_ppm']
    return {'native_generator_times': comparisons['Control']['passes'] is True,
            'both_vco_periods': len(periods) == 2 and all(
                isinstance(v, (float, int)) and not isinstance(v, bool)
                and math.isfinite(v) and 0 <= v <= 58 for v in periods),
            'main_output_spectrum': comparisons['Output']['passes'] is True}


def output():
    setup = read(OLD / 'L1-fixture.json')['setup']
    sources = [{'kind': 'recorded', 'root': str(STUDY), 'label': 'fixed-control-input'},
               {'kind': 'artifact', 'root': str(OLD), 'label': 'L1'}]
    summary = {'machine': 'omarchy', 'source_commit': os.environ['CHAIN_NOTE_COMMIT'], 'rungs': {}, 'status': 'running'}
    baseline = case('output-L3e', 'Output', setup, SOLVERS['L3e'], sources)
    for name, control, audio in [('preliminary-control', 200000, 1000000), ('preliminary-audio', 100000, 2000000)]:
        case(f'output-{name}', 'Output', setup, SOLVERS['L3e'], sources, control=control, audio=audio)
        result = comparison('Output', 'output-L3e', f'output-{name}')
        summary[name] = result
        save(ROOT / 'output-study.json', summary)
        if not result['passes']:
            raise RuntimeError('receiving grid misses; stop for the prescribed refinement assessment')
    for rung in ['L1', 'L3', 'L3h', 'L3q', 'L5', 'L6']:
        case(f'output-{rung}', 'Output', setup, SOLVERS[rung], sources)
        summary['rungs'][rung] = comparison('Output', f'output-{rung}', baseline['label'])
        save(ROOT / 'output-study.json', summary)
    chosen = next(r for r in ['L1', 'L3', 'L3h', 'L3q'] if summary['rungs'][r]['passes'])
    largest = read(ROOT / f'output-{chosen}-validation.json')['time_steps']['maximum_seconds']
    half = half_step(SOLVERS[chosen], largest)
    summary['half_step_selection'] = {'largest_candidate_accepted_step_seconds': largest,
                                    'solver': half,
                                    'reason': 'The proof cap is below the audio knots and below the existing maximum accepted step, so it constrains the integrator.'}
    save(ROOT / 'output-study.json', summary)
    case('output-half', 'Output', setup, half, sources)
    summary['half_step'] = comparison('Output', f'output-{chosen}', 'output-half')
    if not summary['half_step']['passes']:
        raise RuntimeError('half step misses; no qualification')
    for name, control, audio in [('chosen-control', 200000, 1000000), ('chosen-audio', 100000, 2000000)]:
        case(f'output-{name}', 'Output', setup, SOLVERS[chosen], sources, control=control, audio=audio)
        summary[name] = comparison('Output', f'output-{chosen}', f'output-{name}')
        save(ROOT / 'output-study.json', summary)
        if not summary[name]['passes']:
            raise RuntimeError('chosen grid misses; no qualification')
    summary.update(status='complete', chosen_rung=chosen, chosen_solver=SOLVERS[chosen])
    save(ROOT / 'output-study.json', summary)


def local_cuts():
    setup = read(OLD / 'L1-fixture.json')['setup']
    sources = [{'kind': 'recorded', 'root': str(STUDY), 'label': name} for name in ['fixed-control-input', 'fixed-oscillator-input']]
    sources.append({'kind': 'artifact', 'root': str(OLD), 'label': 'L1'})
    case('local-vca-signal', 'Filters', setup, SOLVERS['L1'], sources, input_stage='VcaSignal')
    if not comparison('Filters', 'local-vca-signal', 'L1', OLD)['passes']:
        raise RuntimeError('VCA signal cut costs too much; stop')
    case('local-vca-control-model', 'Control', setup, SOLVERS['L1'], [])
    case('local-vca-control-actual', 'Control', setup, SOLVERS['L1'], sources, input_stage='VcaControl')
    # Compare only the affected generator with its own native timing helper.
    command([EXAMPLE, 'envelope-cut', ROOT, 'local-vca-control-model', 'local-vca-control-actual'], 'comparisons.log')
    if not read(ROOT / 'local-vca-control-comparison.json')['passes']:
        raise RuntimeError('VCA envelope cut costs too much; stop')


def note_chain(prefix, single=False, l1=False):
    setup = read(ROOT / ('single-vco-setup.json' if single else 'plain-setup.json'))
    duration = round(setup['key_on_seconds'] + 0.5 + 1., 12)
    sources = []
    for group, rung in [('Control', 'L1'), ('Oscillators', 'L1' if l1 else 'L3'), ('Filters', 'L1'), ('Output', read(ROOT / 'output-study.json')['chosen_rung'])]:
        source = case(f'{prefix}-{group.lower()}', group, setup, SOLVERS['L1' if l1 else rung], sources, duration, start_guard_required=not l1)
        sources.append(source)
    return setup, duration


if __name__ == '__main__':
    command([EXAMPLE, 'settings', ROOT], 'settings.log')
    SOLVERS = {r['label']: r['options'] for r in read(ROOT / 'solvers.json')}
    phase = sys.argv[1]
    if phase == 'filter-half':
        command([EXAMPLE, 'validate', ROOT, 'filter-half-0.5us'], 'validation.log')
        if not comparison('Filters', 'filter-half-0.5us', 'L1', OLD)['passes']:
            raise RuntimeError('filter half step misses; stop')
    elif phase == 'output':
        output()
    elif phase == 'local-cuts':
        local_cuts()
    elif phase == 'note':
        note_chain('note')
    elif phase == 'whole-comparison':
        setup, duration = note_chain('l1', single=True, l1=True)
        case('whole-L1', 'Output', setup, SOLVERS['L1'], [], duration,
             whole_voice=True, start_guard_required=False)
        command([EXAMPLE, 'pitch-cut', ROOT, 'l1-control', 'whole-L1'], 'comparisons.log')
        comparisons = {group: comparison(group, f'l1-{group.lower()}', 'whole-L1', ledger=False)
                       for group in ['Control', 'Oscillators', 'Output']}
        required = whole_acceptance(comparisons)
        summary = {'machine': 'omarchy', 'comparisons': comparisons, 'required_passes': required,
                   'protocol': read(ROOT / 'measurement-protocol.json'),
                   'native_pitch_projection': read(ROOT / 'whole-L1-pitch-cuts.json'),
                   'passes': all(required.values()),
                   'classification': 'The same single-VCO default note, with both VCO periods and native generator times measured separately from the output harmonics and aligned residual.'}
        save(ROOT / 'whole-comparison.json', summary)
        if (ROOT / 'note.json').exists():
            metadata = read(ROOT / 'note.json')
            metadata['whole_voice_comparison'] = summary
            save(ROOT / 'note.json', metadata)
        state = read(ROOT / 'experiments.json')
        if not any(e['experiment'] == 'whole-L1-against-chain' for e in state['events']):
            state['events'].append({'experiment': 'whole-L1-against-chain', 'passes': summary['passes']})
            state['consecutive_unexplained_failures'] = 0 if summary['passes'] else state['consecutive_unexplained_failures'] + 1
            save(ROOT / 'experiments.json', state)
        if not summary['passes']:
            raise RuntimeError('the all-L1 cuts exceed the briefed targets; retain every required measure and stop')
    else:
        raise ValueError('unknown briefed phase')
