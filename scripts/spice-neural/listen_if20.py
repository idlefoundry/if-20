#!/usr/bin/env python3
"""The listening page: ngspice, the current HI model and the corrected model on frozen-holdout corners.

    python3 listen_if20.py --dataset DIR --rust RUST_HOLDOUT_DIR --scorecard scorecard.json --out OUT_DIR

Each holdout clip is 0.2 s; it is played five times with 60 ms gaps. The real-time outputs are moved
back by the path's latency so the three tracks line up for switching.
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path

import numpy as np

import corrector as C
import listen_page

CLIPS = [
    ("rev1", "rev1_hold_lp_scream", "REV 1 low-pass screaming", "low-pass cutoff 0.66, peak 0.93; saw at 73 Hz, 1.6 V"),
    ("rev1", "rev1_hold_lp_selfosc_click", "REV 1 self-oscillation", "low-pass cutoff 0.40, peak fully up; a kick rings the loop"),
    ("rev1", "rev1_hold_hp_peak", "REV 1 high-pass peak", "high-pass cutoff 0.62, peak 0.85; saw at 165 Hz, 0.6 V"),
    ("rev2", "rev2_hold_hp_peak", "REV 2 high-pass peak", "high-pass cutoff 0.62, peak 0.85; saw at 165 Hz, 0.6 V"),
    ("rev2", "rev2_hold_lp_dark_hot", "REV 2 dark and hot", "low-pass cutoff 0.33, peak 0.35; chord at 1.8 V"),
    ("rev2", "rev2_hold_dual_res_noise", "REV 2 both resonances, noise", "high-pass 0.35 and peak 0.75, low-pass 0.72 and peak 0.75; noise at 0.9 V"),
    ("esp_amp", "esp_hold_clip_hot", "ESP amplifier clipping", "ESP gain 0.88, low cut 0.15, high cut 0.85; saw at 73 Hz, 0.7 V"),
    ("esp_amp", "esp_hold_clip_noise", "ESP amplifier clipping noise", "ESP gain 0.95, low cut 0.40, high cut 0.70; noise at 0.5 V"),
]


def tile(x, times=5, gap=0.06):
    g = np.zeros(int(gap * C.SR))
    return np.concatenate(sum([[x, g] for _ in range(times)], [])[:-1])


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--dataset", required=True)
    ap.add_argument("--rust", required=True)
    ap.add_argument("--scorecard", required=True)
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    sc = {(r["block"], r["name"]): r for r in json.loads(Path(a.scorecard).read_text())["rows"]}
    clips = []
    for block, name, title, sub in CLIPS:
        c = next(c for c in C.load_block(a.dataset, block, "holdout") if c["name"] == name)
        L = c["L"]
        ne = np.fromfile(Path(a.rust) / f"{name}.{block}.f64")
        sp, rt, nn = c["tgt"][L:], c["rt"][L:], ne[L:]
        r = sc.get((block, name), {})
        notes = (f"Against ngspice: ESR {r.get('rt_esr_db', float('nan')):+.1f} dB current, "
                 f"{r.get('neural_esr_db', float('nan')):+.1f} dB corrected; MR-STFT {r.get('rt_mr_stft_db', float('nan')):.2f} dB current, "
                 f"{r.get('neural_mr_stft_db', float('nan')):.2f} dB corrected.")
        clips.append({"title": title, "subtitle": f"{sub} (frozen holdout, {block})", "notes": notes, "tracks": [
            {"label": "SPICE", "key": "spice", "samples": tile(sp)},
            {"label": "Current analytical", "key": "analytic", "samples": tile(rt)},
            {"label": "Grey-box neural", "key": "neural", "samples": tile(nn)},
        ]})
    intro = ("<p>IF-20 (Korg-35 and LM13600 filters, ESP): ngspice 47, the current real-time HI model, and the model with its "
             "SPICE-trained residual corrector, on corners of the frozen holdout that training never saw. Each holdout clip is "
             "0.2 s long and plays five times with short gaps. Switch tracks while playing; the three are time-aligned and "
             "share one gain per clip.</p><p>The analytical model is already close to ngspice on most corners, so differences "
             "are small; the self-oscillation pitch is the model's own and the corrector does not change it.</p>")
    p = listen_page.build(a.out, "IF-20 SPICE vs analytical vs grey-box neural", intro, clips)
    print(p)


if __name__ == "__main__":
    main()
