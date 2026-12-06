#!/usr/bin/env python3
"""Generate & render the IF-20 LFO drawer: four CA-72-style LFO bays in the 1970s Korg MS-20
black crinkle steel chassis, Blender Cycles at native 4K (3840 x 900, the same height as the
OUTPUT and ARP drawers).

The panel is built exactly like build_output_panel.py (same ortho width, AgX look, exposure,
studio lights, steel PBR, ivory silkscreen, brushed side cheeks, Phillips screws and border), so
it stacks seamlessly under face-3d.png / bar-3d.png / output-face-3d.png.

Each bay (912 px wide) follows CA-72's 05-lfo.png drawer row for row:
  top    : curved-bezel CRT scope (552 x 215)       |  MODE (FREE RETRIG ENV), MONO under it
  middle : WAVEFORM (6 legends), RATE (.01 .. 50 Hz) with SYNC under it, PHASE (0 .. 360)
  bottom : FADE (OUT 10 .. OFF .. 10 IN SEC.)  |  OUT 3.5 mm jack -> MODULATES readout (420 x 74)
  footer : ON + bold "LFO n", then UNI REV CONT under the MODE column

Phases (the same split as build_output_panel.py):
  /opt/homebrew/bin/python3 build_lfo_panel.py --phase textures
  Blender --background --python build_lfo_panel.py -- --phase render
  /opt/homebrew/bin/python3 build_lfo_panel.py --phase post      (calibrate + manifest + preview)

Outputs:
  textures/lfo_{albedo,roughness,bump}.png
  vst-pack-raw/lfo-face-3d.png        (raw Cycles render)
  vst-pack/lfo-face-3d.png            (3840 x 900, steel calibrated L=58 / R=41)
  vst-pack/illum-btn-xs-atlas.png     (2 frames OFF / ON, 78 x 44 cap)
  vst-pack/lfo-manifest.json          (every control's 4K pixel coordinates)
  renders/if20-lfo-panel-preview.png  (visual QA composite)
"""
import json
import math
import os
import sys
import tempfile
from pathlib import Path

import numpy as np

PHASE = "all"
if "--phase" in sys.argv:
    idx = sys.argv.index("--phase")
    if idx + 1 < len(sys.argv):
        PHASE = sys.argv[idx + 1]

if PHASE in ("all", "render"):
    import bpy
    from mathutils import Vector

if PHASE in ("all", "textures", "post", "preview"):
    from PIL import Image, ImageDraw, ImageFilter, ImageFont

BLENDER_DIR = Path(__file__).resolve().parent
ROOT = Path(os.environ.get("MS20_ROOT", BLENDER_DIR.parent))
SPEC = (ROOT if "MS20_ROOT" in os.environ else BLENDER_DIR) / "spec.json"
ASSETS = ROOT / "assets"
TEXTURES = ROOT / "textures"
OUT = ROOT / "vst-pack"
RAW = ROOT / "vst-pack-raw"
OUT.mkdir(parents=True, exist_ok=True)

spec = json.loads(SPEC.read_text())

FACE_W = 3840
OUT_H = 900
ORTHO_W = 0.4270
PX_PER_M = FACE_W / ORTHO_W

SAMPLES_FACE = int(os.environ.get("MS20_SAMPLES_FACE", "64"))
SAMPLES_SPRITE = int(os.environ.get("MS20_SAMPLES_SPRITE", "32"))

FP_W_M = spec["faceplate_meters"]["width"]
ENC_W_M = spec["enclosure_meters"]["width"]
CHEEK_W_M = spec["enclosure_meters"]["cheek_width"]
OUT_H_M = OUT_H / PX_PER_M
OUT_FP_H_M = OUT_H_M - 0.0022

TEX_W = 5570
TEX_H = int(round(TEX_W * (OUT_FP_H_M / FP_W_M)))

# Illuminated button (xs): cap size and atlas cell, 4K px
BTN_XS_W, BTN_XS_H = 78, 44
BTN_XS_CELL = (120, 86)


def face_px_to_blender(px, py, total_h):
    bx = (px - FACE_W * 0.5) / PX_PER_M
    by = (total_h * 0.5 - py) / PX_PER_M
    return bx, by


def face_px_to_tex(px, py):
    bx, by = face_px_to_blender(px, py, OUT_H)
    u = bx / FP_W_M + 0.5
    v = 0.5 - by / OUT_FP_H_M
    return u * TEX_W, v * TEX_H


# ---------------------------------------------------------------------------
# Single source of truth: the LFO drawer's layout (4K panel pixels, 3840 x 900)
# ---------------------------------------------------------------------------
BORDER = [94, 28, 3743, 872]
BAY_W = 912
DIVIDERS = [BORDER[0] + BAY_W * k for k in (1, 2, 3)]  # 1006, 1918, 2830
SCREW_YS = (52.0, 848.0)

# Bay-local x; y is the panel's own.
SCREEN = (56, 68, 608, 283)           # CRT window, 552 x 215
COL_XS = (664.0, 752.0, 840.0)        # the right column (MODE row, and the footer pills under it)
MODE_LABEL_Y, MODE_Y, MONO_Y = 98.0, 146.0, 228.0
KNOB_Y = 446.0
KNOB_XS = (160.0, 456.0, 752.0)       # WAVEFORM, RATE, PHASE
FADE_X, FADE_Y = 160.0, 744.0
KNOB_NAME_DY = -115.0                 # names sit above the dials, as on CA-72
SYNC_X, SYNC_Y = 456.0, 572.0         # directly under RATE
JACK_X, JACK_Y = 360.0, 700.0
MOD_RECT = (462, 663, 882, 737)       # MODULATES readout, 420 x 74
LABEL_Y_JACKS = 629.0
FOOT_Y = 794.0
ON_X, TITLE_X = 360.0, 482.0

# Fractions of the dial for RATE's legends: CA-72's skewed RATE range (0.01..50 Hz, factor 0.2)
def rate_frac(hz):
    return ((hz - 0.01) / (50.0 - 0.01)) ** 0.2


