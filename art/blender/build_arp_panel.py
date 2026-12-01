#!/usr/bin/env python3
"""Generate & render IF-20's 1970s Korg MS-20 style 3D ARPEGGIATOR / contour expansion panel in
Blender Cycles (native 4K), matching output-face-3d.png pixel for pixel in width, steel, silkscreen,
AgX look, side cheeks, Phillips corner screws and recessed wells.

The arpeggiator is Ohr's (the `arp-contour` crate Ohr and Olifant both pin); this plate is only its
static hardware. Everything live (button lamps, LED readouts, the contour, note bars, handles,
playhead, step tiles) is drawn by `if-20-test/src/arp.rs` on top of it, at the coordinates written
to arp-manifest.json.

Phases (run in this order):
  /opt/homebrew/bin/python3 build_arp_panel.py --phase textures   # silkscreen PBR maps (+ layout check)
  Blender --background --python build_arp_panel.py -- --phase render
  /opt/homebrew/bin/python3 build_arp_panel.py --phase post       # calibrate, manifest, preview

Outputs:
  textures/arp_{albedo,roughness,bump}.png
  vst-pack-raw/arp-face-3d.png    (raw Cycles render)
  vst-pack/arp-face-3d.png        (3840x900, steel calibrated target_l=58, target_r=41)
  vst-pack/arp-manifest.json      (4K panel-local pixel coordinates of every control and well)
  renders/if20-arp-panel-preview.png  (visual QA composite, 1920 wide)
"""
import json
import math
import os
import sys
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

if PHASE in ("all", "textures", "post", "preview", "check"):
    from PIL import Image, ImageDraw, ImageFilter, ImageFont

BLENDER_DIR = Path(__file__).resolve().parent
ROOT = Path(os.environ.get("MS20_ROOT", BLENDER_DIR.parent))
SPEC = (ROOT if "MS20_ROOT" in os.environ else BLENDER_DIR) / "spec.json"
ASSETS = ROOT / "assets"
TEXTURES = ROOT / "textures"
OUT = ROOT / "vst-pack"
RAW = ROOT / "vst-pack-raw"  # uncalibrated Cycles render (post calibrates it into OUT)
OUT.mkdir(parents=True, exist_ok=True)

spec = json.loads(SPEC.read_text())

# Exact horizontal alignment with face-3d.png / output-face-3d.png (3840 px @ 0.4270 m)
FACE_W = 3840
OUT_H = 900  # the three expansion drawers (OUTPUT, LFO, ARP) share 3840 x 900
ORTHO_W = 0.4270
PX_PER_M = FACE_W / ORTHO_W

SAMPLES_FACE = int(os.environ.get("MS20_SAMPLES_FACE", "64"))

FP_W_M = spec["faceplate_meters"]["width"]          # 0.4080025 m
ENC_W_M = spec["enclosure_meters"]["width"]         # 0.421041 m
CHEEK_W_M = spec["enclosure_meters"]["cheek_width"] # 0.0068855 m
OUT_H_M = OUT_H / PX_PER_M
OUT_FP_H_M = OUT_H_M - 0.0022

TEX_W = 5570
TEX_H = int(round(TEX_W * (OUT_FP_H_M / FP_W_M)))

# Bezel rims (metres): the output panel's 0.00095 for the big glass wells, a slimmer collar for
# the top strip so its two rows breathe.
RIM_BIG = 0.00095
RIM_SLIM = 0.0006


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
# Single source of truth: the arpeggiator panel layout, in 4K panel pixels (3840 x 900).
# Outer ivory frame matches face-3d.png / output-face-3d.png exactly: x in [94, 3743].
#   y  56..182  the control strip (legends at LABEL_Y, controls at CTRL_Y)
#   y 204..744  the CRT contour well (plot 232..728, a 496 px tall pitch / velocity field)
#   y 766..848  the step-tile trough
# ---------------------------------------------------------------------------
LABEL_Y = 74.0
CTRL_Y = 142.0
WELL_H = 72.0
# The backlit button atlases are drawn BUTTON_SCALE up (arp.rs scales them the same way), so
# the strip's caps are as tall as its LED wells.
BUTTON_SCALE = 1.15
WIDE = {"w": round(146.0 * BUTTON_SCALE, 1), "h": round(58.0 * BUTTON_SCALE, 1), "small": False}
SMALL = {"w": round(84.0 * BUTTON_SCALE, 1), "h": round(52.0 * BUTTON_SCALE, 1), "small": True}
SEP_Y = (54.0, 182.0)


def btn(id_, label, cx, kind):
    return {"id": id_, "label": label, "pos": [cx, CTRL_Y], **kind}


def well(id_, label, x0, x1, kind, unit=""):
    h = WELL_H * 0.5
    return {"id": id_, "label": label, "rect": [x0, CTRL_Y - h, x1, CTRL_Y + h], "kind": kind, "unit": unit}


