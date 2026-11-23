#!/tmp/ms20ui/venv/bin/python
"""Print the Markdown tables of section.md from results.json (run eg_analysis.py first)."""
import json
from pathlib import Path

R = json.loads((Path(__file__).resolve().parent / 'results.json').read_text())
T = R['tables_by_mark']
M = range(11)


def f(x, unit='s'):
    if x is None:
        return '-'
    if unit == 'ms':
        return f'{1000 * x:.1f} ms' if x < 1 else f'{x:.3f} s'
    if x < 0.1:
        return f'{1000 * x:.2f} ms'
    return f'{x:.3f} s'


def table(head, rows):
    out = ['| ' + ' | '.join(head) + ' |', '|' + '---|' * len(head)]
    out += ['| ' + ' | '.join(str(c) for c in r) + ' |' for r in rows]
    return '\n'.join(out)


print('### EG1 (EG-AR-mm; DELAY from EG1-delay-mm)\n')
rows = []
for m in M:
    a = R['ar'][f'EG-AR-{m:02d}']['eg1']
    rows.append([m, f(T['eg1_attack_10_90_s'][m]), f(T['eg1_attack_63_s'][m]), f(a['attack'].get('exp_fit', {}).get('tau_s')),
                 f(T['eg1_release_90_10_s'][m]), f(T['eg1_release_63_s'][m]), f(T['eg1_release_tau_s'][m]),
                 f(a['release']['delay_2pct_s']), f(T['eg1_delay_excess_s'][m]) if m else '0 (ref.)'])
print(table(['mark', 'attack 10-90', 'attack to 63 %', 'attack tau', 'release 90-10', 'release to 63 %', 'release tau', 'release delay to 2 %', 'DELAY (excess over mark 0)'], rows))

print('\n### EG2 (EG-AR-mm attack and release; EG2-decay-mm; EG2-hold-mm)\n')
rows = []
for m in M:
    a = R['ar'][f'EG-AR-{m:02d}']['eg2']
    end = a.get('raw_peak_V') if m == 0 else a.get('attack_end_V')
    rows.append([m, f(T['eg2_attack_10_90_s'][m]), f(T['eg2_attack_63_s'][m]), f(a['attack'].get('exp_fit', {}).get('tau_s')),
                 f'{end:.3f}' if end else '-',
                 f(T['eg2_decay_90_10_s'][m]), f(T['eg2_decay_63_s'][m]), f(T['eg2_decay_tau_s'][m]),
                 f(T['eg2_release_90_10_s'][m]), f(T['eg2_release_63_s'][m]), f(T['eg2_release_tau_s'][m]),
                 f(T['eg2_hold_fall50_from_on_s'][m]) if T['eg2_hold_fall50_from_on_s'][m] else '> 11 s'])
print(table(['mark', 'attack 10-90', 'attack to 63 %', 'attack tau (RC fit)', 'attack end V', 'decay 90-10', 'decay to 63 %', 'decay tau',
             'release 90-10', 'release to 63 %', 'release tau', 'HOLD: EG2 off (50 %) after gate on'], rows))

print('\n### Normalised law (t(m) - t(0)) / (t(10) - t(0)), and ratio to the previous mark\n')
keys = ['eg1_attack_63_s', 'eg1_release_tau_s', 'eg1_delay_t50_from_on_s', 'eg2_attack_63_s', 'eg2_decay_tau_s', 'eg2_release_tau_s']
rows = []
for m in M:
    rows.append([m] + [f"{R['laws'][k]['normalised_fraction'][str(m)]:.3f}" for k in keys])
print(table(['mark', 'EG1 attack 63 %', 'EG1 release tau', 'EG1 DELAY', 'EG2 attack 63 %', 'EG2 decay tau', 'EG2 release tau'], rows))
rows = []
for m in range(1, 11):
    rows.append([f'{m - 1}->{m}'] + [f"{R['laws'][k]['ratio_per_mark'][f'{m - 1}->{m}']:.2f}" for k in keys]
                + [f"{R['laws']['eg2_hold_fall50_from_on_s']['ratio_per_mark'].get(f'{m - 1}->{m}', 0):.2f}" if m <= 8 else '-'])
print()
print(table(['marks', 'EG1 attack 63 %', 'EG1 release tau', 'EG1 DELAY', 'EG2 attack 63 %', 'EG2 decay tau', 'EG2 release tau', 'EG2 HOLD'], rows))

print('\n### SUSTAIN (VCA-sus-mm, gate held, DECAY 0)\n')
rows = []
for m in M:
    v = R['vca'][f'VCA-sus-{m:02d}']
    dz = v.get('decay0_to_sustain', {}).get('two_exp', {})
    rows.append([m, f"{v['eg2_sustain_V']:.4f}", f"{v['eg2_sustain_V_unloaded']:.4f}", f"{T['eg2_sustain_frac_of_sus10'][m]:.3f}",
                 f"{v['eg2_sustain_V'] / v['eg2_attack_peak_V']:.3f}", f"{1000 * dz['tau_fast_s']:.1f}" if dz.get('tau_fast_s') else '-',
                 f"{v['eg2rev_rest_V']:.3f}", f"{v['eg2rev_during_sustain_V']:.3f}",
                 f"{v['eg2rev_vs_eg2_minus_sustain']['decay']['slope']:.3f}" if v['eg2rev_vs_eg2_minus_sustain']['decay'] else '-'])
print(table(['mark', 'EG2 V (ES-6)', 'EG2 V unloaded', 'of SUSTAIN 10', 'of attack peak', 'DECAY-0 fall tau, ms', 'EG2 REV at rest V', 'EG2 REV in sustain V', 'REV slope in the decay'], rows))

print('\n### VCA (VCA-sus-mm)\n')
rows = []
for p, (k, v) in zip(R['vca_law']['points'], R['vca'].items()):
    rows.append([p['mark'], f"{p['eg2_V']:.4f}", f"{v['main_amp_fs']:.4g}", f"{p['rel_db']:.2f}", f"{p['amp_over_top']:.4f}",
                 f"{v['leak_before_fs']:.2g} / {v['leak_after_fs']:.2g}"])
print(table(['mark', 'EG2 V', 'main 1 kHz amplitude, FS', 'gain rel. SUSTAIN 10, dB', 'gain / gain at SUSTAIN 10', 'gate-off 1 kHz before / after, FS'], rows))
print('\nTransient curve (DECAY-0 falls of all 11 takes, 2 ms lock-in, binned 0.1 V):\n')
rows = [[c['eg2_V'], f"{c['amp_over_top']:.4f}", c['n']] for c in R['vca_law']['transient_curve']]
print(table(['EG2 V', 'gain / gain at SUSTAIN 10', 'points'], rows))