# FADE: CA-72 symmetric cube law, 10 t^3 s each side of the centre
def fade_frac(sec):
    t = (abs(sec) / 10.0) ** (1.0 / 3.0)
    return 0.5 + math.copysign(0.5 * t, sec)


WAVE_ICONS = ["tri", "shark", "saw", "square", "wide", "narrow"]


def knob_specs(n, x0):
    lfo = f"lfo{n + 1}"
    return [
        {
            "id": f"{lfo}_wave", "kind": "wave", "name": "WAVEFORM", "sprite": "knob_small",
            "pos": [x0 + KNOB_XS[0], KNOB_Y], "hit_r": 62.0,
            "ticks": [[k / 5.0, WAVE_ICONS[k]] for k in range(6)], "minor": 0, "icons": True,
        },
        {
            "id": f"{lfo}_rate", "kind": "rate", "name": "RATE", "sprite": "knob_small",
            "pos": [x0 + KNOB_XS[1], KNOB_Y], "hit_r": 62.0,
            "ticks": [[0.0, ".01"], [rate_frac(0.1), ".1"], [rate_frac(1.0), "1"], [rate_frac(2.0), "2"],
                      [rate_frac(5.0), "5"], [rate_frac(10.0), "10"], [1.0, "50"]],
            "minor": 12, "under": "Hz",
        },
        {
            "id": f"{lfo}_phase", "kind": "phase", "name": "PHASE", "sprite": "knob_small",
            "pos": [x0 + KNOB_XS[2], KNOB_Y], "hit_r": 62.0,
            "ticks": [[0.0, "0"], [0.25, "90"], [0.5, "180"], [0.75, "270"], [1.0, "360"]], "minor": 8,
        },
        {
            "id": f"{lfo}_fade", "kind": "fade", "name": "FADE", "sprite": "knob_small",
            "pos": [x0 + FADE_X, FADE_Y], "hit_r": 62.0,
            "ticks": [[0.0, "10"], [fade_frac(-1.0), "1"], [0.5, "OFF"], [fade_frac(1.0), "1"], [1.0, "10"]],
            "words": [[-41.0, "OUT"], [41.0, "IN"]],
            "minor": 10, "under": "SEC.",
        },
    ]


def button_specs(n, x0):
    lfo = f"lfo{n + 1}"
    b = []
    for (key, label), x in zip((("free", "FREE"), ("retrig", "RETRIG"), ("env", "ENV")), COL_XS):
        b.append({"id": f"{lfo}_mode_{key}", "kind": "mode", "label": label, "pos": [x0 + x, MODE_Y]})
    b.append({"id": f"{lfo}_mono", "kind": "mono", "label": "MONO", "pos": [x0 + COL_XS[1], MONO_Y]})
    for (key, label), x in zip((("uni", "UNI"), ("rev", "REV"), ("cont", "CONT")), COL_XS):
        b.append({"id": f"{lfo}_{key}", "kind": key, "label": label, "pos": [x0 + x, FOOT_Y]})
    b.append({"id": f"{lfo}_on", "kind": "on", "label": "ON", "pos": [x0 + ON_X, FOOT_Y]})
    b.append({"id": f"{lfo}_sync", "kind": "sync", "label": "SYNC", "pos": [x0 + SYNC_X, SYNC_Y]})
    for e in b:
        e["w"], e["h"] = float(BTN_XS_W), float(BTN_XS_H)
    return b


# Buttons that sit alone in their own recessed collar (the rows share one strip each)
SOLO_BUTTONS = ("mono", "on", "sync")


def row_collar(x0, y):
    pad = 7
    return [x0 + COL_XS[0] - BTN_XS_W / 2 - pad, y - BTN_XS_H / 2 - pad,
            x0 + COL_XS[-1] + BTN_XS_W / 2 + pad, y + BTN_XS_H / 2 + pad]


def build_layout():
    lfos = []
    for n in range(4):
        x0 = BORDER[0] + BAY_W * n
        sx0, sy0, sx1, sy1 = SCREEN
        mx0, my0, mx1, my1 = MOD_RECT
        lfos.append({
            "index": n,
            "bay": [x0, BORDER[1], x0 + BAY_W, BORDER[3]],
            "title": f"LFO {n + 1}",
            "title_pos": [x0 + TITLE_X, FOOT_Y],
            "screen": [x0 + sx0, sy0, x0 + sx1, sy1],
            "knobs": knob_specs(n, x0),
            "buttons": button_specs(n, x0),
            "jack": {"id": f"lfo{n + 1}_out", "pos": [x0 + JACK_X, JACK_Y], "hit_r": 38.0},
            "modulates": [x0 + mx0, my0, x0 + mx1, my1],
            # Grouped recessed collars behind the button rows (MODE; UNI REV CONT)
            "groups": [row_collar(x0, MODE_Y), row_collar(x0, FOOT_Y)],
        })
    screws = []
    for sx in [120.0] + [float(d) for d in DIVIDERS] + [3717.0]:
        for sy in SCREW_YS:
            screws.append([sx, sy])
    return {
        "face": {"w": FACE_W, "h": OUT_H},
        "bays": {"border": BORDER, "bay_w": BAY_W, "dividers": DIVIDERS},
        "screws": screws,
        "colors": [[255, 174, 56], [64, 224, 136], [88, 178, 255], [255, 84, 72]],
        "lfos": lfos,
    }


LAYOUT = build_layout()


def all_buttons():
    for l in LAYOUT["lfos"]:
        yield from l["buttons"]


def all_knobs():
    for l in LAYOUT["lfos"]:
        yield from l["knobs"]


# ---------------------------------------------------------------------------
# Silkscreen
# ---------------------------------------------------------------------------
def load_font(size):
    for c in (
        "/System/Library/Fonts/Supplemental/DIN Alternate Bold.ttf",
        "/System/Library/Fonts/Supplemental/Arial Narrow Bold.ttf",
        "/System/Library/Fonts/HelveticaNeue.ttc",
    ):
        if Path(c).exists():
            return ImageFont.truetype(c, size)
    return ImageFont.load_default(size=size)