LAYOUT = {
    "face": {"w": FACE_W, "h": OUT_H},
    "border": [94, 28, 3743, 872],
    "separators": [505, 1250, 2135, 2477, 2925],
    "title": {"text": "ARPEGGIATOR", "pos": [330.75, 72.0]},
    "button_scale": BUTTON_SCALE,
    "buttons": [
        btn("on", "ON", 330.0, WIDE),
        btn("layer_pitch", "PITCH", 610.0, WIDE),
        btn("layer_velocity", "VELOCITY", 788.0, WIDE),
        btn("draw", "DRAW", 968.0, SMALL),
        btn("invert", "INV", 1072.0, SMALL),
        btn("reverse", "REV", 1176.0, SMALL),
        btn("auto", "AUTO", 2060.0, SMALL),
        btn("skip", "SKIP", 2549.0, SMALL),
        btn("wait", "WAIT", 2653.0, SMALL),
        btn("hold", "HOLD", 2820.0, WIDE),
    ],
    # Shared recessed collars: one per group of buttons (segmented, like PRIORITY on the output panel)
    "button_groups": [["on"], ["layer_pitch", "layer_velocity"], ["draw", "invert", "reverse"],
                      ["auto"], ["skip", "wait"], ["hold"]],
    # Recessed dark-glass amber LED wells. select: click left/right half (or wheel) to step;
    # drag: vertical drag for smooth % adjustment; readout: display only.
    "wells": [
        well("shape", "SHAPE", 1270.0, 1510.0, "select"),
        well("octaves", "OCTAVES", 1532.0, 1642.0, "select"),
        well("rate", "RATE", 1664.0, 1844.0, "select"),
        well("steps", "STEPS", 1866.0, 1986.0, "select"),
        well("gate", "GATE", 2155.0, 2295.0, "drag", "%"),
        well("swing", "SWING", 2317.0, 2457.0, "drag", "%"),
        well("pattern", "PATTERN", 2945.0, 3185.0, "select"),
        well("loop", "LOOP", 3207.0, 3676.0, "readout"),
    ],
    "group_labels": [
        ["EDIT", 699.0], ["CONTOUR", 1072.0], ["RESTS & TIES", 2601.0], ["LATCH", 2820.0],
    ],
    # The CRT contour display well and its plot (pitch rail to the left of the plot).
    "display": [132, 204, 3706, 744],
    "plot": [212, 232, 3628, 728],
    # A strip of glass above the plot for the live corner legends (layer / DRAW / preview)
    "legend_y": 218,
    # The step-tile trough, its tiles spanning exactly the plot's columns.
    "steps": [204, 766, 3636, 848],
    "screws": [[136.0, 54.0], [3702.0, 54.0], [136.0, 846.0], [3702.0, 846.0]],
}
SCREW_R = 22.0


def load_font(size):
    for c in (
        "/System/Library/Fonts/Supplemental/DIN Alternate Bold.ttf",
        "/System/Library/Fonts/Supplemental/Arial Narrow Bold.ttf",
        "/System/Library/Fonts/HelveticaNeue.ttc",
    ):
        if Path(c).exists():
            return ImageFont.truetype(c, size)
    return ImageFont.load_default(size=size)


def tracked_extent(draw, text, font, tracking):
    widths = [draw.textlength(ch, font=font) for ch in text]
    total_w = sum(widths) + tracking * max(0, len(text) - 1)
    bbox = draw.textbbox((0, 0), text, font=font)
    return widths, total_w, bbox


def draw_centered_tracked(draw, cx, cy, text, font, tracking=0.0, fill=0):
    widths, total_w, bbox = tracked_extent(draw, text, font, tracking)
    th = bbox[3] - bbox[1]
    tx = cx - total_w * 0.5
    ty = cy - th * 0.5 - bbox[1]
    for ch, gw in zip(text, widths):
        draw.text((tx, ty), ch, fill=fill, font=font)
        tx += gw + tracking


# Silkscreen type sizes in 4K face px (the output panel's, a size up for the taller strip)
F_TITLE = 44
F_SUB = 25
F_SMALL = 20


def silkscreen_items():
    """Every silkscreen legend: (text, cx, cy, font_px, tracking_px)."""
    items = [(LAYOUT["title"]["text"], *LAYOUT["title"]["pos"], F_TITLE, 4.5)]
    for w in LAYOUT["wells"]:
        x0, _, x1, _ = w["rect"]
        items.append((w["label"], (x0 + x1) * 0.5, LABEL_Y, F_SUB, 1.6))
    for text, cx in LAYOUT["group_labels"]:
        items.append((text, cx, LABEL_Y, F_SUB, 1.6))
    return items


def group_rect(ids):
    bs = [b for b in LAYOUT["buttons"] if b["id"] in ids]
    x0 = min(b["pos"][0] - b["w"] * 0.5 for b in bs) - 6.0
    x1 = max(b["pos"][0] + b["w"] * 0.5 for b in bs) + 6.0
    h = max(b["h"] for b in bs)
    return [x0, CTRL_Y - h * 0.5 - 4.0, x1, CTRL_Y + h * 0.5 + 4.0]


