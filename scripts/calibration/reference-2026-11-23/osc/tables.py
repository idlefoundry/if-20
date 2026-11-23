#!/tmp/ms20ui/venv/bin/python
"""Print section.md's tables from results.json (Markdown), so the report's numbers come from the file."""
import json

from common import HERE

R = json.loads((HERE / 'results.json').read_text())


def f(v, n=1, sign=False):
    if v is None: return '-'
    return (f'{v:+.{n}f}' if sign else f'{v:.{n}f}')


def t(head, rows):
    print('| ' + ' | '.join(head) + ' |'); print('|' + '---|' * len(head))
    for r in rows: print('| ' + ' | '.join(str(c) for c in r) + ' |')
    print()


V = R['vco']; sc = V['scale']
print('### pitch, VCO1 saw 8 and VCO2 saw 8')
rows = []
v1 = {n['midi']: n for n in sc['VCO1-saw-8']['notes']}; v2 = {n['midi']: n for n in sc['VCO2-saw-8']['notes']}
for k in sorted(v1):
    rows.append([k, f(v1[k]['f0_hz'], 3), f(v1[k]['cents_re_et_a440'], 1, 1), f(v1[k]['cents_re_et_anchored_60'], 1, 1),
                 f(v2[k]['f0_hz'], 3), f(v2[k]['cents_re_et_a440'], 1, 1), f(v2[k]['cents_re_et_anchored_60'], 1, 1),
                 f(V['scale_ratios']['VCO2-saw-8_vs_VCO1-saw-8_cents'][str(k)], 1, 1), f(V['kbd_cv']['volts_per_note'][str(k)], 4)])
t(['MIDI', 'VCO1 Hz', 'c A440', 'c @60', 'VCO2 Hz', 'c A440', 'c @60', 'VCO2-VCO1 c', 'KBD CV V'], rows)

print('### tracking per take')
rows = []
for st, d in sc.items():
    tr = d['tracking']; o = tr['octave_cents_per_12_semitones']
    rows.append([st] + [f(o[k], 1) for k in ('24-36', '36-48', '48-60', '60-72', '72-84', '84-88')] +
                [f(tr['stretch_cents_per_octave_36_84'], 2, 1), f(tr['fit_cents_per_octave_24_88'] - 1200, 2, 1)])
t(['take', '24-36', '36-48', '48-60', '60-72', '72-84', '84-88 (x3)', 'stretch 36-84', 'stretch 24-88'], rows)

print('### scale ratios (cents from exact footage)')
for k, d in V['scale_ratios'].items():
    print(k, {kk: f(vv, 1, 1) for kk, vv in d.items()})
print()
print('### KBD CV'); kc = V['kbd_cv']
print({k: f(v, 4) for k, v in kc['volts_per_note'].items()}, 'doubling', kc['doubling_per_octave_fit'], 'v60', kc['v_at_60_fit'])
print('cents dev', {k: f(v, 2, 1) for k, v in kc['cents_dev_from_exact_doubling'].items()})
print('spread mV', kc['spread_mv_across_takes']); print('Hz/V', {k: f(v, 3) for k, v in kc['vco1_8ft_hz_per_volt'].items()})
print()

print('### waveforms at MIDI 48 and 60: harmonics 2-10 dB re fundamental')
rows = []
for st in ('VCO1-saw-8', 'VCO1-tri-4', 'VCO1-tri-32', 'VCO1-pulse-8', 'VCO2-saw-8', 'VCO2-square-8', 'VCO2-pulse-8'):
    for n in sc[st]['notes']:
        if n['midi'] in ((48, 60) if '32' not in st else (72,)):
            rows.append([st, n['midi'], f(n['f0_hz'], 1)] + [f(v, 1) for v in n['harmonics_db_re_fundamental'][1:10]])
t(['take', 'MIDI', 'Hz', 'h2', 'h3', 'h4', 'h5', 'h6', 'h7', 'h8', 'h9', 'h10'], rows)