def draw_centered_tracked(draw, cx, cy, text, font, tracking=0.0, fill=0):
    widths = [draw.textlength(ch, font=font) for ch in text]
    total_w = sum(widths) + tracking * max(0, len(text) - 1)
    bbox = draw.textbbox((0, 0), text, font=font)
    th = bbox[3] - bbox[1]
    tx = cx - total_w * 0.5
    ty = cy - th * 0.5 - bbox[1]
    for ch, gw in zip(text, widths):
        draw.text((tx, ty), ch, fill=fill, font=font)
        tx += gw + tracking


def wave_icon_points(kind):
    """CA-72's WAVEFORM legends, x 0..1, y -1..1 (up)."""
    pk = 14.0 / 22.0
    return {
        "tri": [(0, -1), (0.5, 1), (1, -1)],
        "shark": [(0, -1), (pk, 1), (pk, 0), (1, -1)],
        "saw": [(0, -1), (1, 1), (1, -1)],
        "square": [(0, -1), (0, 1), (0.5, 1), (0.5, -1), (1, -1)],
        "wide": [(0, -1), (0, 1), (0.30, 1), (0.30, -1), (1, -1)],
        "narrow": [(0, -1), (0, 1), (0.179, 1), (0.179, -1), (1, -1)],
    }[kind]


