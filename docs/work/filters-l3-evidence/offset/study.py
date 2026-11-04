"""Run D54's bounded cure and its conditional, unchanged solver ladder."""
import json
from pathlib import Path
import subprocess
import sys
import time
import run as driver

ROOT = Path(__file__).resolve().parent
REPO = ROOT.parents[3]
EXAMPLE = Path('/home/idlewile/.cache/ms20-target-filters-l3/debug/examples/filters_l3')
STUDY = Path('/home/idlewile/Code/ms20-circuit-w-block-chain/docs/work/block-chain-uniform-study')
BASELINE = Path('/home/idlewile/.t3/worktrees/ms20-circuit/t3-c90ede71/docs/work/korg35-devices-evidence/cache/3c14e3430c6a63475b3bc866fe11e7cd37600b3192f559fe27dd7159362ec7e7/circuit.cir')


def read(name):
    return json.loads((ROOT / name).read_text())


class NumericalFailure(RuntimeError):
    pass


def command(args, log, check=True):
    args = [str(arg) for arg in args]
    with (ROOT / 'commands.jsonl').open('a') as journal:
        journal.write(json.dumps({'utc': time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime()), 'argv': args}) + '\n')
    with (ROOT / log).open('a') as output:
        result = subprocess.run(args, cwd=REPO, stdout=output, stderr=subprocess.STDOUT, check=False)
    if result.returncode and check:
        raise RuntimeError(f'command failed with {result.returncode}: {args}; see {log}')
    return result.returncode


def case(label, rung, control=100000, audio=1000000):
    if driver.state()['consecutive_unexplained_failures'] >= 3:
        raise RuntimeError('three-experiment stop is active')
    result_path = ROOT / f'{label}.json'
    fixture_path = ROOT / f'{label}-fixture.json'
    if not fixture_path.exists():
        command([EXAMPLE, 'prepare-offset', BASELINE, STUDY, ROOT, label, rung, control, audio], f'{label}-preparation.log')
    fixture = read(f'{label}-fixture.json')
    if fixture['rung'] != rung or fixture['control_hz'] != control or fixture['audio_hz'] != audio:
        raise ValueError('existing prepared fixture differs from the prescribed case')
    if not result_path.exists():
        print(f'Running {label}: {rung}, control {control} Hz, audio {audio} Hz, offset 0.25 us', flush=True)
        code = command([sys.executable, ROOT / 'run.py', label], f'{label}-runner.log', check=False)
        if code and not result_path.exists():
            raise RuntimeError(f'{label} failed before producing a run record')
    status = read(f'{label}.json')['status']
    if status == 'collapsed':
        raise NumericalFailure(f'{label} collapsed; its numerical identity is not repeated')
    if status != 'completed':
        raise RuntimeError(f'{label} has invalid or unfinished evidence; it is not repeated')
    command([EXAMPLE, 'validate', ROOT, label], f'{label}-validation.log')
    return label


def compare(first, second, ledger=True):
    if driver.state()["consecutive_unexplained_failures"] >= 3:
        raise RuntimeError("three-experiment stop is active")
    command([EXAMPLE, 'compare', ROOT, first, second], 'comparisons.log')
    result = read(f'{first}-against-{second}.json')
    print(f'Comparison {first} against {second}: passes {result["passes"]}', flush=True)
    if ledger:
        driver.event('comparison:' + first + '-against-' + second, result['passes'])
    return result


