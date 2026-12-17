#!/usr/bin/env python3
"""Render the study's retained records without starting simulations."""
import json
import math
import subprocess
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent
STUDY = json.loads((ROOT / 'study.json').read_text())
LABELS = [r['label'] for r in STUDY['rungs']]
CASES = ['plain', 'single-vco', 'bright', 'self-oscillating']
NODES = ['eg2_vca', 'eg2_vcf', 'eg1_vco']
TIME_KEYS = ['attack_10_to_90_seconds', 'decay_to_within_10_percent_of_sustain_seconds', 'release_90_to_10_seconds']
DOC = ROOT.parents[1] / 'circuit/convergence.md'
lines = []


def add(text=''):
    lines.append(text)


def number(value, digits=3, multiplier=1):
    if value is None:
        return '—'
    if not math.isfinite(value):
        raise ValueError('nonfinite table value')
    return f'{value * multiplier:.{digits}f}'


def table(headers, rows):
    add('| ' + ' | '.join(headers) + ' |')
    add('| ' + ' | '.join(['---'] * len(headers)) + ' |')
    for row in rows:
        add('| ' + ' | '.join(map(str, row)) + ' |')
    add()


records = {}
for label in LABELS:
    for case in CASES:
        directory = ROOT / f'{label}-{case}'
        settings = json.loads((directory / 'settings.json').read_text())
        evaluation = json.loads((directory / 'evaluation.json').read_text()) if (directory / 'evaluation.json').exists() else {}
        records[label, case] = settings, evaluation
comparisons = STUDY['comparisons_against_baseline']
complete = sum(s['status'] == 'complete' for s, _ in records.values())
collapsed = sum(s['status'] == 'collapse' for s, _ in records.values())
outcomes = Counter(s['status'] for s, _ in records.values())
outcome_text = ', '.join(f'{count} {status}' for status, count in outcomes.items())
cpu = sum(s['child_cpu_seconds'] for s, _ in records.values())
add('# Convergence of the calibrated voice')
add()
add(f"The second study records all 28 planned runs: {outcome_text}. "
    f"Total child user plus system cost is {cpu:.3f} CPU s on the Linux workstation. "
    f"Study status is **{STUDY['status']}**.")
add()
if 'reference_label' in STUDY:
    add(f"The reference is {STUDY['reference_label']}, proved at half its maximum step. "
        f"The preview is {STUDY['preview_label']}, with {STUDY['preview_speedup_total']:.3f} times the total throughput.")
else:
    add('No independent candidate completes every case with its start guards. '
        'No reference setting is proved and no half-step simulation is added. '
        'The candidate gaps below are the result; no part, device card, trim or tolerance target is changed.')
add()
failed_baseline = [case for case in CASES if records['L3e', case][0]['status'] != 'complete']
if failed_baseline:
    add('The 0.25 us baseline itself fails in ' + ', '.join(failed_baseline) + '. '
        'Comparisons for those cases are unavailable. Missing comparisons never qualify '
        'a setting; absolute measures from completed candidates are retained below.')
    add()
add('## Circuit, runs and measurements')
add()
add('The voice uses D35\'s R169 4.3k, D37\'s `Trims::FACTORY`, D38\'s transistor cards, '
    'the same thirteen electrically connected sections and ideal +15 V, -15 V and +18 V rails. '
    'Every run uses ngspice 47, Gear order 2, nice 19 and idle I/O priority through '
    'plugin-kit-spice\'s four shared slots and shared timing lock. '
    'The CPU bound is 1,200 s for each run. Comparisons use only Linux workstation results. '
    'Child CPU includes user and system time; ngspice\'s reported analysis time is listed separately. '
    'Rejected fraction is rejected / (accepted + rejected).')
add()
add('D28\'s previous key holds through 20 ms and releases by 20.010 ms. '
    'The note presses at 70.014 ms and releases from 190.014 to 190.024 ms. '
    'Every candidate must have complete finite coverage and pass the existing checks '
    'for both oscillators steady and all envelope outputs released before the new key. '
    'The hold capacitor\'s voltage at 20 ms is recorded separately.')
add()
add('Plain keeps the default patch. Single VCO keeps it with VCO2 mixer level 0; '
    'both oscillators remain electrically connected and running. Bright uses both highest '
    'ranges, sawtooth and open filters. Self-oscillating sets both mixer levels to 0, '
    'both filter cutoffs to 5 and low-pass peak to 10, using the complete existing '
    '`calibrate::panel(Procedure::LowPass)` factory 7-4 fixture. Its volume is 10, '
    'MG controls are 0 and waveforms are pulse and square; both VCOs remain connected.')
