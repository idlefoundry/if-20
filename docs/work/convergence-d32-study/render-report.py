#!/usr/bin/env python3
"""Render retained study measurements; never start a simulator."""
import json
import math
import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parent
CASES = ['plain', 'bright', 'lp-driven']
NAMES = ['Plain', 'Bright', 'Driven low-pass']
ENV = ['attack_10_to_90_seconds', 'decay_to_within_10_percent_of_sustain_seconds', 'release_90_to_10_seconds']


def read(path):
    def reject(value):
        raise ValueError(f'Nonfinite JSON: {value}')
    return json.loads(path.read_text(), parse_constant=reject)


def number(value, digits=6, scale=1):
    if value is None:
        return '—'
    assert math.isfinite(value)
    return f'{value * scale:.{digits}f}'


def table(headers, rows):
    return '| ' + ' | '.join(headers) + ' |\n| ' + ' | '.join(['---'] * len(headers)) + ' |\n' + '\n'.join('| ' + ' | '.join(map(str, row)) + ' |' for row in rows) + '\n'


def record(directory):
    info = read(directory / 'settings.json')
    evaluation = read(directory / 'evaluation.json') if (directory / 'evaluation.json').exists() else {}
    return info, evaluation


def comparison_rows(values, evaluations):
    rows = []
    for level, row in enumerate(values):
        if not evaluations[level]:
            continue
        for case, result in enumerate(row):
            if case >= len(evaluations[level]):
                continue
            if 'Ok' in result:
                c = result['Ok']
                errors = c['envelope_time_errors_percent']
                guard = evaluations[level][case].get('start_guard_passes', False)
                rows.append([f'L{level}', NAMES[case], *[number(v, 3) for v in c['vco_period_errors_ppm']],
                    number(c['output_period_error_ppm'], 3), *[number(v, 4) for v in errors],
                    number(max(c['harmonic_errors_db']), 5), number(c['residual_db'], 3),
                    'Yes' if c['meets_reference_targets'] and guard else 'No'])
            else:
                rows.append([f'L{level}', NAMES[case], *['—'] * 8, result['Err']])
    return rows