def build_lfo_silkscreen_textures():
    canvas = Image.new("L", (TEX_W, TEX_H), 255)
    draw = ImageDraw.Draw(canvas)
    s = TEX_W / (FP_W_M * PX_PER_M)

    f_title = load_font(int(round(50 * s)))
    f_sub = load_font(int(round(24 * s)))
    f_small = load_font(int(round(19 * s)))
    f_tick = load_font(int(round(18 * s)))
    lw = max(2, int(round(4.0 * s)))

    # 1. Outer frame + bay dividers (broken around the divider screws)
    x0, y0, x1, y1 = BORDER
    tx0, ty0 = face_px_to_tex(x0, y0)
    tx1, ty1 = face_px_to_tex(x1, y1)
    draw.rectangle([tx0, ty0, tx1, ty1], outline=0, width=lw)
    for dx in DIVIDERS:
        tdx, tdy0 = face_px_to_tex(dx, SCREW_YS[0] + 28)
        _, tdy1 = face_px_to_tex(dx, SCREW_YS[1] - 28)
        draw.line([(tdx, tdy0), (tdx, tdy1)], fill=0, width=lw)

    for lfo in LAYOUT["lfos"]:
        bx0 = lfo["bay"][0]
        # 2. Bold "LFO n" beside its ON lamp (CA-72's footer legend)
        tcx, tcy = face_px_to_tex(*lfo["title_pos"])
        draw_centered_tracked(draw, tcx, tcy, lfo["title"], f_title, tracking=5.0 * s, fill=0)

        # 3. Group labels
        for txt, lx, ly in (
            ("MODE", COL_XS[1], MODE_LABEL_Y),
            ("OUT", JACK_X, LABEL_Y_JACKS),
            ("MODULATES", (MOD_RECT[0] + MOD_RECT[2]) * 0.5, LABEL_Y_JACKS),
        ):
            cx, cy = face_px_to_tex(bx0 + lx, ly)
            draw_centered_tracked(draw, cx, cy, txt, f_sub, tracking=1.8 * s, fill=0)

        # Arrow from the OUT jack into the MODULATES readout (signal flow)
        ax0, ay = face_px_to_tex(bx0 + JACK_X + 46, JACK_Y)
        ax1, _ = face_px_to_tex(bx0 + MOD_RECT[0] - 18, JACK_Y)
        aw = max(2, int(round(2.6 * s)))
        draw.line([(ax0, ay), (ax1, ay)], fill=0, width=aw)
        draw.polygon([(ax1 + 9 * s, ay), (ax1 - 3 * s, ay - 7 * s), (ax1 - 3 * s, ay + 7 * s)], fill=0)

        # SYNC's note legend (CA-72's crotchet beside the button)
        nx, ny = face_px_to_tex(bx0 + SYNC_X + BTN_XS_W / 2 + 24, SYNC_Y + 8)
        hr, vr = 7.5 * s, 5.5 * s
        draw.ellipse([nx - hr, ny - vr, nx + hr, ny + vr], fill=0)
        draw.line([(nx + hr - 1.2 * s, ny), (nx + hr - 1.2 * s, ny - 30 * s)], fill=0, width=max(2, int(round(2.4 * s))))

        # 4. Knob dials
        for k in lfo["knobs"]:
            kx, ky = k["pos"]
            tkx, tky = face_px_to_tex(kx, ky)
            ntx, nty = face_px_to_tex(kx, ky + KNOB_NAME_DY)
            draw_centered_tracked(draw, ntx, nty, k["name"], f_sub, tracking=1.6 * s, fill=0)
            if k.get("under"):
                ux, uy = face_px_to_tex(kx, ky + 80.0)
                draw_centered_tracked(draw, ux, uy, k["under"], f_small, tracking=0.8 * s, fill=0)

            r_in, r_maj, r_min, r_lbl = 60.0 * s, 72.0 * s, 66.0 * s, 86.0 * s
            n_minor = k["minor"]
            for i in range(n_minor + 1 if n_minor else 0):
                rad = math.radians(-150.0 + 300.0 * i / n_minor - 90.0)
                draw.line([(tkx + r_in * math.cos(rad), tky + r_in * math.sin(rad)),
                           (tkx + r_min * math.cos(rad), tky + r_min * math.sin(rad))],
                          fill=0, width=max(2, int(round(1.8 * s))))
            for frac, lbl in k["ticks"]:
                rad = math.radians(-150.0 + 300.0 * frac - 90.0)
                draw.line([(tkx + r_in * math.cos(rad), tky + r_in * math.sin(rad)),
                           (tkx + r_maj * math.cos(rad), tky + r_maj * math.sin(rad))],
                          fill=0, width=max(2, int(round(3.0 * s))))
                if k.get("icons"):
                    r_ic = 92.0 * s
                    icx = tkx + r_ic * math.cos(rad)
                    icy = tky + r_ic * math.sin(rad)
                    iw, ih = 28.0 * s, 15.0 * s
                    pts = [(icx - iw / 2 + px * iw, icy - py * ih / 2) for px, py in wave_icon_points(lbl)]
                    draw.line(pts, fill=0, width=max(2, int(round(2.4 * s))), joint="curve")
                else:
                    lx = tkx + r_lbl * math.cos(rad)
                    ly = tky + r_lbl * math.sin(rad)
                    draw_centered_tracked(draw, lx, ly, lbl, f_tick, tracking=0.3 * s, fill=0)
            for deg, word in k.get("words", []):
                rad = math.radians(deg - 90.0)
                r_w = 96.0 * s
                draw_centered_tracked(draw, tkx + r_w * math.cos(rad), tky + r_w * math.sin(rad),
                                      word, f_small, tracking=0.8 * s, fill=0)

    ink = np.clip((255.0 - np.asarray(canvas, dtype=np.float32)) / 255.0, 0.0, 1.0)
    ink = np.clip(ink * 1.12, 0.0, 1.0)

    rng = np.random.default_rng(20261126)
    h, w = TEX_H, TEX_W
    n_fine = rng.normal(0.0, 1.0, (h, w)).astype(np.float32)
    n_coarse_small = rng.normal(0.0, 1.0, (max(4, h // 3), max(4, w // 3))).astype(np.float32)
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

    base_r = np.clip((24.0 + grain * 2.4) * vignette, 14.0, 40.0)
    base_g = np.clip((25.0 + grain * 2.4) * vignette, 15.0, 41.0)
    base_b = np.clip((27.0 + grain * 2.6) * vignette, 16.0, 44.0)
    ink_r, ink_g, ink_b = 240.0, 236.0, 224.0
    alb = np.stack([
        base_r * (1.0 - ink) + ink_r * ink,
        base_g * (1.0 - ink) + ink_g * ink,
        base_b * (1.0 - ink) + ink_b * ink,
    ], axis=-1).clip(0, 255).astype(np.uint8)
    TEXTURES.mkdir(parents=True, exist_ok=True)
    Image.fromarray(alb, mode="RGB").save(TEXTURES / "lfo_albedo.png", optimize=True)

    rgh = np.clip((0.50 + grain * 0.045) * (1.0 - ink) + 0.28 * ink, 0.15, 0.85)
    Image.fromarray(np.clip(rgh * 255.0, 0, 255).astype(np.uint8), mode="L").save(
        TEXTURES / "lfo_roughness.png", optimize=True)
    bmp = np.clip(0.50 + grain * 0.10 + ink * 0.22, 0.0, 1.0)
    Image.fromarray(np.clip(bmp * 255.0, 0, 255).astype(np.uint8), mode="L").save(
        TEXTURES / "lfo_bump.png", optimize=True)
    print(f"Built LFO silkscreen PBR maps ({TEX_W}x{TEX_H})", flush=True)


# ---------------------------------------------------------------------------
# Blender (identical look to build_output_panel.py)
# ---------------------------------------------------------------------------
def reset_scene(samples, transparent=False):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    prefs = bpy.context.preferences.addons["cycles"].preferences
    used_gpu = False
    try:
        prefs.compute_device_type = "METAL"
        prefs.get_devices()
        for d in prefs.devices:
            if d.type == "METAL":
                d.use = True
                used_gpu = True
    except Exception:
        used_gpu = False
    scene.cycles.device = "GPU" if used_gpu else "CPU"
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.render.film_transparent = transparent
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA" if transparent else "RGB"
    scene.render.image_settings.compression = 85
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"
    scene.view_settings.exposure = -0.30
    return scene


def setup_studio_lights(scene, center=(0.0, 0.0, 0.0), with_world=True):
    world = bpy.data.worlds.new("StudioWorld")
    scene.world = world
    bg = world.node_tree.nodes.get("Background")
    if with_world:
        bg.inputs["Color"].default_value = (0.012, 0.013, 0.016, 1.0)
        bg.inputs["Strength"].default_value = 0.65
    else:
        bg.inputs["Color"].default_value = (0.0, 0.0, 0.0, 1.0)
        bg.inputs["Strength"].default_value = 0.0
    cx, cy, cz = center

    def area(name, offset, energy, size_x, size_y, color):
        ldata = bpy.data.lights.new(name, type="AREA")
        ldata.energy = energy
        ldata.shape = "RECTANGLE"
        ldata.size = size_x
        ldata.size_y = size_y
        ldata.color = color
        lobj = bpy.data.objects.new(name, ldata)
        scene.collection.objects.link(lobj)
        loc = Vector((cx + offset[0], cy + offset[1], cz + offset[2]))
        lobj.location = loc
        lobj.rotation_euler = (Vector((cx, cy, cz)) - loc).to_track_quat("-Z", "Y").to_euler()
        return lobj

    area("KeySoftbox", (-0.16, 0.28, 0.44), 5.4, 0.44, 0.24, (1.0, 0.96, 0.91))
    area("FillSoftbox", (0.30, -0.22, 0.34), 1.9, 0.48, 0.30, (0.80, 0.89, 1.0))
    area("RimStrip", (0.0, 0.36, 0.20), 3.2, 0.60, 0.08, (1.0, 0.93, 0.84))


def make_ortho_cam(scene, cx, cy, w_px, h_px):
    cam_data = bpy.data.cameras.new("OrthoCam")
    cam_data.type = "ORTHO"
    cam_data.clip_start = 0.01
    cam_data.clip_end = 5.0
    cam_data.sensor_fit = "HORIZONTAL"
    cam_data.ortho_scale = w_px / PX_PER_M
    cam = bpy.data.objects.new("OrthoCam", cam_data)
    scene.collection.objects.link(cam)
    cam.location = (cx, cy, 0.85)
    cam.rotation_euler = (0.0, 0.0, 0.0)
    scene.camera = cam
    scene.render.resolution_x = w_px
    scene.render.resolution_y = h_px
    return cam


def import_glb_collection(name):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(ASSETS / f"{name}.glb"))
    added = [o for o in bpy.data.objects if o not in before]
    col = bpy.data.collections.new(f"tpl_{name}")
    parent = bpy.data.objects.new(f"root_{name}", None)
    col.objects.link(parent)
    roots = [o for o in added if o.parent is None]
    for o in added:
        for c in list(o.users_collection):
            c.objects.unlink(o)
        col.objects.link(o)
    for r in roots:
        r.parent = parent
    return added, col


def instantiate(col, name, loc=(0, 0, 0), rot_z_deg=0.0):
    inst = bpy.data.objects.new(name, None)
    inst.instance_type = "COLLECTION"
    inst.instance_collection = col
    inst.location = loc
    inst.rotation_euler = (0.0, 0.0, math.radians(rot_z_deg))
    bpy.context.scene.collection.objects.link(inst)
    return inst


def add_beveled_box(name, loc, dims, bevel=0.0005, mat=None):
    bpy.ops.mesh.primitive_cube_add(size=1.0, location=loc)
    obj = bpy.context.active_object
    obj.name = name
    obj.scale = dims
    bpy.ops.object.transform_apply(scale=True)
    if bevel > 0.0:
        mod = obj.modifiers.new("Bevel", "BEVEL")
        mod.width = bevel
        mod.segments = 3
        bpy.ops.object.modifier_apply(modifier="Bevel")
    if mat is not None:
        obj.data.materials.append(mat)
    return obj


def make_metal_mat(name, color, metallic=0.65, roughness=0.36):
    mat = bpy.data.materials.new(name)
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = (*color, 1.0)
    bsdf.inputs["Metallic"].default_value = metallic
    bsdf.inputs["Roughness"].default_value = roughness
    return mat


def add_recessed_well(name, rect_px, total_h, bezel_mat, glass_mat, rim=0.00095, collar_h=0.0009):
    """Beveled anodized collar around a dark smoked-glass recessed pocket (as the output panel)."""
    x0, y0, x1, y1 = rect_px
    w_m = (x1 - x0) / PX_PER_M
    h_m = (y1 - y0) / PX_PER_M
    bx, by = face_px_to_blender((x0 + x1) * 0.5, (y0 + y1) * 0.5, total_h)
    add_beveled_box(f"{name}_Bezel", (bx, by, collar_h * 0.5),
                    (w_m + rim * 2.0, h_m + rim * 2.0, collar_h), bevel=min(0.00028, rim * 0.45), mat=bezel_mat)
    add_beveled_box(f"{name}_Glass", (bx, by, collar_h * 0.8),
                    (w_m, h_m, collar_h * 0.5), bevel=0.00012, mat=glass_mat)


def render_lfo_face():
    scene = reset_scene(SAMPLES_FACE, transparent=False)
    setup_studio_lights(scene, (0.0, 0.0, 0.0), with_world=True)

    bpy.ops.mesh.primitive_plane_add(size=2.5, location=(0, 0, -0.045))
    bpy.context.active_object.data.materials.append(
        make_metal_mat("DeskMat", (0.010, 0.011, 0.013), metallic=0.0, roughness=0.7))

    cheek_mat = make_metal_mat("SideCheek", (0.045, 0.048, 0.054), metallic=0.55, roughness=0.38)
    rail_mat = make_metal_mat("ChassisRail", (0.024, 0.026, 0.030), metallic=0.35, roughness=0.44)
    bezel_mat = make_metal_mat("WellBezel", (0.052, 0.055, 0.062), metallic=0.48, roughness=0.32)
    glass_mat = make_metal_mat("SmokedGlass", (0.006, 0.007, 0.008), metallic=0.05, roughness=0.14)
    # CRT: warmer brass-anodized collar (CA-72's scope bezel) and a faintly green-black tube face
    crt_bezel = make_metal_mat("CrtBezel", (0.070, 0.058, 0.044), metallic=0.62, roughness=0.30)
    crt_glass = make_metal_mat("CrtGlass", (0.004, 0.007, 0.006), metallic=0.02, roughness=0.08)

    add_beveled_box("ChassisBody", (0.0, 0.0, -0.016), (ENC_W_M, OUT_H_M, 0.0318), bevel=0.0008, mat=rail_mat)
    for side in (-1.0, 1.0):
        cx = side * (FP_W_M * 0.5 + CHEEK_W_M * 0.5 + 0.0002)
        add_beveled_box(f"Cheek_{side}", (cx, 0.0, 0.00035), (CHEEK_W_M, OUT_H_M - 0.0004, 0.0024),
                        bevel=0.00045, mat=cheek_mat)

    bpy.ops.mesh.primitive_plane_add(size=1.0, location=(0.0, 0.0, 0.00006))
    plane = bpy.context.active_object
    plane.scale = (FP_W_M, OUT_FP_H_M, 1.0)
    bpy.ops.object.transform_apply(scale=True)
    mat = bpy.data.materials.new("LfoFaceplate_PBR")
    nt = mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["Metallic"].default_value = 0.22
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])
    tex_alb = nt.nodes.new("ShaderNodeTexImage")
    tex_alb.image = bpy.data.images.load(str(TEXTURES / "lfo_albedo.png"))
    tex_alb.image.colorspace_settings.name = "sRGB"
    nt.links.new(tex_alb.outputs["Color"], bsdf.inputs["Base Color"])
    tex_rgh = nt.nodes.new("ShaderNodeTexImage")
    tex_rgh.image = bpy.data.images.load(str(TEXTURES / "lfo_roughness.png"))
    tex_rgh.image.colorspace_settings.name = "Non-Color"
    nt.links.new(tex_rgh.outputs["Color"], bsdf.inputs["Roughness"])
    tex_bmp = nt.nodes.new("ShaderNodeTexImage")
    tex_bmp.image = bpy.data.images.load(str(TEXTURES / "lfo_bump.png"))
    tex_bmp.image.colorspace_settings.name = "Non-Color"
    bump = nt.nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.12
    bump.inputs["Distance"].default_value = 0.00025
    nt.links.new(tex_bmp.outputs["Color"], bump.inputs["Height"])
    nt.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])
    plane.data.materials.append(mat)

    _, screw_col = import_glb_collection("screw_phillips")
    _, jack_col = import_glb_collection("jack_35mm")

    for idx, (sx, sy) in enumerate(LAYOUT["screws"]):
        bx, by = face_px_to_blender(sx, sy, OUT_H)
        instantiate(screw_col, f"Screw_{idx}", (bx, by, 0.00008), (idx * 37) % 180)

    for lfo in LAYOUT["lfos"]:
        n = lfo["index"]
        # CRT scope: deeper, wider collar than a readout
        add_recessed_well(f"Crt_{n}", lfo["screen"], OUT_H, crt_bezel, crt_glass, rim=0.0012, collar_h=0.0012)
        add_recessed_well(f"Mod_{n}", lfo["modulates"], OUT_H, bezel_mat, glass_mat)
        for gi, g in enumerate(lfo["groups"]):
            add_recessed_well(f"Grp_{n}_{gi}", g, OUT_H, bezel_mat, glass_mat, rim=0.0005)
        for b in lfo["buttons"]:
            if b["kind"] in SOLO_BUTTONS:
                cx, cy = b["pos"]
                add_recessed_well(
                    f"Btn_{b['id']}",
                    [cx - b["w"] / 2 - 4, cy - b["h"] / 2 - 4, cx + b["w"] / 2 + 4, cy + b["h"] / 2 + 4],
                    OUT_H, bezel_mat, glass_mat, rim=0.0005)
        jx, jy = lfo["jack"]["pos"]
        bx, by = face_px_to_blender(jx, jy, OUT_H)
        instantiate(jack_col, f"Jack_{n}", (bx, by, 0.00008), 0.0)

    make_ortho_cam(scene, 0.0, 0.0, FACE_W, OUT_H)
    RAW.mkdir(parents=True, exist_ok=True)
    scene.render.filepath = str(RAW / "lfo-face-3d.png")
    bpy.ops.render.render(write_still=True)
    print("EXPORTED lfo-face-3d.png", flush=True)