def continuation(summary):
    if read('cure-L3q.json')['status'] != 'completed':
        raise RuntimeError('A must complete before B')
    try:
        baseline = case('L3e', 'L3e')
    except NumericalFailure as error:
        baseline = None
        summary['baseline_error'] = str(error)
        driver.meter.save(ROOT / 'study.json', summary)
    for label, control, audio in [('preliminary-control-200k', 200000, 1000000), ('preliminary-audio-2MHz', 100000, 2000000)]:
        if baseline is None:
            break
        fine = case(label, 'L3e', control, audio)
        result = compare(baseline, fine)
        summary.setdefault('preliminary_grids', {})[label] = result
        driver.meter.save(ROOT / 'study.json', summary)
        if not result['passes']:
            raise RuntimeError('preliminary grid misses D40/D47; no setting is promoted; assess the prescribed octave refinement before continuing')
    labels = {'L3q': 'cure-L3q', 'L3e': 'L3e'}
    summary['rungs'] = {}
    for rung in ['L1', 'L3', 'L3h', 'L3q', 'L5', 'L6']:
        if driver.state()['consecutive_unexplained_failures'] >= 3:
            raise RuntimeError('three-experiment stop is active, including cached rungs')
        try:
            label = labels.get(rung) or case(rung, rung)
        except NumericalFailure as error:
            summary['rungs'][rung] = {'passes': False, 'error': str(error)}
            driver.meter.save(ROOT / 'study.json', summary)
            continue
        labels[rung] = label
        # As in solver_ladder, the four independent candidates enter the stop
        # ledger; the tighter L5 and L6 runs remain documented cross-checks.
        summary['rungs'][rung] = compare(label, baseline, rung in ['L1', 'L3', 'L3h', 'L3q']) if baseline else {'passes': False, 'comparison_available': False, 'reason': 'L3e did not complete'}
        driver.meter.save(ROOT / 'study.json', summary)
    for rung in ['L1', 'L3', 'L3h', 'L3q']:
        if not summary['rungs'][rung]['passes']:
            continue
        half_rung = {'L3': 'L3h', 'L3h': 'L3q', 'L3q': 'L3e'}.get(rung)
        try:
            if half_rung and half_rung not in labels:
                continue
            half = labels[half_rung] if half_rung else case('half-L1', 'L1-half')
        except NumericalFailure as error:
            summary.setdefault('half_step_proofs', {})[rung] = {'passes': False, 'error': str(error)}
            driver.meter.save(ROOT / 'study.json', summary)
            continue
        proof = compare(labels[rung], half)
        summary.setdefault('half_step_proofs', {})[rung] = proof
        driver.meter.save(ROOT / 'study.json', summary)
        if not proof['passes']:
            continue
        summary['chosen_rung'] = rung
        summary['chosen_solver'] = read(f'{labels[rung]}-fixture.json')['solver']
        for label, control, audio in [('chosen-control-200k', 200000, 1000000), ('chosen-audio-2MHz', 100000, 2000000)]:
            fine = case(label, rung, control, audio)
            result = compare(labels[rung], fine)
            summary.setdefault('chosen_grid_proofs', {})[label] = result
            driver.meter.save(ROOT / 'study.json', summary)
            if not result['passes']:
                raise RuntimeError('chosen grid misses D40/D47; no setting is promoted; assess the prescribed octave refinement before continuing')
        summary['status'] = 'complete'
        summary['scope'] = 'Filters only, for the 0.3 s single-VCO fixture. No full note, output stage, VCA cuts or full-chain reference is qualified.'
        return
    raise RuntimeError('no independent candidate and half step pass every target')


def main(phase):
    path = ROOT / 'study.json'
    summary = read('study.json') if path.exists() else {
        'machine': 'omarchy', 'decision': 'D54 with the lead\'s common 0.25 us offset',
        'status': 'running', 'control_offset_seconds': 0.25e-6,
        'source_commit': subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=REPO, text=True).strip(),
        'targets': {'period_ppm': 58., 'harmonic_db': 0.1, 'vco_residual_db': -55.}}
    summary['phase'] = phase
    summary.setdefault('phase_source_commits', {})[phase] = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=REPO, text=True).strip()
    try:
        if phase == 'A':
            case('cure-L3q', 'L3q')
            summary['A'] = 'complete'
            summary['status'] = 'A-complete'
        elif phase == 'B':
            continuation(summary)
        else:
            raise ValueError('only A or B')
    except Exception as error:
        summary['status'] = 'stopped'
        summary['error'] = str(error)
        driver.meter.save(path, summary)
        raise
    driver.meter.save(path, summary)


if __name__ == '__main__':
    if len(sys.argv) != 2:
        raise SystemExit('usage: study.py A|B')
    main(sys.argv[1])
