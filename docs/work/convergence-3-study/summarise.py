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
        if not evaluation and settings['status'] == 'collapse':
            evaluation = json.loads((directory / 'collapse.json').read_text())
            evaluation['start_guard_passes'] = 'Ok' in evaluation.get('startup', {})
            evaluation['hold_capacitor_at_20_ms_volts'] = settings.get('hold_capacitor_at_20_ms_volts')
        records[label, case] = settings, evaluation
comparisons = STUDY['comparisons_against_baseline']
complete = sum(s['status'] == 'complete' for s, _ in records.values())
collapsed = sum(s['status'] == 'collapse' for s, _ in records.values())
outcomes = Counter(s['status'] for s, _ in records.values())
outcome_text = ', '.join(f'{count} {status}' for status, count in outcomes.items())
cpu = sum(s['child_cpu_seconds'] for s, _ in records.values())
add('# Convergence with 1 pF at every node')
add()
add(f"The third study records all 28 prescribed runs: {outcome_text}. "
    f"Total child user plus system cost is {cpu:.3f} CPU s on Windows, lab-windows. "
    f"Study status is **{STUDY['status']}**.")
add()
if 'reference_label' in STUDY:
    add(f"The reference is {STUDY['reference_label']}, proved at half its maximum step. "
        f"The preview is {STUDY['preview_label']}, with {STUDY['preview_speedup_total']:.3f} times the total throughput.")