def render_illum_button_atlas(out_name, btn_w_px, btn_h_px, cell_w, cell_h):
    """2-frame (OFF / ON) backlit smoked-amber cap, same materials as build_output_panel.py."""
    scene = reset_scene(SAMPLES_SPRITE, transparent=True)
    setup_studio_lights(scene, (0.0, 0.0, 0.0), with_world=True)
    bpy.ops.mesh.primitive_plane_add(size=0.12, location=(0.0, 0.0, 0.0))
    bpy.context.active_object.is_shadow_catcher = True

    w_m, h_m, d_m = btn_w_px / PX_PER_M, btn_h_px / PX_PER_M, 0.0036

    mat_off = bpy.data.materials.new("BtnOff")
    b_off = mat_off.node_tree.nodes.get("Principled BSDF")
    b_off.inputs["Base Color"].default_value = (0.055, 0.024, 0.010, 1.0)
    b_off.inputs["Roughness"].default_value = 0.24
    b_off.inputs["Coat Weight"].default_value = 0.65
    b_off.inputs["Coat Roughness"].default_value = 0.12
    mat_on = bpy.data.materials.new("BtnOn")
    b_on = mat_on.node_tree.nodes.get("Principled BSDF")
    b_on.inputs["Base Color"].default_value = (0.98, 0.36, 0.03, 1.0)
    b_on.inputs["Roughness"].default_value = 0.20
    b_on.inputs["Coat Weight"].default_value = 0.72
    b_on.inputs["Coat Roughness"].default_value = 0.10
    b_on.inputs["Emission Color"].default_value = (1.0, 0.36, 0.025, 1.0)
    b_on.inputs["Emission Strength"].default_value = 1.45

    cap = add_beveled_box("BtnCap", (0.0, 0.0, d_m * 0.5 + 0.0002), (w_m, h_m, d_m), bevel=0.0008, mat=mat_off)
    make_ortho_cam(scene, 0.0, 0.0, cell_w, cell_h)

    atlas = np.zeros((cell_h, cell_w * 2, 4), dtype=np.float32)
    with tempfile.TemporaryDirectory() as td:
        tmp = Path(td) / "btn.png"
        scene.render.filepath = str(tmp)
        for i, m in enumerate((mat_off, mat_on)):
            cap.data.materials[0] = m
            bpy.ops.render.render(write_still=True)
            img = bpy.data.images.load(str(tmp), check_existing=False)
            arr = np.flipud(np.array(img.pixels[:], dtype=np.float32).reshape((cell_h, cell_w, 4)))
            bpy.data.images.remove(img)
            a = arr[:, :, 3]
            veil = 18.0 / 255.0
            a = np.where(a >= 0.96, a, np.clip((a - veil) / (1.0 - veil), 0.0, 1.0) * 0.55)
            yy, xx = np.mgrid[0:cell_h, 0:cell_w].astype(np.float32)
            bp = 8.0
            bx = np.clip(np.minimum(xx, (cell_w - 1) - xx) / bp, 0.0, 1.0)
            by = np.clip(np.minimum(yy, (cell_h - 1) - yy) / bp, 0.0, 1.0)
            bm = (bx * bx * (3.0 - 2.0 * bx)) * (by * by * (3.0 - 2.0 * by))
            arr[:, :, 3] = np.where(a >= 0.96, a, a * bm)
            arr[arr[:, :, 3] <= 0.004, :3] = 0.0
            atlas[:, i * cell_w:(i + 1) * cell_w] = arr

    out_img = bpy.data.images.new(out_name, width=cell_w * 2, height=cell_h, alpha=True, float_buffer=False)
    out_img.pixels.foreach_set(np.ascontiguousarray(np.flipud(atlas), dtype=np.float32).ravel())
    out_img.filepath_raw = str(OUT / out_name)
    out_img.file_format = "PNG"
    out_img.save()
    bpy.data.images.remove(out_img)
    print(f"EXPORTED {out_name} ({cell_w}x{cell_h} x 2)", flush=True)


