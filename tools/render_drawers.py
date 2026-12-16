"""Blender 5.1.2: blender -b -t 4 --factory-startup --python-exit-code 1 -P tools/render_drawers.py

Pass -- followed by one or more cabinet IDs to limit the run. Add --cpu after
the separator for a machine without Metal. Atlas coordinates are pixels,
measured from the upper left. Camera and softboxes stay fixed for all finishes.
Metal can round a few channels differently. Report the raw difference and
retain the reference for one-code RGB rounding with identical alpha. Use
--raw to write the fresh result even when it only differs in rounding.
"""
import math
from pathlib import Path
import sys
import tempfile

import numpy as np

import bpy
import bmesh
from mathutils import Vector

PACK = Path(__file__).resolve().parents[1] / "crates/if20-plugin/vst-pack/wave4"
# Enamel, metal, witness, natural key, corner fillet.
FINISHES = {
    "if20-brass-orrery": ("2a3a48", "cc9a57", "ffc360", "f7e5bf", 9),
    "if20-exchange-switchboard": ("4c342a", "c69256", "64f5b6", "f2ddba", 6),
    "if20-eastern-bloc-v2": ("223649", "637e96", "ff7b37", "e6e9e9", 3),
    "if20-deep-space-freighter": ("2c4157", "e3a35b", "5bf2e8", "e0eaf3", 4),
    "if20-ligne-claire": ("14508b", "2874af", "ff7d56", "fff5dc", 7),
    "if20-deco-waterfall-radio": ("561c13", "dca65d", "ffba65", "ffeaca", 14),
    "if20-subway-interlocking": ("2f3c3a", "bb9351", "ffc16e", "efead7", 3),
}
W, H = 1792, 1024
MM = 0.001
args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
cpu = "--cpu" in args
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.render.engine = "CYCLES"
if not cpu:
    prefs = bpy.context.preferences.addons["cycles"].preferences
    prefs.compute_device_type = "METAL"
    prefs.refresh_devices()
    for device in prefs.devices:
        device.use = device.type == "METAL"
    if not any(d.use for d in prefs.devices):
        raise RuntimeError("Metal unavailable")
    print("Rendering on", [d.name for d in prefs.devices if d.use])
    scene.cycles.device = "GPU"
scene.cycles.samples = 32
scene.cycles.seed = 29
scene.cycles.use_animated_seed = False
scene.cycles.use_adaptive_sampling = False
scene.cycles.use_denoising = True
scene.cycles.max_bounces = 3
scene.render.resolution_x, scene.render.resolution_y = W, H
scene.render.resolution_percentage = 100
scene.render.film_transparent = True
scene.render.image_settings.file_format = "PNG"
scene.render.image_settings.color_mode = "RGBA"
scene.render.dither_intensity = 0
scene.view_settings.view_transform = "AgX"
scene.view_settings.look = "AgX - Medium High Contrast"
scene.world = bpy.data.worlds.new("Studio")
scene.world.color = (0.20, 0.20, 0.20)


def put(name, data, x, y, z):
    o = bpy.data.objects.new(name, data)
    scene.collection.objects.link(o)
    o.location = Vector((x - W / 2, H / 2 - y, z)) * MM
    return o


cam = bpy.data.cameras.new("Orthographic")
cam.type, cam.ortho_scale = "ORTHO", W * MM
scene.camera = put("Camera", cam, W / 2, H / 2, 3200)
for name, x, y, z, width, height, watts in [
        ("Key", -1200, -1350, 2550, 3000, 1400, 230),
        ("Ribbon", 2550, 100, 1450, 500, 2800, 74),
        ("Edge", 460, 2400, 570, 2450, 320, 48)]:
    data = bpy.data.lights.new(name, "AREA")
    data.shape, data.size, data.size_y = "RECTANGLE", width * MM, height * MM
    data.energy = watts
    light = put(name, data, x, y, z)
    light.rotation_euler = (-light.location).to_track_quat("-Z", "Y").to_euler()


