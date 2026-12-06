"""Export a VST-ready 0-degree flat-orthographic Blender Cycles sprite pack for tiny-skia / softbuffer.

By default, read blender/spec.json and use the parent art directory for textures,
assets, and outputs. With MS20_ROOT set, read spec.json and use those subdirectories
directly under the staging root.

Produces in vst-pack/:
  - face-3d.png                 (2400x778 static panel plate: chassis, silkscreen, jacks, DIN, bezels, screws)
  - knob-large-atlas.png        (13x5 grid = 65 frames, -150..+150 deg, 180x180 RGBA with Shadow Catcher)
  - knob-large-detent-atlas.png (4x1 grid = 4 frames, -45/-15/+15/+45 deg, 180x180 RGBA with Shadow Catcher)
  - knob-small-atlas.png        (13x5 grid = 65 frames, -150..+150 deg, 144x144 RGBA with Shadow Catcher)
  - slide-switch-atlas.png      (2x1 grid = OFF/ON, 64x96 RGBA with Shadow Catcher)
  - trig-button-atlas.png       (2x1 grid = UP/DOWN, 64x64 RGBA with Shadow Catcher)
  - led-amber-glow.png          (128x128 RGB additive glow map for BlendMode::Plus)
  - led-red-glow.png            (128x128 RGB additive glow map for BlendMode::Plus)
  - patch-plugs-atlas.png       (6x1 grid = 6 cable-colored 3.5mm plugs, 72x72 RGBA with Shadow Catcher)
  - manifest.json               (exact pixel coordinates, anchors, grid geometry, and control metadata)

The original face and sprite renders are also written to vst-pack-raw/ for the cleaner.
"""
import json
import math
import os
import shutil
import tempfile
from pathlib import Path

import bpy
import numpy as np
from mathutils import Vector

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
CY = spec["faceplate_svg_bounds"]["cy"]

# Master orthographic resolution: native 4K 3840x1245 @ 0.4270 m horizontal span (1.6x of 2400x778)
FACE_W = int(os.environ.get("MS20_FACE_W", "3840"))
FACE_H = int(round(FACE_W * 778.0 / 2400.0))
SCALE_K = FACE_W / 2400.0
ORTHO_W = 0.4270
PX_PER_M = FACE_W / ORTHO_W

SAMPLES_FACE = int(os.environ.get("MS20_SAMPLES_FACE", "64"))
SAMPLES_SPRITE = int(os.environ.get("MS20_SAMPLES_SPRITE", "32"))
CONT_FRAMES = int(os.environ.get("MS20_CONT_FRAMES", "49"))
CONT_COLS = int(os.environ.get("MS20_CONT_COLS", "7"))

CABLE_HEX = ["#d9382e", "#e8e2d0", "#3b9b68", "#2f70cf", "#e5a830", "#8e52c8"]


def svg_to_blender(sx, sy, z=0.0):
    return ((sx - CX) * SCALE, -(sy - CY) * SCALE, z)


def svg_to_face_px(sx, sy):
    bx, by, _ = svg_to_blender(sx, sy, 0.0)
    return [round(FACE_W * 0.5 + bx * PX_PER_M, 2), round(FACE_H * 0.5 - by * PX_PER_M, 2)]


def reset_scene(samples, transparent=False):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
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

    # Identical studio rig used for BOTH static plate and every moving sprite
    # Broad overhead softbox keeps steel falloff rich & even across the 408mm faceplate
    area("KeySoftbox", (-0.16, 0.28, 0.44), 5.4, 0.44, 0.24, (1.0, 0.96, 0.91))
    area("FillSoftbox", (0.30, -0.22, 0.34), 1.9, 0.48, 0.30, (0.80, 0.89, 1.0))
    area("RimStrip", (0.0, 0.36, 0.20), 3.2, 0.60, 0.08, (1.0, 0.93, 0.84))


def make_ortho_cam(scene, cx, cy, w_px, h_px):
    cam_data = bpy.data.cameras.new("OrthoCam")
    cam_data.type = "ORTHO"
    cam_data.clip_start = 0.01
    cam_data.clip_end = 5.0
    # Blender ortho_scale is the longer sensor edge when sensor_fit == AUTO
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


