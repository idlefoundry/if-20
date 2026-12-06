#!/usr/bin/env python3
"""Build native 5570x1789 PBR faceplate textures with IDLE FOUNDRY hardware silkscreen."""
import os

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont
from pathlib import Path

ROOT = Path(os.environ.get("MS20_ROOT", Path(__file__).resolve().parents[1]))
RAW = ROOT / "textures" / "silkscreen_raw_2x.png"
OUT = ROOT / "textures"

# Faceplate bounds in 2x SVG coordinates (70.5..2855.5, 24.5..919.0) -> native 5570x1789
X0, Y0, X1, Y1 = 141, 49, 5711, 1838
TARGET_W, TARGET_H = X1 - X0, Y1 - Y0

raw = Image.open(RAW).convert("L")
crop = raw.crop((X0, Y0, X1, Y1)).copy()

# Replace MIDI IN label with a clean silkscreen "IDLE FOUNDRY" nameplate centered in the bay
# Bay inner boundaries: x in [2267, 3020] (cx=2643.5), y in [21, 398] (cy=209.5)
draw = ImageDraw.Draw(crop)
draw.rectangle([2288, 42, 2998, 378], fill=255)

font_candidates = [
    "/System/Library/Fonts/Supplemental/DIN Alternate Bold.ttf",
    "/System/Library/Fonts/Supplemental/Arial Narrow Bold.ttf",
    "/System/Library/Fonts/HelveticaNeue.ttc",
]
font_path = next((p for p in font_candidates if Path(p).exists()), None)
font = ImageFont.truetype(font_path, 76) if font_path else ImageFont.load_default(size=76)

text = "IDLE FOUNDRY"
tracking = 9.0  # architectural hardware silkscreen letter-spacing
glyph_widths = [draw.textlength(ch, font=font) for ch in text]
total_w = sum(glyph_widths) + tracking * (len(text) - 1)
bbox = draw.textbbox((0, 0), text, font=font)
text_h = bbox[3] - bbox[1]

cx = (2267.0 + 3020.0) * 0.5
cy = (21.0 + 398.0) * 0.5
tx = cx - total_w * 0.5
ty = cy - text_h * 0.5 - bbox[1]

for ch, gw in zip(text, glyph_widths):
    draw.text((tx, ty), ch, fill=0, font=font)
    tx += gw + tracking

# Ink mask: black on white in raw -> 1.0 where silkscreen ink is, 0.0 on panel metal
ink = np.clip((255.0 - np.asarray(crop, dtype=np.float32)) / 255.0, 0.0, 1.0)
ink = np.clip(ink * 1.12, 0.0, 1.0)

rng = np.random.default_rng(20261123)
h, w = TARGET_H, TARGET_W
n_fine = rng.normal(0.0, 1.0, (h, w)).astype(np.float32)
n_coarse_small = rng.normal(0.0, 1.0, (h // 3, w // 3)).astype(np.float32)
n_coarse = np.asarray(
    Image.fromarray(np.clip(n_coarse_small * 40 + 128, 0, 255).astype(np.uint8))
    .resize((w, h), Image.Resampling.BILINEAR)
    .filter(ImageFilter.GaussianBlur(radius=1.0)),
    dtype=np.float32,
)
n_coarse = (n_coarse - 128.0) / 40.0
grain = 0.65 * n_fine + 0.35 * n_coarse

yy = np.linspace(-1.0, 1.0, h, dtype=np.float32)[:, None]
xx = np.linspace(-1.0, 1.0, w, dtype=np.float32)[None, :]
vignette = 1.0 - 0.06 * (xx * xx * 0.6 + yy * yy * 0.4)

# Albedo: matte powder-coated charcoal-black steel (#191a1d) + warm ivory silkscreen (#f0ece2)
base_r = np.clip((24.0 + grain * 2.4) * vignette, 14.0, 40.0)
base_g = np.clip((25.0 + grain * 2.4) * vignette, 15.0, 41.0)
base_b = np.clip((27.0 + grain * 2.6) * vignette, 16.0, 44.0)

ink_r, ink_g, ink_b = 240.0, 236.0, 224.0
alb_r = base_r * (1.0 - ink) + ink_r * ink
alb_g = base_g * (1.0 - ink) + ink_g * ink
alb_b = base_b * (1.0 - ink) + ink_b * ink
albedo = np.stack([alb_r, alb_g, alb_b], axis=-1).clip(0, 255).astype(np.uint8)
Image.fromarray(albedo, mode="RGB").save(OUT / "panel_albedo.png", optimize=True)

# Roughness: powder-coated black steel ~0.50 with micro-variation, silkscreen ink smoother ~0.28
rough = (0.50 + grain * 0.045) * (1.0 - ink) + 0.28 * ink
rough_u8 = np.clip(rough * 255.0, 40, 210).astype(np.uint8)
Image.fromarray(rough_u8, mode="L").save(OUT / "panel_roughness.png", optimize=True)

# Bump / height: fine powder-coat grain + subtly raised silkscreen paint
bump = 0.48 + grain * 0.065 * (1.0 - ink * 0.7) + ink * 0.22
bump_u8 = np.clip(bump * 255.0, 0, 255).astype(np.uint8)
Image.fromarray(bump_u8, mode="L").save(OUT / "panel_bump.png", optimize=True)

# Save a quick preview crop of the IDLE FOUNDRY bay
Image.fromarray(albedo[0:520, 2180:3100], mode="RGB").save("/tmp/idle_foundry_bay_preview.png")
print("TEXTURES_BUILT:", TARGET_W, "x", TARGET_H, "font:", font_path)
