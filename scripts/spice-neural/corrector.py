"""The SPICE-to-neural residual corrector (`docs/spice-neural.md`): a bounded, causal,
knob-conditioned correction of the real-time HI model's output towards ngspice 47.

    y[n] = rt[n] + B isru(r[n] / B)
    r[n] = sum_j a_j rt[n-j] + sum_j b_j x[n-L-j] + g sum_i w2_i (isru(W1 u + b1)_i - isru(b1_i))
    u    = [rt[n] / 4, rt[n-1] / 4, x[n-L] / 2]          (each clamped to +-8)

`rt` is the model's output (SIGNAL OUT for the filters, AMP OUT or band-pass OUT for the ESP),
`x` the block's input, `L` the model's latency in samples. The taps `a`, `b` and the gain `g`
come from a hypernet of the block's four knobs (evaluated when a knob moves, never per sample);
the MLP's weights are global. `isru(v) = v / sqrt(1 + v^2)`; `B` bounds the correction. The
corrector is exactly zero when `rt` and `x` are zero.

`Corrector` (torch) trains; `reference` (numpy float64, a per-sample loop) is the time-domain
twin of the Rust corrector (`crates/ms20/src/hi/neural.rs`).
"""

from __future__ import annotations

import json
import math
from pathlib import Path

import numpy as np

SR = 48000.0
K = 16
NL_H = 8
HYP_H = 16
KNOBS = 4
P_OUT = 2 * K + 1
B_BOUND = {"rev1": 1.0, "rev2": 1.0, "esp_amp": 1.0, "esp_bpf": 1.0}
CLAMP = 8.0


def isru(v):
    return v / np.sqrt(1.0 + v * v)


# ------------------------------------------------------------------------------------------------
# Data
# ------------------------------------------------------------------------------------------------


def spice_at_48k(st: np.ndarray, sy: np.ndarray, n: int) -> np.ndarray:
    """ngspice's non-uniform transient onto the 48 kHz grid: linear interpolation at 384 kHz
    (its steps are at most 1 or 2 us), then a polyphase anti-alias decimation by 8."""
    from scipy.signal import resample_poly

    tg = np.arange(int(round(st[-1] * 384000.0)) + 1) / 384000.0
    y = resample_poly(np.interp(tg, st, sy), 1, 8)
    out = np.zeros(n)
    m = min(n, len(y))
    out[:m] = y[:m]
    return out


def spice_target_48k(base, n, second=False):
    """ngspice's output at 48 kHz (`spice_at_48k`), cached beside the traces as `.y48`/`.y48b`
    so a training machine needs only the cache, never the raw ngspice time points."""
    cache = Path(str(base) + (".y48b" if second else ".y48"))
    if cache.exists():
        y = np.fromfile(cache)
        if len(y) == n:
            return y
    st = np.fromfile(str(base) + ".st")
    sy = np.fromfile(str(base) + (".sy2" if second else ".sy"))
    y = spice_at_48k(st, sy, n)
    y.tofile(cache)
    return y


def load_block(dataset: str | Path, block: str, split: str | None = None):
    """Corners of one corrector block: `rev1`, `rev2`, `esp_amp` or `esp_bpf`."""
    root = Path(dataset)
    man = json.loads((root / "manifest.json").read_text())
    src = "esp" if block.startswith("esp") else block
    out = []
    for e in man["entries"]:
        if e["block"] != src or (split and e["split"] != split):
            continue
        b = root / e["base"]
        x = np.fromfile(str(b) + ".x")
        n = len(x)
        two = block == "esp_bpf"
        rt = np.fromfile(str(b) + (".rt2" if two else ".rt"))
        y = spice_target_48k(b, n, two)
        L = int(round(e["latency"]))
        # The corrector's target at output sample n is ngspice at n - L.
        tgt = np.zeros(n)
        tgt[L:] = y[: n - L]
        out.append({"name": e["name"], "split": e["split"], "knobs": np.array(e["knobs"], dtype=np.float64),
                    "x": x, "rt": rt, "tgt": tgt, "L": L, "stim": e["stim"], "amp": e["amp"], "entry": e})
    return out


# ------------------------------------------------------------------------------------------------
# Reference (numpy float64, per sample)
# ------------------------------------------------------------------------------------------------


def hyper_np(w, knobs):
    h = np.tanh(w["w1"] @ knobs + w["b1"])
    h = np.tanh(w["w2"] @ h + w["b2"])
    return 0.1 * (w["w3"] @ h + w["b3"])