add()
add('Both VCO periods use native rising midrange crossings from 130.014 to 185.014 ms. '
    'The self-oscillating filter period uses the existing calibration detector at '
    '`lp_out`: at least twenty native cycles, midpoint or Schmitt 25/75 percent '
    'crossings, and maximum relative period spread 0.1 percent. It rejects silent, '
    'non-repeating or drifting traces; a spectral peak alone cannot prove oscillation. '
    'Plain envelope times use native voltage crossings at `eg2_vca`, `eg2_vcf` and '
    '`eg1_vco`, with measured DC level and polarity and time-weighted baseline and sustain '
    'averages. Attack is 10 to 90 percent of the peak excursion; release is 90 to '
    '10 percent of the sustained excursion. Decay is peak to within 10 percent of the '
    'peak-to-sustain difference, including EG2\'s overshoot above sustain. It is '
    'not applicable when the difference is at most 1 uV, or for EG1, which has no decay control. '
    'A disagreement about decay resolution fails selection.')
add()
filter_frequencies = [e.get('measures', {}).get('Ok', {}).get('output_period_check', {}).get('frequency_hz')
                      for (label, case), (s, e) in records.items() if case == 'self-oscillating']
filter_frequencies = [value for value in filter_frequencies if value is not None]
if filter_frequencies:
    add(f'The resolved native low-pass periods in the D28 window correspond to '
        f'{min(filter_frequencies):.6f} to {max(filter_frequencies):.6f} Hz. '
        'The brief expects about 500 Hz in the factory fixture. This difference is '
        'recorded for the lead; no further diagnosis or recalibration is part of this study.')
    add()
add('Harmonics and residual use `signal_output` only in the single-VCO and self-oscillating '
    'cases, avoiding the two-VCO beat. Audio uses the existing 768 kHz interpolation, '
    '513-tap Blackman low-pass at 44 kHz and 96 kHz samples. Twenty measured periods '
    'and an 8192-point phase grid give the first ten absolute harmonic levels in dB re 1 V. '
    'Residual alignment over 130.014 to 185.014 ms uses the measured period and one '
    'constant phase offset, removes window DC and retains amplitude. Its reference is '
    'that case\'s steady RMS. There is no audio target for plain or bright.')
add()
add('D40 targets are 58 ppm for each measured period, 0.1 percent for every applicable '
    'generator time, 0.1 dB for each of ten harmonics, and residual at most -60 dB. '
    'Preview requires each period within 1 cent, evaluated as the absolute base-2 log '
    'of the period ratio times 1200, '
    'residual at most -40 dB and every start guard. '
    'L3e is the comparison baseline; its self-comparison cannot select a reference. '
    'L0, L1, L3, L3h and L3q are candidates in that order; L5 is informational. '
    'A chosen candidate must pass the same targets against its own half step. '
    'There is no additional trapezoidal experiment in this brief.')
add()
add('## Rungs')
add()
table(['Rung', 'reltol', 'trtol', 'Maximum step, us', 'Role'], [
    [r['label'], r['options']['reltol'], r['options']['trtol'], number(r['options']['maximum_step_seconds'], 2, 1e6),
     'Baseline' if r['label'] == 'L3e' else 'Information' if r['label'] == 'L5' else 'Candidate'] for r in STUDY['rungs']])
add('## Every run')
add()
rows = []
for (label, case), (s, e) in records.items():
    st = s['statistics']
    steps = s.get('time_steps') or s.get('partial_time_steps') or {}
    minimum = (steps.get('smallest_steps') or [{}])[0].get('step_seconds')
    rows.append([label, case, s['status'], 'lab-linux', number(s['child_cpu_seconds']), number(st.get('Total analysis time (seconds)')),
                 number(st.get('Accepted timepoints'), 0), number(st.get('Rejected timepoints'), 0), number(s.get('rejected_step_fraction'), 3, 100),
                 number(minimum, 6, 1e12), s['operating_point'].get('Ok', (s.get('collapse') or {}).get('operating_point_stage', 'Failed'))])
table(['Rung', 'Case', 'Outcome', 'Machine', 'Child CPU s', 'Analysis time s', 'Accepted', 'Rejected', 'Rejected %', 'Smallest saved step, ps', 'Operating point'], rows)
add('## Start guards')
add()
rows = []
for (label, case), (s, e) in records.items():
    startup = e.get('startup', {}).get('Ok', {})
    osc = startup.get('oscillators', {})
    env = startup.get('envelopes', {})
    result = 'Pass' if e.get('start_guard_passes') else e.get('startup', {}).get('Err', 'Collapsed; ineligible')
    rows.append([label, case, number(e.get('hold_capacitor_at_20_ms_volts'), 9),
                 *[number(osc.get(n, {}).get('condition_met_at_seconds'), 6, 1e3) for n in ['vco1_ramp', 'vco2_ramp']],
                 *[number(env.get(n, {}).get('condition_met_at_seconds'), 6, 1e3) for n in ['eg1', 'eg2']], result])