def check_layout():
    """Fail loudly on any overlap: collars (with their rims), silkscreen legends, screws, frame."""
    img = Image.new("L", (16, 16))
    d = ImageDraw.Draw(img)
    rim_slim = RIM_SLIM * PX_PER_M
    rim_big = RIM_BIG * PX_PER_M
    boxes = []
    for ids in LAYOUT["button_groups"]:
        x0, y0, x1, y1 = group_rect(ids)
        boxes.append(("collar " + "/".join(ids), [x0 - rim_slim, y0 - rim_slim, x1 + rim_slim, y1 + rim_slim]))
    for w in LAYOUT["wells"]:
        x0, y0, x1, y1 = w["rect"]
        boxes.append(("well " + w["id"], [x0 - rim_slim, y0 - rim_slim, x1 + rim_slim, y1 + rim_slim]))
    for key, rim in (("display", rim_big), ("steps", rim_slim)):
        x0, y0, x1, y1 = LAYOUT[key]
        boxes.append((key, [x0 - rim, y0 - rim, x1 + rim, y1 + rim]))
    for i, (sx, sy) in enumerate(LAYOUT["screws"]):
        boxes.append((f"screw{i}", [sx - SCREW_R, sy - SCREW_R, sx + SCREW_R, sy + SCREW_R]))
    for text, cx, cy, fpx, tr in silkscreen_items():
        f = load_font(fpx)
        _, tw, bbox = tracked_extent(d, text, f, tr)
        th = bbox[3] - bbox[1]
        boxes.append((f"text {text}", [cx - tw * 0.5, cy - th * 0.5, cx + tw * 0.5, cy + th * 0.5]))
    for sx in LAYOUT["separators"]:
        boxes.append((f"sep{sx}", [sx - 1.5, SEP_Y[0], sx + 1.5, SEP_Y[1]]))

    bx0, by0, bx1, by1 = LAYOUT["border"]
    inner = [bx0 + 4, by0 + 4, bx1 - 4, by1 - 4]
    problems = []
    gaps = []
    for name, b in boxes:
        if b[0] < inner[0] or b[1] < inner[1] or b[2] > inner[2] or b[3] > inner[3]:
            problems.append(f"{name} {np.round(b, 1).tolist()} crosses the frame {inner}")
    for i in range(len(boxes)):
        for j in range(i + 1, len(boxes)):
            (na, a), (nb, b) = boxes[i], boxes[j]
            gx = max(a[0], b[0]) - min(a[2], b[2])
            gy = max(a[1], b[1]) - min(a[3], b[3])
            gap = max(gx, gy)
            if gap < 3.0:
                problems.append(f"{na} and {nb} overlap/touch (gap {gap:.1f}px)")
            else:
                gaps.append((gap, na, nb))
    gaps.sort()
    print("Layout check: tightest clearances:", ", ".join(f"{n1}|{n2} {g:.1f}px" for g, n1, n2 in gaps[:6]), flush=True)
    if problems:
        raise SystemExit("LAYOUT FAULTS:\n  " + "\n  ".join(problems))
    print(f"Layout check: {len(boxes)} items, zero overlaps", flush=True)


def build_arp_silkscreen_textures():
    """5570xTEX_H PBR albedo, roughness and bump maps, same steel and ink as output_*.png."""
    canvas = Image.new("L", (TEX_W, TEX_H), 255)  # white=metal, black=silkscreen ink
    draw = ImageDraw.Draw(canvas)
    s = TEX_W / (FP_W_M * PX_PER_M)  # tex px per 4K face px (~1.518)

    # 1. Outer ivory MS-20 frame
    x0, y0, x1, y1 = LAYOUT["border"]
    tx0, ty0 = face_px_to_tex(x0, y0)
    tx1, ty1 = face_px_to_tex(x1, y1)
    lw = max(2, int(round(4.0 * s)))
    draw.rectangle([tx0, ty0, tx1, ty1], outline=0, width=lw)

    # 2. Section separators in the control strip
    for sx in LAYOUT["separators"]:
        a = face_px_to_tex(sx, SEP_Y[0])
        b = face_px_to_tex(sx, SEP_Y[1])
        draw.line([a, b], fill=0, width=max(2, int(round(2.0 * s))))

    # 3. Legends
    fonts = {}
    for text, cx, cy, fpx, tr in silkscreen_items():
        f = fonts.setdefault(fpx, load_font(int(round(fpx * s))))
        tcx, tcy = face_px_to_tex(cx, cy)
        draw_centered_tracked(draw, tcx, tcy, text, f, tracking=tr * s, fill=0)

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
    Image.fromarray(alb, mode="RGB").save(TEXTURES / "arp_albedo.png", optimize=True)

    rgh = np.clip((0.50 + grain * 0.045) * (1.0 - ink) + 0.28 * ink, 0.15, 0.85)
    Image.fromarray(np.clip(rgh * 255.0, 0, 255).astype(np.uint8), mode="L").save(
        TEXTURES / "arp_roughness.png", optimize=True
    )
    bmp = np.clip(0.50 + grain * 0.10 + ink * 0.22, 0.0, 1.0)
    Image.fromarray(np.clip(bmp * 255.0, 0, 255).astype(np.uint8), mode="L").save(
        TEXTURES / "arp_bump.png", optimize=True
    )
    print(f"Built arp silkscreen PBR maps ({TEX_W}x{TEX_H})", flush=True)