def add_shadow_catcher():
    bpy.ops.mesh.primitive_plane_add(size=0.30, location=(0.0, 0.0, 0.0))
    plane = bpy.context.active_object
    plane.name = "ShadowCatcher"
    plane.is_shadow_catcher = True
    mat = bpy.data.materials.new("CatcherMat")
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = (0.03, 0.03, 0.035, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.55
    plane.data.materials.append(mat)
    return plane


def read_png_rgba(path):
    img = bpy.data.images.load(str(path), check_existing=False)
    w, h = img.size
    arr = np.array(img.pixels[:], dtype=np.float32).reshape((h, w, 4))
    bpy.data.images.remove(img)
    # Blender stores bottom-to-top; flip to top-to-bottom for atlas assembly
    return np.flipud(arr)


def save_rgba_png(arr_top_down, out_path, mode="RGBA"):
    h, w, c = arr_top_down.shape
    flipped = np.flipud(arr_top_down).astype(np.float32)
    img = bpy.data.images.new("AtlasOut", width=w, height=h, alpha=(mode == "RGBA"))
    img.pixels.foreach_set(flipped.ravel())
    img.filepath_raw = str(out_path)
    img.file_format = "PNG"
    bpy.context.scene.render.image_settings.color_mode = mode
    img.save()
    bpy.data.images.remove(img)


def save_raw_atlas(atlas, filename):
    RAW.mkdir(parents=True, exist_ok=True)
    save_rgba_png(atlas, RAW / filename)
    shutil.copyfile(RAW / filename, OUT / filename)


def render_static_face():
    scene = reset_scene(SAMPLES_FACE, transparent=False)
    setup_studio_lights(scene, (0.0, 0.0, 0.0), with_world=True)

    # Dark backdrop plane under enclosure
    bpy.ops.mesh.primitive_plane_add(size=2.5, location=(0, 0, -spec["enclosure_meters"]["depth"] - 0.0005))
    desk = bpy.context.active_object
    dmat = bpy.data.materials.new("DeskMat")
    dmat.node_tree.nodes.get("Principled BSDF").inputs["Base Color"].default_value = (0.010, 0.011, 0.013, 1.0)
    desk.data.materials.append(dmat)

    tpls = {}
    for nm in ["chassis", "jack_35mm", "slide_switch_bezel", "led_dome", "trig_button_bezel", "screw_phillips"]:
        _, col = import_glb_collection(nm)
        tpls[nm] = col

    instantiate(tpls["chassis"], "Chassis")

    # Silkscreen faceplate
    w = spec["faceplate_meters"]["width"]
    h = spec["faceplate_meters"]["height"]
    bpy.ops.mesh.primitive_plane_add(size=1.0, location=(0.0, 0.0, 0.00006))
    plane = bpy.context.active_object
    plane.scale = (w, h, 1.0)
    bpy.ops.object.transform_apply(scale=True)
    mat = bpy.data.materials.new("Faceplate_PBR")
    nt = mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["Metallic"].default_value = 0.22
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    tex_alb = nt.nodes.new("ShaderNodeTexImage")
    tex_alb.image = bpy.data.images.load(str(TEXTURES / "panel_albedo.png"))
    tex_alb.image.colorspace_settings.name = "sRGB"
    nt.links.new(tex_alb.outputs["Color"], bsdf.inputs["Base Color"])

    tex_rgh = nt.nodes.new("ShaderNodeTexImage")
    tex_rgh.image = bpy.data.images.load(str(TEXTURES / "panel_roughness.png"))
    tex_rgh.image.colorspace_settings.name = "Non-Color"
    nt.links.new(tex_rgh.outputs["Color"], bsdf.inputs["Roughness"])

    tex_bmp = nt.nodes.new("ShaderNodeTexImage")
    tex_bmp.image = bpy.data.images.load(str(TEXTURES / "panel_bump.png"))
    tex_bmp.image.colorspace_settings.name = "Non-Color"
    bump = nt.nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.12
    bump.inputs["Distance"].default_value = 0.00025
    nt.links.new(tex_bmp.outputs["Color"], bump.inputs["Height"])
    nt.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])
    plane.data.materials.append(mat)

    # Static panel hardware (bezels, jacks, MIDI DIN, dark unlit LEDs, screws)
    for sw in spec["switches"]:
        instantiate(tpls["slide_switch_bezel"], f"SwBezel_{sw['id']}", svg_to_blender(sw["x"], sw["y"], 0.00008))
    for j in spec["jacks"]:
        instantiate(tpls["jack_35mm"], f"Jack_{j['id']}", svg_to_blender(j["x"], j["y"], 0.00008))
    for l in spec["leds"]:
        loc = svg_to_blender(l["x"], l["y"], 0.00008)
        instantiate(tpls["led_dome"], f"Led_{l['id']}", loc)
        # Subtle dark tinted glass cap for unlit state
        hx = l["color"]
        r, g, b = int(hx[1:3], 16) / 255.0, int(hx[3:5], 16) / 255.0, int(hx[5:7], 16) / 255.0
        bpy.ops.mesh.primitive_uv_sphere_add(segments=18, ring_count=10, radius=0.00148, location=(loc[0], loc[1], 0.0013))
        dome = bpy.context.active_object
        lmat = bpy.data.materials.new(f"LedOff_{l['id']}")
        lbsdf = lmat.node_tree.nodes.get("Principled BSDF")
        lbsdf.inputs["Base Color"].default_value = (r * 0.18, g * 0.18, b * 0.18, 1.0)
        lbsdf.inputs["Roughness"].default_value = 0.12
        dome.data.materials.append(lmat)

    instantiate(tpls["trig_button_bezel"], "TrigBezel", svg_to_blender(spec["trig_sw"]["x"], spec["trig_sw"]["y"], 0.00008))
    for idx, (sx, sy) in enumerate(spec["screws"]):
        instantiate(tpls["screw_phillips"], f"Screw_{idx}", svg_to_blender(sx, sy, 0.00008), (idx * 37) % 180)

    make_ortho_cam(scene, 0.0, 0.0, FACE_W, FACE_H)
    RAW.mkdir(parents=True, exist_ok=True)
    raw_face = RAW / "face-3d.png"
    scene.render.filepath = str(raw_face)
    bpy.ops.render.render(write_still=True)
    shutil.copyfile(raw_face, OUT / raw_face.name)
    print("EXPORTED face-3d.png", flush=True)


