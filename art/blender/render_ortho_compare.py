"""Render side-by-side VST-style orthographic Cycles comparisons:
Option A: Flat Orthographic (0 deg) — full panel + detail crop
Option B: Tilted Orthographic (12 deg) — full panel + detail crop
"""
import json
import math
import os
from pathlib import Path
import bpy
from mathutils import Vector

BLENDER_DIR = Path(__file__).resolve().parent
ROOT = Path(os.environ.get("MS20_ROOT", BLENDER_DIR.parent))
SPEC = (ROOT if "MS20_ROOT" in os.environ else BLENDER_DIR) / "spec.json"
ASSETS = ROOT / "assets"
TEXTURES = ROOT / "textures"
RENDERS = ROOT / "renders"
RENDERS.mkdir(parents=True, exist_ok=True)

spec = json.loads(SPEC.read_text())
SCALE = spec["scale_m_per_unit"]
CX = spec["faceplate_svg_bounds"]["cx"]
CY = spec["faceplate_svg_bounds"]["cy"]


def svg_to_blender(sx, sy, z=0.0):
    return ((sx - CX) * SCALE, -(sy - CY) * SCALE, z)


def angle_for_knob(k):
    if "det" in k:
        return k["ang"][int(round(k["val"]))]
    return -150.0 + 300.0 * k["val"] / 10.0


def reset_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = int(os.environ.get("MS20_SAMPLES", "44"))
    scene.cycles.use_denoising = True
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"
    scene.view_settings.exposure = -0.30
    return scene


def import_glb_template(name):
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
    return parent, col


def instantiate(template_col, name, loc=(0, 0, 0), rot_z_deg=0.0):
    inst = bpy.data.objects.new(name, None)
    inst.instance_type = "COLLECTION"
    inst.instance_collection = template_col
    inst.location = loc
    inst.rotation_euler = (0.0, 0.0, math.radians(rot_z_deg))
    bpy.context.scene.collection.objects.link(inst)
    return inst


def build_faceplate():
    w = spec["faceplate_meters"]["width"]
    h = spec["faceplate_meters"]["height"]
    bpy.ops.mesh.primitive_plane_add(size=1.0, location=(0.0, 0.0, 0.00006))
    plane = bpy.context.active_object
    plane.name = "Faceplate_Silkscreen"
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
    return plane


