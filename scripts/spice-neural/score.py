#!/usr/bin/env python3
"""The frozen-holdout scorecard: ngspice 47 vs the current real-time HI model vs the model with
its SPICE-to-neural corrector (Rust), and the Python reference's parity with the Rust render.

    python3 score.py --dataset DIR --rust DIR --models DIR [--bench bench.json] --out scorecard.json

Each clip is compared from 20 ms after its silent lead (both signals at the model's latency).
Metrics: multi-resolution STFT log-magnitude error (dB, bins within 50 dB of the peak), ESR (dB),
mean (DC) error (mV), third-octave band error (dB, bands within 40 dB of the peak), THD error (dB:
harmonics 2 to 10 over the fundamental, single-pitch periodic clips), and on the self-oscillation
clip (a click into PEAK 1) the ringing's pitch (cents) and level (dB) after the click.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
from pathlib import Path

import numpy as np
from scipy.signal import stft

import corrector as C

SR = 48000


def mr_stft_db(yp, yr):
    errs = []
    for n_fft in (256, 512, 1024, 2048):
        hop = n_fft // 4
        _, _, sp = stft(yp, fs=SR, nperseg=n_fft, noverlap=n_fft - hop, boundary=None)
        _, _, sr = stft(yr, fs=SR, nperseg=n_fft, noverlap=n_fft - hop, boundary=None)
        mp, mr = np.abs(sp), np.abs(sr)
        peak = float(mr.max())
        if peak < 1e-12:
            continue
        floor = peak * 10 ** (-50 / 20)
        m = mr >= floor
        eps = floor * 0.1
        errs.append(float(np.mean(np.abs(20 * np.log10(mp[m] + eps) - 20 * np.log10(mr[m] + eps)))))
    return float(np.mean(errs))


def esr_db(yp, yr):
    return 10 * math.log10(max(float(np.sum((yp - yr) ** 2)), 1e-24) / (float(np.sum(yr ** 2)) + 1e-24))


def band_db(yp, yr, range_db=40.0):
    n = len(yr)
    nfft = 1 << int(math.ceil(math.log2(n)))
    P = np.abs(np.fft.rfft(yp * np.hanning(n), nfft)) ** 2
    R = np.abs(np.fft.rfft(yr * np.hanning(n), nfft)) ** 2
    f = np.fft.rfftfreq(nfft, 1 / SR)
    bp, br = [], []
    for i in range(14, 44):
        fc = 10 ** (i / 10)
        m = (f >= fc * 2 ** (-1 / 6)) & (f < fc * 2 ** (1 / 6))
        if fc > 0.45 * SR or not m.any():
            continue
        bp.append(10 * math.log10(P[m].sum() + 1e-30))
        br.append(10 * math.log10(R[m].sum() + 1e-30))
    bp, br = np.array(bp), np.array(br)
    m = br > br.max() - range_db
    return float(np.mean(np.abs(bp[m] - br[m])))


def thd_db(y, f0):
    n = len(y)
    nfft = 1 << (int(math.ceil(math.log2(n))) + 2)
    P = np.abs(np.fft.rfft(y * np.hanning(n), nfft)) ** 2
    f = np.fft.rfftfreq(nfft, 1 / SR)

    def band(k):
        m = (f > (k - 0.3) * f0) & (f < (k + 0.3) * f0)
        return P[m].sum()

    fund = band(1)
    harm = sum(band(k) for k in range(2, 11) if (k + 0.3) * f0 < 0.45 * SR)
    return 10 * math.log10((harm + 1e-30) / (fund + 1e-30))


def ring(y):
    """The ringing's pitch (Hz, a parabolic-interpolated FFT peak) and RMS level (dB)."""
    n = len(y)
    nfft = 1 << (int(math.ceil(math.log2(n))) + 3)
    P = np.abs(np.fft.rfft(y * np.hanning(n), nfft))
    f = np.fft.rfftfreq(nfft, 1 / SR)
    i = int(np.argmax(P[5:])) + 5
    a, b, c = np.log(P[i - 1] + 1e-30), np.log(P[i] + 1e-30), np.log(P[i + 1] + 1e-30)
    d = 0.5 * (a - c) / (a - 2 * b + c)
    return (f[i] + d * (f[1] - f[0])), 20 * math.log10(float(np.sqrt(np.mean(y ** 2))) + 1e-30)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--dataset", required=True)
    ap.add_argument("--rust", required=True)
    ap.add_argument("--models", required=True)
    ap.add_argument("--bench")
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    man = json.loads((Path(a.dataset) / "manifest.json").read_text())
    rows, parity = [], {}
    for block in ("rev1", "rev2", "esp_amp", "esp_bpf"):
        w = {k: np.array(v) for k, v in json.loads((Path(a.models) / f"{block}.json").read_text()).items()}
        for c in C.load_block(a.dataset, block, "holdout"):
            rs = np.fromfile(Path(a.rust) / f"{c['name']}.{block}.f64")
            py = C.reference(w, c["knobs"], c["x"], c["rt"], c["L"], C.B_BOUND[block])
            par = float(np.max(np.abs(py - rs)))
            parity[block] = max(parity.get(block, 0.0), par)
            k0 = c["L"] + int(0.04 * SR)
            ref = c["tgt"][k0:]
            row = {"name": c["name"], "block": block, "stim": c["stim"], "amp": c["amp"], "knobs": c["knobs"].tolist(), "parity": par}
            for tag, y in (("rt", c["rt"][k0:]), ("neural", rs[k0:])):
                row[f"{tag}_mr_stft_db"] = mr_stft_db(y, ref)
                row[f"{tag}_esr_db"] = esr_db(y, ref)
                row[f"{tag}_dc_mv"] = 1000 * abs(float(np.mean(y) - np.mean(ref)))
                row[f"{tag}_band_db"] = band_db(y, ref)
                st = c["stim"]
                if st.startswith("saw") or st.startswith("sq"):
                    f0 = float(st[3:] if st.startswith("saw") else st[2:])
                    row[f"{tag}_thd_err_db"] = abs(thd_db(y, f0) - thd_db(ref, f0))
                if st == "kick":
                    tail = slice(int(0.03 * SR), None)
                    fr, lr = ring(ref[tail])
                    fy, ly = ring(y[tail])
                    row[f"{tag}_selfosc_cents"] = abs(1200 * math.log2(fy / fr))
                    row[f"{tag}_selfosc_level_db"] = abs(ly - lr)
                    row["selfosc_ref_hz"] = fr
            rows.append(row)
            print(block, c["name"], {k: round(v, 2) for k, v in row.items() if isinstance(v, float)}, flush=True)
    agg = {}
    for block in ("rev1", "rev2", "esp_amp", "esp_bpf"):
        rr = [r for r in rows if r["block"] == block]
        g = {"n": len(rr), "parity_max": parity.get(block)}
        for k in rr[0]:
            if k.startswith("rt_") or k.startswith("neural_"):
                vals = [r[k] for r in rr if k in r and math.isfinite(r[k])]
                g[k] = float(np.mean(vals)) if vals else None
        agg[block] = g
    bench = json.loads(Path(a.bench).read_text()) if a.bench else None
    hold = "\n".join(sorted(f"{e['name']}:{e['sha256']}" for e in man["entries"] if e["split"] == "holdout"))
    out = {"holdout_sha256": man["holdout_sha256"], "recomputed_holdout_sha256": hashlib.sha256(hold.encode()).hexdigest(),
           "per_block": agg, "rows": rows, "bench": bench}
    Path(a.out).write_text(json.dumps(out, indent=1))
    print("| Block | N | Model | MR-STFT (dB) | ESR (dB) | DC (mV) | 1/3-oct (dB) | THD err (dB) | Self-osc pitch (cents) | Self-osc level (dB) |")
    for b, g in agg.items():
        for tag in ("rt", "neural"):
            fmt = lambda k: "-" if g.get(f"{tag}_{k}") is None else f"{g[f'{tag}_{k}']:.2f}"  # noqa: E731
            print(f"| {b} | {g['n']} | {tag} | {fmt('mr_stft_db')} | {fmt('esr_db')} | {fmt('dc_mv')} | {fmt('band_db')} | {fmt('thd_err_db')} | {fmt('selfosc_cents')} | {fmt('selfosc_level_db')} |")
    print("parity", parity)


if __name__ == "__main__":
    main()