# ---------------------------------------------------------------------------
# Post: calibration (identical to build_output_panel.py), manifest, preview
# ---------------------------------------------------------------------------
def s2l(x):
    return np.where(x <= 0.04045, x / 12.92, ((x + 0.055) / 1.055) ** 2.4)


def l2s(x):
    x = np.clip(x, 0.0, 1.0)
    return np.where(x <= 0.0031308, x * 12.92, 1.055 * (x ** (1.0 / 2.4)) - 0.055)


def calibrate_plate(filename, target_l=58.0, target_r=41.0):
    arr = np.array(Image.open(RAW / filename).convert("RGB"), dtype=np.float32) / 255.0
    H, W, _ = arr.shape
    lin = s2l(arr)
    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
    u = xx / max(1.0, W - 1.0)
    v = yy / max(1.0, H - 1.0)
    luma = 0.2126 * lin[:, :, 0] + 0.7152 * lin[:, :, 1] + 0.0722 * lin[:, :, 2]
    is_steel = 1.0 - np.clip((luma - 0.11) / 0.14, 0.0, 1.0)
    is_steel = is_steel * is_steel * (3.0 - 2.0 * is_steel)
    raw_u8 = np.clip(np.round(arr * 255.0), 0, 255)
    # The output panel's windows (columns 3..8 % / 90..96 %) fall on this panel's CRT glass, which
    # would read dark and over-brighten the steel. Sample the bare crinkle-steel margins of bay 1 and
    # bay 4 instead (between the border line and the CRT / readout collars, clear of the screws):
    # on output-face-3d.png those same strips read 57 / 40 after its own calibration.
    left_med = float(np.median(raw_u8[84:816, 100:118]))
    right_med = float(np.median(raw_u8[84:816, 3722:3738]))
    left_ratio = float(s2l(np.array([target_l / 255.0]))[0] / max(1e-4, s2l(np.array([left_med / 255.0]))[0]))
    right_ratio = float(s2l(np.array([target_r / 255.0]))[0] / max(1e-4, s2l(np.array([right_med / 255.0]))[0]))
    steel_gain = (left_ratio + (right_ratio - left_ratio) * (u ** 0.85)) * (0.96 + 0.06 * v)
    accent_gain = 0.97 + 0.04 * (1.0 - u)
    gain = steel_gain * is_steel + accent_gain * (1.0 - is_steel)
    out_srgb = np.clip(np.round(l2s(lin * gain[:, :, None]) * 255.0), 0, 255).astype(np.uint8)
    Image.fromarray(out_srgb, mode="RGB").save(OUT / filename, optimize=True)
    print(f"Calibrated {filename} ({W}x{H}, raw L={left_med:.1f} R={right_med:.1f})", flush=True)