def render_knob_atlas(glb_name, angles_deg, cell_size, anchor_xy, cols, out_name):
    scene = reset_scene(SAMPLES_SPRITE, transparent=True)
    setup_studio_lights(scene, (0.0, 0.0, 0.0), with_world=True)
    add_shadow_catcher()
    _, col = import_glb_collection(glb_name)
    knob = instantiate(col, "Knob", (0.0, 0.0, 0.0001), 0.0)

    # Anchor (ax, ay) in cell pixels (from top-left) maps to world (0, 0):
    # cell center is at (cell_size/2, cell_size/2), so camera center offset in world meters:
    ax, ay = anchor_xy
    cam_cx = (cell_size * 0.5 - ax) / PX_PER_M
    cam_cy = -(cell_size * 0.5 - ay) / PX_PER_M
    make_ortho_cam(scene, cam_cx, cam_cy, cell_size, cell_size)

    rows = math.ceil(len(angles_deg) / cols)
    atlas = np.zeros((rows * cell_size, cols * cell_size, 4), dtype=np.float32)

    with tempfile.TemporaryDirectory() as td:
        tmp_png = Path(td) / "frame.png"
        scene.render.filepath = str(tmp_png)
        for i, deg in enumerate(angles_deg):
            # Clockwise positive dial deg = negative Z rotation in Blender
            knob.rotation_euler = (0.0, 0.0, math.radians(-deg))
            bpy.ops.render.render(write_still=True)
            frame = read_png_rgba(tmp_png)
            r, c = divmod(i, cols)
            atlas[r * cell_size : (r + 1) * cell_size, c * cell_size : (c + 1) * cell_size] = frame

    save_raw_atlas(atlas, out_name)
    print(f"EXPORTED {out_name} ({cols}x{rows}, {len(angles_deg)} frames)", flush=True)
    return {"file": out_name, "cell_w": cell_size, "cell_h": cell_size, "anchor": [ax, ay], "cols": cols, "rows": rows, "frames": len(angles_deg)}