def material(name, color, metal=0, rough=0.42, emission=0, grain=0):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    socket = nodes.get("Principled BSDF").inputs
    rgba = tuple((c / 255) ** 2.2 for c in bytes.fromhex(color)) + (1,)
    socket["Base Color"].default_value = rgba
    socket["Metallic"].default_value = metal
    socket["Roughness"].default_value = rough
    if emission:
        socket["Emission Color"].default_value = rgba
        socket["Emission Strength"].default_value = emission
    if grain:
        noise = nodes.new("ShaderNodeTexNoise")
        noise.inputs["Scale"].default_value = 92
        bump = nodes.new("ShaderNodeBump")
        bump.inputs["Strength"].default_value = grain
        bump.inputs["Distance"].default_value = 0.0005
        links.new(noise.outputs["Fac"], bump.inputs["Height"])
        links.new(bump.outputs["Normal"], socket["Normal"])
    return mat


def solid(name, mat, center, size, bevel, sides=0, angle=0):
    key = (mat.name, size, bevel, sides)
    if key not in meshes:
        mesh = bpy.data.meshes.new(name)
        bm = bmesh.new()
        if sides:
            bmesh.ops.create_cone(bm, cap_ends=True, segments=sides,
                                  radius1=0.5, radius2=0.5, depth=1)
        else:
            bmesh.ops.create_cube(bm, size=1)
        bmesh.ops.scale(bm, vec=Vector(size) * MM, verts=list(bm.verts))
        bm.to_mesh(mesh)
        bm.free()
        mesh.materials.append(mat)
        meshes[key] = mesh
    obj = put(name, meshes[key], *center)
    obj.rotation_euler.x = angle
    if bevel:
        edge = obj.modifiers.new("Fillet", "BEVEL")
        edge.width, edge.segments = bevel * MM, 5
        edge.harden_normals = True
        obj.modifiers.new("Face normals", "WEIGHTED_NORMAL")
    return obj


def drum(x, y, frame):
    solid("Bezel", trim, (x, y, -4), (117, 246, 18), 8)
    solid("Recess", dark, (x, y, 4), (107, 237, 15), 7)
    solid("Drum", rubber, (x, y, 14), (204, 204, 86), 5, 96).rotation_euler.y = math.pi / 2
    for i in range(-12, 13):
        a = (frame - 16) * 0.064 + i * 0.21
        if abs(a) > 1.52:
            continue
        for radius, mat, depth, length in [(102, enamel, 11, 79), (108, glow, 5, 66)]:
            if i and mat == glow:
                continue
            pos = (x, y - radius * math.sin(a), 14 + radius * math.cos(a))
            solid("Grip", mat, pos, (length, 12 if i else 17, depth), 2, angle=-a)
    for sign in (-1, 1):
        for mark in range(-3, 4):
            solid("Scale", trim, (x + sign * 49, y + mark * 29, 13),
                  (7 if mark == 0 else 4, 3, 4), 1)


def keycap(x, sharp, down):
    width, length = (70, 394) if sharp else (110, 636)
    mat = (ebony if sharp else ivory) if not down else (bright if sharp else enamel)
    tilt = 0.067 if down else 0
    solid("Heel", dark, (x, length / 2 + 9, -48), (width, length + 10, 28), 6)
    z = 12 - length * math.sin(tilt) / 2
    solid("Key", mat, (x, length / 2 + 4, z), (width, length, 48),
          7 if sharp else 5, angle=tilt)
    if down:
        top = z + 25 - (length / 2 - 38) * math.sin(tilt)
        solid("Channel", dark, (x, length - 34, top), (width - 9, 29, 6), 3, angle=tilt)
        solid("Inlay", glow, (x, length - 34, top + 4),
              (width - 17, 19, 6), 3, angle=tilt)