print('### pulse duty per note')
rows = []
for st in ('VCO1-pulse-8', 'VCO2-pulse-8', 'VCO2-square-8'):
    for n in sc[st]['notes']:
        rows.append([st, n['midi'], f(n['f0_hz'], 1), f(n['duty_narrow_from_harmonics'] * 100, 2), f(n['duty_fit_rms_db'], 2),
                     f(n['duty_high_time_domain'] * 100, 1), f(n['narrow_width_us'], 1)])
t(['take', 'MIDI', 'Hz', 'narrow duty %', 'fit rms dB', 'high % (time)', 'narrow us'], rows)

print('### triangle')
rows = []
for st in ('VCO1-tri-32', 'VCO1-tri-4'):
    for n in sc[st]['notes']:
        rows.append([st, n['midi'], f(n['f0_hz'], 1), f(n['rise_fraction_of_period'], 3)] + [f(v, 1) for v in n['even_harmonics_db']] +
                    [f(v, 1, 1) for v in n['odd_vs_ideal_tri_db_h3_h5_h7']])
t(['take', 'MIDI', 'Hz', 'rise frac', 'h2', 'h4', 'h6', 'h3 vs 1/n^2', 'h5', 'h7'], rows)

print('### saw deviation from 1/n (dB) h2..h10 at 60 and level re VCO1 saw')
for st in ('VCO1-saw-8', 'VCO2-saw-8', 'VCO1-saw-32', 'VCO1-saw-4', 'VCO2-saw-4', 'VCO2-saw-2'):
    for n in sc[st]['notes']:
        if n['midi'] in (36, 60, 84): print(st, n['midi'], round(n['f0_hz'], 1), [f(v, 1, 1) for v in n['dev_from_ideal_saw_db_h2_h10']], n.get('reset_direction'))
print(V['relative_levels_db_re_vco1_saw8'])
print()

print('### ring / sync / fm')
rs = V['ring_sync_fm']
for st in ('RING-p2', 'RING-p5', 'FMSW-p3'):
    print(st, [(n['midi'], f(n['f2_vco2_hz'], 1), f(n['f2_ratio_re_vco2_pitch_centre'], 3), f(n['f2_cents_re_vco2_pitch_centre'], 0)) for n in rs[st]['notes']])
for st in ('RING-p2', 'RING-p5'):
    for n in rs[st]['notes']:
        if n['midi'] in (48, 60, 72): print(st, n['midi'], {k: f(v, 1) for k, v in n['components_db_re_f2'].items()})
print(rs['ring_vco1_wave_independence'])
for n in rs['SYNC-p3']['notes']: print('SYNC', n['midi'], f(n['f0_cents_re_vco1'], 2, 1), n['strongest_harmonic'], [f(v, 1) for v in n['harmonics_db_re_strongest'][:8]])
for n in rs['FMSW-p3']['notes']:
    if n['midi'] in (48, 60): print('FMSW', n['midi'], [f(v, 1, 1) for v in n['harmonics_db_re_vco2_saw_ideal'][:10]])
print()
print('### noise wave', V['vco1_noise'])
print('### open', json.dumps({k: v for k, v in V['open'].items()}, indent=0)[:3000])
print('### vs 2026-11-06 json'); print(json.dumps(V['vs_2026_11_06_oscillators_json'], indent=0)[:5000])
print('### tri32 repeat', V['superseded_tri32_repeat'].get('cents_retake_vs_first'))

P = R['pw']
print('### PW marks')
rows = [[st, f(q['duty_narrow_from_harmonics'] * 100, 1), f(q['duty_high_time_domain'] * 100, 1), f(q['duty_fit_rms_db'], 2), f(q['fund_db_re_mark0'], 2, 1),
         f(q['fund_db_expected_from_duty'], 2, 1), f(q['rms_dbfs'], 1)] + [f(v, 1) for v in q['harmonics_db_re_fundamental'][1:6]] for st, q in P['marks'].items()]
