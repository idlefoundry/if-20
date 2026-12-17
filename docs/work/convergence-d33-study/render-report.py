#!/usr/bin/env python3
"""Render recorded D33 results. Never start a simulation."""
import json
import math
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parent
CASES = ['plain', 'bright', 'lp-driven']
NAMES = ['Plain', 'Bright', 'Driven low-pass']
ENV = ['attack_10_to_90_seconds', 'decay_to_within_10_percent_of_sustain_seconds', 'release_90_to_10_seconds']


def read(p):
    def reject(x):
        raise ValueError('Nonfinite JSON: ' + x)
    return json.loads(p.read_text(), parse_constant=reject)


def n(x, digits=6, scale=1):
    if x is None:
        return '—'
    assert math.isfinite(x)
    return f'{x * scale:.{digits}f}'


def table(headers, rows):
    return '| ' + ' | '.join(headers) + ' |\n| ' + ' | '.join(['---'] * len(headers)) + ' |\n' + '\n'.join('| ' + ' | '.join(map(str, r)) + ' |' for r in rows) + '\n'


def details(label, case):
    d = ROOT / f'{label}-{case}'
    if not (d / 'settings.json').exists():
        return {}, {}, {}
    return read(d / 'settings.json'), read(d / 'evaluation.json') if (d / 'evaluation.json').exists() else {}, read(d / 'collapse.json') if (d / 'collapse.json').exists() else {}