else:
    add('No independent candidate meets every convergence target and start guard. '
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
    'The one change is `voice::STRAY_CAPACITANCE`, 1e-12 F, written as '
    '`.option cshunt=1e-12` in every note and section deck. Device cards remain unchanged. '
    'Every study run uses Windows ngspice 47, Gear order 2, below-normal priority, '
    'the kit\'s four shared native slots and a shared timing lock. '
    'The Windows job bound is 1,200 user CPU s per run. All comparisons use Windows results. '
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
    rows.append([label, case, s['status'], s['machine'], number(s['child_cpu_seconds']), number(st.get('Total analysis time (seconds)')),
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
    if s['status'] == 'collapse':
        result += '; collapsed; ineligible'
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
    'Not applicable measures are shown as —; unavailable comparisons never pass. '
    'A guard can pass on a collapsed prefix; completion remains required.')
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
if 'reference_label' in STUDY:
    add('The lab selects the proved reference and preview settings recorded above.')
else:
    add('`REFERENCE_OPTIONS` and `PREVIEW_OPTIONS` stay unset. `note` and `note-preview` '
        'refuse an unproved default before creating output. No unplanned proof or remedy follows the gaps.')
add()
add('## Comparison with the second study')
add()
old_root = ROOT.with_name('convergence-2-study')
rows = []
old_rejected = []
new_rejected = []
lower_rejections = 0
for label in LABELS:
    for case in CASES:
        old = json.loads((old_root / f'{label}-{case}/settings.json').read_text())
        new = records[label,case][0]
        old_rejected.append(old['rejected_step_fraction'])
        new_rejected.append(new['rejected_step_fraction'])
        lower_rejections += new['rejected_step_fraction'] < old['rejected_step_fraction']
        rows.append([label,case,old['status'],new['status'],number(old['rejected_step_fraction'],6,100),
                     number(new['rejected_step_fraction'],6,100),
                     number(100*(new['rejected_step_fraction']-old['rejected_step_fraction']),6)])
add(f'The second study had 11 collapses in 28 runs; this study has {collapsed}. '
    f'Rejected fractions were {100*min(old_rejected):.6f} to {100*max(old_rejected):.6f} percent, '
    f'and are now {100*min(new_rejected):.6f} to {100*max(new_rejected):.6f} percent. '
    f'They fell in {lower_rejections} of the 28 paired case/rung records. '
    'These historical results use different machines: study 2 used the Linux workstation and study 3 uses Windows. '
    'They describe the observed outcomes; the machine change prevents attributing all differences to capacitance.')
add()
table(['Rung','Case','Study 2 outcome','Study 3 outcome','Study 2 rejected %','Study 3 rejected %','Change in percentage points'],rows)
add('## What the capacitance moves')
add()
movement = json.loads((ROOT / 'movement.json').read_text())
add('These pairs use Windows, the same 300 ms D28 note, reltol 1e-4, trtol 1, and a 2 us maximum step. '
    'Each pair differs only in cshunt. Plain uses the default patch; the filters use their complete '
    'manual 7-4 self-oscillation fixtures. Plain and low-pass after records reuse the L3 study runs. '
    'No trim changes. VCO pitch uses the shared steady prefix from 45 to 65 ms; the high-pass uses its own node from 32 to 69 ms. '
    'Collapsed traces cannot supply the later envelope cycle or low-pass window. '
    'These are observed shifts at the stated solver, whose convergence remains subject to the study.')
add()
rows=[]
for i in range(2):
    a=movement['plain']['before'].get('vco_pitch',[{},{}])[i].get('frequency_hz')
    b=movement['plain']['after'].get('vco_pitch',[{},{}])[i].get('frequency_hz')
    rows.append([f'VCO{i+1}',number(a,9),number(b,9),number(movement.get('vco_shift_cents',[None,None])[i],6)])
for kind in ['hp','lp']:
    a=movement[kind]['before'].get('filter_frequency',{}).get('Ok',{}).get('hz')
    b=movement[kind]['after'].get('filter_frequency',{}).get('Ok',{}).get('hz')
    rows.append([{'hp':'High-pass','lp':'Low-pass'}[kind],number(a,9),number(b,9),number(movement.get('filter_shift',{}).get(kind,{}).get('cents'),6)])
table(['Source','Before Hz','After Hz','Shift cents'],rows)
if 'high_pass_mean_shift_finding' in movement:
    m=movement['high_pass_mean_shift_finding']
    add(f"The high-pass prefix means are {m['before_hz']:.9f} and {m['after_hz']:.9f} Hz, "
        f"an observed shift of {m['cents']:.6f} cents. Their period spreads are "
        f"{100*m['before_period_spread']:.6f} and {100*m['after_period_spread']:.6f} percent. "
        'The before trace fails the unchanged 0.1 percent steady-period guard, so this is an unproved mean shift, not a qualified frequency.')
    add()
add('The capacitance runs collapse before the new envelope cycle and before the low-pass measurement window. '
    'Their controlled timing and low-pass shifts are unavailable. No additional simulation attempts to fill these gaps.')
add()

rows=[]
for node in NODES:
    for key in TIME_KEYS:
        a=movement['plain']['before'].get('envelopes',{}).get(node,{}).get(key)
        b=movement['plain']['after'].get('envelopes',{}).get(node,{}).get(key)
        rows.append([node,key,number(a,9,1e3),number(b,9,1e3),number(movement.get('envelope_time_change_percent',{}).get(node,{}).get(key),6)])
table(['Node','Time','Before ms','After ms','Change %'],rows)
rows=[]
for kind in ['plain','hp','lp']:
    for phase in ['before','after']:
        m=movement[kind][phase]
        rows.append([kind,phase,m['directory'],number(m['child_cpu_seconds']),number(m['rejected_step_fraction'],6,100),
                     'Collapse' if m.get('collapse') else m.get('filter_frequency',{}).get('Err','Complete')])
table(['Pair','Phase','Record','Child CPU s','Rejected %','Outcome'],rows)
add('[The paired metadata](../work/convergence-3-study/movement.json) records every result, '
    'including unavailable shifts if a run collapses or fails the native-cycle guard. '
    'Calibration can absorb measured pitch and filter shifts later; it is outside this task.')
add()
add('## Reproduction and validation')
add()
add('Build offline at nice 19 under idle I/O priority with '
    '`ionice -c3 python3 docs/work/convergence-3-study/build.py`. '
    '`target/convergence-3/runner prepare` writes fresh study inputs; `native.py` transports '
    'them to the recorded Windows task directory and launches the native pinned kit. '
    '`target/convergence-3/runner study` reanalyses transported records without simulations. '
    'See [the complete reproduction instructions](../work/convergence-3-study/README.md).')
add()
add('[The run records](../work/convergence-3-study/README.md) retain exact decks, logs, '
    'settings, evaluations, child accounting and [the study metadata](../work/convergence-3-study/study.json). '
    'Native rawfiles stay local and ignored. `summarise.py` regenerates these tables without simulations. '
    'The two earlier studies below are preserved from commit `a79b734`.')
add()
add('The named tests `generator_crossings_measure_signed_dc_offset_envelopes_and_reject_invalid_data`, '
    '`comparisons_enforce_node_times_audio_and_pitch_targets_independently`, '
    '`convergence_measurements_reject_nan_short_missing_and_invalid_inputs`, '
    '`choice_excludes_baseline_self_comparison_and_requires_every_case_guard`, '
    '`filter_period_requires_twenty_native_cycles_and_rejects_drift_nan_short_and_missing_data`, '
    '`note_defaults_require_proved_reference_and_preview_choices_before_creating_output`, '
    'and the retained collapse and accounting tests enforce the measurements and fail-closed selection. '
    '`every_voice_patch_and_section_deck_has_the_same_board_parasitic` and '
    '`transported_study_rejects_a_different_recorded_machine` enforce the new option and declared transport machine. '
    '[Required debug checks](../work/convergence-3-study/checks.md) record the final validation.')
add()
add('## History: the second study (D40 and D42)')
add()
history = subprocess.run(['git','show','a79b734:docs/circuit/convergence.md'],check=True,capture_output=True,text=True).stdout
second, first = history.split('## History: the first study (D33 and D34)\n',1)
for line in second.splitlines():
    add('##'+line if line.startswith('#') else line)
add('## History: the first study (D33 and D34)')
add(first.strip('\n'))
DOC.write_text('\n'.join(lines)+'\n')
print(f'Wrote {DOC}; {complete} complete, {collapsed} collapse; {cpu:.3f} child CPU s')
