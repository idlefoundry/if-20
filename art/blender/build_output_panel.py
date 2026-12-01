#!/usr/bin/env python3
"""Generate & render the 1970s Korg MS-20 style 3D Output / Voices / Stereo expansion panel,
preset/tab bridge rail, and illuminated vintage push-button atlases in Blender Cycles (native 4K).

Render writes the output plate and bar to vst-pack-raw/. Post calibrates them into
vst-pack/, which also holds the button atlases and manifest:
  - output-face-3d.png       (3840x540 static 3D expansion chassis + silkscreen + wells + bezels + screws)
  - bar-3d.png               (3840x116 static 3D dark steel preset & tab rail)
  - illum-btn-atlas.png      (2x1 frames: OFF / ON wide backlit 1970s amber push-button)
  - illum-btn-sm-atlas.png   (2x1 frames: OFF / ON compact backlit 1970s amber push-button)
  - output-manifest.json     (exact 4K pixel coordinates for every control, readout well, and stereo scope)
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

if PHASE in ("all", "render", "bar_render"):
    import bpy
    from mathutils import Vector

if PHASE in ("all", "textures", "post", "preview", "bar_post"):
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
SCALE = spec["scale_m_per_unit"]
CX = spec["faceplate_svg_bounds"]["cx"]

# Exact horizontal alignment with face-3d.png (3840 px @ 0.4270 m)
FACE_W = 3840
OUT_H = 900
BAR_H = 116
SCALE_K = FACE_W / 2400.0
ORTHO_W = 0.4270
PX_PER_M = FACE_W / ORTHO_W

SAMPLES_FACE = int(os.environ.get("MS20_SAMPLES_FACE", "64"))
SAMPLES_SPRITE = int(os.environ.get("MS20_SAMPLES_SPRITE", "32"))

# Physical dimensions of the expansion panel matching face-3d.png width to the exact millimeter
FP_W_M = spec["faceplate_meters"]["width"]          # 0.4080025 m
ENC_W_M = spec["enclosure_meters"]["width"]         # 0.421041 m
CHEEK_W_M = spec["enclosure_meters"]["cheek_width"] # 0.0068855 m
OUT_H_M = OUT_H / PX_PER_M                          # ~0.06005 m
OUT_FP_H_M = OUT_H_M - 0.0022                       # slight top/bottom bezel reveal
BAR_H_M = BAR_H / PX_PER_M

# Texture resolution for crisp laser-etched silkscreen (~1.45x of 3840x540)
TEX_W = 5570
TEX_H = int(round(TEX_W * (OUT_FP_H_M / FP_W_M)))


def face_px_to_blender(px, py, total_h):
    """Map 4K pixel (px, py) in [0..FACE_W, 0..total_h] to Blender (x, y) meters."""
    bx = (px - FACE_W * 0.5) / PX_PER_M
    by = (total_h * 0.5 - py) / PX_PER_M
    return bx, by


def face_px_to_tex(px, py):
    """Map 4K output-face pixel (px, py) onto silkscreen texture pixel (tx, ty)."""
    bx, by = face_px_to_blender(px, py, OUT_H)
    u = bx / FP_W_M + 0.5
    v = 0.5 - by / OUT_FP_H_M
    return u * TEX_W, v * TEX_H


# ---------------------------------------------------------------------------
# Single Source of Truth: 1970s Korg MS-20 Output / Voices / Stereo Layout
# All coordinates are in 4K output-panel pixel space (3840 x 540).
# Outer ivory silkscreen frame matches face-3d.png exactly: x in [94, 3743].
# ---------------------------------------------------------------------------
LAYOUT = {
    "face": {"w": FACE_W, "h": OUT_H, "bar_h": BAR_H},
    "bays": {
        "border": [94, 28, 3743, 872],
        "div1_x": 1150,   # VOICES | STEREO
        "div2_x": 2760,   # STEREO | OUTPUT
    },
    # 7 rotary knobs (all reuse 4K Cycles knob-small-atlas.png with spacious 900px breathing room!)
    "knobs": [
        {
            "id": "voices", "name": "VOICES", "sprite": "knob_small",
            "pos": [555.0, 560.0], "hit_r": 68.0,
            "ticks": [[0.0, "2"], [0.25, "4"], [0.5, "6"], [0.75, "8"], [1.0, "10"]], "minor": 8,
        },
        {
            "id": "entropy", "name": "ENTROPY", "sprite": "knob_small",
            "pos": [875.0, 560.0], "hit_r": 68.0,
            "ticks": [[0.0, "0"], [0.2, "2"], [0.4, "4"], [0.6, "6"], [0.8, "8"], [1.0, "10"]], "minor": 10,
        },
        {
            "id": "spread", "name": "WIDTH", "sprite": "knob_small",
            "pos": [1305.0, 466.0], "hit_r": 68.0,
            "ticks": [[0.0, "0"], [0.2, "2"], [0.4, "4"], [0.6, "6"], [0.8, "8"], [1.0, "10"]], "minor": 10,
        },
        {
            "id": "inner", "name": "INNER", "sprite": "knob_small",
            "pos": [1815.0, 466.0], "hit_r": 68.0,
            "ticks": [[0.0, "0"], [0.2, "2"], [0.4, "4"], [0.6, "6"], [0.8, "8"], [1.0, "10"]], "minor": 10,
        },
        {
            "id": "double", "name": "DETUNE", "sprite": "knob_small",
            "pos": [2325.0, 466.0], "hit_r": 68.0,
            "ticks": [[0.0, "0"], [0.25, "25"], [0.5, "50"], [0.75, "75"], [1.0, "100"]], "minor": 8,
        },
        {
            "id": "drive", "name": "DRIVE", "sprite": "knob_small",
            "pos": [2915.0, 560.0], "hit_r": 68.0,
            "ticks": [[0.0, "0"], [0.25, "6"], [0.5, "12"], [0.75, "18"], [1.0, "24"]], "minor": 8,
        },
        {
            "id": "level", "name": "LEVEL", "sprite": "knob_small",
            "pos": [3395.0, 560.0], "hit_r": 68.0,
            "ticks": [[0.0, "-30"], [12.0/42.0, "-18"], [24.0/42.0, "-6"], [30.0/42.0, "0"], [1.0, "+12"]], "minor": 7,
        },
    ],
    # Illuminated 1970s amber push-buttons
    "buttons": [
        # MODE (VOICES bay)
        {"id": "mode_mono",   "label": "MONO",      "pos": [555.0, 248.0],  "w": 146.0, "h": 62.0, "small": False},
        {"id": "mode_poly",   "label": "POLY",      "pos": [735.0, 248.0],  "w": 146.0, "h": 62.0, "small": False},
        {"id": "mode_unison", "label": "UNISON",    "pos": [915.0, 248.0],  "w": 146.0, "h": 62.0, "small": False},
        # PRIORITY (VOICES left sub-column, compact buttons)
        {"id": "prio_low",    "label": "LOW",       "pos": [186.0, 248.0],  "w": 84.0,  "h": 54.0, "small": True},
        {"id": "prio_last",   "label": "LAST",      "pos": [280.0, 248.0],  "w": 84.0,  "h": 54.0, "small": True},
        {"id": "prio_high",   "label": "HIGH",      "pos": [374.0, 248.0],  "w": 84.0,  "h": 54.0, "small": True},
        # STEREO mode & placement
        {"id": "st_scatter",  "label": "SCATTER",   "pos": [1460.0, 232.0], "w": 156.0, "h": 58.0, "small": False},
        {"id": "st_double",   "label": "DOUBLE",    "pos": [1650.0, 232.0], "w": 156.0, "h": 58.0, "small": False},
        {"id": "pl_even",     "label": "EVEN",      "pos": [2190.0, 232.0], "w": 156.0, "h": 58.0, "small": False},
        {"id": "pl_center",   "label": "CENTER",    "pos": [2380.0, 232.0], "w": 156.0, "h": 58.0, "small": False},
        # OUTPUT AUTO GAIN
        {"id": "auto_gain",   "label": "ON",        "pos": [2965.0, 248.0], "w": 156.0, "h": 62.0, "small": False},
    ],
    # 3D MS-20 slide switch for RETRIGGER (reuses slide-switch-atlas.png!)
    "switches": [
        {"id": "retrigger", "name": "RETRIGGER", "pos": [280.0, 560.0], "hit_w": 56.0, "hit_h": 124.0},
    ],
    # Recessed dark-glass 3D LED numeric readout wells [x0, y0, x1, y1]
    "readouts": [
        {"id": "voices",    "rect": [664, 530, 770, 592],  "unit": ""},
        {"id": "entropy",   "rect": [984, 530, 1094, 592], "unit": "%"},
        {"id": "spread",    "rect": [1414, 436, 1550, 498], "unit": "%"},
        {"id": "inner",     "rect": [1924, 436, 2060, 498], "unit": "%"},
        {"id": "double",    "rect": [2434, 436, 2576, 498], "unit": "CT"},
        {"id": "auto_gain", "rect": [3090, 216, 3294, 280], "unit": "dB"},
        {"id": "drive",     "rect": [3024, 530, 3170, 592], "unit": "dB"},
        {"id": "level",     "rect": [3504, 530, 3658, 592], "unit": "dB"},
    ],
    # Spacious 120px-tall Stereo voice-placement oscilloscope well
    "stereo_scope": [1228, 704, 2648, 824],
    # Preset & Tab bar control rects (in 3840 x 116 bar-local coords)
    "bar": {
        "prev":       [96,   22, 172,  94],
        "next":       [182,  22, 258,  94],
        "preset_box": [274,  22, 1980, 94],
        "clear_btn":  [2004, 22, 2320, 94],
        "tab_panel":  [2690, 22, 2938, 94],
        "tab_output": [2958, 22, 3206, 94],
        "tab_lfo":    [3226, 22, 3474, 94],
        "tab_arp":    [3494, 22, 3742, 94],
    },
}


def load_font(size):
    candidates = [
        "/System/Library/Fonts/Supplemental/DIN Alternate Bold.ttf",
        "/System/Library/Fonts/Supplemental/Arial Narrow Bold.ttf",
        "/System/Library/Fonts/HelveticaNeue.ttc",
    ]
    for c in candidates:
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


def build_output_silkscreen_textures():
    """Build 5570x783 PBR albedo, roughness, and bump maps matching the MS-20 main faceplate."""
    canvas = Image.new("L", (TEX_W, TEX_H), 255)  # white=metal, black=silkscreen ink
    draw = ImageDraw.Draw(canvas)

    s = TEX_W / (FP_W_M * PX_PER_M)  # tex px per 4K face px (~1.518)

    f_bay   = load_font(int(round(44 * s)))
    f_sub   = load_font(int(round(23 * s)))
    f_small = load_font(int(round(19 * s)))
    f_tick  = load_font(int(round(18 * s)))

    # 1. Outer white MS-20 frame & bay vertical dividers
    x0, y0, x1, y1 = LAYOUT["bays"]["border"]
    tx0, ty0 = face_px_to_tex(x0, y0)
    tx1, ty1 = face_px_to_tex(x1, y1)
    lw = max(2, int(round(4.0 * s)))
    draw.rectangle([tx0, ty0, tx1, ty1], outline=0, width=lw)

    for dx in (LAYOUT["bays"]["div1_x"], LAYOUT["bays"]["div2_x"]):
        tdx, _ = face_px_to_tex(dx, 0)
        draw.line([(tdx, ty0), (tdx, ty1)], fill=0, width=lw)

    # Sub-divider inside VOICES (between PRIORITY/RETRIGGER column and MODE/VOICES/ENTROPY)
    tdv, tvy0 = face_px_to_tex(436, 138)
    _, tvy1 = face_px_to_tex(436, 824)
    draw.line([(tdv, tvy0), (tdv, tvy1)], fill=0, width=max(2, int(round(2.0 * s))))

    # Sub-divider inside STEREO top row (between SCATTER/DOUBLE and EVEN/CENTER)
    tds, tsy0 = face_px_to_tex(1920, 148)
    _, tsy1 = face_px_to_tex(1920, 304)
    draw.line([(tds, tsy0), (tds, tsy1)], fill=0, width=max(2, int(round(2.0 * s))))

    # 2. Bay headers (clean MS-20 architectural headers along top of each bay)
    for label, cx in (("VOICES", 622), ("STEREO", 1955), ("OUTPUT", 3251)):
        tcx, tcy = face_px_to_tex(cx, 84)
        draw_centered_tracked(draw, tcx, tcy, label, f_bay, tracking=5.0 * s, fill=0)

    # 3. Group sub-labels
    sub_labels = [
        ("PRIORITY", 280, 176),
        ("MODE", 735, 176),
        ("RETRIGGER", 280, 442),
        ("ON", 280, 480),
        ("OFF", 280, 642),
        ("VOICES PLAYED AS", 1555, 162),
        ("PLACEMENT", 2285, 162),
        ("WHERE THE VOICES SOUND", 1938, 668),
        ("L", 1194, 764),
        ("R", 2682, 764),
        ("AUTO GAIN", 2965, 176),
        ("REV 1/2 LEVEL MATCHED", 3510, 248),
    ]
    for txt, cx, cy in sub_labels:
        tcx, tcy = face_px_to_tex(cx, cy)
        fnt = f_small if txt in ("ON", "OFF", "REV 1/2 LEVEL MATCHED") else f_sub
        draw_centered_tracked(draw, tcx, tcy, txt, fnt, tracking=1.8 * s, fill=0)

    # Small indicator line under REV 1/2 LEVEL MATCHED
    rx0, ry = face_px_to_tex(3368, 272)
    rx1, _ = face_px_to_tex(3652, 272)
    draw.line([(rx0, ry), (rx1, ry)], fill=0, width=max(2, int(round(1.8 * s))))

    # 5. Radial MS-20 tick dials & numeric scale markings for all 7 rotary knobs
    for k in LAYOUT["knobs"]:
        kx, ky = k["pos"]
        tkx, tky = face_px_to_tex(kx, ky)
        # Knob name cleanly centered below the 300-deg MS-20 dial with crisp air below +/-150 deg labels
        label_dy = 104
        ntx, nty = face_px_to_tex(kx, ky + label_dy)
        draw_centered_tracked(draw, ntx, nty, k["name"], f_sub, tracking=1.6 * s, fill=0)

        ticks = k["ticks"]
        n_minor = k["minor"]
        r_in = 60.0 * s
        r_out_maj = 71.0 * s
        r_out_min = 66.0 * s
        r_lbl = 84.0 * s
        # 300-degree sweep: -150 deg (bottom-left) to +150 deg (bottom-right), 0 deg = straight up
        for i in range(n_minor + 1):
            frac = i / n_minor
            deg = -150.0 + 300.0 * frac
            rad = math.radians(deg - 90.0)
            x_a = tkx + r_in * math.cos(rad)
            y_a = tky + r_in * math.sin(rad)
            x_b = tkx + r_out_min * math.cos(rad)
            y_b = tky + r_out_min * math.sin(rad)
            draw.line([(x_a, y_a), (x_b, y_b)], fill=0, width=max(2, int(round(1.8 * s))))
        for frac, lbl in ticks:
            deg = -150.0 + 300.0 * frac
            rad = math.radians(deg - 90.0)
            x_a = tkx + r_in * math.cos(rad)
            y_a = tky + r_in * math.sin(rad)
            x_b = tkx + r_out_maj * math.cos(rad)
            y_b = tky + r_out_maj * math.sin(rad)
            draw.line([(x_a, y_a), (x_b, y_b)], fill=0, width=max(2, int(round(2.8 * s))))
            lx = tkx + r_lbl * math.cos(rad)
            ly = tky + r_lbl * math.sin(rad)
            draw_centered_tracked(draw, lx, ly, lbl, f_tick, tracking=0.3 * s, fill=0)

    # 6. Unit labels right beside readout wells (dB, %)
    for ro in LAYOUT["readouts"]:
        if ro["unit"]:
            x0r, y0r, x1r, y1r = ro["rect"]
            ucx, ucy = face_px_to_tex(x1r + 22, (y0r + y1r) * 0.5)
            draw_centered_tracked(draw, ucx, ucy, ro["unit"], f_small, tracking=0.5 * s, fill=0)

    # Convert crisp mask into matching MS-20 PBR Albedo, Roughness, and Bump maps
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
    Image.fromarray(alb, mode="RGB").save(TEXTURES / "output_albedo.png", optimize=True)

    rgh = np.clip((0.50 + grain * 0.045) * (1.0 - ink) + 0.28 * ink, 0.15, 0.85)
    Image.fromarray(np.clip(rgh * 255.0, 0, 255).astype(np.uint8), mode="L").save(
        TEXTURES / "output_roughness.png", optimize=True
    )

    bmp = np.clip(0.50 + grain * 0.10 + ink * 0.22, 0.0, 1.0)
    Image.fromarray(np.clip(bmp * 255.0, 0, 255).astype(np.uint8), mode="L").save(
        TEXTURES / "output_bump.png", optimize=True
    )
    print(f"Built output silkscreen PBR maps ({TEX_W}x{TEX_H})", flush=True)


# ---------------------------------------------------------------------------
# Blender Cycles Helpers (identical lighting & AgX look as export_vst_pack.py)
# ---------------------------------------------------------------------------
def reset_scene(samples, transparent=False):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    # Use Metal GPU on Apple Silicon if available, else fast CPU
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
        direction = Vector((cx, cy, cz)) - loc
        lobj.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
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


def add_recessed_well(name, rect_px, total_h, bezel_mat, glass_mat, depth=0.0014):
    """3D beveled aluminum/anodized bezel surrounding a dark smoked-glass recessed LED pocket."""
    x0, y0, x1, y1 = rect_px
    cx_px, cy_px = (x0 + x1) * 0.5, (y0 + y1) * 0.5
    w_m = (x1 - x0) / PX_PER_M
    h_m = (y1 - y0) / PX_PER_M
    bx, by = face_px_to_blender(cx_px, cy_px, total_h)
    rim = 0.00095

    # Outer raised chamfered collar
    add_beveled_box(
        f"{name}_Bezel",
        (bx, by, 0.00045),
        (w_m + rim * 2.0, h_m + rim * 2.0, 0.0009),
        bevel=0.00028,
        mat=bezel_mat,
    )
    # Recessed dark glass window slightly proud inside the collar for subtle specular reflection
    add_beveled_box(
        f"{name}_Glass",
        (bx, by, 0.00072),
        (w_m, h_m, 0.00045),
        bevel=0.00012,
        mat=glass_mat,
    )


def render_output_face():
    scene = reset_scene(SAMPLES_FACE, transparent=False)
    setup_studio_lights(scene, (0.0, 0.0, 0.0), with_world=True)

    # Backdrop desk plane
    bpy.ops.mesh.primitive_plane_add(size=2.5, location=(0, 0, -0.045))
    desk = bpy.context.active_object
    desk.data.materials.append(make_metal_mat("DeskMat", (0.010, 0.011, 0.013), metallic=0.0, roughness=0.7))

    cheek_mat = make_metal_mat("SideCheek", (0.045, 0.048, 0.054), metallic=0.55, roughness=0.38)
    rail_mat  = make_metal_mat("ChassisRail", (0.024, 0.026, 0.030), metallic=0.35, roughness=0.44)
    bezel_mat = make_metal_mat("WellBezel", (0.052, 0.055, 0.062), metallic=0.48, roughness=0.32)
    glass_mat = make_metal_mat("SmokedGlass", (0.006, 0.007, 0.008), metallic=0.05, roughness=0.14)

    # Chassis body + matching left/right brushed steel side cheeks + top/bottom edge rails
    add_beveled_box("ChassisBody", (0.0, 0.0, -0.016), (ENC_W_M, OUT_H_M, 0.0318), bevel=0.0008, mat=rail_mat)
    for side in (-1.0, 1.0):
        cx = side * (FP_W_M * 0.5 + CHEEK_W_M * 0.5 + 0.0002)
        add_beveled_box(
            f"Cheek_{side}",
            (cx, 0.0, 0.00035),
            (CHEEK_W_M, OUT_H_M - 0.0004, 0.0024),
            bevel=0.00045,
            mat=cheek_mat,
        )

    # Silkscreen steel faceplate plane
    bpy.ops.mesh.primitive_plane_add(size=1.0, location=(0.0, 0.0, 0.00006))
    plane = bpy.context.active_object
    plane.scale = (FP_W_M, OUT_FP_H_M, 1.0)
    bpy.ops.object.transform_apply(scale=True)
    mat = bpy.data.materials.new("OutputFaceplate_PBR")
    nt = mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["Metallic"].default_value = 0.22
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    tex_alb = nt.nodes.new("ShaderNodeTexImage")
    tex_alb.image = bpy.data.images.load(str(TEXTURES / "output_albedo.png"))
    tex_alb.image.colorspace_settings.name = "sRGB"
    nt.links.new(tex_alb.outputs["Color"], bsdf.inputs["Base Color"])

    tex_rgh = nt.nodes.new("ShaderNodeTexImage")
    tex_rgh.image = bpy.data.images.load(str(TEXTURES / "output_roughness.png"))
    tex_rgh.image.colorspace_settings.name = "Non-Color"
    nt.links.new(tex_rgh.outputs["Color"], bsdf.inputs["Roughness"])

    tex_bmp = nt.nodes.new("ShaderNodeTexImage")
    tex_bmp.image = bpy.data.images.load(str(TEXTURES / "output_bump.png"))
    tex_bmp.image.colorspace_settings.name = "Non-Color"
    bump = nt.nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.12
    bump.inputs["Distance"].default_value = 0.00025
    nt.links.new(tex_bmp.outputs["Color"], bump.inputs["Height"])
    nt.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])
    plane.data.materials.append(mat)

    # Static 3D hardware: Phillips screws (aligned vertically with main MS-20 screw columns!),
    # slide switch bezel for RETRIGGER, recessed LED readout wells, stereo scope well, and button bezels
    _, screw_col = import_glb_collection("screw_phillips")
    _, sw_col = import_glb_collection("slide_switch_bezel")

    # 8 screws: clean top & bottom bay corners (zero overlap with stereo scope)
    screw_xs = [136.0, 1112.0, 2798.0, 3702.0]
    for idx, sx in enumerate(screw_xs):
        for r_i, sy in enumerate((62.0, 838.0)):
            bx, by = face_px_to_blender(sx, sy, OUT_H)
            instantiate(screw_col, f"Screw_{idx}_{r_i}", (bx, by, 0.00008), ((idx * 37 + r_i * 53) % 180))

    for sw in LAYOUT["switches"]:
        bx, by = face_px_to_blender(sw["pos"][0], sw["pos"][1], OUT_H)
        instantiate(sw_col, f"SwBezel_{sw['id']}", (bx, by, 0.00008))

    for ro in LAYOUT["readouts"]:
        add_recessed_well(f"RO_{ro['id']}", ro["rect"], OUT_H, bezel_mat, glass_mat)

    add_recessed_well("StereoScope", LAYOUT["stereo_scope"], OUT_H, bezel_mat, glass_mat)

    # Recessed metallic collars under every illuminated push-button
    for b in LAYOUT["buttons"]:
        cx, cy = b["pos"]
        w, h = b["w"], b["h"]
        add_recessed_well(
            f"BtnBezel_{b['id']}",
            [cx - w * 0.5 - 3, cy - h * 0.5 - 3, cx + w * 0.5 + 3, cy + h * 0.5 + 3],
            OUT_H,
            bezel_mat,
            glass_mat,
        )

    make_ortho_cam(scene, 0.0, 0.0, FACE_W, OUT_H)
    RAW.mkdir(parents=True, exist_ok=True)
    scene.render.filepath = str(RAW / "output-face-3d.png")
    bpy.ops.render.render(write_still=True)
    print("EXPORTED output-face-3d.png", flush=True)


def render_preset_bar():
    """Render 3840x116 3D dark machined steel preset/tab bridge bar matching MS-20 cheeks."""
    scene = reset_scene(SAMPLES_FACE, transparent=False)
    setup_studio_lights(scene, (0.0, 0.0, 0.0), with_world=True)

    cheek_mat = make_metal_mat("BarCheek", (0.042, 0.045, 0.050), metallic=0.55, roughness=0.38)
    bar_mat   = make_metal_mat("BarPlate", (0.014, 0.015, 0.017), metallic=0.22, roughness=0.50)
    bezel_mat = make_metal_mat("BarBezel", (0.046, 0.049, 0.055), metallic=0.45, roughness=0.34)
    glass_mat = make_metal_mat("BarGlass", (0.005, 0.006, 0.007), metallic=0.05, roughness=0.14)

    add_beveled_box("BarBase", (0.0, 0.0, -0.008), (ENC_W_M, BAR_H_M, 0.016), bevel=0.0005, mat=bar_mat)
    for side in (-1.0, 1.0):
        cx = side * (FP_W_M * 0.5 + CHEEK_W_M * 0.5 + 0.0002)
        add_beveled_box(
            f"BarCheek_{side}",
            (cx, 0.0, 0.00035),
            (CHEEK_W_M, BAR_H_M - 0.0003, 0.0022),
            bevel=0.0004,
            mat=cheek_mat,
        )

    # Recessed VFD pocket for preset display + recessed pockets for bar buttons & 4 drawer tabs
    add_recessed_well("PresetVFD", LAYOUT["bar"]["preset_box"], BAR_H, bezel_mat, glass_mat)
    for key in ("prev", "next", "clear_btn", "tab_panel", "tab_output", "tab_lfo", "tab_arp"):
        add_recessed_well(f"Bar_{key}", LAYOUT["bar"][key], BAR_H, bezel_mat, glass_mat)

    make_ortho_cam(scene, 0.0, 0.0, FACE_W, BAR_H)
    RAW.mkdir(parents=True, exist_ok=True)
    scene.render.filepath = str(RAW / "bar-3d.png")
    bpy.ops.render.render(write_still=True)
    print("EXPORTED bar-3d.png", flush=True)


def render_illum_button_atlas(out_name, btn_w_px, btn_h_px, cell_w, cell_h):
    """Render 2-frame (OFF / ON) 1970s Korg backlit smoked-amber push-button cap in Cycles."""
    scene = reset_scene(SAMPLES_SPRITE, transparent=True)
    setup_studio_lights(scene, (0.0, 0.0, 0.0), with_world=True)

    # Shadow catcher plane
    bpy.ops.mesh.primitive_plane_add(size=0.12, location=(0.0, 0.0, 0.0))
    catcher = bpy.context.active_object
    catcher.is_shadow_catcher = True

    w_m = btn_w_px / PX_PER_M
    h_m = btn_h_px / PX_PER_M
    d_m = 0.0042

    # Off material: deep smoked obsidian-amber translucent 1970s resin
    mat_off = bpy.data.materials.new("BtnOff")
    b_off = mat_off.node_tree.nodes.get("Principled BSDF")
    b_off.inputs["Base Color"].default_value = (0.055, 0.024, 0.010, 1.0)
    b_off.inputs["Roughness"].default_value = 0.24
    b_off.inputs["Coat Weight"].default_value = 0.65
    b_off.inputs["Coat Roughness"].default_value = 0.12

    # On material: rich warm incandescent 1970s Korg amber-gold backlit cap (calibrated for AgX)
    mat_on = bpy.data.materials.new("BtnOn")
    b_on = mat_on.node_tree.nodes.get("Principled BSDF")
    b_on.inputs["Base Color"].default_value = (0.98, 0.36, 0.03, 1.0)
    b_on.inputs["Roughness"].default_value = 0.20
    b_on.inputs["Coat Weight"].default_value = 0.72
    b_on.inputs["Coat Roughness"].default_value = 0.10
    b_on.inputs["Emission Color"].default_value = (1.0, 0.36, 0.025, 1.0)
    b_on.inputs["Emission Strength"].default_value = 1.45

    cap = add_beveled_box("BtnCap", (0.0, 0.0, d_m * 0.5 + 0.0002), (w_m, h_m, d_m), bevel=0.0010, mat=mat_off)
    make_ortho_cam(scene, 0.0, 0.0, cell_w, cell_h)

    atlas = np.zeros((cell_h, cell_w * 2, 4), dtype=np.float32)
    with tempfile.TemporaryDirectory() as td:
        tmp = Path(td) / "btn.png"
        scene.render.filepath = str(tmp)
        for i, mat in enumerate((mat_off, mat_on)):
            cap.data.materials[0] = mat
            bpy.ops.render.render(write_still=True)
            img = bpy.data.images.load(str(tmp), check_existing=False)
            arr = np.flipud(np.array(img.pixels[:], dtype=np.float32).reshape((cell_h, cell_w, 4)))
            bpy.data.images.remove(img)
            # Clean faint shadow-catcher ambient veil around edges
            a = arr[:, :, 3]
            veil = 18.0 / 255.0
            a = np.where(a >= 0.96, a, np.clip((a - veil) / (1.0 - veil), 0.0, 1.0) * 0.55)
            # Feather strictly to 0 near borders
            yy, xx = np.mgrid[0:cell_h, 0:cell_w].astype(np.float32)
            bp = 8.0
            bx = np.clip(np.minimum(xx, (cell_w - 1) - xx) / bp, 0.0, 1.0)
            by = np.clip(np.minimum(yy, (cell_h - 1) - yy) / bp, 0.0, 1.0)
            bm = (bx * bx * (3.0 - 2.0 * bx)) * (by * by * (3.0 - 2.0 * by))
            arr[:, :, 3] = np.where(a >= 0.96, a, a * bm)
            arr[arr[:, :, 3] <= 0.004, :3] = 0.0
            atlas[:, i * cell_w : (i + 1) * cell_w] = arr

    # Save RGBA atlas directly via Blender's native PNG writer (no PIL dependency inside Blender)
    out_img = bpy.data.images.new(out_name, width=cell_w * 2, height=cell_h, alpha=True, float_buffer=False)
    out_img.pixels.foreach_set(np.ascontiguousarray(np.flipud(atlas), dtype=np.float32).ravel())
    out_img.filepath_raw = str(OUT / out_name)
    out_img.file_format = "PNG"
    out_img.save()
    bpy.data.images.remove(out_img)
    print(f"EXPORTED {out_name} ({cell_w}x{cell_h} x 2)", flush=True)
    return {"file": out_name, "cell_w": cell_w, "cell_h": cell_h, "anchor": [cell_w // 2, cell_h // 2], "cols": 2, "frames": 2}


def calibrate_plate(filename, target_l=58.0, target_r=41.0, sample_bar=False):
    """Apply identical steel studio luminance calibration as clean_vst_pack_shadows.py."""
    im = Image.open(RAW / filename).convert("RGB")
    arr = np.array(im, dtype=np.float32) / 255.0
    H, W, _ = arr.shape

    def s2l(x):
        return np.where(x <= 0.04045, x / 12.92, ((x + 0.055) / 1.055) ** 2.4)

    def l2s(x):
        x = np.clip(x, 0.0, 1.0)
        return np.where(x <= 0.0031308, x * 12.92, 1.055 * (x ** (1.0 / 2.4)) - 0.055)

    lin = s2l(arr)
    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
    u = xx / max(1.0, W - 1.0)
    v = yy / max(1.0, H - 1.0)

    luma = 0.2126 * lin[:, :, 0] + 0.7152 * lin[:, :, 1] + 0.0722 * lin[:, :, 2]
    is_steel = 1.0 - np.clip((luma - 0.11) / 0.14, 0.0, 1.0)
    is_steel = is_steel * is_steel * (3.0 - 2.0 * is_steel)

    raw_u8 = np.clip(np.round(arr * 255.0), 0, 255)
    if sample_bar:
        # Sample clean uninterrupted steel span between CLEAR CABLES (2320) and PANEL tab (2690)
        mid_med = float(np.median(raw_u8[int(H * 0.25) : int(H * 0.75), int(W * 0.61) : int(W * 0.69)]))
        left_med = mid_med
        right_med = mid_med
    else:
        left_med = float(np.median(raw_u8[int(H * 0.20) : int(H * 0.45), int(W * 0.03) : int(W * 0.08)]))
        right_med = float(np.median(raw_u8[int(H * 0.20) : int(H * 0.45), int(W * 0.90) : int(W * 0.96)]))
    left_ratio = float(s2l(np.array([target_l / 255.0]))[0] / max(1e-4, s2l(np.array([left_med / 255.0]))[0]))
    right_ratio = float(s2l(np.array([target_r / 255.0]))[0] / max(1e-4, s2l(np.array([right_med / 255.0]))[0]))

    steel_gain = (left_ratio + (right_ratio - left_ratio) * (u ** 0.85)) * (0.96 + 0.06 * v)
    accent_gain = 0.97 + 0.04 * (1.0 - u)
    gain = steel_gain * is_steel + accent_gain * (1.0 - is_steel)

    out_srgb = np.clip(np.round(l2s(lin * gain[:, :, None]) * 255.0), 0, 255).astype(np.uint8)
    Image.fromarray(out_srgb, mode="RGB").save(OUT / filename, optimize=True)
    print(f"Calibrated {filename} ({W}x{H}, raw L={left_med:.1f} R={right_med:.1f})", flush=True)


def render_preview_composite():
    """Composite face-3d.png + bar-3d.png + output-face-3d.png + knobs/buttons for visual QA."""
    face = Image.open(OUT / "face-3d.png").convert("RGBA")
    bar = Image.open(OUT / "bar-3d.png").convert("RGBA")
    outp = Image.open(OUT / "output-face-3d.png").convert("RGBA")
    knob_atlas = Image.open(OUT / "knob-small-atlas.png").convert("RGBA")
    sw_atlas = Image.open(OUT / "slide-switch-atlas.png").convert("RGBA")
    btn_w_atlas = Image.open(OUT / "illum-btn-atlas.png").convert("RGBA")
    btn_s_atlas = Image.open(OUT / "illum-btn-sm-atlas.png").convert("RGBA")

    # Crop exact 12-o'clock frame from manifest.json grid atlases
    main_m = json.loads((OUT / "manifest.json").read_text())
    ks = main_m["sprites"]["knob_small"]
    kw, kh = ks["cell_w"], ks["cell_h"]
    kax, kay = ks["anchor"]
    k_cols = ks["cols"]
    f_mid = 24  # center of 0..48
    kc, kr = f_mid % k_cols, f_mid // k_cols
    knob_mid = knob_atlas.crop((kc * kw, kr * kh, (kc + 1) * kw, (kr + 1) * kh))

    sws = main_m["sprites"]["slide_switch"]
    sww, swh = sws["cell_w"], sws["cell_h"]
    swax, sway = sws["anchor"]
    sw_up = sw_atlas.crop((0, 0, sww, swh))

    # Composite controls onto output panel copy
    out_comp = outp.copy()
    for k in LAYOUT["knobs"]:
        cx, cy = int(round(k["pos"][0])), int(round(k["pos"][1]))
        # Place LEVEL knob at exact 0 dB mark (30/42 of 0..48 = frame 34)
        if k["id"] == "level":
            fi = 34
        elif k["id"] == "voices":
            fi = 36
        elif k["id"] == "entropy":
            fi = 3
        elif k["id"] == "spread":
            fi = 35
        elif k["id"] == "inner":
            fi = 22
        elif k["id"] == "double":
            fi = 7
        else:
            fi = 9
        c, r = fi % k_cols, fi // k_cols
        kf = knob_atlas.crop((c * kw, r * kh, (c + 1) * kw, (r + 1) * kh))
        out_comp.alpha_composite(kf, (cx - kax, cy - kay))
    for sw in LAYOUT["switches"]:
        cx, cy = int(round(sw["pos"][0])), int(round(sw["pos"][1]))
        out_comp.alpha_composite(sw_up, (cx - swax, cy - sway))

    lit = {"mode_poly", "prio_last", "st_scatter", "pl_even", "auto_gain"}
    f_btn = load_font(22)
    f_btn_sm = load_font(19)
    f_led = load_font(26)
    draw_o = ImageDraw.Draw(out_comp)
    for b in LAYOUT["buttons"]:
        cx, cy = int(round(b["pos"][0])), int(round(b["pos"][1]))
        is_on = b["id"] in lit
        atlas = btn_s_atlas if b["small"] else btn_w_atlas
        cw, ch = atlas.width // 2, atlas.height
        frame = atlas.crop((cw if is_on else 0, 0, cw * 2 if is_on else cw, ch))
        out_comp.alpha_composite(frame, (cx - cw // 2, cy - ch // 2))
        col = (24, 10, 4, 240) if is_on else (210, 165, 130, 210)
        draw_centered_tracked(draw_o, cx, cy, b["label"], f_btn_sm if b["small"] else f_btn, tracking=1.0, fill=col)

    sample_ro = {
        "voices": "8", "entropy": "5", "spread": "72", "inner": "45",
        "double": "OFF", "auto_gain": "-3.2", "drive": "4.5", "level": "0.0",
    }
    for ro in LAYOUT["readouts"]:
        x0, y0, x1, y1 = ro["rect"]
        txt = sample_ro.get(ro["id"], "0")
        col = (120, 75, 45, 180) if txt == "OFF" else (255, 174, 66, 255)
        draw_centered_tracked(draw_o, (x0 + x1) * 0.5, (y0 + y1) * 0.5, txt, f_led, tracking=1.0, fill=col)

    # Draw sample stereo dots in scope
    sx0, sy0, sx1, sy1 = LAYOUT["stereo_scope"]
    scy = (sy0 + sy1) * 0.5
    draw_o.line([(sx0 + 18, scy), (sx1 - 18, scy)], fill=(70, 52, 34, 180), width=2)
    draw_o.line([((sx0 + sx1) * 0.5, sy0 + 8), ((sx0 + sx1) * 0.5, sy1 - 8)], fill=(90, 68, 42, 180), width=2)
    for frac in (0.14, 0.30, 0.44, 0.56, 0.70, 0.86):
        dx = sx0 + 28 + frac * (sx1 - sx0 - 56)
        draw_o.ellipse([dx - 16, scy - 16, dx + 16, scy + 16], fill=(255, 150, 40, 80))
        draw_o.ellipse([dx - 8, scy - 8, dx + 8, scy + 8], fill=(255, 198, 92, 255))

    # Draw sample bar labels
    bar_comp = bar.copy()
    draw_b = ImageDraw.Draw(bar_comp)
    for key, label, col in (
        ("prev", "<", (235, 228, 212, 230)),
        ("next", ">", (235, 228, 212, 230)),
        ("preset_box", "01  INIT POLY BRASS   [REV 1]", (255, 180, 72, 255)),
        ("clear_btn", "CLEAR CABLES", (230, 224, 210, 225)),
        ("tab_panel", "PANEL", (210, 204, 192, 200)),
        ("tab_output", "OUTPUT", (255, 182, 74, 255)),
        ("tab_lfo", "LFO", (210, 204, 192, 200)),
        ("tab_arp", "ARP", (210, 204, 192, 200)),
    ):
        x0, y0, x1, y1 = LAYOUT["bar"][key]
        draw_centered_tracked(draw_b, (x0 + x1) * 0.5, (y0 + y1) * 0.5, label, f_led if key == "preset_box" else f_btn, tracking=1.4, fill=col)

    full = Image.new("RGBA", (FACE_W, face.height + BAR_H + OUT_H), (12, 12, 14, 255))
    full.paste(face, (0, 0))
    full.paste(bar_comp, (0, face.height))
    full.paste(out_comp, (0, face.height + BAR_H))

    out_preview_full = ROOT / "renders" / "if20-full-stack-preview.png"
    out_preview_out = ROOT / "renders" / "if20-output-panel-preview.png"
    out_preview_full.parent.mkdir(parents=True, exist_ok=True)
    full.resize((1920, int(round(full.height * 0.5))), Image.Resampling.LANCZOS).save(out_preview_full)
    out_comp.resize((1920, int(round(out_comp.height * 0.5))), Image.Resampling.LANCZOS).save(out_preview_out)
    print(f"WROTE {out_preview_full} and {out_preview_out}", flush=True)


def main():
    if PHASE in ("all", "textures"):
        build_output_silkscreen_textures()
    if PHASE in ("all", "render"):
        render_output_face()
        render_preset_bar()
        render_illum_button_atlas("illum-btn-atlas.png", 148, 56, 196, 100)
        render_illum_button_atlas("illum-btn-sm-atlas.png", 80, 50, 124, 92)
    if PHASE == "bar_render":
        render_preset_bar()
    if PHASE in ("all", "post", "bar_post"):
        if PHASE != "bar_post":
            calibrate_plate("output-face-3d.png", target_l=58.0, target_r=41.0)
        calibrate_plate("bar-3d.png", target_l=36.0, target_r=28.0, sample_bar=True)
        manifest = dict(LAYOUT)
        manifest["sprites"] = {
            "illum_btn": {"file": "illum-btn-atlas.png", "cell_w": 196, "cell_h": 100, "anchor": [98, 50], "cols": 2, "frames": 2},
            "illum_btn_sm": {"file": "illum-btn-sm-atlas.png", "cell_w": 124, "cell_h": 92, "anchor": [62, 46], "cols": 2, "frames": 2},
        }
        (OUT / "output-manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
        print("EXPORTED output-manifest.json", flush=True)
    if PHASE in ("all", "post", "preview", "bar_post"):
        render_preview_composite()


if __name__ == "__main__":
    main()