table(['Rung', 'Case', 'C6 at 20 ms, V', 'VCO1 steady, ms', 'VCO2 steady, ms', 'EG1 released, ms', 'EG2 released, ms', 'Guard'], rows)
add('## Periods and comparisons against L3e')
add()
rows = []
for i, label in enumerate(LABELS):
    for j, case in enumerate(CASES):
        m = records[label, case][1].get('measures', {}).get('Ok', {})
        result = comparisons[i][j]
        c = result.get('Ok', {})
        rows.append([label, case, *[number(v, 9, 1e3) for v in m.get('vco_periods_seconds', [None, None])],
                     number(m.get('output_period_seconds'), 9, 1e3),
                     *[number(v) for v in c.get('vco_period_errors_ppm', [None, None])], number(c.get('output_period_error_ppm')),
                     number(max(c['harmonic_errors_db']) if c.get('harmonic_errors_db') else None, 6), number(c.get('residual_db')),
                     'Self; baseline' if label == 'L3e' and c else 'Pass' if c.get('meets_reference_targets') else result.get('Err', 'Miss')])
table(['Rung', 'Case', 'VCO1 ms', 'VCO2 ms', 'Filter ms', 'VCO1 ppm', 'VCO2 ppm', 'Filter ppm', 'Largest harmonic error dB', 'Residual dB', 'Targets'], rows)
add('## Plain generator times and errors against L3e')
add()
rows = []
for i, label in enumerate(LABELS):
    m = records[label, 'plain'][1].get('measures', {}).get('Ok', {})
    c = comparisons[i][0].get('Ok', {})
    for node in NODES:
        env = m.get('envelope', {}).get(node, {})
        errors = c.get('envelope_time_errors_percent', {}).get(node, [None] * 3)
        rows.append([label, node, *[number(env.get(k), 9, 1e3) for k in TIME_KEYS], *[number(v, 6) for v in errors],
                     'Same' if c.get('matching_resolved_envelope_times') else 'Unavailable or mismatched'])
table(['Rung', 'Node', 'Attack ms', 'Decay ms', 'Release ms', 'Attack error %', 'Decay error %', 'Release error %', 'Resolution'], rows)
add('## Gaps against the targets')
add()
add('Positive values exceed the target; negative values are margin. Period gaps are ppm, '
    'envelope gaps are percentage points, harmonic and residual gaps are dB. '
    'Not applicable measures are shown as —; unavailable comparisons never pass.')
add()
rows = []
for i, label in enumerate(LABELS):
    if label == 'L3e':
        continue
    for j, case in enumerate(CASES):
        c = comparisons[i][j].get('Ok', {})
        def gap(key, target):
            return number(c[key] - target) if c.get(key) is not None else '—'
        env = [v for values in c.get('envelope_time_errors_percent', {}).values() for v in values if v is not None]
        rows.append([label, case, *[number(v - 58) for v in c.get('vco_period_errors_ppm', [None, None]) if v is not None]
                     + (['—', '—'] if 'vco_period_errors_ppm' not in c else []), gap('output_period_error_ppm', 58),
                     number(max(env) - 0.1, 6) if env else '—',
                     number(max(c['harmonic_errors_db']) - 0.1, 6) if c.get('harmonic_errors_db') else '—',
                     gap('residual_db', -60), 'Pass' if records[label, case][1].get('start_guard_passes') else 'Fail'])
table(['Rung', 'Case', 'VCO1 gap', 'VCO2 gap', 'Filter gap', 'Largest time gap', 'Largest harmonic gap', 'Residual gap', 'Guard'], rows)
for j, case in [(1, 'single-vco'), (3, 'self-oscillating')]:
    add(f'## {case}: ten absolute harmonic levels, dB re 1 V')
    add()
    table(['Rung'] + [str(i) for i in range(1, 11)], [[label] + [number(v, 6) for v in
          (records[label, case][1].get('measures', {}).get('Ok', {}).get('harmonics_db_volts') or [None] * 10)] for label in LABELS])
    if case == 'single-vco':
        add('The completed single-VCO candidates have first harmonics near -94 dB re 1 V. '
            'The completed informational L5 run has -32.267447 dB re 1 V. '
            'This large difference is retained as a gap; the collapsed L3e baseline prevents '
            'target comparisons. No additional experiment investigates its cause.')
        add()
    add(f'## {case}: ten harmonic errors against L3e, dB')
    add()
    table(['Rung'] + [str(i) for i in range(1, 11)], [[label] + [number(v, 6) for v in
          (comparisons[i][j].get('Ok', {}).get('harmonic_errors_db') or [None] * 10)] for i, label in enumerate(LABELS)])