def main():
    study = read(ROOT / 'study.json')
    rungs = study['rungs']
    costs, starts, absolute, failures = [], [], [], []
    records = {}
    reused = 0
    for rung in rungs:
        label = rung['label']
        for j, case in enumerate(CASES):
            info, ev, collapse = details(label, case)
            records[label, case] = info, ev, collapse
            if not info:
                continue
            reused += bool(info.get('retained_source_directory'))
            stats = info.get('statistics', {})
            steps = info.get('time_steps', info.get('partial_time_steps', collapse.get('time_steps', {})))
            minimum = (steps.get('smallest_steps') or [{}])[0].get('step_seconds')
            op = collapse.get('operating_point_stage', info.get('operating_point', {}).get('Ok'))
            if not op:
                log_path = ROOT/f'{label}-{case}'/'ngspice.log'
                if log_path.exists():
                    log = log_path.read_text()
                elif info['status']=='running':
                    log = ''
                else:
                    raise FileNotFoundError(log_path)
                op = next((name for marker, name in [('Note: Transient op finished successfully', 'transient operating-point fallback'), ('Note: Source stepping completed', 'source stepping'), ('Note: True gmin stepping completed', 'true gmin stepping'), ('Note: Dynamic gmin stepping completed', 'dynamic gmin stepping')] if marker in log), 'Incomplete')
            status = 'Collapse' if collapse else 'Complete' if ev else info['status']
            fraction = info.get('rejected_step_fraction', collapse.get('rejected_step_fraction'))
            costs.append([label, NAMES[j], status, n(stats.get('Total analysis time (seconds)', info.get('child_cpu_seconds'))), n(stats.get('Accepted timepoints'), 0), n(stats.get('Rejected timepoints'), 0), n(fraction, 3, 100), n(minimum, 6, 1e12), op])
            startup = ev.get('startup', collapse.get('startup', {}))
            guard = ev.get('start_guard_passes', False)
            value = startup.get('Ok', {})
            osc = value.get('oscillators', {})
            eg = value.get('envelopes', {})
            hold = ev.get('hold_capacitor_at_20_ms_volts', collapse.get('hold_voltage_at_20_ms', {}).get('Ok'))
            starts.append([label, NAMES[j], n(hold, 12), n(osc.get('vco1_ramp', {}).get('condition_met_at_seconds'), 6, 1000), n(osc.get('vco2_ramp', {}).get('condition_met_at_seconds'), 6, 1000), n(eg.get('eg1', {}).get('condition_met_at_seconds'), 6, 1000), n(eg.get('eg2', {}).get('condition_met_at_seconds'), 6, 1000), 'Pass' if guard else 'Collapsed; not eligible' if collapse else startup.get('Err', 'Unavailable')])
            m = ev.get('measures', {}).get('Ok')
            if m:
                check = m.get('output_period_check') or {}
                absolute.append([label, NAMES[j], *[n(p, 9, 1000) for p in m['vco_periods_seconds']], n(m['output_period_seconds'], 9, 1000), n(check.get('frequency_hz')), n(check.get('frequency_over_vco1')), *[n(m['envelope'][k], 9, 1000) for k in ENV]])
            if collapse:
                failures.append([label, NAMES[j], 'Initial timepoint' if collapse.get('initial_timepoint') else n(collapse['time_seconds'], 9, 1000), collapse['element'], n(steps.get('reached_seconds'), 9, 1000), n(collapse['attempted_step_seconds'], 21)])
    report = '''# D33 convergence study

All runs use the unchanged D32 cards and the same thirteen connected sections,
ideal rails, default trims and three panels. Each requests 300 ms under a
1200 CPU s limit on the Linux workstation, with ngspice 47, nice 19 and ionice class 3.
The kit's four shared simulator slots and timing lock apply. The three cases
of a rung may run together; all finish before the next rung begins.
Exact decks, logs, settings and step summaries are retained. Native rawfiles
remain local and ignored. Reused runs retain their original cost and metadata.
Rejected fraction means rejected / (accepted + rejected); missing final
accounting after a CPU limit is unavailable, never inferred as zero.

A collapse is a rung result under D33. Its exact log, element, time, attempted
and saved steps, cost and counters are recorded and excluded from selection.
The strict note gate still rejects it. For a collapse after a completed operating point, the study classifier
removes exactly one collapse line and its abort before validating other lines.
The initial-timepoint form records the exact failed homotopy, zero data rows,
abort and resulting unavailable-vector/write diagnostics as a failed rung.
It requires zero accepted points, iterations and transient timepoints, positive
integer rejected points and no rawfile. Its rejected fraction is 100 percent,
with no saved or attempted step claimed. Every additional diagnostic or NaN
is rejected. The note gate accepts neither form.
No circuit remedy, altered start, part, card or trim is tried.

The previous key is held from 0 to 20 ms and released over 10 us. The new key
presses at 70.014 ms and releases from 190.014 to 190.024 ms. Every eligible
run must have finite full coverage, a measured hold voltage at 20 ms, both
VCOs steady and both envelopes confirmed released before the new key.
Plain keeps the default panel. Bright uses both highest ranges, sawtooth and
open filters. Driven low-pass uses VCO1 sawtooth at level 10, VCO2 at 0,
low-pass cutoff 5 and peak 10, and the high-pass open.
Self-oscillation remains **pending factory 7-4 calibration of VR8**. This
study does not investigate that circuit question.

## Measurements

VCO periods use native rising midrange crossings over 130.014 to 185.014 ms.
Audio uses the common 768 kHz interpolation, 513-tap Blackman low-pass at
44 kHz and 96 kHz samples. The driven output period is the strongest spectral
line from 40 to 5000 Hz over that steady window, with a Blackman window and
continuous peak interpolation. Two centred one-driving-period mean
subtractions remove slow DC drift only in the detector. Its frequency ratio
to VCO1 is reported independently; the drive never substitutes for the output
period. The retained driven traces' strongest line is near 806 Hz, about
1.46 times VCO1, explaining why the old VCO-constrained cycle detector failed.
The synthetic resonant-line test measures a known 805.271 Hz output with a
551.731 Hz drive, harmonics and DC drift, within 5 ppm.

Output envelope attack is the 10-to-90-percent rise, decay the interval from
peak to within 10 percent of sustain, and release the 90-to-10-percent fall,
using centred one-primary-period RMS with local mean removed. A separate decay
resolved by neither run is not applicable; mismatched resolution fails.
Twenty primary periods and an 8192-point phase grid give the ten absolute
harmonic levels in dB re 1 V without level normalization. The primary is VCO1
for plain and bright and the output's spectral period for driven low-pass.
Residual alignment uses that primary period and one constant phase offset
over 130.014 to 185.014 ms. Window DC is removed, amplitude retained, and the
other oscillator is not separately warped.

Targets are 10 ppm for each VCO period and the driven output period,
0.1 percent for envelope times, 0.1 dB for each harmonic and at most -70 dB
for residual. Preview requires at most -40 dB plus every start guard.
L3q is the comparison baseline. L0 through L3h are independent candidates;
L3q's self-comparison cannot select a reference. L4 through L7 are information.
The chosen candidate must pass the same targets at half its maximum step.
L3h is L3's half step; L3q is L3h's half step.

'''
    report += f"The record contains {len(costs)} attempted runs, including {reused} reused runs and {len(costs)-reused} new runs.\n\n"
    report += '## Rungs\n\n' + table(['Rung', 'reltol', 'trtol', 'Maximum step, us', 'Role'], [[r['label'], f"{r['options']['reltol']:g}", f"{r['options']['trtol']:g}", n(r['options']['maximum_step_seconds'], 3, 1e6), 'Baseline' if r['label']=='L3q' else 'Information' if r['label'] in study['informational_labels'] else 'Candidate'] for r in rungs])
    report += '\n## Every run\n\n' + table(['Rung', 'Case', 'Outcome', 'Analysis CPU s', 'Accepted', 'Rejected', 'Rejected fraction %', 'Minimum saved step, ps', 'Completed operating-point stage'], costs)
    report += '\n## Start guards\n\nTimes are absolute ms; envelopes include their 10 ms confirmation.\n\n' + table(['Rung', 'Case', 'C6 at 20 ms, V', 'VCO1 steady, ms', 'VCO2 steady, ms', 'EG1 released, ms', 'EG2 released, ms', 'Guard'], starts)
    report += '\n## Absolute measures\n\n' + table(['Rung', 'Case', 'VCO1 period, ms', 'VCO2 period, ms', 'Output period, ms', 'Output Hz', 'Output Hz / VCO1 Hz', 'Attack, ms', 'Decay, ms', 'Release, ms'], absolute)
    headers = ['Rung', 'Case', 'VCO1 ppm', 'VCO2 ppm', 'Output ppm', 'Attack %', 'Decay %', 'Release %', 'Largest harmonic error dB', 'Residual dB', 'Targets and guard']
    rows, gaps = [], []
    comparisons = study.get('comparisons_against_l3q', [])
    for rung, results in zip(rungs, comparisons):
        label = rung['label']
        for j, result in enumerate(results):
            c = result.get('Ok')
            if not c:
                rows.append([label, NAMES[j], *['—']*8, result['Err']])
                gaps.append([label, NAMES[j], *['—']*8, 'Unavailable; excluded'])
                continue
            guard = records[label, CASES[j]][1].get('start_guard_passes', False)
            rows.append([label, NAMES[j], *[n(v, 3) for v in c['vco_period_errors_ppm']], n(c['output_period_error_ppm'], 3), *[n(v, 4) for v in c['envelope_time_errors_percent']], n(max(c['harmonic_errors_db']), 6), n(c['residual_db'], 3), 'Self; baseline only' if label=='L3q' else 'Pass' if c['meets_reference_targets'] and guard else 'Miss'])
            gaps.append([label, NAMES[j], *[n(v-10, 3) for v in c['vco_period_errors_ppm']], n(c['output_period_error_ppm']-10 if c['output_period_error_ppm'] is not None else None, 3), *[n(v-0.1 if v is not None else None, 4) for v in c['envelope_time_errors_percent']], n(max(c['harmonic_errors_db'])-0.1, 6), n(c['residual_db']+70, 3), 'Same' if c['matching_resolved_envelope_times'] else 'Different'])
    report += '\n## Every measure against L3q\n\n' + (table(headers, rows) if rows else 'Comparison baseline still running.\n')
    report += '\n## Gaps against the targets\n\nPositive values exceed the target; negative values are margin within it. Period gaps are ppm, envelope gaps are percentage points, harmonic and residual gaps are dB. Unavailable measures never pass.\n\n' + (table(['Rung', 'Case', 'VCO1 gap', 'VCO2 gap', 'Output gap', 'Attack gap', 'Decay gap', 'Release gap', 'Largest harmonic gap', 'Residual gap', 'Envelope resolution'], gaps) if gaps else 'Pending baseline.\n')
    for j, name in enumerate(NAMES):
        levels, errors = [], []
        for i, rung in enumerate(rungs):
            label = rung['label'];m = records[label, CASES[j]][1].get('measures', {}).get('Ok')
            if m: levels.append([label, *[n(v) for v in m['harmonics_db_volts']]])
            if i<len(comparisons) and 'Ok' in comparisons[i][j]: errors.append([label, *[n(v) for v in comparisons[i][j]['Ok']['harmonic_errors_db']]])
        report += f'\n## {name}: all ten harmonic levels, dB re 1 V\n\n' + table(['Rung', *map(str, range(1, 11))], levels)
        report += f'\n## {name}: all ten harmonic errors against L3q, dB\n\n' + (table(['Rung', *map(str, range(1, 11))], errors) if errors else 'Pending baseline.\n')
    report += '\n## Collapses\n\n' + (table(['Rung', 'Case', 'Log time, ms', 'Element', 'Last saved time, ms', 'Attempted step, s'], failures) if failures else 'None recorded.\n')
    report += '\n## Choice and half-step proof\n\n'
    for label, proof in study['proofs'].items():
        proof_rows = []
        for j, result in enumerate(proof['comparisons']):
            c = result.get('Ok')
            proof_rows.append([label, NAMES[j], *[n(v, 3) for v in c['vco_period_errors_ppm']], n(c['output_period_error_ppm'], 3), *[n(v, 4) for v in c['envelope_time_errors_percent']], n(max(c['harmonic_errors_db']), 6), n(c['residual_db'], 3), 'Pass' if c['meets_reference_targets'] and proof['half_step_guards_pass'][j] else 'Miss'] if c else [label, NAMES[j], *['—']*8, result['Err']])
        report += f"{label} versus its same options at half the maximum step: `{proof['half_step_options']}`. Identical completed half-step rungs are reused.\n\n" + table(headers, proof_rows)
    if 'reference_label' in study:
        report += f"\nProved reference: **{study['reference_label']}**, `{study['reference_options']}`.\n"
    else:
        report += '\nNo reference or lab constant is proved. ' + study.get('reason', 'The walk is still running.') + '\n'
    report += '\n## Preview\n\n'
    if 'preview_label' in study:
        report += f"Approved preview: {study['preview_label']}, `{study['preview_options']}`. Aggregate CPU speed-up is {study['preview_speedup_total']:.6f} times.\n\n" + table(['Case', 'CPU speed-up'], [[name, n(v)] for name, v in zip(NAMES, study['preview_speedup_by_case'])])
    elif 'preview_candidate_label' in study:
        report += f"Informational preview candidate: {study['preview_candidate_label']}, `{study['preview_candidate_options']}`. No approved preview constant is claimed without a proved reference.\n\n" + table(['Case', 'CPU speed-up against L3q'], [[name, n(v)] for name, v in zip(NAMES, study['preview_speedup_against_l3q'])])
    else:
        report += 'No independent candidate is recorded meeting the preview residual and all start guards.\n'
    report += '\n## Trapezoidal cross-check\n\n'
    report += json.dumps(study['trapezoidal_cross_check'], indent=2) + '\n' if study['trapezoidal_cross_check'] else 'Not run before a reference choice is proved.\n'
    report += f"\nStudy status: **{study['status']}**." + (" " + study["error"] if study.get("error") else "") + "\n"
    report += '\n[Required debug checks](checks.md), [read-only reanalysis](reanalyse.rs), and [complete study metadata](study.json) retain the evidence.\n'
    if (ROOT/'workspace-tests.log').exists():
        checks=(ROOT/'workspace-tests.log').read_text();results=re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored', checks)
        if results and all(int(a)==int(b)==0 for _,a,b in results) and 'Doc-tests ms20_lab' in checks:
            report += f"\nAll {sum(int(p) for p,_,_ in results)} required debug tests pass.\n"
    (ROOT/'README.md').write_text(report)
    print(f'Rendered {len(costs)} run records, {len(rows)} comparisons and {len(failures)} collapses.')


if __name__ == '__main__':
    main()
