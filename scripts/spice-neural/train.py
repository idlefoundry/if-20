#!/usr/bin/env python3
"""Train the four correctors (`rev1`, `rev2`, `esp_amp`, `esp_bpf`) on the TRAIN split.

    python3 train.py --dataset DIR --out models/ [--blocks rev1,rev2,esp_amp,esp_bpf] [--steps 3000] [--seeds 1]

Three training corners per block are set aside as validation for choosing the step (the frozen
holdout is never read); the untrained corrector (exactly the analytical path) is a candidate, so a
corrector that never beats it on validation ships as the identity.

Loss, over each clip after its 20 ms of silence, float64:
- per-corner ESR in decades, `log10(ESR)`, averaged over the PHASE-LOCKED corners: those whose
  analytical path is already within -6 dB ESR of ngspice. Most corners are at -20 to -45 dB, and a
  plain mean ESR would be dominated by the few self-oscillating ones;
- 0.5 x multi-resolution log-STFT over every corner. Self-oscillating corners (analytical ESR above
  -6 dB: the oscillation runs free of the input, so its phase is not comparable sample by sample)
  are judged on the spectrum only;
- 1e-3 L2 on the hypernet's taps.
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


LOCK_DB = -6.0


def locked_mask(data, k0, dev):
    """Corners whose analytical path is within LOCK_DB of ngspice (TRAIN data only)."""
    _, _, rt, tg = data
    e = ((rt[:, k0:] - tg[:, k0:]) ** 2).sum(1) / (tg[:, k0:] ** 2).sum(1).clamp_min(1e-9)
    return (10 * torch.log10(e) < LOCK_DB).to(torch.float64)


def loss_of(model, data, L, bound, k0, lock):
    kn, x, rt, tg = data
    y = model(kn, x, rt, L, bound)
    y, tg = y[:, k0:], tg[:, k0:]
    e = ((y - tg) ** 2).sum(1) / (tg ** 2).sum(1).clamp_min(1e-12)
    le = (torch.log10(e.clamp_min(1e-12)) * lock).sum() / lock.sum().clamp_min(1.0)
    esr = (e * lock).sum() / lock.sum().clamp_min(1.0)
    return le + 0.5 * mrstft(y, tg), esr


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
    lf, lv_ = locked_mask(df, k0, dev), locked_mask(dv, k0, dev)
    m = C.make_torch(torch).to(dev).double()
    opt = torch.optim.Adam(m.parameters(), lr=2e-3)
    log = []
    t0 = time.time()
    with torch.no_grad():
        base_v = float(loss_of(m, dv, L, bound, k0, lv_)[0])
    best = (base_v, m.export(), -1)  # the identity (analytical path) is a candidate
    for s in range(steps):
        l, esr = loss_of(m, df, L, bound, k0, lf)
        h = torch.tanh(m.l2(torch.tanh(m.l1(df[0]))))
        reg = 1e-3 * ((0.1 * m.l3(h)) ** 2).sum(1).mean()
        opt.zero_grad()
        (l + reg).backward()
        torch.nn.utils.clip_grad_norm_(m.parameters(), 1.0)
        opt.step()
        if s % 25 == 0 or s == steps - 1:
            with torch.no_grad():
                lv, ev = loss_of(m, dv, L, bound, k0, lv_)
            lv = float(lv)
            if lv < best[0]:
                best = (lv, m.export(), s)
            if s % 250 == 0 or s == steps - 1:
                rec = dict(step=s, train=float(l.detach()), train_esr_db=10 * math.log10(float(esr)), val=lv,
                           val_esr_db=10 * math.log10(float(ev)), s=round(time.time() - t0, 1))
                log.append(rec)
                print(block, rec, flush=True)
    return best[1], {"block": block, "seed": seed, "locked_fit": int(lf.sum()), "locked_val": int(lv_.sum()),
                     "val_loss_untrained": base_v, "val_loss_best": best[0], "best_step": best[2],
                     "fit": [c["name"] for c in fit], "val": [c["name"] for c in val], "latency": L, "bound": bound,
                     "log": log, "seconds": time.time() - t0}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--dataset", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--blocks", default="rev1,rev2,esp_amp,esp_bpf")
    ap.add_argument("--steps", type=int, default=3000)
    ap.add_argument("--seeds", type=int, default=1, help="restarts per block; the lowest VALIDATION loss wins")
    ap.add_argument("--device", default="cuda" if torch.cuda.is_available() else "cpu")
    a = ap.parse_args()
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    logs = []
    for b in a.blocks.split(","):
        runs = [train_block(b, a.dataset, a.steps, a.device, seed=sd) for sd in range(a.seeds)]
        w, lg = min(runs, key=lambda r: r[1]["val_loss_best"])
        lg["seed_val_losses"] = [r[1]["val_loss_best"] for r in runs]
        (out / f"{b}.json").write_text(json.dumps({k: v.tolist() for k, v in w.items()}))
        logs.append(lg)
        (out / "train_log.json").write_text(json.dumps(logs, indent=1))


if __name__ == "__main__":
    main()
