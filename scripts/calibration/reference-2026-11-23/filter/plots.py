#!/usr/bin/python3
"""Figures for section.md, from results.json and curves.npz (run analyse.py first). Needs matplotlib, which the
session venv lacks: run with /usr/bin/python3 plots.py. Writes PNGs beside this file."""
import json
from pathlib import Path

import matplotlib
matplotlib.use('Agg')
import matplotlib.pyplot as plt
import numpy as np

HERE = Path(__file__).resolve().parent
R = json.loads((HERE / 'results.json').read_text())
C = np.load(HERE / 'curves.npz')
G = C['grid_hz']

SURF, INK, INK2, GRID = '#fcfcfb', '#0b0b0b', '#52514e', '#e4e3df'
CAT = ['#2a78d6', '#eb6834', '#1baf7a', '#eda100', '#e87ba4', '#008300', '#6250d6', '#e34948']
RAMP = ['#86b6ef', '#6da7ec', '#5598e7', '#3987e5', '#2a78d6', '#256abf', '#1c5cab', '#184f95', '#104281', '#0d366b', '#0a2a55']
plt.rcParams.update({'figure.facecolor': SURF, 'axes.facecolor': SURF, 'axes.edgecolor': INK2, 'axes.labelcolor': INK,
                     'xtick.color': INK2, 'ytick.color': INK2, 'text.color': INK, 'axes.grid': True, 'grid.color': GRID,
                     'grid.linewidth': 0.6, 'axes.spines.top': False, 'axes.spines.right': False, 'lines.linewidth': 1.6,
                     'font.size': 9, 'legend.frameon': False})


def curve(take, lv, what='Rdb'):
    y = C[f'{take}__{lv}__{what}'].astype(float)
    v = C[f'{take}__{lv}__valid']
    return np.where(v, y, np.nan)


def ramp(i, n):
    return RAMP[int(round(i * (len(RAMP) - 1) / max(n - 1, 1)))]


def responses(ax, takes, title, ylim=(-45, 22)):
    for i, (t, lab) in enumerate(takes):
        col = ramp(i, len(takes))
        ax.semilogx(G, curve(t, '0.3Vpp'), color=col, label=lab)
        ax.semilogx(G, curve(t, '2Vpp'), color=col, ls='--', lw=1.1)
    ax.set_xlim(25, 18000); ax.set_ylim(*ylim); ax.set_title(title, loc='left')
    ax.set_xlabel('Hz'); ax.set_ylabel('dB re open take')


def fig_responses():
    T = R['sweeps']['takes']
    sets = [('LP, REV 1', 'SW-LP{:02d}-pk{}', (0, 2, 4, 6, 8, 10)), ('HP, REV 1', 'SW-HP{:02d}-pk{}', (0, 2, 4, 6, 8, 10)),
            ('LP, REV 2', 'R2-SW-LP{:02d}-pk{}', (0, 2, 4, 6, 8, 10))]
    fig, axs = plt.subplots(3, 2, figsize=(11, 11), constrained_layout=True)
    for row, (name, pat, marks) in enumerate(sets):
        for col, pk in enumerate((0, 7)):
            takes = [(pat.format(m, pk), f'CUTOFF {m}') for m in marks if pat.format(m, pk) in T]
            responses(axs[row, col], takes, f'{name}, PEAK {pk}')
            axs[row, col].legend(ncol=2, fontsize=8, loc='lower left' if 'LP' in name else 'lower right')
    fig.suptitle('Response re the open take; solid 0.3 V p-p, dashed 2 V p-p (only where 10 dB over noise)', x=0.01, ha='left')
    fig.savefig(HERE / 'responses.png', dpi=130); plt.close(fig)


def fig_peak_law():
    fig, axs = plt.subplots(1, 2, figsize=(11, 4.3), constrained_layout=True)
    for ax, K in zip(axs, ('LP', 'HP')):
        takes = [(f'SW-{K}06-pk{p}', f'PEAK {p}') for p in range(0, 9)]
        responses(ax, takes, f'{K} CUTOFF 6, PEAK 0 to 8 (REV 1)', ylim=(-35, 20))
        ax.legend(ncol=3, fontsize=8, loc='lower left' if K == 'LP' else 'lower right')
    fig.savefig(HERE / 'peak_law.png', dpi=130); plt.close(fig)