# ---------------------------------------------------------------------------
# Blender Cycles (identical lighting & AgX look as build_output_panel.py / export_vst_pack.py)
# ---------------------------------------------------------------------------
def reset_scene(samples):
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
    print(f"Cycles device: {scene.cycles.device}", flush=True)
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.render.film_transparent = False
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGB"
    scene.render.image_settings.compression = 85
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"
    scene.view_settings.exposure = -0.30
    return scene


def setup_studio_lights(scene, center=(0.0, 0.0, 0.0)):
    world = bpy.data.worlds.new("StudioWorld")
    scene.world = world
    bg = world.node_tree.nodes.get("Background")
    bg.inputs["Color"].default_value = (0.012, 0.013, 0.016, 1.0)
    bg.inputs["Strength"].default_value = 0.65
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


def add_recessed_well(name, rect_px, bezel_mat, glass_mat, rim=RIM_BIG):
    """The output panel's well: beveled collar around a dark smoked-glass LED pocket."""
    x0, y0, x1, y1 = rect_px
    w_m = (x1 - x0) / PX_PER_M
    h_m = (y1 - y0) / PX_PER_M
    bx, by = face_px_to_blender((x0 + x1) * 0.5, (y0 + y1) * 0.5, OUT_H)
    add_beveled_box(f"{name}_Bezel", (bx, by, 0.00045), (w_m + rim * 2.0, h_m + rim * 2.0, 0.0009),
                    bevel=0.00028, mat=bezel_mat)
    add_beveled_box(f"{name}_Glass", (bx, by, 0.00072), (w_m, h_m, 0.00045), bevel=0.00012, mat=glass_mat)


def add_deep_well(name, rect_px, bezel_mat, glass_mat, rim=RIM_BIG, sink=0.0011):
    """A deep CRT pocket: a raised collar of four chamfered rails whose inner bevels catch the key
    light, around a smoked-glass screen sunk below the steel."""
    x0, y0, x1, y1 = rect_px
    w_m = (x1 - x0) / PX_PER_M
    h_m = (y1 - y0) / PX_PER_M
    bx, by = face_px_to_blender((x0 + x1) * 0.5, (y0 + y1) * 0.5, OUT_H)
    t = 0.0013  # collar height
    zc = t * 0.5
    bev = min(rim * 0.62, 0.00058)
    # top / bottom rails span the full outer width, left / right fill between them
    for side in (-1.0, 1.0):
        add_beveled_box(f"{name}_RailH{side}", (bx, by + side * (h_m + rim) * 0.5, zc),
                        (w_m + rim * 2.0, rim, t), bevel=bev, mat=bezel_mat)
        add_beveled_box(f"{name}_RailV{side}", (bx + side * (w_m + rim) * 0.5, by, zc),
                        (rim, h_m + rim * 0.2, t), bevel=bev, mat=bezel_mat)
    # sunk dark floor + smoked glass pane
    add_beveled_box(f"{name}_Floor", (bx, by, -sink - 0.0004), (w_m + 0.0002, h_m + 0.0002, 0.0008),
                    bevel=0.0, mat=bezel_mat)
    add_beveled_box(f"{name}_Glass", (bx, by, -sink + 0.0001), (w_m + 0.0001, h_m + 0.0001, 0.0003),
                    bevel=0.00008, mat=glass_mat)


