#!/usr/bin/env python3
"""
Resolution-independent lighting & directional shadow calibration for the MS-20 Cycles VST pack.
Reads exact face dimensions, cell sizes, and anchors from vst-pack/manifest.json so it works
at 2400x778, native 4K 3840x1245, or any higher resolution.
"""
import json
import shutil
from pathlib import Path
import numpy as np
from PIL import Image

ROOT = Path("/Users/idlewile/Code/MS20 Reference 2026-11-06/ms20-3d-ui")
PACK = ROOT / "vst-pack"
RAW = ROOT / "vst-pack-raw"
RAW.mkdir(exist_ok=True)


def smoothstep(t: np.ndarray) -> np.ndarray:
    t = np.clip(t, 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def srgb_to_linear(x: np.ndarray) -> np.ndarray:
    return np.where(x <= 0.04045, x / 12.92, ((x + 0.055) / 1.055) ** 2.4)


def linear_to_srgb(x: np.ndarray) -> np.ndarray:
    x = np.clip(x, 0.0, 1.0)
    return np.where(x <= 0.0031308, x * 12.92, 1.055 * (x ** (1.0 / 2.4)) - 0.055)


def ensure_raw_backup(filename: str) -> Path:
    src = PACK / filename
    raw = RAW / filename
    if not raw.exists():
        shutil.copy2(src, raw)
    else:
        # If resolution changed (e.g., 2400 -> 3840 4K upgrade), refresh raw backup
        with Image.open(src) as a, Image.open(raw) as b:
            if a.size != b.size:
                shutil.copy2(src, raw)
    return raw


def calibrate_face(manifest: dict):
    raw = ensure_raw_backup("face-3d.png")
    src = PACK / "face-3d.png"

    im = Image.open(raw).convert("RGB")
    arr = np.array(im, dtype=np.float32) / 255.0
    H, W, _ = arr.shape
    lin = srgb_to_linear(arr)

    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
    u = xx / max(1.0, W - 1.0)
    v = yy / max(1.0, H - 1.0)

    luma = 0.2126 * lin[:, :, 0] + 0.7152 * lin[:, :, 1] + 0.0722 * lin[:, :, 2]
    is_steel = 1.0 - smoothstep((luma - 0.11) / 0.14)

    # Measure raw left vs right median steel luminance so calibration adapts to the Cycles rig
    raw_u8 = np.clip(np.round(arr * 255.0), 0, 255)
    left_med = float(np.median(raw_u8[int(H * 0.25) : int(H * 0.34), int(W * 0.04) : int(W * 0.08)]))
    right_med = float(np.median(raw_u8[int(H * 0.25) : int(H * 0.34), int(W * 0.90) : int(W * 0.96)]))
    # Target rich powder-coated steel: ~58 sRGB on left -> ~41 sRGB on right
    left_lin_ratio = float(srgb_to_linear(np.array([58.0 / 255.0]))[0] / max(1e-4, srgb_to_linear(np.array([left_med / 255.0]))[0]))
    right_lin_ratio = float(srgb_to_linear(np.array([41.0 / 255.0]))[0] / max(1e-4, srgb_to_linear(np.array([right_med / 255.0]))[0]))

    steel_gain = (left_lin_ratio + (right_lin_ratio - left_lin_ratio) * (u ** 0.85)) * (0.95 + 0.07 * v)
    accent_gain = 0.97 + 0.04 * (1.0 - u)
    gain = steel_gain * is_steel + accent_gain * (1.0 - is_steel)

    out_lin = lin * gain[:, :, None]
    out_srgb = np.clip(np.round(linear_to_srgb(out_lin) * 255.0), 0.0, 255.0).astype(np.uint8)
    Image.fromarray(out_srgb, mode="RGB").save(src, optimize=True)

    vals = []
    for frac in [0.05, 0.21, 0.42, 0.62, 0.83, 0.95]:
        x = int(W * frac)
        vals.append(f"u={frac:.2f}:{np.median(out_srgb[int(H*0.25):int(H*0.33), x:x+max(20,W//60)]):.1f}")
    print(f"Calibrated face-3d.png ({W}x{H}, raw L={left_med:.1f} R={right_med:.1f}):", "  ".join(vals))


BASE_SPRITES = {
    "knob_large": dict(body_r=48.1, veil=18.0, shift=(9.0, 11.0), r_inner=46.5, rx=65.0, ry=65.0, border_pad=8.0, lit_gain=0.20, shadow_gain=0.52),
    "knob_large_detent": dict(body_r=48.1, veil=18.0, shift=(9.0, 11.0), r_inner=46.5, rx=65.0, ry=65.0, border_pad=8.0, lit_gain=0.20, shadow_gain=0.52),
    "knob_small": dict(body_r=37.2, veil=18.0, shift=(7.0, 8.5), r_inner=36.0, rx=51.0, ry=51.0, border_pad=7.0, lit_gain=0.20, shadow_gain=0.50),
    "slide_switch": dict(body_r=26.0, veil=10.0, shift=(3.0, 3.5), r_inner=24.0, rx=28.0, ry=40.0, border_pad=4.0, lit_gain=0.28, shadow_gain=0.50),
    "trig_button": dict(body_r=21.5, veil=12.0, shift=(3.0, 3.5), r_inner=20.0, rx=27.0, ry=27.0, border_pad=4.0, lit_gain=0.28, shadow_gain=0.50),
    "patch_plugs": dict(body_r=21.0, veil=14.0, shift=(5.0, 6.0), r_inner=19.5, rx=29.0, ry=29.0, border_pad=5.0, lit_gain=0.22, shadow_gain=0.55),
}


def clean_sheet(key: str, meta: dict, cfg: dict, s: float):
    filename = meta["file"]
    raw_path = ensure_raw_backup(filename)
    src_path = PACK / filename

    im = Image.open(raw_path).convert("RGBA")
    arr = np.array(im, dtype=np.float32)
    H, W, _ = arr.shape
    cw, ch = int(meta["cell_w"]), int(meta["cell_h"])
    cols = W // cw
    rows = H // ch

    yy, xx = np.mgrid[0:ch, 0:cw].astype(np.float32)
    ax, ay = float(meta["anchor"][0]), float(meta["anchor"][1])
    dx = xx - ax
    dy = yy - ay
    r_body_dist = np.hypot(dx, dy)

    body_r = cfg["body_r"] * s
    sx, sy = ax + cfg["shift"][0] * s, ay + cfg["shift"][1] * s
    rx, ry = cfg["rx"] * s, cfg["ry"] * s
    r_inner = cfg["r_inner"] * s
    bp = cfg["border_pad"] * s

    e_dist = np.hypot((xx - sx) / rx, (yy - sy) / ry)
    inner_norm = r_inner / min(rx, ry)
    t_rad = (1.0 - e_dist) / max(1e-4, 1.0 - inner_norm)
    rad_mask = smoothstep(t_rad) ** 1.55

    dir_cos = (dx * 0.60 + dy * 0.80) / np.maximum(1.0, r_body_dist)
    dir_t = smoothstep((dir_cos + 0.35) / 1.15)
    dir_gain = cfg["lit_gain"] * (1.0 - dir_t) + cfg["shadow_gain"] * dir_t

    bx = np.minimum(xx, (cw - 1) - xx) / bp
    by = np.minimum(yy, (ch - 1) - yy) / bp
    border_mask = smoothstep(bx) * smoothstep(by)

    shadow_mask = rad_mask * border_mask * dir_gain
    body_blend = smoothstep((r_body_dist - (body_r - 1.5 * s)) / (3.0 * s))

    veil = cfg["veil"]
    for r in range(rows):
        for c in range(cols):
            y0, x0 = r * ch, c * cw
            cell = arr[y0 : y0 + ch, x0 : x0 + cw]
            a = cell[:, :, 3]
            a_no_veil = np.maximum(0.0, (a - veil) * (255.0 / (255.0 - veil)))
            a_shadow = a_no_veil * shadow_mask
            is_ext = np.where(a >= 245.0, 0.0, body_blend)
            a_new = a * (1.0 - is_ext) + a_shadow * is_ext
            cell[:, :, 3] = np.clip(np.round(a_new), 0.0, 255.0)
            zero = cell[:, :, 3] <= 0.5
            cell[zero, :3] = 0.0
            arr[y0 : y0 + ch, x0 : x0 + cw] = cell

    Image.fromarray(arr.astype(np.uint8), mode="RGBA").save(src_path, optimize=True)
    cell0 = arr[:ch, :cw, 3]
    bmax = max(cell0[0, :].max(), cell0[-1, :].max(), cell0[:, 0].max(), cell0[:, -1].max())
    print(f"Cleaned {filename} ({cw}x{ch} x {cols*rows}, scale={s:.2f}): border max={bmax:.0f}")


if __name__ == "__main__":
    manifest = json.loads((PACK / "manifest.json").read_text())
    scale = manifest["face"]["w"] / 2400.0
    calibrate_face(manifest)
    for key, cfg in BASE_SPRITES.items():
        if key in manifest["sprites"]:
            clean_sheet(key, manifest["sprites"][key], cfg, scale)