def fig_dial():
    fig, ax = plt.subplots(figsize=(7.5, 4.6), constrained_layout=True)
    for i, lab in enumerate(('REV 1 LP', 'REV 1 HP', 'REV 2 LP')):
        d = R['dial_law'][lab]['f0_by_mark']; m = sorted(int(k) for k in d)
        ax.semilogy(m, [d[str(k)] for k in m], marker='o', ms=5, color=CAT[i], label=f'{lab}, self-oscillation (K-2)')
    so = R['selfosc']
    for i, (k, lab) in enumerate((('SELF-LP09', 'REV 1 LP 9'), ('SELF-HP09', 'REV 1 HP 9'))):
        ax.semilogy([9], [so[k]['f0_hz']], marker='o', mfc='none', ms=7, color=CAT[i], ls='none')
    for i, kind in enumerate(('lp', 'hp')):
        d = R['selfosc_vs_ngspice_d87'][kind]; m = sorted(int(k) for k in d)
        ax.semilogy(m, [d[str(k)]['ngspice_hz'] for k in m], marker='x', ms=8, ls='none', color=CAT[i], label=f'REV 1 {kind.upper()}, D87 build in ngspice')
    ax.set_xlabel('CUTOFF mark'); ax.set_ylabel('Hz'); ax.set_xticks(range(11))
    ax.set_title('Self-oscillation frequency per CUTOFF mark (PEAK 10). Open circles: 23 kHz, or 25 kHz aliased', loc='left', fontsize=9)
    ax.legend(fontsize=8)
    fig.savefig(HERE / 'dial_law.png', dpi=130); plt.close(fig)


def fig_thd():
    fig, axs = plt.subplots(1, 2, figsize=(11, 4.2), constrained_layout=True, sharey=True)
    for ax, lv in zip(axs, ('0.3Vpp', '2Vpp')):
        for i, (t, lab) in enumerate((('SW-HP00-pk0', 'open, REV 1'), ('R2-SW-LP10-pk0', 'open, REV 2'), ('SW-LP06-pk7', 'LP 6 PEAK 7, REV 1'),
                                      ('SW-HP06-pk7', 'HP 6 PEAK 7, REV 1'), ('R2-SW-LP06-pk7', 'LP 6 PEAK 7, REV 2'))):
            y = C[f'{t}__{lv}__thd'].astype(float)
            k = 9; ys = np.convolve(np.nan_to_num(y, nan=-120), np.ones(k) / k, mode='same')
            stop = ~(curve(t, lv) >= -6.0)          # fundamental in the stopband or under the noise: THD meaningless
            ys[np.isnan(y) | stop] = np.nan
            ys[G > 8500] = np.nan
            ax.semilogx(G, ys, color=CAT[i], label=lab)
        ax.set_xlim(25, 9000); ax.set_ylim(-70, -5); ax.set_xlabel('drive frequency, Hz')
        ax.set_title(f'THD (k = 2 to 5) re output fundamental, {lv.replace("Vpp", " V p-p")}', loc='left')
    axs[0].set_ylabel('dB'); axs[0].legend(fontsize=8)
    fig.suptitle('Shown only where the response is within 6 dB of the passband. At 0.3 V, values under about -45 dB are near the noise floor (per-harmonic noise checks: results.json).', x=0.01, ha='left', fontsize=8, color=INK2)
    fig.savefig(HERE / 'thd.png', dpi=130); plt.close(fig)


def fig_open():
    fig, ax = plt.subplots(figsize=(7.5, 4), constrained_layout=True)
    for i, rev in enumerate((1, 2)):
        for lv, ls in (('0.3Vpp', '-'), ('2Vpp', '--')):
            ax.semilogx(G, C[f'open__REV{rev}__{lv}__Hdb'], color=CAT[i], ls=ls, label=f'REV {rev}, {lv.replace("Vpp", " V p-p")}')
    ax.set_xlim(25, 18000); ax.set_xlabel('Hz'); ax.set_ylabel('main dBFS per volt at EXT SIGNAL IN')
    ax.set_title('The open path (HP 0, LP 10, PEAK 0): EXT SIGNAL IN to main out', loc='left'); ax.legend(fontsize=8)
    fig.savefig(HERE / 'open_path.png', dpi=130); plt.close(fig)


if __name__ == '__main__':
    fig_responses(); fig_peak_law(); fig_dial(); fig_thd(); fig_open()
    print('wrote', ', '.join(p.name for p in sorted(HERE.glob('*.png'))))