def render_arp_face():
    scene = reset_scene(SAMPLES_FACE)
    setup_studio_lights(scene, (0.0, 0.0, 0.0))

    bpy.ops.mesh.primitive_plane_add(size=2.5, location=(0, 0, -0.045))
    desk = bpy.context.active_object
    desk.data.materials.append(make_metal_mat("DeskMat", (0.010, 0.011, 0.013), metallic=0.0, roughness=0.7))

    cheek_mat = make_metal_mat("SideCheek", (0.045, 0.048, 0.054), metallic=0.55, roughness=0.38)
    rail_mat = make_metal_mat("ChassisRail", (0.024, 0.026, 0.030), metallic=0.35, roughness=0.44)
    bezel_mat = make_metal_mat("WellBezel", (0.052, 0.055, 0.062), metallic=0.48, roughness=0.32)
    glass_mat = make_metal_mat("SmokedGlass", (0.006, 0.007, 0.008), metallic=0.05, roughness=0.14)
    crt_mat = make_metal_mat("CrtGlass", (0.0045, 0.0050, 0.0055), metallic=0.04, roughness=0.10)

    chassis = add_beveled_box("ChassisBody", (0.0, 0.0, -0.016), (ENC_W_M, OUT_H_M, 0.0318), bevel=0.0008, mat=rail_mat)
    for side in (-1.0, 1.0):
        cx = side * (FP_W_M * 0.5 + CHEEK_W_M * 0.5 + 0.0002)
        add_beveled_box(f"Cheek_{side}", (cx, 0.0, 0.00035), (CHEEK_W_M, OUT_H_M - 0.0004, 0.0024),
                        bevel=0.00045, mat=cheek_mat)

    # Silkscreen steel faceplate, with rectangular holes where the deep wells sink through it
    bpy.ops.mesh.primitive_plane_add(size=1.0, location=(0.0, 0.0, 0.00006))
    plane = bpy.context.active_object
    plane.name = "ArpFaceplate"
    plane.scale = (FP_W_M, OUT_FP_H_M, 1.0)
    bpy.ops.object.transform_apply(scale=True)
    mat = bpy.data.materials.new("ArpFaceplate_PBR")
    nt = mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["Metallic"].default_value = 0.22
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])
    tex_alb = nt.nodes.new("ShaderNodeTexImage")
    tex_alb.image = bpy.data.images.load(str(TEXTURES / "arp_albedo.png"))
    tex_alb.image.colorspace_settings.name = "sRGB"
    nt.links.new(tex_alb.outputs["Color"], bsdf.inputs["Base Color"])
    tex_rgh = nt.nodes.new("ShaderNodeTexImage")
    tex_rgh.image = bpy.data.images.load(str(TEXTURES / "arp_roughness.png"))
    tex_rgh.image.colorspace_settings.name = "Non-Color"
    nt.links.new(tex_rgh.outputs["Color"], bsdf.inputs["Roughness"])
    tex_bmp = nt.nodes.new("ShaderNodeTexImage")
    tex_bmp.image = bpy.data.images.load(str(TEXTURES / "arp_bump.png"))
    tex_bmp.image.colorspace_settings.name = "Non-Color"
    bump = nt.nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.12
    bump.inputs["Distance"].default_value = 0.00025
    nt.links.new(tex_bmp.outputs["Color"], bump.inputs["Height"])
    nt.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])
    plane.data.materials.append(mat)

    # Cut the two deep pockets out of the faceplate so the sunk glass is visible
    for key in ("display", "steps"):
        x0, y0, x1, y1 = LAYOUT[key]
        bx, by = face_px_to_blender((x0 + x1) * 0.5, (y0 + y1) * 0.5, OUT_H)
        bpy.ops.mesh.primitive_cube_add(size=1.0, location=(bx, by, 0.0))
        cutter = bpy.context.active_object
        cutter.scale = ((x1 - x0) / PX_PER_M, (y1 - y0) / PX_PER_M, 0.004)
        bpy.ops.object.transform_apply(scale=True)
        cutter.hide_render = True
        # through the faceplate and the chassis top, so the sunk glass is what the camera sees
        for target in (plane, chassis):
            mod = target.modifiers.new(f"Cut_{key}", "BOOLEAN")
            mod.operation = "DIFFERENCE"
            mod.object = cutter
            bpy.context.view_layer.objects.active = target
            bpy.ops.object.modifier_apply(modifier=mod.name)
        bpy.data.objects.remove(cutter, do_unlink=True)

    _, screw_col = import_glb_collection("screw_phillips")
    for idx, (sx, sy) in enumerate(LAYOUT["screws"]):
        bx, by = face_px_to_blender(sx, sy, OUT_H)
        instantiate(screw_col, f"Screw_{idx}", (bx, by, 0.00008), (idx * 37 + 11) % 180)

    for w in LAYOUT["wells"]:
        add_recessed_well(f"Well_{w['id']}", w["rect"], bezel_mat, glass_mat, rim=RIM_SLIM)
    for ids in LAYOUT["button_groups"]:
        add_recessed_well("BtnGroup_" + "_".join(ids), group_rect(ids), bezel_mat, glass_mat, rim=RIM_SLIM)

    add_deep_well("ContourCRT", LAYOUT["display"], bezel_mat, crt_mat, rim=RIM_BIG, sink=0.0012)
    add_deep_well("StepTrough", LAYOUT["steps"], bezel_mat, crt_mat, rim=RIM_SLIM, sink=0.0008)

    make_ortho_cam(scene, 0.0, 0.0, FACE_W, OUT_H)
    RAW.mkdir(parents=True, exist_ok=True)
    scene.render.filepath = str(RAW / "arp-face-3d.png")
    bpy.ops.render.render(write_still=True)
    print("EXPORTED arp-face-3d.png", flush=True)


# ---------------------------------------------------------------------------
# Post: steel calibration (same law as build_output_panel.calibrate_plate), manifest, preview
# ---------------------------------------------------------------------------
def s2l(x):
    return np.where(x <= 0.04045, x / 12.92, ((x + 0.055) / 1.055) ** 2.4)


def l2s(x):
    x = np.clip(x, 0.0, 1.0)
    return np.where(x <= 0.0031308, x * 12.92, 1.055 * (x ** (1.0 / 2.4)) - 0.055)