def write_manifest():
    main_m = json.loads((OUT / "manifest.json").read_text())
    manifest = dict(LAYOUT)
    manifest["sprites"] = {
        "illum_btn_xs": {"file": "illum-btn-xs-atlas.png", "cell_w": BTN_XS_CELL[0], "cell_h": BTN_XS_CELL[1],
                         "anchor": [BTN_XS_CELL[0] // 2, BTN_XS_CELL[1] // 2], "cols": 2, "frames": 2},
        "knob_small": main_m["sprites"]["knob_small"],
    }
    (OUT / "lfo-manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    print("EXPORTED lfo-manifest.json", flush=True)


# --- the preview's emulation of the Rust live layer ---------------------------------------------
SHARK = 14.0 / 22.0


def wave_at(at, p):
    def place(k, p):
        if k == 0:
            return -1 + 4 * p if p < 0.5 else 3 - 4 * p
        if k == 1:
            return -1 + 2 * p / SHARK if p < SHARK else -(p - SHARK) / (1 - SHARK)
        if k == 2:
            return 2 * p - 1
        return 1.0 if p < 0.5 else -1.0
    if at >= 3.0:
        x = min(at - 3.0, 2.95)
        b = -1.5 * x if x <= 1 else -1.5 - (x - 1)
        d = 0.5 + (b / -1.5) * (0.30 - 0.5) if b >= -1.5 else 0.30 + (-1.5 - b) * (0.179 - 0.30)
        return 1.0 if p < d else -1.0
    k = int(at)
    f = at - k
    return place(k, p) if f == 0 else (1 - f) * place(k, p) + f * place(k + 1, p)


def render_preview_composite():
    face = Image.open(OUT / "lfo-face-3d.png").convert("RGBA")
    knob_atlas = Image.open(OUT / "knob-small-atlas.png").convert("RGBA")
    btn_atlas = Image.open(OUT / "illum-btn-xs-atlas.png").convert("RGBA")
    main_m = json.loads((OUT / "manifest.json").read_text())
    ks = main_m["sprites"]["knob_small"]
    kw, kh, (kax, kay), kcols = ks["cell_w"], ks["cell_h"], ks["anchor"], ks["cols"]
    last_frame = ks["frames"] - 1

    comp = face.copy()
    sample = [
        # at, phase, positions in 48 steps for wave/rate/phase/fade, lit buttons, modulates text, rate text
        dict(at=0.0, ph=0.0, knob_steps=(0, 30, 0, 24), lit={"free", "mono", "on"}, mod="LP CUT +40", rate="2.00 HZ"),
        dict(at=1.0, ph=0.25, knob_steps=(10, 26, 12, 40), lit={"retrig", "uni", "on", "sync"}, mod="PW -25", rate="1/8"),
        dict(at=4.0, ph=0.0, knob_steps=(38, 18, 0, 8), lit={"env", "rev"}, mod="NOT IN USE", rate="0.35 HZ"),
        dict(at=3.6, ph=0.5, knob_steps=(29, 36, 24, 24), lit={"free", "mono", "cont", "on"}, mod="VOLUME +12 +2", rate="6.40 HZ"),
    ]
    f_btn = load_font(20)
    f_led = load_font(36)
    draw = ImageDraw.Draw(comp)
    for lfo, smp in zip(LAYOUT["lfos"], sample):
        col = tuple(LAYOUT["colors"][lfo["index"]])
        for k, step in zip(lfo["knobs"], smp["knob_steps"]):
            fi = (step * last_frame + 24) // 48
            c, r = fi % kcols, fi // kcols
            kf = knob_atlas.crop((c * kw, r * kh, (c + 1) * kw, (r + 1) * kh))
            comp.alpha_composite(kf, (int(round(k["pos"][0])) - kax, int(round(k["pos"][1])) - kay))
        for b in lfo["buttons"]:
            key = b["id"].split("_")[-1]
            on = key in smp["lit"]
            cw, ch = btn_atlas.width // 2, btn_atlas.height
            frame = btn_atlas.crop((cw if on else 0, 0, cw * 2 if on else cw, ch))
            cx, cy = int(round(b["pos"][0])), int(round(b["pos"][1]))
            comp.alpha_composite(frame, (cx - cw // 2, cy - ch // 2))
            draw_centered_tracked(draw, cx, cy, b["label"], f_btn, tracking=0.9,
                                  fill=(24, 10, 4, 240) if on else (210, 165, 130, 210))
        # CRT (as lfo.rs draw_crt): everything scales with the tube's height, k = h / 136
        x0, y0, x1, y1 = lfo["screen"]
        k = max(1.0, (y1 - y0) / 136.0)
        kw_ = math.sqrt(k)
        layer = Image.new("RGBA", comp.size, (0, 0, 0, 0))
        ld = ImageDraw.Draw(layer)
        pad = 10 * kw_
        gx0, gy0, gx1, gy1 = x0 + pad, y0 + pad, x1 - pad, y1 - pad
        for i in range(11):
            gx = gx0 + (gx1 - gx0) * i / 10
            ld.line([(gx, gy0), (gx, gy1)], fill=(*col, 26 if i != 5 else 52), width=1)
        for i in range(7):
            gy = gy0 + (gy1 - gy0) * i / 6
            ld.line([(gx0, gy), (gx1, gy)], fill=(*col, 26 if i != 3 else 52), width=1)
        cyx = (gy0 + gy1) * 0.5
        for i in range(51):  # minor ticks on the centre axes
            gx = gx0 + (gx1 - gx0) * i / 50
            ld.line([(gx, cyx - 3 * kw_), (gx, cyx + 3 * kw_)], fill=(*col, 52), width=1)
        legend_h = 20 * k
        f_crt = load_font(int(round(18 * k)))
        amp = (gy1 - gy0 - legend_h) * 0.5 - 7 * k
        mid = (gy0 + legend_h + gy1) * 0.5
        pts = []
        for i in range(240):
            f = i / 239
            v = wave_at(smp["at"], (smp["ph"] + f * (1 - 1e-9)) % 1.0)
            pts.append((gx0 + 6 * k + (gx1 - gx0 - 12 * k) * f, mid - amp * v))
        halo = Image.new("RGBA", comp.size, (0, 0, 0, 0))
        hd = ImageDraw.Draw(halo)
        hd.line(pts, fill=(*col, 150), width=int(11 * kw_), joint="curve")
        halo = halo.filter(ImageFilter.GaussianBlur(7 * kw_))
        layer.alpha_composite(halo)
        ld.line(pts, fill=(*col, 255), width=int(round(2.6 * kw_)), joint="curve")
        ld.line(pts, fill=(255, 250, 235, 200), width=1, joint="curve")
        px, py = pts[70]
        ld.ellipse([px - 13 * kw_, py - 13 * kw_, px + 13 * kw_, py + 13 * kw_], fill=(*col, 70))
        ld.ellipse([px - 5.5 * kw_, py - 5.5 * kw_, px + 5.5 * kw_, py + 5.5 * kw_], fill=(255, 248, 230, 255))
        tw = ld.textlength(smp["rate"], font=f_crt)
        ld.text((gx1 - 6 - tw, gy0 + 2), smp["rate"], font=f_crt, fill=(*col, 170))
        mode = next(b["label"] for b in lfo["buttons"] if b["kind"] == "mode" and b["id"].split("_")[-1] in smp["lit"])
        ld.text((gx0 + 6, gy0 + 2), mode, font=f_crt, fill=(*col, 170))
        comp.alpha_composite(layer)
        # MODULATES readout
        mx0, my0, mx1, my1 = lfo["modulates"]
        idle = smp["mod"] == "NOT IN USE"
        draw_centered_tracked(draw, (mx0 + mx1) * 0.5, (my0 + my1) * 0.5, smp["mod"], f_led, tracking=1.4,
                              fill=(120, 75, 45, 180) if idle else (*col, 255))

    out = ROOT / "renders" / "if20-lfo-panel-preview.png"
    out.parent.mkdir(parents=True, exist_ok=True)
    comp.resize((1920, OUT_H // 2), Image.Resampling.LANCZOS).save(out)
    comp.crop((0, 0, 1920, OUT_H)).save(ROOT / "renders" / "if20-lfo-panel-preview-crop-left.png")
    comp.crop((1920, 0, 3840, OUT_H)).save(ROOT / "renders" / "if20-lfo-panel-preview-crop-right.png")
    print(f"WROTE {out}", flush=True)


def main():
    if PHASE in ("all", "textures"):
        build_lfo_silkscreen_textures()
    if PHASE in ("all", "render"):
        render_lfo_face()
        render_illum_button_atlas("illum-btn-xs-atlas.png", BTN_XS_W, BTN_XS_H, *BTN_XS_CELL)
    if PHASE in ("all", "post"):
        calibrate_plate("lfo-face-3d.png", target_l=58.0, target_r=41.0)
        write_manifest()
    if PHASE in ("all", "post", "preview"):
        render_preview_composite()


if __name__ == "__main__":
    main()