def render_switch_atlas():
    cell_w = int(round(64 * SCALE_K))
    cell_h = int(round(96 * SCALE_K))
    ax = int(round(28 * SCALE_K))
    ay = int(round(46 * SCALE_K))
    scene = reset_scene(SAMPLES_SPRITE, transparent=True)
    setup_studio_lights(scene, (0.0, 0.0, 0.0), with_world=True)
    add_shadow_catcher()
    _, col = import_glb_collection("slide_switch_cap")
    cap = instantiate(col, "SwCap", (0.0, 0.0, 0.00008), 0.0)

    cam_cx = (cell_w * 0.5 - ax) / PX_PER_M
    cam_cy = -(cell_h * 0.5 - ay) / PX_PER_M
    make_ortho_cam(scene, cam_cx, cam_cy, cell_w, cell_h)

    travel = spec["part_dimensions_meters"]["slide_switch"]["actuator_travel"]
    atlas = np.zeros((cell_h, cell_w * 2, 4), dtype=np.float32)
    with tempfile.TemporaryDirectory() as td:
        tmp_png = Path(td) / "sw.png"
        scene.render.filepath = str(tmp_png)
        for i, dy in enumerate((-travel * 0.5, travel * 0.5)):  # 0=OFF(down), 1=ON(up)
            cap.location = (0.0, dy, 0.00008)
            bpy.ops.render.render(write_still=True)
            atlas[:, i * cell_w : (i + 1) * cell_w] = read_png_rgba(tmp_png)

    save_raw_atlas(atlas, "slide-switch-atlas.png")
    print("EXPORTED slide-switch-atlas.png", flush=True)
    return {"file": "slide-switch-atlas.png", "cell_w": cell_w, "cell_h": cell_h, "anchor": [ax, ay], "cols": 2, "rows": 1, "frames": 2}


def render_trig_atlas():
    cell_w = int(round(64 * SCALE_K))
    cell_h = int(round(64 * SCALE_K))
    ax = int(round(28 * SCALE_K))
    ay = int(round(28 * SCALE_K))
    scene = reset_scene(SAMPLES_SPRITE, transparent=True)
    setup_studio_lights(scene, (0.0, 0.0, 0.0), with_world=True)
    add_shadow_catcher()
    _, col = import_glb_collection("trig_button_cap")
    cap = instantiate(col, "TrigCap", (0.0, 0.0, 0.00008), 0.0)

    cam_cx = (cell_w * 0.5 - ax) / PX_PER_M
    cam_cy = -(cell_h * 0.5 - ay) / PX_PER_M
    make_ortho_cam(scene, cam_cx, cam_cy, cell_w, cell_h)

    press = spec["part_dimensions_meters"]["trig_button"]["press_travel"]
    atlas = np.zeros((cell_h, cell_w * 2, 4), dtype=np.float32)
    with tempfile.TemporaryDirectory() as td:
        tmp_png = Path(td) / "trig.png"
        scene.render.filepath = str(tmp_png)
        for i, dz in enumerate((0.00008, 0.00008 - press)):  # 0=UP, 1=DOWN
            cap.location = (0.0, 0.0, dz)
            bpy.ops.render.render(write_still=True)
            atlas[:, i * cell_w : (i + 1) * cell_w] = read_png_rgba(tmp_png)

    save_raw_atlas(atlas, "trig-button-atlas.png")
    print("EXPORTED trig-button-atlas.png", flush=True)
    return {"file": "trig-button-atlas.png", "cell_w": cell_w, "cell_h": cell_h, "anchor": [ax, ay], "cols": 2, "rows": 1, "frames": 2}