# Clean steel sample patches (panel px) on this plate: free of wells, legends, screws, the
# frame and their shadows (left: under the corner screw, before the title and ON; right: between
# the LOOP well and the frame).
STEEL_L = (104, 100, 166, 186)
STEEL_R = (3696, 100, 3736, 186)
# Where output-face-3d.png's own steel was sampled when it was calibrated to 58 / 41.
REF_L = (104, 76, 228, 146)
REF_R = (3650, 76, 3734, 146)


def steel_median(arr_u8, box):
    x0, y0, x1, y1 = box
    return float(np.median(arr_u8[y0:y1, x0:x1]))


def calibrate_arp_plate(filename="arp-face-3d.png", target_l=58.0, target_r=41.0):
    # Always from the raw render, so running post again never stacks gains.
    path = OUT / filename
    im = Image.open(RAW / filename).convert("RGB")
    arr = np.array(im, dtype=np.float32) / 255.0
    H, W, _ = arr.shape
    lin = s2l(arr)
    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
    u = xx / max(1.0, W - 1.0)
    v = yy / max(1.0, H - 1.0)
    luma = 0.2126 * lin[:, :, 0] + 0.7152 * lin[:, :, 1] + 0.0722 * lin[:, :, 2]
    is_steel = 1.0 - np.clip((luma - 0.11) / 0.14, 0.0, 1.0)
    is_steel = is_steel * is_steel * (3.0 - 2.0 * is_steel)
    raw_u8 = np.clip(np.round(arr * 255.0), 0, 255)
    left_med = steel_median(raw_u8, STEEL_L)
    right_med = steel_median(raw_u8, STEEL_R)
    # The target is the output plate's own steel at its sample patches (it was calibrated to
    # 58/41 there): matching it matches the two plates edge to edge. If that plate's layout has
    # since put something on those patches (not steel-dark), the 58 / 41 law itself is used.
    ref = OUT / "output-face-3d.png"
    if ref.exists():
        ref_u8 = np.array(Image.open(ref).convert("RGB"), dtype=np.float32)
        rl, rr = steel_median(ref_u8, REF_L), steel_median(ref_u8, REF_R)
        if 40.0 <= rl <= 76.0 and 28.0 <= rr <= 56.0 and rl > rr:
            target_l, target_r = rl, rr
        else:
            print(f"output-face-3d.png patches read L={rl:.1f} R={rr:.1f} (not steel): using 58 / 41", flush=True)
    ul = (STEEL_L[0] + STEEL_L[2]) * 0.5 / (W - 1.0)
    ur = (STEEL_R[0] + STEEL_R[2]) * 0.5 / (W - 1.0)
    left_ratio = float(s2l(np.array([target_l / 255.0]))[0] / max(1e-4, s2l(np.array([left_med / 255.0]))[0]))
    right_ratio = float(s2l(np.array([target_r / 255.0]))[0] / max(1e-4, s2l(np.array([right_med / 255.0]))[0]))
    t = np.clip((u - ul) / max(1e-6, ur - ul), 0.0, 1.0) ** 0.85
    steel_gain = (left_ratio + (right_ratio - left_ratio) * t) * (0.96 + 0.06 * v)
    # (0.96 + 0.06 v) is the output plate's vertical falloff; divide out its mean over the patch rows
    steel_gain /= (0.96 + 0.06 * ((STEEL_L[1] + STEEL_L[3]) * 0.5 / (H - 1.0)))
    accent_gain = 0.97 + 0.04 * (1.0 - u)
    gain = steel_gain * is_steel + accent_gain * (1.0 - is_steel)
    out_srgb = np.clip(np.round(l2s(lin * gain[:, :, None]) * 255.0), 0, 255).astype(np.uint8)
    Image.fromarray(out_srgb, mode="RGB").save(path, optimize=True)
    after = np.array(Image.open(path).convert("RGB"), dtype=np.float32)
    print(
        f"Calibrated {filename} ({W}x{H}): raw steel L={left_med:.1f} R={right_med:.1f} -> "
        f"L={steel_median(after, STEEL_L):.1f} R={steel_median(after, STEEL_R):.1f} "
        f"(target from output-face-3d.png: L={target_l:.1f} R={target_r:.1f})",
        flush=True,
    )


def write_manifest():
    m = json.loads(json.dumps(LAYOUT))
    m["button_group_rects"] = [{"ids": ids, "rect": group_rect(ids)} for ids in LAYOUT["button_groups"]]
    m["sprites"] = {
        "illum_btn": {"file": "illum-btn-atlas.png", "cell_w": 196, "cell_h": 100, "anchor": [98, 50], "cols": 2, "frames": 2},
        "illum_btn_sm": {"file": "illum-btn-sm-atlas.png", "cell_w": 124, "cell_h": 92, "anchor": [62, 46], "cols": 2, "frames": 2},
    }
    m["arp_contour"] = {"crate": "arp-contour", "version": "0.1.0", "max_steps": 64}
    (OUT / "arp-manifest.json").write_text(json.dumps(m, indent=2) + "\n")
    print("EXPORTED arp-manifest.json", flush=True)