def controls():
    for i in range(5):
        x, y = 120 + i * 240, 836
        solid("Surround", trim, (x, y, 3), (236, 108, 16), 7)
        solid("Slot", dark, (x, y, 9), (226, 99, 15), 6)
        face = [enamel, hover, bright, rubber, smoked][i]
        solid("Pad", face, (x, y + (3 if i in (2, 4) else -2), 19 if i in (2, 4) else 25),
              (214, 86, 25), min(fillet, 12))
    solid("Channel", trim, (512, 961, 1), (1022, 116, 18), 6)
    solid("Grained plate", enamel, (512, 961, 5), (1022, 104, 20), 6)
    for y in (920, 1002):
        solid("Pinstripe", trim, (512, y, 16), (1021, 2, 2), 0.7)
    solid("Fastener", trim, (1100, 960, 10), (79, 79, 26), 11, 96)
    solid("Slot", dark, (1100, 960, 23), (58, 8, 4), 2).rotation_euler.z = 0.6
    for j in range(3):
        x, y = 1264 + j * 128, 836
        for r, z, mat, sides in [(58, 0, dark, 96), (54, 6, trim, 96),
                                 (48, 12, enamel, 6), (40, 17, trim, 96),
                                 (34, 21, dark, 96), (29, 25, trim, 96)]:
            solid("Ferrule", mat, (x, y, z), (r * 2, r * 2, 11), 3, sides)
        solid("Insert", [dark, smoked, glow][j], (x, y, 29),
              (46, 46, 10 if not j else 23), 4 if not j else 11, 96)


def remove_render_stamps(path):
    """Keep the PNG image stream intact and drop variable render times."""
    data = path.read_bytes()
    result = bytearray(data[:8])
    cursor = 8
    while cursor < len(data):
        end = cursor + 12 + int.from_bytes(data[cursor:cursor + 4], "big")
        if end > len(data):
            raise ValueError(f"Truncated PNG at {path}")
        if data[cursor + 4:cursor + 8] not in (b"tEXt", b"zTXt", b"iTXt", b"tIME"):
            result.extend(data[cursor:end])
        cursor = end
    path.write_bytes(result)


def samples(path):
    image = bpy.data.images.load(str(path), check_existing=False)
    try:
        image.colorspace_settings.name = "Non-Color"
        image.alpha_mode = "CHANNEL_PACKED"
        pixels = np.empty(len(image.pixels), dtype=np.single)
        image.pixels.foreach_get(pixels)
        return np.rint(255 * pixels).astype(np.int16).reshape(-1, 4)
    finally:
        bpy.data.images.remove(image)


def render(path):
    with tempfile.TemporaryDirectory(dir=path.parent) as work:
        fresh = Path(work) / path.name
        scene.render.filepath = str(fresh)
        bpy.ops.render.render(write_still=True)
        remove_render_stamps(fresh)
        if path.exists():
            previous, current = samples(path), samples(fresh)
            if previous.shape == current.shape:
                diff = np.abs(previous - current)
                rgb, alpha = diff[:, :3].max(), diff[:, 3].max()
                print(path.parent.name, "channel changes", np.count_nonzero(diff),
                      "max RGB", rgb, "max alpha", alpha)
                if "--raw" not in args and rgb <= 1 and alpha == 0:
                    print("Retaining reference", path.name)
                    return
        fresh.replace(path)


for cabinet in [s for s in args if s not in ("--cpu", "--raw")] or FINISHES:
    for obj in list(scene.objects):
        if obj.type == "MESH":
            bpy.data.objects.remove(obj, do_unlink=True)
    bpy.data.orphans_purge(do_recursive=True)
    meshes = {}
    paint, metal, accent, natural, fillet = FINISHES[cabinet]
    dark = material("Lining", "040608", rough=0.84)
    rubber = material("Grip", "181c21", rough=0.66)
    enamel = material("Enamel", paint, grain=0.18)
    trim = material("Trim", metal, 0.81, 0.26, grain=0.08)
    hover = material("Highlight", paint, emission=0.85)
    bright = material("Translucent", accent, emission=0.24)
    glow = material("Witness", accent, emission=1.65)
    smoked = material("Smoke", "626661", rough=0.58)
    ivory = material("Natural", natural, rough=0.36, grain=0.06)
    ebony = material("Sharp", "11151a", rough=0.34)
    for i, cx in enumerate((56, 168, 264, 344)):
        keycap(cx, i >= 2, i % 2)
    for index in range(33):
        drum(448 + 128 * (index % 11), 128 + 256 * (index // 11), index)
    controls()
    render(PACK / cabinet / "hardware.png")