def reference(w, knobs: np.ndarray, x: np.ndarray, rt: np.ndarray, L: int, bound: float) -> np.ndarray:
    raw = hyper_np(w, np.clip(knobs, 0.0, 1.0))
    a, b, g = raw[:K], raw[K:2 * K], raw[2 * K]
    rest = float(np.sum(w["nl_w2"] * isru(w["nl_b1"])))
    n = len(x)
    y = np.empty(n)
    rth = np.zeros(K)
    xh = np.zeros(L + K)
    for i in range(n):
        rth[1:] = rth[:-1]
        rth[0] = min(max(rt[i], -1e3), 1e3)
        xh[1:] = xh[:-1]
        xh[0] = min(max(x[i], -1e3), 1e3)
        lin = 0.0
        for j in range(K):
            lin += a[j] * rth[j]
        for j in range(K):
            lin += b[j] * xh[L + j]
        u0 = min(max(rth[0] / 4.0, -CLAMP), CLAMP)
        u1 = min(max(rth[1] / 4.0, -CLAMP), CLAMP)
        u2 = min(max(xh[L] / 2.0, -CLAMP), CLAMP)
        nl = -rest
        for h in range(NL_H):
            pre = w["nl_w1"][h, 0] * u0 + w["nl_w1"][h, 1] * u1 + w["nl_w1"][h, 2] * u2 + w["nl_b1"][h]
            nl += w["nl_w2"][h] * (pre / math.sqrt(1.0 + pre * pre))
        r = lin + g * nl
        y[i] = rth[0] + bound * (r / bound) / math.sqrt(1.0 + (r / bound) ** 2)
    return y


# ------------------------------------------------------------------------------------------------
# Torch
# ------------------------------------------------------------------------------------------------


def make_torch(torch):
    nn = torch.nn

    class Corrector(nn.Module):
        def __init__(self):
            super().__init__()
            self.l1 = nn.Linear(KNOBS, HYP_H)
            self.l2 = nn.Linear(HYP_H, HYP_H)
            self.l3 = nn.Linear(HYP_H, P_OUT)
            nn.init.zeros_(self.l3.weight)
            nn.init.zeros_(self.l3.bias)
            self.nl_w1 = nn.Parameter(0.5 * torch.randn(NL_H, 3))
            self.nl_b1 = nn.Parameter(0.2 * torch.randn(NL_H))
            self.nl_w2 = nn.Parameter(torch.zeros(NL_H))

        def export(self):
            ws = {"w1": self.l1.weight, "b1": self.l1.bias, "w2": self.l2.weight, "b2": self.l2.bias,
                  "w3": self.l3.weight, "b3": self.l3.bias, "nl_w1": self.nl_w1, "nl_b1": self.nl_b1, "nl_w2": self.nl_w2}
            return {k: v.detach().double().cpu().numpy().copy() for k, v in ws.items()}

        def forward(self, knobs, x, rt, L, bound):
            """`knobs [B, 4]`, `x`, `rt [B, n]` -> `[B, n]` (one latency `L` per batch)."""
            h = torch.tanh(self.l1(knobs.clamp(0.0, 1.0)))
            h = torch.tanh(self.l2(h))
            raw = 0.1 * self.l3(h)
            a, b, g = raw[:, :K], raw[:, K:2 * K], raw[:, 2 * K]
            Bn, n = rt.shape
            rtc = rt.clamp(-1e3, 1e3)
            xc = x.clamp(-1e3, 1e3)
            rp = torch.nn.functional.pad(rtc, (K - 1, 0))
            xp = torch.nn.functional.pad(xc, (L + K - 1, 0))[:, : n + K - 1]
            # lin[n] = sum_j a_j rt[n-j] + b_j x[n-L-j]
            ur = rp.unfold(1, K, 1).flip(-1)  # [B, n, K], index j = rt[n-j]
            ux = xp.unfold(1, K, 1).flip(-1)
            lin = (ur * a[:, None, :]).sum(-1) + (ux * b[:, None, :]).sum(-1)
            u0 = (rtc / 4.0).clamp(-8.0, 8.0)
            u1 = (torch.nn.functional.pad(rtc, (1, 0))[:, :n] / 4.0).clamp(-8.0, 8.0)
            u2 = (torch.nn.functional.pad(xc, (L, 0))[:, :n] / 2.0).clamp(-8.0, 8.0)
            pre = u0[..., None] * self.nl_w1[:, 0] + u1[..., None] * self.nl_w1[:, 1] + u2[..., None] * self.nl_w1[:, 2] + self.nl_b1
            act = pre / torch.sqrt(1.0 + pre * pre)
            rest = (self.nl_w2 * (self.nl_b1 / torch.sqrt(1.0 + self.nl_b1 ** 2))).sum()
            nl = act @ self.nl_w2 - rest
            r = lin + g[:, None] * nl
            q = r / bound
            return rtc + bound * q / torch.sqrt(1.0 + q * q)

    return Corrector()