add('## Collapses')
add()
rows = []
for (label, case), (s, _) in records.items():
    if s['status'] != 'collapse':
        continue
    c = s['collapse']
    rows.append([label, case, 'Initial timepoint' if c.get('initial_timepoint') else number(c.get('time_seconds'), 9, 1e3),
                 c.get('element'), f"{c['attempted_step_seconds']:.12e}" if c.get('attempted_step_seconds') is not None else '—',
                 number((s.get('partial_time_steps') or {}).get('reached_seconds'), 9, 1e3)])
table(['Rung', 'Case', 'Log time ms', 'Element', 'Attempted step s', 'Last saved time ms'], rows)
add('## Choice, half-step proof and preview')
add()
add(STUDY.get('reason', 'The recorded proof meets every target.'))
add()
add('```json\n' + json.dumps({k: STUDY[k] for k in ['eligible_candidates', 'proofs', 'reference_label', 'reference_options',
    'preview_candidate_label', 'preview_candidate_options', 'preview_label', 'preview_options', 'preview_speedup_by_case', 'preview_speedup_total'] if k in STUDY}, indent=2) + '\n```')
add()
add('Both lab selections, `REFERENCE_OPTIONS` (ReferenceOptions) and '
    '`PREVIEW_OPTIONS` (PreviewOptions), are unset. `note` and `note-preview` '
    'refuse an unproved default before creating output. Explicit solver settings '
    'remain available to the bounded measurement API.')
add()
add('## Excluded fixture attempts')
add()
add('Six earlier self-oscillating fixture attempts are excluded: '
    '[three with high-pass cutoff 0](../work/convergence-2-study/excluded-open-high-pass/README.md), '
    'and [three with the correct filter settings but the remaining plain panel]'
    '(../work/convergence-2-study/excluded-default-panel/README.md). '
    'Four completed or collapsed and two were deliberately cancelled by verified exact PID. '
    'Their child cost is 567.349 CPU s, separately from the 28 requested runs. '
    'A false spectral period on a non-oscillating drift prompted the native-cycle guard. '
    'No excluded measure qualifies a setting. The identical decks for the other cases were reused; '
    'their original evaluations remain beside the final reanalysis.')
add()
add('## Reproduction and validation')
add()
add('Build offline in this worktree with `CARGO_TARGET_DIR="$PWD/target/convergence-2" '
    'CARGO_BUILD_JOBS=4 ionice -c3 cargo build --offline -p ms20-lab --bin ms20-lab`. '
    'Run `ionice -c3 target/convergence-2/debug/ms20-lab convergence <absolute-output-directory>`. '
    'The existing output directory is reused only when machine, simulator, setup, '
    'solver, duration and the complete deck match. The simulator belongs to the kit; '
    'the accounting wrapper adds the CPU limit and child accounting. '
    'No ngspice executable is launched directly.')
add()
add('[The run records](../work/convergence-2-study/README.md) retain exact decks, logs, '
    'settings, evaluations, child accounting and [the study metadata](../work/convergence-2-study/study.json). '
    'Native rawfiles stay local and ignored. `summarise.py` regenerates this document '
    'without simulations. The first study below is preserved from commit `1db0644`.')
add()
add('The named tests `generator_crossings_measure_signed_dc_offset_envelopes_and_reject_invalid_data`, '
    '`comparisons_enforce_node_times_audio_and_pitch_targets_independently`, '
    '`convergence_measurements_reject_nan_short_missing_and_invalid_inputs`, '
    '`choice_excludes_baseline_self_comparison_and_requires_every_case_guard`, '
    '`filter_period_requires_twenty_native_cycles_and_rejects_drift_nan_short_and_missing_data`, '
    '`note_defaults_require_proved_reference_and_preview_choices_before_creating_output`, '
    'and the retained collapse and accounting tests enforce the measurements and fail-closed selection. '
    '[Required debug checks](../work/convergence-2-study/checks.md) record the final validation.')
add()
add('## History: the first study (D33 and D34)')
add()
history = subprocess.run(['git', 'show', '1db0644:docs/circuit/convergence.md'], check=True, capture_output=True, text=True).stdout
for line in history.splitlines():
    add('##' + line if line.startswith('#') else line)
DOC.write_text('\n'.join(lines) + '\n')
print(f'Wrote {DOC}; {complete} complete, {collapsed} collapse; {cpu:.3f} child CPU s')