def render_led_glow(hex_col, out_name):
    size = 128
    scene = reset_scene(SAMPLES_SPRITE, transparent=False)
    # Zero ambient/studio lights: render PURE additive emission + spillover onto charcoal panel!
    world = bpy.data.worlds.new("BlackWorld")
    scene.world = world
    bg = world.node_tree.nodes.get("Background")
    bg.inputs["Color"].default_value = (0.0, 0.0, 0.0, 1.0)
    bg.inputs["Strength"].default_value = 0.0

    # Matte panel surface to catch realistic LED light falloff
    bpy.ops.mesh.primitive_plane_add(size=0.12, location=(0.0, 0.0, 0.0))
    p = bpy.context.active_object
    pmat = bpy.data.materials.new("PanelSpill")
    pbsdf = pmat.node_tree.nodes.get("Principled BSDF")
    pbsdf.inputs["Base Color"].default_value = (0.032, 0.033, 0.036, 1.0)
    pbsdf.inputs["Roughness"].default_value = 0.45
    pbsdf.inputs["Metallic"].default_value = 0.22
    p.data.materials.append(pmat)

    r = int(hex_col[1:3], 16) / 255.0
    g = int(hex_col[3:5], 16) / 255.0
    b = int(hex_col[5:7], 16) / 255.0
    bpy.ops.mesh.primitive_uv_sphere_add(segments=24, ring_count=16, radius=0.00150, location=(0.0, 0.0, 0.0013))
    dome = bpy.context.active_object
    lmat = bpy.data.materials.new("GlowDome")
    lbsdf = lmat.node_tree.nodes.get("Principled BSDF")
    lbsdf.inputs["Base Color"].default_value = (r * 0.4, g * 0.4, b * 0.4, 1.0)
    lbsdf.inputs["Roughness"].default_value = 0.08
    lbsdf.inputs["Emission Color"].default_value = (r, g, b, 1.0)
    lbsdf.inputs["Emission Strength"].default_value = 22.0
    dome.data.materials.append(lmat)

    ldata = bpy.data.lights.new("LedPoint", type="POINT")
    ldata.energy = 0.042
    ldata.color = (r, g, b)
    ldata.shadow_soft_size = 0.0025
    lobj = bpy.data.objects.new("LedPoint", ldata)
    scene.collection.objects.link(lobj)
    lobj.location = (0.0, 0.0, 0.0042)

    make_ortho_cam(scene, 0.0, 0.0, size, size)
    with tempfile.TemporaryDirectory() as td:
        tmp_png = Path(td) / "led.png"
        scene.render.filepath = str(tmp_png)
        bpy.ops.render.render(write_still=True)
        arr = read_png_rgba(tmp_png)
        # Apply smooth radial vignette so edges fade strictly to 0.000 (zero square seam under BlendMode::Plus)
        yy, xx = np.mgrid[0:size, 0:size].astype(np.float32)
        dist = np.hypot(xx - (size * 0.5 - 0.5), yy - (size * 0.5 - 0.5)) / (size * 0.5)
        falloff = np.clip(1.0 - np.clip((dist - 0.45) / 0.52, 0.0, 1.0), 0.0, 1.0)
        falloff = falloff * falloff * (3.0 - 2.0 * falloff)
        arr[:, :, :3] *= falloff[:, :, None]
        arr[:, :, 3] = 1.0
        save_rgba_png(arr, OUT / out_name, mode="RGB")

    print(f"EXPORTED {out_name}", flush=True)
    return {"file": out_name, "w": size, "h": size, "anchor": [size // 2, size // 2], "blend": "plus"}


def render_plugs_atlas():
    cell = int(round(72 * SCALE_K))
    ax = int(round(32 * SCALE_K))
    ay = int(round(32 * SCALE_K))
    scene = reset_scene(SAMPLES_SPRITE, transparent=True)
    setup_studio_lights(scene, (0.0, 0.0, 0.0), with_world=True)
    add_shadow_catcher()

    added, _ = import_glb_collection("patch_plug")
    # Put meshes directly in scene collection so we can tint Plug_Boot cleanly per color
    boot_mat = None
    for o in added:
        scene.collection.objects.link(o)
        if o.type == "MESH" and "boot" in o.name.lower() and o.data.materials:
            boot_mat = o.data.materials[0]

    cam_cx = (cell * 0.5 - ax) / PX_PER_M
    cam_cy = -(cell * 0.5 - ay) / PX_PER_M
    make_ortho_cam(scene, cam_cx, cam_cy, cell, cell)

    atlas = np.zeros((cell, cell * len(CABLE_HEX), 4), dtype=np.float32)
    with tempfile.TemporaryDirectory() as td:
        tmp_png = Path(td) / "plug.png"
        scene.render.filepath = str(tmp_png)
        for i, hx in enumerate(CABLE_HEX):
            if boot_mat and boot_mat.node_tree:
                bsdf = next((n for n in boot_mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED"), None)
                if bsdf:
                    r, g, b = int(hx[1:3], 16) / 255.0, int(hx[3:5], 16) / 255.0, int(hx[5:7], 16) / 255.0
                    # Convert sRGB hex to linear for Blender Principled Base Color
                    lin = lambda c: ((c + 0.055) / 1.055) ** 2.4 if c > 0.04045 else c / 12.92
                    bsdf.inputs["Base Color"].default_value = (lin(r), lin(g), lin(b), 1.0)
            bpy.ops.render.render(write_still=True)
            atlas[:, i * cell : (i + 1) * cell] = read_png_rgba(tmp_png)

    save_raw_atlas(atlas, "patch-plugs-atlas.png")
    print("EXPORTED patch-plugs-atlas.png", flush=True)
    return {"file": "patch-plugs-atlas.png", "cell_w": cell, "cell_h": cell, "anchor": [ax, ay], "cols": len(CABLE_HEX), "rows": 1, "colors": CABLE_HEX}


def main():
    render_static_face()
    if os.environ.get("MS20_FACE_ONLY") == "1":
        print("VST_FACE_ONLY_COMPLETE", flush=True)
        return

    cont_angles = [round(-150.0 + 300.0 * i / float(CONT_FRAMES - 1), 4) for i in range(CONT_FRAMES)]
    det_angles = [-45.0, -15.0, 15.0, 45.0]

    kl_cell = int(round(180 * SCALE_K))
    kl_anc = (int(round(70 * SCALE_K)), int(round(70 * SCALE_K)))
    ks_cell = int(round(144 * SCALE_K))
    ks_anc = (int(round(56 * SCALE_K)), int(round(56 * SCALE_K)))

    knob_large = render_knob_atlas("knob_large", cont_angles, kl_cell, kl_anc, CONT_COLS, "knob-large-atlas.png")
    knob_large_det = render_knob_atlas("knob_large", det_angles, kl_cell, kl_anc, 4, "knob-large-detent-atlas.png")
    knob_small = render_knob_atlas("knob_small", cont_angles, ks_cell, ks_anc, CONT_COLS, "knob-small-atlas.png")
    sw_meta = render_switch_atlas()
    trig_meta = render_trig_atlas()
    plugs_meta = render_plugs_atlas()

    manifest = {
        "format": "idlefoundry-3d-sprite-pack-v1",
        "projection": "flat-orthographic-0deg",
        "face": {"file": "face-3d.png", "w": FACE_W, "h": FACE_H, "px_per_m": PX_PER_M},
        "sprites": {
            "knob_large": knob_large,
            "knob_large_detent": knob_large_det,
            "knob_small": knob_small,
            "slide_switch": sw_meta,
            "trig_button": trig_meta,
            "patch_plugs": plugs_meta,
        },
        "knobs": [
            {
                "id": k["id"],
                "name": k["name"],
                "size": k["size"],
                "sprite": "knob_large_detent" if "det" in k else ("knob_large" if k["size"] == "large" else "knob_small"),
                "pos": svg_to_face_px(k["x"], k["y"]),
                "hit_r": round((54 if k["size"] == "large" else 42) * SCALE_K, 2),
                "val": k["val"],
                "det": k.get("det"),
                "dial": k.get("dial", "n"),
            }
            for k in spec["knobs"]
        ],
        "switches": [
            {
                "id": sw["id"],
                "name": sw["name"],
                "pos": svg_to_face_px(sw["x"], sw["y"]),
                "hit_w": round(36 * SCALE_K, 2),
                "hit_h": round(68 * SCALE_K, 2),
                "val": sw["val"],
                "labels": sw["labels"],
            }
            for sw in spec["switches"]
        ],
        "jacks": [
            {
                "id": j["id"],
                "name": j["name"],
                "pos": svg_to_face_px(j["x"], j["y"]),
                "hit_r": round(24 * SCALE_K, 2),
                "out": j["out"],
            }
            for j in spec["jacks"]
        ],
        "leds": [
            {
                "id": l["id"],
                "name": l["name"],
                "pos": svg_to_face_px(l["x"], l["y"]),
                "sprite": "led_amber" if l["id"] == "on" else "led_red",
                "default_on": l.get("default_on", False),
            }
            for l in spec["leds"]
        ],
        "trig_sw": {
            "id": "trig_sw",
            "name": "TRIG SW",
            "pos": svg_to_face_px(spec["trig_sw"]["x"], spec["trig_sw"]["y"]),
            "hit_r": round(26 * SCALE_K, 2),
        },
    }
    (OUT / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    print("VST_PACK_EXPORT_COMPLETE", flush=True)


if __name__ == "__main__":
    main()