def main():
    study = read(ROOT / 'study.json')
    native = read(ROOT/'native-periods.json') if (ROOT/'native-periods.json').exists() else {}
    records = []
    evaluations = []
    costs = []
    starts = []
    absolute = []
    levels = []
    for level in range(8):
        data = []
        for case, name in zip(CASES, NAMES):
            directory = ROOT / f'L{level}-{case}'
            if not (directory / 'settings.json').exists():
                continue
            info, ev = record(directory)
            data.append((info, ev))
            stats = info.get('statistics', {})
            steps = info.get('time_steps', info.get('partial_time_steps', {}))
            minimum = steps.get('smallest_steps', [{}])[0].get('step_seconds')
            op = info.get('operating_point', {}).get('Ok', 'Incomplete')
            op = op.replace('transient operating-point fallback', 'transient fallback').replace(' stepping', '')
            if op == 'Incomplete':
                log = (directory/'ngspice.log').read_text()
                for marker, label in [('Note: Dynamic gmin stepping completed','dynamic gmin'),('Note: True gmin stepping completed','true gmin'),('Note: Source stepping completed','source stepping'),('Note: Transient op finished successfully','transient fallback')]:
                    if marker in log: op = label + ' (transient failed)'
            status = 'Completes' if ev else info['status']
            costs.append([f'L{level}', name, status, number(stats.get('Total analysis time (seconds)',info.get('child_cpu_seconds'))),
                number(stats.get('Accepted timepoints'), 0), number(stats.get('Rejected timepoints'), 0),
                number(info.get('rejected_step_fraction'), 3, 100), number(minimum, 3, 1e12), op])
            failure = read(directory/'failure-evidence.json') if (directory/'failure-evidence.json').exists() else {}
            startup = ev.get('startup', {}) if ev else {'Ok':failure['startup']} if failure.get('startup') else {}
            guard = ev.get('start_guard_passes', False)
            value = startup.get('Ok', {})
            oscillators = value.get('oscillators', {})
            envelopes = value.get('envelopes', {})
            starts.append([f'L{level}', name, number(ev.get('hold_capacitor_at_20_ms_volts', failure.get('hold_capacitor_at_20_ms_volts')), 12),
                number(oscillators.get('vco1_ramp', {}).get('condition_met_at_seconds'), 6, 1000),
                number(oscillators.get('vco2_ramp', {}).get('condition_met_at_seconds'), 6, 1000),
                number(envelopes.get('eg1', {}).get('condition_met_at_seconds'), 6, 1000),
                number(envelopes.get('eg2', {}).get('condition_met_at_seconds'), 6, 1000),
                'Pass' if guard else 'Pre-key pass in partial trace; run aborted' if failure.get('startup') else startup.get('Err', 'No complete trace')])
            m = ev.get('measures', {}).get('Ok')
            if m:
                absolute.append([f'L{level}', name, *[number(v, 9, 1000) for v in m['vco_periods_seconds']],
                    number(m['output_period_seconds'], 9, 1000), *[number(m['envelope'][v], 9, 1000) for v in ENV]])
            elif ev:
                partial = native.get('vco_periods_seconds', [])[native['levels'].index(level)][CASES.index(case)] if level in native.get('levels', []) else [None, None]
                absolute.append([f'L{level}', name, *[number(v, 9, 1000) for v in partial], *['—'] * 4])
        records.append(data)
        evaluations.append([ev for _, ev in data])
        opts = study['ladder'][level]
        levels.append([f'L{level}', f"{opts['reltol']:g}", f"{opts['trtol']:g}", number(opts['maximum_step_seconds'], 3, 1e6)])
    report = '# Three-case convergence study\n\n'
    report += '''This study uses the D32 2SK30A cards merged from main at b158e24.
The planned eight-rung walk begins at L2 and would rerun L0 and L1 with
these same cards after L7. It stops at L4 plain's simulator collapse. Previous-card runs remain historical.
A measure or start-guard miss disqualifies a rung and continues the ladder.
A simulator error or timestep collapse stops it. Each transient is bounded
to 1200 CPU s through the kit's shared slots and timing lock, at nice 19
and ionice class 3 on the Linux workstation. All comparisons use ngspice 47 on this
machine. Exact decks, logs, settings and native step summaries are retained;
native rawfiles and wrappers remain locally and are ignored.
Rejected-step fraction means rejected / (accepted + rejected).

The cases each request 0.3 s, holding the previous key until 20 ms,
releasing it from 20.000 to 20.010 ms, pressing the new key at 70.014 ms
and releasing it from 190.014 to 190.024 ms. Plain uses the note's default
panel and provisional trims. Bright sets both highest ranges, both sawtooth
waveforms and open filters. Driven low-pass sets VCO1 sawtooth at level
10 (fraction 1), VCO2 at 0, low-pass cutoff 5 (0.5), peak 10 (1) and the
high-pass open (cutoff 0). D29's thirteen connected sections, all parts,
trims and rails remain unchanged; all runs use the revised D32 cards. The low-pass self-oscillation
check is pending factory 7-4 calibration of VR8, after which it will be
added as a check of the choice. This study does not investigate that question.

## Methods and targets

Native rising midrange crossings give each VCO's mean period over
130.014 to 185.014 ms. Output is interpolated at 768 kHz, filtered at
44 kHz with the existing 513-tap Blackman kernel and sampled at 96 kHz.
The driven output's independent cycle detector uses two centred one-period
moving-mean subtractions to remove slow DC drift, then a zero-phase
Blackman low-pass at 1.4 times the approximate driving frequency. Its
rising zero crossings measure the period at SIGNAL OUT. That filter is
used only for cycle detection, not for harmonics or the aligned residual.

Output envelope times use centred one-period RMS with local mean removed.
The attack is the 10-to-90-percent rise, decay is the interval from peak
to within 10 percent of sustain, and release is the 90-to-10-percent fall.
An explicitly unresolved separate decay is not applicable when both runs
resolve none. Harmonics integrate twenty primary periods on an 8192-point
phase grid, as absolute amplitudes in dB re 1 V, without level normalisation.
For plain and bright the primary period is VCO1's; for driven low-pass it
is the measured output period. The residual aligns that period and one
constant phase offset over 130.014 to 185.014 ms, using a 64-tap fractional-delay
kernel. Each window's DC is removed; amplitude is retained, and the second
VCO is not separately warped. Targets are 10 ppm for periods, 0.1 percent
for envelope times, 0.1 dB for each harmonic and at most -70 dB for residual.
Preview uses at most -40 dB and must pass every start guard in all cases.

'''
    report += '## Ladder\n\n' + table(['Rung', 'reltol', 'trtol', 'Maximum step, us'], levels)
    report += '\n## Every run\n\n' + table(['Rung', 'Case', 'Transient', 'Analysis CPU s', 'Accepted', 'Rejected', 'Rejected fraction %', 'Smallest saved step, ps', 'Completed operating-point stage'], costs)
    report += '\n## Physical start\n\nTimes are absolute ms, measured after the previous release. Each VCO needs ten cycles within 0.1 percent of their mean and cycle to cycle; every envelope output needs its 10 ms released confirmation. All must be before the key.\n\n'
    report += table(['Rung', 'Case', 'C6 at 20 ms, V', 'VCO1 steady, ms', 'VCO2 steady, ms', 'EG1 released, ms', 'EG2 released, ms', 'Guard'], starts)
    report += '\n## Absolute measures\n\n' + table(['Rung', 'Case', 'VCO1 period, ms', 'VCO2 period, ms', 'Output period, ms', 'Attack, ms', 'Decay, ms', 'Release, ms'], absolute)
    if native:
        rows = [[f'L{level}', name, *[number(v, 3) for v in native['vco_period_errors_ppm'][i][j]]] for i, level in enumerate(native['levels']) for j, name in enumerate(NAMES)]
        report += '\nNative VCO periods remain available for both driven runs. The independent output period reports `unsteady or ambiguous output period`; dependent envelope times, harmonic levels and aligned residual are withheld. Both misses disqualify a rung and the walk continues.\n\n' + table(['Rung', 'Case', 'VCO1 ppm against L3', 'VCO2 ppm against L3'], rows)
    for case, name in enumerate(NAMES):
        rows = []
        for level, data in enumerate(records):
            if len(data) != 3:
                continue
            m = data[case][1].get('measures', {}).get('Ok')
            if m:
                rows.append([f'L{level}', *[number(v) for v in m['harmonics_db_volts']]])
        report += f'\n## {name}: ten harmonic levels, dB re 1 V\n\n' + (table(['Rung', *map(str, range(1, 11))], rows) if rows else 'Unavailable because the independent output period is unresolved.\n')
    comparison_headers = ['Rung', 'Case', 'VCO1 ppm', 'VCO2 ppm', 'Output ppm', 'Attack error %', 'Decay error %', 'Release error %', 'Largest harmonic error dB', 'Residual dB', 'All targets and guard']
    bounded = read(ROOT/'bounded-comparisons.json') if (ROOT/'bounded-comparisons.json').exists() else {}
    comparisons = study.get('comparisons_against_tightest',bounded.get('comparisons'))
    tightest = study.get('tightest_measured_level',bounded.get('reference_level'))
    if comparisons:
        report += '\n## Errors against the tightest completed measure set\n\nL3 is the tightest completed setting for plain and bright. Their self-comparisons pass by construction. No completed driven run has a resolved independent output period, so there is no common all-case measure set. Partial traces are excluded and no half-step proof exists.\n\n' + table(comparison_headers, comparison_rows(comparisons, evaluations))
        for case, name in enumerate(NAMES):
            rows = [[f'L{i}', *[number(v) for v in row[case]['Ok']['harmonic_errors_db']]] for i, row in enumerate(comparisons) if 'Ok' in row[case]]
            report += f'\n## {name}: ten harmonic errors, dB\n\n' + (table(['Rung', *map(str, range(1, 11))], rows) if rows else 'Unavailable because the independent output period is unresolved.\n')
    else:
        report += '\nNo tightest all-case comparison is available yet.\n'
    if (ROOT/'L4-plain/failure-evidence.json').exists():
        report += '''
## Simulator stop

L4 plain's exact diagnostic is:

```text
doAnalyses: TRAN:  Timestep too small; time = 0.00242679, timestep = 2.5e-18: trouble with j2sk30ao-instance j_vco1_q5
```

The last saved time is 2.426788080169 ms. The operating-point fallback
completes after the three accepted homotopy warnings; the subsequent
transient fails. A zero process exit and final batch marker do not pass
the log or coverage gates. The run reports 1.806880 analysis CPU s and
1.813 child CPU s, with 2099 accepted and 567 rejected points (21.268 percent).
Its minimum saved step is 0.232356669 ps and its final saved step is
1.616774111 ns; neither is the attempted 2.5e-18 s step in the diagnostic.
The trace ends before 20 ms, so C6's required hold check and the pre-key
settling guards are unavailable. [Native evidence](L4-plain/failure-evidence.json)
retains the finite partial trace's steps and final saved voltages.
The cause is not established. No further simulation, remedy, card, part,
trim or option change follows the collapse.

The remaining L4 cases, L5 through L7 and the planned revised-card L0/L1
runs are not started. No reference choice, proof, trapezoidal cross-check,
preview setting, speed-up or approved lab constant is produced.
The note's default solver options remain provisional.
'''
    report += '\n## Half-step proof\n\n'
    proof_costs = []
    for label, proof in study.get('proofs', {}).items():
        rows = []
        for case, result in enumerate(proof['comparisons']):
            c = result.get('Ok')
            rows.append([NAMES[case], *[number(v, 3) for v in c['vco_period_errors_ppm']], number(c['output_period_error_ppm'], 3),
                *[number(v, 4) for v in c['envelope_time_errors_percent']], number(max(c['harmonic_errors_db']), 6), number(c['residual_db'], 3),
                'Yes' if c['meets_reference_targets'] and proof['half_step_guards_pass'][case] else 'No'] if c else [NAMES[case], *['—']*8, result['Err']])
        report += f'{label} compared with the same options at half its maximum step.\n\n'
        report += table(comparison_headers[1:], rows) + '\n'
        opts = dict(study['ladder'][int(label[1:])]);opts['maximum_step_seconds'] /= 2
        reused = next((i for i, setting in enumerate(study['ladder']) if setting == opts), None)
        if reused is not None:
            report += f'The already completed L{reused} runs are the half-step runs; no duplicate transient was started.\n\n'
        else:
            for case, name in zip(CASES, NAMES):
                directory = ROOT/f'half-{label}-{case}'
                if (directory/'settings.json').exists():
                    info, ev = record(directory)
                    stats = info.get('statistics', {})
                    proof_costs.append([label, name, number(stats.get('Total analysis time (seconds)',info.get('child_cpu_seconds'))), number(stats.get('Accepted timepoints'), 0), number(stats.get('Rejected timepoints'), 0), number(info.get('rejected_step_fraction'), 3, 100), 'Pass' if ev.get('start_guard_passes') else 'Miss'])
    if proof_costs:
        report += table(['Half-step candidate', 'Case', 'Analysis CPU s', 'Accepted', 'Rejected', 'Rejected fraction %', 'Start guard'], proof_costs)
    if 'reference_options' in study:
        report += f"\nThe first proved setting is L{study['reference_level']}. Its options are `{study['reference_options']}`.\n"
    else:
        report += '\nNo reference setting is proved yet.\n'
    report += '\n## Preview\n\n'
    if 'preview_options' in study:
        report += f"The first all-case preview setting is L{study['preview_level']}: `{study['preview_options']}`. It passes the start guards and at most -40 dB residual. Aggregate speed-up against the proved reference is {study['preview_speedup_total']:.6f} times.\n\n"
        report += table(['Case', 'CPU speed-up'], [[name, number(v)] for name, v in zip(NAMES, study['preview_speedup_by_case'])])
    else:
        report += 'No preview setting is selected yet.\n'
    report += '\n## Trapezoidal cross-check\n\n'
    trap_rows = []
    trap_costs = []
    for case, name in zip(CASES, NAMES):
        directory = ROOT / f'trap-{case}'
        if (directory / 'settings.json').exists():
            info, ev = record(directory);stats = info.get('statistics', {})
            trap_costs.append([name, number(stats.get('Total analysis time (seconds)',info.get('child_cpu_seconds'))), number(stats.get('Accepted timepoints'), 0), number(stats.get('Rejected timepoints'), 0), number(info.get('rejected_step_fraction'), 3, 100), 'Pass' if ev.get('start_guard_passes') else 'Miss'])
        result = study.get('trapezoidal_cross_check', {}).get(case, {}).get('comparison', {})
        if 'Ok' in result:
            c = result['Ok'];trap_rows.append([name, *[number(v, 3) for v in c['vco_period_errors_ppm']], number(c['output_period_error_ppm'], 3),
                *[number(v, 4) for v in c['envelope_time_errors_percent']], number(max(c['harmonic_errors_db']), 6), number(c['residual_db'], 3), 'Yes' if c['meets_reference_targets'] else 'No'])
    if trap_costs:
        report += table(['Case', 'Analysis CPU s', 'Accepted', 'Rejected', 'Rejected fraction %', 'Start guard'], trap_costs) + '\n'
    if trap_rows:
        report += table(comparison_headers[1:], trap_rows)
    report += f"\nThe recorded study status is **{study['status']}**. {study.get('error', '')}\n"
    report += '\n[Required debug checks](checks.md) retain commands, results and output. The [passing D31 note](../convergence-d31-note/README.md) retains the prerequisite full note, pitch, settling and cost.\n'
    report += '\nThe note renderer carries the recorded solver options and maximum step through simulation, export and retained-note reanalysis.\n'
    checks = (ROOT/'workspace-tests.log').read_text() if (ROOT/'workspace-tests.log').exists() else ''
    results = re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored',checks)
    if results and all(int(failed)==0 and int(ignored)==0 for _,failed,ignored in results) and 'Doc-tests ms20_lab' in checks:
        report += f"\nAll {sum(int(passed) for passed,_,_ in results)} required debug workspace tests pass. The check record retains formatting and Clippy results.\n"
    (ROOT / 'README.md').write_text(report)
    print(f'Rendered {len(costs)} ladder runs, {len(proof_costs)} new half-step runs and {len(trap_costs)} trapezoidal runs.')


if __name__ == '__main__':
    main()