def add_cable(p_a, p_b, color_rgb, name, layer_idx=0):
    plug_top = spec["part_dimensions_meters"]["patch_plug"]["barrel_length"] + 0.0068
    v0 = Vector((p_a[0], p_a[1], plug_top))
    v3 = Vector((p_b[0], p_b[1], plug_top))
    dist = (v3 - v0).length
    tier = (layer_idx % 4) * 0.007
    sag = min(0.056, 0.015 + dist * 0.34 + tier * 0.5)
    arch = min(0.052, 0.014 + dist * 0.20 + tier)
    v1 = v0.lerp(v3, 0.28) + Vector((0, -sag * 0.72, arch * 0.85))
    v2 = v0.lerp(v3, 0.72) + Vector((0, -sag * 0.72, arch * 0.85))

    curve_data = bpy.data.curves.new(name, type="CURVE")
    curve_data.dimensions = "3D"
    curve_data.bevel_depth = spec["part_dimensions_meters"]["patch_plug"]["cable_radius"]
    curve_data.bevel_resolution = 6
    curve_data.resolution_u = 28

    spline = curve_data.splines.new("BEZIER")
    spline.bezier_points.add(1)
    p0, p1 = spline.bezier_points[0], spline.bezier_points[1]
    p0.co = v0
    p0.handle_left = v0 - Vector((0, 0, 0.02))
    p0.handle_right = v1
    p1.co = v3
    p1.handle_left = v2
    p1.handle_right = v3 - Vector((0, 0, 0.02))

    obj = bpy.data.objects.new(name, curve_data)
    bpy.context.scene.collection.objects.link(obj)
    mat = bpy.data.materials.new(f"Mat_{name}")
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = (*color_rgb, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.42
    obj.data.materials.append(mat)
    return obj


def add_led_mesh(loc, hex_col, lit, name):
    r = int(hex_col[1:3], 16) / 255.0
    g = int(hex_col[3:5], 16) / 255.0
    b = int(hex_col[5:7], 16) / 255.0
    bpy.ops.mesh.primitive_uv_sphere_add(segments=20, ring_count=12, radius=0.00148, location=(loc[0], loc[1], 0.0013))
    dome = bpy.context.active_object
    dome.name = f"LED_Glow_{name}"
    mat = bpy.data.materials.new(f"LED_Mat_{name}")
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = (r * 0.4, g * 0.4, b * 0.4, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.08
    bsdf.inputs["Emission Color"].default_value = (r, g, b, 1.0)
    bsdf.inputs["Emission Strength"].default_value = 18.0 if lit else 0.15
    dome.data.materials.append(mat)
    if lit:
        ldata = bpy.data.lights.new(f"LED_Light_{name}", type="POINT")
        ldata.energy = 0.035
        ldata.color = (r, g, b)
        ldata.shadow_soft_size = 0.0025
        lobj = bpy.data.objects.new(f"LED_Light_{name}", ldata)
        bpy.context.scene.collection.objects.link(lobj)
        lobj.location = (loc[0], loc[1], 0.004)


def setup_studio(scene):
    # Clean dark studio backdrop plane beneath enclosure
    bpy.ops.mesh.primitive_plane_add(size=2.5, location=(0, 0, -spec["enclosure_meters"]["depth"] - 0.0005))
    desk = bpy.context.active_object
    mat = bpy.data.materials.new("Desk_Mat")
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = (0.012, 0.013, 0.015, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.72
    desk.data.materials.append(mat)

    world = bpy.data.worlds.new("StudioWorld")
    scene.world = world
    bg = world.node_tree.nodes.get("Background")
    bg.inputs["Color"].default_value = (0.012, 0.013, 0.016, 1.0)
    bg.inputs["Strength"].default_value = 0.65

    def area(name, loc, target, energy, size_x, size_y, color):
        ldata = bpy.data.lights.new(name, type="AREA")
        ldata.energy = energy
        ldata.shape = "RECTANGLE"
        ldata.size = size_x
        ldata.size_y = size_y
        ldata.color = color
        lobj = bpy.data.objects.new(name, ldata)
        scene.collection.objects.link(lobj)
        lobj.location = loc
        direction = Vector(target) - Vector(loc)
        lobj.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
        return lobj

    # Classic VST studio lighting: upper-left softbox casting soft downward-right shadows
    # so every knob pops off the panel in both 0-deg and 12-deg orthographic views!
    area("KeySoftbox", (-0.20, 0.24, 0.36), (0.0, 0.0, 0.0), 5.6, 0.30, 0.18, (1.0, 0.96, 0.91))
    # Subtle cool fill from lower-right
    area("FillSoftbox", (0.32, -0.24, 0.28), (0.0, 0.0, 0.0), 1.5, 0.42, 0.28, (0.78, 0.88, 1.0))
    # Top rim strip to catch upper bevels & flute edges cleanly
    area("RimStrip", (0.0, 0.36, 0.18), (0.0, 0.0, 0.008), 3.4, 0.56, 0.07, (1.0, 0.92, 0.82))


def render_ortho(scene, cam, target, tilt_deg, ortho_scale, w, h, out_path):
    t = Vector(target)
    rad = math.radians(tilt_deg)
    dist = 0.85
    loc = t + Vector((0.0, -dist * math.sin(rad), dist * math.cos(rad)))
    cam.data.type = "ORTHO"
    cam.data.ortho_scale = ortho_scale
    cam.location = loc
    # Use explicit X-axis pitch so +Y stays perfectly vertical on screen (even at 0 deg!)
    cam.rotation_euler = (rad, 0.0, 0.0)
    scene.render.resolution_x = w
    scene.render.resolution_y = h
    scene.render.filepath = str(out_path)
    bpy.ops.render.render(write_still=True)


def main():
    scene = reset_scene()
    setup_studio(scene)

    tpls = {}
    for nm in [
        "chassis", "knob_large", "knob_small", "jack_35mm",
        "slide_switch_bezel", "slide_switch_cap", "midi_din",
        "led_dome", "trig_button_bezel", "trig_button_cap",
        "screw_phillips", "patch_plug",
    ]:
        _, col = import_glb_template(nm)
        tpls[nm] = col

    instantiate(tpls["chassis"], "Chassis")
    build_faceplate()

    for k in spec["knobs"]:
        loc = svg_to_blender(k["x"], k["y"], 0.0001)
        deg = -angle_for_knob(k)
        tpl = tpls["knob_large"] if k["size"] == "large" else tpls["knob_small"]
        instantiate(tpl, f"Knob_{k['id']}", loc, deg)

    sw_travel = spec["part_dimensions_meters"]["slide_switch"]["actuator_travel"]
    for sw in spec["switches"]:
        loc = svg_to_blender(sw["x"], sw["y"], 0.00008)
        instantiate(tpls["slide_switch_bezel"], f"SwBezel_{sw['id']}", loc)
        dy = sw_travel * 0.5 if sw["val"] else -sw_travel * 0.5
        instantiate(tpls["slide_switch_cap"], f"SwCap_{sw['id']}", (loc[0], loc[1] + dy, loc[2]))

    jacks = {}
    for j in spec["jacks"]:
        loc = svg_to_blender(j["x"], j["y"], 0.00008)
        jacks[j["id"]] = loc
        instantiate(tpls["jack_35mm"], f"Jack_{j['id']}", loc)

    for l in spec["leds"]:
        loc = svg_to_blender(l["x"], l["y"], 0.00008)
        instantiate(tpls["led_dome"], f"LedBezel_{l['id']}", loc)
        add_led_mesh(loc, l["color"], l.get("default_on", False), l["id"])

    instantiate(tpls["midi_din"], "MIDI_IN", svg_to_blender(spec["midi_in"]["x"], spec["midi_in"]["y"], 0.00008))
    tloc = svg_to_blender(spec["trig_sw"]["x"], spec["trig_sw"]["y"], 0.00008)
    instantiate(tpls["trig_button_bezel"], "TrigBezel", tloc)
    instantiate(tpls["trig_button_cap"], "TrigCap", tloc)

    for idx, (sx, sy) in enumerate(spec["screws"]):
        instantiate(tpls["screw_phillips"], f"Screw_{idx}", svg_to_blender(sx, sy, 0.00008), (idx * 37) % 180)

    demo = [
        ("mg_tri", "lp_cv", (0.78, 0.14, 0.11)),
        ("eg1_out", "freq", (0.86, 0.82, 0.72)),
        ("pink", "ext_in", (0.16, 0.50, 0.30)),
    ]
    for i, (a, b, col) in enumerate(demo):
        pa, pb = jacks[a], jacks[b]
        instantiate(tpls["patch_plug"], f"PlugA_{i}", (pa[0], pa[1], 0.0012))
        instantiate(tpls["patch_plug"], f"PlugB_{i}", (pb[0], pb[1], 0.0012))
        add_cable(pa, pb, col, f"Cable_{i}", i)

    cam_data = bpy.data.cameras.new("OrthoCam")
    cam_data.clip_start = 0.01
    cam_data.clip_end = 5.0
    cam = bpy.data.objects.new("OrthoCam", cam_data)
    scene.collection.objects.link(cam)
    scene.camera = cam

    # Option A: Flat Orthographic (0 deg)
    render_ortho(scene, cam, (0.0, 0.0, 0.0), 0.0, 0.432, 1600, 540, RENDERS / "vst_flat_ortho.png")
    render_ortho(scene, cam, (-0.056, 0.012, 0.0), 0.0, 0.124, 1000, 620, RENDERS / "vst_flat_ortho_detail.png")

    # Option B: Tilted Orthographic (12 deg)
    render_ortho(scene, cam, (0.0, -0.004, -0.002), 12.0, 0.436, 1600, 560, RENDERS / "vst_tilted_ortho.png")
    render_ortho(scene, cam, (-0.056, 0.012, 0.002), 12.0, 0.124, 1000, 620, RENDERS / "vst_tilted_ortho_detail.png")
    print("ORTHO_COMPARE_COMPLETE")


if __name__ == "__main__":
    main()