NOTE_NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]


def note_name(n):
    return f"{NOTE_NAMES[n % 12]}{n // 12 - 1}"


def render_preview():
    """Composite plate + lamps + LED text + a mock live contour (C3 E3 G3 over 2 octaves, Up,
    8 steps, step 3 playing, one rest and one tie) for visual QA. Rust draws the real thing
    (`arp.rs`), at the same sizes: sk = 1.6 px per 2400-wide unit."""
    sk = FACE_W / 2400.0
    scale = LAYOUT["button_scale"]
    face = Image.open(OUT / "arp-face-3d.png").convert("RGBA")
    if face.size != (FACE_W, OUT_H):
        raise SystemExit(f"arp-face-3d.png is {face.size}, expected {(FACE_W, OUT_H)}")

    def frames(name):
        atlas = Image.open(OUT / name).convert("RGBA")
        cw, ch = atlas.width // 2, atlas.height
        size = (round(cw * scale), round(ch * scale))
        return [atlas.crop((k * cw, 0, (k + 1) * cw, ch)).resize(size, Image.Resampling.LANCZOS) for k in (0, 1)]

    btn_w, btn_s = frames("illum-btn-atlas.png"), frames("illum-btn-sm-atlas.png")
    comp = face.copy()
    d = ImageDraw.Draw(comp, "RGBA")
    lit = {"on", "layer_pitch", "auto", "skip"}
    f_btn = load_font(round(23 * scale))
    f_btn_sm = load_font(round(20 * scale))
    f_led = load_font(34)
    f_rail = load_font(22)
    f_tile = load_font(30)
    f_legend = load_font(20)
    for b in LAYOUT["buttons"]:
        cx, cy = int(round(b["pos"][0])), int(round(b["pos"][1]))
        on = b["id"] in lit
        frame = (btn_s if b["small"] else btn_w)[1 if on else 0]
        comp.alpha_composite(frame, (cx - frame.width // 2, cy - frame.height // 2))
        col = (24, 10, 4, 240) if on else (216, 178, 138, 220)
        draw_centered_tracked(d, cx, cy, b["label"], f_btn_sm if b["small"] else f_btn, tracking=1.2, fill=col)
    sample = {"shape": "<   UP   >", "octaves": "<  2  >", "rate": "<  1/16  >", "steps": "<  8  >",
              "gate": "65%", "swing": "0%", "pattern": "<  TIDE  >", "loop": "STEP 3/8    2 BEATS"}
    for w in LAYOUT["wells"]:
        x0, y0, x1, y1 = w["rect"]
        draw_centered_tracked(d, (x0 + x1) * 0.5, (y0 + y1) * 0.5, sample[w["id"]], f_led, tracking=1.2,
                              fill=(255, 178, 70, 255))
        if w["kind"] == "drag":
            f = 0.65 if w["id"] == "gate" else 0.0
            d.rectangle([x0 + 10, y1 - 8, x1 - 10, y1 - 6], fill=(90, 60, 30, 120))
            d.rectangle([x0 + 10, y1 - 8, x0 + 10 + (x1 - x0 - 20) * f, y1 - 6], fill=(255, 170, 60, 220))

    # Mock contour, on its own layer so alpha blends
    layer = Image.new("RGBA", comp.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    px0, py0, px1, py1 = LAYOUT["plot"]
    pool = [48, 52, 55, 60, 64, 67]          # C3 E3 G3 C4 E4 G4: two octaves of the chord
    n = len(pool)
    total = 8
    ranks = [0, 1, 2, None, 3, 4, 5, 5]      # step 4 a rest, step 8 a tie (holds G4)
    kinds = ["note", "note", "note", "rest", "note", "note", "note", "tie"]
    playing = 2
    lvl = lambda r: r / (n - 1)
    X = lambda x: px0 + x * (px1 - px0)
    Y = lambda y: py0 + (1.0 - y) * (py1 - py0)
    # scanlines + phosphor wash
    d.rectangle([px0, py0, px1, py1], fill=(255, 140, 40, 6))
    yy = float(py0)
    while yy < py1:
        d.line([(px0, yy), (px1, yy)], fill=(0, 0, 0, 46), width=1)
        yy += 4.0 * sk * 0.75
    for i, p in enumerate(pool):
        octave = i > 0 and (p - pool[0]) % 12 == 0
        d.line([(px0, Y(lvl(i))), (px1, Y(lvl(i)))], fill=(168, 112, 52, 150 if octave else 76), width=3 if octave else 2)
        tw = d.textlength(note_name(p), font=f_rail)
        d.text((px0 - 14 * sk - tw, Y(lvl(i)) - 11), note_name(p), font=f_rail, fill=(196, 150, 92, 230))
    for i in range(total):
        beat = i % 4 == 0
        d.line([(X(i / total), py0), (X(i / total), py1)], fill=(168, 112, 52, 107 if beat else 46), width=2)
    # playhead column
    d.rectangle([X(playing / total), py0, X((playing + 1) / total), py1], fill=(255, 150, 40, 26))
    d.line([(X(playing / total), py0), (X(playing / total), py1)], fill=(255, 150, 40, 56), width=8)
    d.line([(X(playing / total), py0), (X(playing / total), py1)], fill=(255, 220, 150, 242), width=3)
    # the contour through the corners (step starts), held flat to the plot's edges
    corners = [(X(i / total), Y(lvl(r))) for i, r in enumerate(ranks) if r is not None and kinds[i] == "note"]
    pts = corners + [(X(1.0), corners[-1][1])]
    d.polygon([(px0, corners[0][1])] + pts + [(X(1.0), py1), (px0, py1)], fill=(255, 168, 58, 18))
    d.line(pts, fill=(255, 168, 58, 31), width=int(11 * sk), joint="curve")
    d.line(pts, fill=(255, 168, 58, 56), width=int(5.5 * sk), joint="curve")
    d.line(pts, fill=(255, 168, 58, 242), width=int(round(2.2 * sk)), joint="curve")
    for i in range(total):
        if kinds[i] != "note":
            continue
        x0 = X(i / total)
        end = (i + (2 if i + 1 < total and kinds[i + 1] == "tie" else 0.65)) / total
        y = Y(lvl(ranks[i]))
        hot = i == playing
        core = (255, 220, 150) if hot else (255, 168, 58)
        d.rounded_rectangle([x0 - 2 * sk, y - 7 * sk, X(end) + 2 * sk, y + 7 * sk], radius=6 * sk,
                            fill=(255, 168, 58, 90 if hot else 40))
        d.rounded_rectangle([x0, y - 3.5 * sk, X(end), y + 3.5 * sk], radius=3 * sk, fill=(*core, 255))
        r = (8.5 if hot else 6.5) * sk
        d.ellipse([x0 - r - 5 * sk, y - r - 5 * sk, x0 + r + 5 * sk, y + r + 5 * sk], fill=(255, 168, 58, 64 if hot else 26))
        d.ellipse([x0 - r, y - r, x0 + r, y + r], outline=(255, 168, 58, 255), width=int(2.4 * sk),
                  fill=(255, 168, 58, 255) if hot else (10, 9, 8, 255))
    # corner legends on the glass strip above the plot
    ly = LAYOUT["legend_y"]
    d.text((px0 + 16 * sk, ly), "PITCH", font=f_legend, fill=(196, 150, 92, 180), anchor="lm")
    # step tiles
    sx0, sy0, sx1, sy1 = LAYOUT["steps"]
    gap = 3.0 * sk
    for i in range(total):
        a, b = X(i / total) + gap, X((i + 1) / total) - gap
        hot = i == playing
        t0, t1 = sy0 + 6 * sk, sy1 - 6 * sk
        d.rounded_rectangle([a, t0, b, t1], radius=4 * sk,
                            fill=(84, 52, 18, 242) if hot else (20, 19, 18, 235),
                            outline=(255, 220, 150, 255) if hot else (84, 72, 58, 191), width=int(round((2.0 if hot else 1.3) * sk)))
        if hot:
            d.rounded_rectangle([a + 3 * sk, t1 - 4.5 * sk, b - 3 * sk, t1 - 2 * sk], radius=1, fill=(255, 168, 58, 255))
        cx, cy = (a + b) / 2, (t0 + t1) / 2
        ink = (255, 220, 150, 255) if hot else (196, 150, 92, 217)
        if kinds[i] == "note":
            draw_centered_tracked(d, cx, cy, note_name(pool[ranks[i]]), f_tile, 1.2,
                                  fill=(255, 220, 150, 255) if hot else (236, 196, 140, 235))
        elif kinds[i] == "rest":
            k = 9 * sk
            d.line([(cx - k, cy - k), (cx + k, cy + k)], fill=ink, width=int(2.2 * sk))
            d.line([(cx - k, cy + k), (cx + k, cy - k)], fill=ink, width=int(2.2 * sk))
        else:
            k = 20 * sk
            d.arc([cx - k, cy - 6 * sk, cx + k, cy + 14 * sk], 200, 340, fill=ink, width=int(2.2 * sk))

    comp.alpha_composite(layer)
    out = ROOT / "renders" / "if20-arp-panel-preview.png"
    out.parent.mkdir(parents=True, exist_ok=True)
    comp.convert("RGB").resize((1920, OUT_H // 2), Image.Resampling.LANCZOS).save(out)
    print(f"WROTE {out} (from the {face.size[0]}x{face.size[1]} plate)", flush=True)


def main():
    if PHASE in ("all", "textures", "check"):
        check_layout()
    if PHASE in ("all", "textures"):
        build_arp_silkscreen_textures()
    if PHASE in ("all", "render"):
        render_arp_face()
    if PHASE in ("all", "post"):
        calibrate_arp_plate("arp-face-3d.png", target_l=58.0, target_r=41.0)
        write_manifest()
    if PHASE in ("all", "post", "preview"):
        render_preview()


if __name__ == "__main__":
    main()
