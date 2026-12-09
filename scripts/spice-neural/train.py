#!/usr/bin/env python3
"""Train the four correctors (`rev1`, `rev2`, `esp_amp`, `esp_bpf`) on the TRAIN split.

    python3 train.py --dataset DIR --out models/ [--blocks rev1,rev2,esp_amp,esp_bpf] [--steps 3000]

Three training corners per block are set aside as validation for choosing the step (the frozen
holdout is never read). Loss: ESR + 0.5 multi-resolution log-STFT + 1e-3 L2 on the hypernet's
taps, over each clip after its 20 ms of silence. float64.
"""

from __future__ import annotations

import argparse
import json
import math
import time
from pathlib import Path

import numpy as np
import torch

import corrector as C


def mrstft(y, t):
    loss = 0.0
    for nfft in (256, 1024, 4096):
        win = torch.hann_window(nfft, dtype=y.dtype, device=y.device)
        Y = torch.stft(y, nfft, nfft // 4, window=win, return_complex=True).abs()
        T = torch.stft(t, nfft, nfft // 4, window=win, return_complex=True).abs()
        loss = loss + (torch.log(Y + 1e-5) - torch.log(T + 1e-5)).abs().mean()
    return loss / 3.0


def batch(corners, dev):
    n = max(len(c["x"]) for c in corners)

    def pad(v):
        o = np.zeros(n)
        o[: len(v)] = v
        return o

    t = lambda k: torch.tensor(np.stack([pad(c[k]) for c in corners]), dtype=torch.float64, device=dev)  # noqa: E731
    return (torch.tensor(np.stack([c["knobs"] for c in corners]), dtype=torch.float64, device=dev), t("x"), t("rt"), t("tgt"))


def loss_of(model, data, L, bound, k0):
    kn, x, rt, tg = data
    y = model(kn, x, rt, L, bound)
    y, tg = y[:, k0:], tg[:, k0:]
    esr = (((y - tg) ** 2).sum(1) / (tg ** 2).sum(1).clamp_min(1e-9)).mean()
    return esr + 0.5 * mrstft(y, tg), esr


def train_block(block, dataset, steps, dev, seed=0):
    torch.manual_seed(seed)
    tr = C.load_block(dataset, block, "train")
    rng = np.random.default_rng(1234)
    idx = rng.permutation(len(tr))
    val = [tr[i] for i in idx[:3]]
    fit = [tr[i] for i in idx[3:]]
    L = tr[0]["L"]
    assert all(c["L"] == L for c in tr)
    bound = C.B_BOUND[block]
    k0 = L + int(0.02 * C.SR)
    df, dv = batch(fit, dev), batch(val, dev)
    m = C.make_torch(torch).to(dev).double()
    opt = torch.optim.Adam(m.parameters(), lr=2e-3)
    best = (math.inf, None, -1)
    log = []
    t0 = time.time()
    with torch.no_grad():
        base_v = float(loss_of(m, dv, L, bound, k0)[0])
    for s in range(steps):
        l, esr = loss_of(m, df, L, bound, k0)
        h = torch.tanh(m.l2(torch.tanh(m.l1(df[0]))))
        reg = 1e-3 * ((0.1 * m.l3(h)) ** 2).sum(1).mean()
        opt.zero_grad()
        (l + reg).backward()
        torch.nn.utils.clip_grad_norm_(m.parameters(), 1.0)
        opt.step()
        if s % 25 == 0 or s == steps - 1:
            with torch.no_grad():
                lv, ev = loss_of(m, dv, L, bound, k0)
            lv = float(lv)
            if lv < best[0]:
                best = (lv, m.export(), s)
            if s % 250 == 0 or s == steps - 1:
                rec = dict(step=s, train=float(l), train_esr_db=10 * math.log10(float(esr)), val=lv,
                           val_esr_db=10 * math.log10(float(ev)), s=round(time.time() - t0, 1))
                log.append(rec)
                print(block, rec, flush=True)
    return best[1], {"block": block, "val_loss_untrained": base_v, "val_loss_best": best[0], "best_step": best[2],
                     "fit": [c["name"] for c in fit], "val": [c["name"] for c in val], "latency": L, "bound": bound,
                     "log": log, "seconds": time.time() - t0}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--dataset", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--blocks", default="rev1,rev2,esp_amp,esp_bpf")
    ap.add_argument("--steps", type=int, default=3000)
    ap.add_argument("--device", default="cuda" if torch.cuda.is_available() else "cpu")
    a = ap.parse_args()
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    logs = []
    for b in a.blocks.split(","):
        w, lg = train_block(b, a.dataset, a.steps, a.device)
        (out / f"{b}.json").write_text(json.dumps({k: v.tolist() for k, v in w.items()}))
        logs.append(lg)
        (out / "train_log.json").write_text(json.dumps(logs, indent=1))


if __name__ == "__main__":
    main()