t(['take', 'narrow %', 'high % (time)', 'fit dB', 'fund re 0', 'expected', 'rms dBFS', 'h2', 'h3', 'h4', 'h5', 'h6'], rows)
print('ramp', {k: v for k, v in P['pwm_ramp'].items() if k != 'frames'})
print('v5', P['v5_pwm_check']['h3_swing_db'], [(b['pwm_in_v'], b['h2_db'], b['h3_db']) for b in P['v5_pwm_check']['folded_on_triangle_phase']])

Q = R['porta']
print('### porta')
rows = [[st, f(q['up_48_72']['t5_90_ms'], 1), f(q['up_48_72'].get('tau_ms'), 1), f(q['up_48_72'].get('exp_fit_max_resid_pct_of_step'), 2),
         f(q['down_72_48']['t5_90_ms'], 1), f(q['down_72_48'].get('tau_ms'), 1), f(q['up_48_72'].get('t5_90_over_tau'), 3)] for st, q in Q['marks'].items()]
t(['take', 'up 5-90 ms', 'up tau ms', 'exp resid %', 'down 5-90 ms', 'down tau ms', '5-90/tau'], rows)
print({k: v for k, v in Q['audio_vs_cv'].items() if k != 'frames'}); print(Q['kbd_hold']['cv_change_times_s'], Q['kbd_hold']['gates_s'])

M = R['mix']
print('### mixer')
rows = [[m, f(M['vco1_level'][m]['fund_db_re_mark10'], 2, 1), f(M['vco1_level'][m]['amplitude_fraction_of_mark10'], 4),
         f(M['vco2_level'][m]['fund_db_re_mark10'], 2, 1), f(M['vco2_level'][m]['amplitude_fraction_of_mark10'], 4),
         f(M['vco1_level'][m]['harm_shape_vs_mark5_db_h2_h6'][1], 2, 1), f(M['vco1_level'][m]['fund_dbfs'], 1)] for m in M['vco1_level']]
t(['mark', 'VCO1 dB re 10', 'VCO1 amp', 'VCO2 dB re 10', 'VCO2 amp', 'VCO1 h3 vs mark 5', 'VCO1 fund dBFS'], rows)
print(M['both_5']['rms_db_re_sum_of_powers_L1_5_L2_5'], M['both_5']['vco2_re_vco1_at_level5_fund_db'])

G = R['mg_noise']['mg']
print('### MG freq')
rows = [[m, q['stage'], f(q.get('freq_hz'), 4), f(q.get('tri_pp_v'), 3), f(q.get('tri_mean_v'), 3), f(q.get('square_high_v'), 3),
         f(q.get('square_duty_high'), 3), f(q.get('tri_rise_fraction'), 3), q.get('cycles')] for m, q in G['freq_by_mark'].items()]
t(['mark', 'take', 'Hz', 'tri p-p V', 'tri mean V', 'sq high V', 'sq duty', 'tri rise', 'cycles'], rows)
rows = [[m, q['stage'], f(q.get('freq_hz'), 3), f(q.get('tri_rise_fraction'), 3), f(q.get('square_duty_high'), 3), f(q.get('tri_pp_v'), 3),
         f(q.get('tri_mean_v'), 3)] + [f(v, 1) for v in q.get('tri_harmonics_db_h2_h5', [])] for m, q in G['wave_by_mark'].items()]
t(['mark', 'take', 'Hz', 'tri rise', 'sq duty', 'tri p-p', 'tri mean', 'h2', 'h3', 'h4', 'h5'], rows)
print({k: v for k, v in G['home_takes'].items() if k != 'rows'}); print(G['octaves_per_mark'])
N = R['mg_noise']['noise']
for nm in ('white', 'pink'): print(nm, json.dumps(N[nm]))

print('### voices')
for st, q in R['voices'].items():
    print(st, q['n_gates'], q['n_program_notes'], f(q['rms_dbfs'], 1), f(q['peak_dbfs'], 1), f(q['centroid_hz'], 0),
          [(n['midi'], f(n.get('f0_hz'), 1), f(n.get('f0_cents_re_et_nearest_octave'), 1, 1), f(n['centroid_hz'], 0)) for n in q['notes']][:8])
