#!/usr/bin/env python3
"""Build the two standalone GLBs and their Cycles studio verification image.

Use Blender 5.0.1's Python, or pass the script to Blender with --python.
Options may follow Blender's -- separator.
"""

import argparse
import json
import os
import math
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

import bpy
import bmesh
from mathutils import Vector
import numpy as np


PANEL_Z = 0.00006
BACKING_Z = -0.0006
BODY_BOTTOM = -0.043


def material(name, color, metallic, roughness):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    mat.diffuse_color = color
    shader = mat.node_tree.nodes.get("Principled BSDF")
    shader.inputs["Base Color"].default_value = color
    shader.inputs["Metallic"].default_value = metallic
    shader.inputs["Roughness"].default_value = roughness
    return mat


def mesh_object(name, vertices, faces, mat=None):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(vertices, [], faces)
    mesh.update()
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    if mat:
        mesh.materials.append(mat)
    return obj


def apply(obj, modifier):
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.modifier_apply(modifier=modifier.name)


def bevel(obj, width, segments):
    modifier = obj.modifiers.new("Radiused edges", "BEVEL")
    modifier.width = width
    modifier.segments = segments
    modifier.limit_method = "ANGLE"
    apply(obj, modifier)


def weighted_normals(obj):
    for face in obj.data.polygons:
        face.use_smooth = True
    modifier = obj.modifiers.new("Weighted surface normals", "WEIGHTED_NORMAL")
    apply(obj, modifier)


def box(name, dimensions, center, mat=None, radius=0, segments=4):
    bpy.ops.mesh.primitive_cube_add(size=1, location=center)
    obj = bpy.context.object
    obj.name = name
    obj.data.name = name
    obj.dimensions = dimensions
    if mat:
        obj.data.materials.append(mat)
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    if radius:
        bevel(obj, radius, segments)
    return obj


def prism(vertices, axis, start, end):
    """Extrude a 2D polygon along the given coordinate axis."""
    rings = []
    for depth in (start, end):
        for point in vertices:
            co = list(point)
            co.insert(axis, depth)
            rings.append(co)

    count = len(vertices)
    faces = [tuple(reversed(range(count))), tuple(range(count, count * 2))]
    for i in range(count):
        following = (i + 1) % count
        faces.append((i, following, count + following, count + i))
    return rings, faces


def subtract(obj, cutter):
    modifier = obj.modifiers.new("Machined openings", "BOOLEAN")
    modifier.operation = "DIFFERENCE"
    modifier.solver = "EXACT"
    modifier.object = cutter
    apply(obj, modifier)
    bpy.data.objects.remove(cutter, do_unlink=True)


def cut_rear_vents(rear, half_y):
    vertices, faces = [], []
    radius = 0.00085
    for group in (-0.104, 0.104):
        for column in range(-4, 5):
            x = group + column * 0.0105
            outline = []
            for cap_x, start in ((x + 0.0028, -math.pi / 2), (x - 0.0028, math.pi / 2)):
                for step in range(9):
                    angle = start + step * math.pi / 8
                    outline.append((cap_x + radius * math.cos(angle),
                                    -0.021 + radius * math.sin(angle)))
            verts, slot_faces = prism(outline, 1, half_y - 0.0025, half_y + 0.001)
            faces.extend(tuple(i + len(vertices) for i in face) for face in slot_faces)
            vertices.extend(verts)
    subtract(rear, mesh_object("Rear vent cutters", vertices, faces))


def build_chassis(spec, steel, aluminum, rubber):
    enclosure = spec["enclosure_meters"]
    panel = spec["faceplate_meters"]
    half_x, half_y = enclosure["width"] / 2, enclosure["height"] / 2
    panel_x, panel_y = panel["width"] / 2, panel["height"] / 2
    foot_bottom = -enclosure["depth"]

    backing = box("Steel faceplate backing", (2 * panel_x, 2 * panel_y, 0.0012),
                  (0, 0, BACKING_Z - 0.0006), steel)
    floor = box("Folded underside", (2 * panel_x, 2 * (half_y - 0.0010), 0.0015),
                (0, 0, BODY_BOTTOM + 0.00075), steel, 0.00038)
    weighted_normals(floor)
    parts = [backing, floor]

    # Section of a folded wall, starting at the lip's inner face. The small
    # rounded transitions on the upper rim retain the full opening at Z=0.
    wall_section = [
        (panel_y, 0.00098),
        (panel_y + 0.00005, 0.00112),
        (panel_y + 0.00029, 0.00136),
        (panel_y + 0.00039, 0.00140),
        (half_y - 0.00016, 0.00140),
        (half_y - 0.00006, 0.00135),
        (half_y, 0.00122),
        (half_y, BODY_BOTTOM + 0.00052),
        (half_y - 0.00038, BODY_BOTTOM),
        (half_y - 0.00124, BODY_BOTTOM),
        (half_y - 0.00124, -0.0021),
        (panel_y, -0.0021),
    ]
    for side, name in ((-1, "Front fold and bezel"), (1, "Rear fold and vented bezel")):
        section = [(side * y, z) for y, z in wall_section]
        wall = mesh_object(name, *prism(section, 0, -panel_x, panel_x), steel)
        if side == 1:
            cut_rear_vents(wall, half_y)
        weighted_normals(wall)
        parts.append(wall)

    cheek_top = 0.0032
    cheek_width = half_x - panel_x
    for side, label in ((-1, "Left"), (1, "Right")):
        cheek = box(f"{label} anodized end cheek",
                    (cheek_width, 2 * half_y, cheek_top - BODY_BOTTOM),
                    (side * (panel_x + cheek_width / 2), 0,
                     (cheek_top + BODY_BOTTOM) / 2), aluminum, 0.00105, 6)
        pocket = box("Rounded cheek pocket cutter", (0.0044, 0.111, 0.024),
                     (side * (half_x + 0.00160), 0, -0.021), radius=0.0018, segments=7)
        subtract(cheek, pocket)
        bevel(cheek, 0.00017, 3)
        weighted_normals(cheek)
        parts.append(cheek)

    for x in (-panel_x + 0.016, panel_x - 0.016):
        for y in (-panel_y + 0.012, panel_y - 0.012):
            bpy.ops.mesh.primitive_cylinder_add(
                vertices=48, radius=0.006, depth=BODY_BOTTOM - foot_bottom,
                location=(x, y, (BODY_BOTTOM + foot_bottom) / 2),
            )
            foot = bpy.context.object
            foot.name = "Low-profile rubber foot"
            foot.data.materials.append(rubber)
            bevel(foot, 0.00022, 4)
            weighted_normals(foot)
            parts.append(foot)
    return parts


def cross_outline(arm, half_width, fillet):
    # Follow a counterclockwise cruciform and round every corner in plan.
    a, w = arm, half_width
    corners = [(-w, -a), (w, -a), (w, -w), (a, -w), (a, w), (w, w),
               (w, a), (-w, a), (-w, w), (-a, w), (-a, -w), (-w, -w)]
    corners = [np.array(point) for point in corners]
    outline = []
    for i, corner in enumerate(corners):
        incoming = corners[i - 1] - corner
        outgoing = corners[(i + 1) % len(corners)] - corner
        start = corner + incoming * (fillet / np.linalg.norm(incoming))
        end = corner + outgoing * (fillet / np.linalg.norm(outgoing))
        for t in (0, 0.25, 0.5, 0.75, 1):
            outline.append((1 - t)**2 * start + 2 * (1 - t) * t * corner + t*t * end)
    return outline


def build_screw(spec, steel):
    sizes = spec["part_dimensions_meters"]["screw_phillips"]
    radius, height = sizes["head_radius"], sizes["protrusion"]
    outline = cross_outline(0.00158, 0.00040, 0.000075)
    turn = math.tau
    corner_angles = {math.atan2(y, x) % turn for x, y in outline}
    # Keep plan-view fillet vertices and omit nearby regular samples.
    circle_angles = (i * turn / 128 for i in range(128))
    angles = sorted(corner_angles | {
        a for a in circle_angles if all(abs(math.remainder(a - b, turn)) >= 0.002
                                        for b in corner_angles)
    })
    directions = [(math.cos(a), math.sin(a)) for a in angles]

    def recess_radius(dx, dy):
        for i, (ax, ay) in enumerate(outline):
            bx, by = outline[(i + 1) % len(outline)]
            ex, ey = bx - ax, by - ay
            denominator = dx * ey - dy * ex
            if abs(denominator) < 1e-12:
                continue
            edge_t = (ax * dy - ay * dx) / denominator
            if -1e-7 <= edge_t <= 1 + 1e-7:
                length = (ax * ey - ay * ex) / denominator
                if length > 0:
                    return length
        raise ValueError("Ray missed the Phillips outline")

    def dome(r):
        return height - 0.000106 * (max(0, r - 0.00077) / 0.001)**2

    recess_radii = [recess_radius(dx, dy) for dx, dy in directions]
    rings = [
        [(r * dx, r * dy, z) for dx, dy in directions]
        for r, z in (
            (radius - 0.00014, 0),
            (radius - 0.000045, 0.000043),
            (radius, 0.000125),
            (radius, 0.000242),
            (radius - 0.00004, 0.000355),
            (radius - 0.00013, 0.000464),
            (radius - 0.00025, 0.000585),
            (0.00214, 0.000765),
            (0.00196, 0.001000),
            (0.00178, dome(0.00178)),
        )
    ]
    for blend in (0.28, 0.56, 0.83, 1.0):
        radii = [0.00178 * (1 - blend) + r * blend for r in recess_radii]
        rings.append([(r * dx, r * dy, dome(r)) for r, (dx, dy) in zip(radii, directions)])
    for scale, drop in ((0.970, 0.000030), (0.90, 0.000121), (0.66, 0.000532)):
        rings.append([(r * scale * dx, r * scale * dy, dome(r) - drop)
                      for r, (dx, dy) in zip(recess_radii, directions)])
    rings.append([(r * 0.62 * dx, r * 0.62 * dy, 0.00049)
                  for r, (dx, dy) in zip(recess_radii, directions)])

    count = len(directions)
    vertices = [p for ring in rings for p in ring]
    bottom_center = len(vertices)
    floor_center = bottom_center + 1
    vertices.extend(((0, 0, 0), (0, 0, 0.00049)))
    faces = []
    for ring in range(len(rings) - 1):
        start = ring * count
        for i in range(count):
            following = (i + 1) % count
            faces.append((start + i, start + following,
                          start + following + count, start + i + count))
    last = (len(rings) - 1) * count
    for i in range(count):
        following = (i + 1) % count
        faces.extend(((bottom_center, following, i), (floor_center, last + i, last + following)))
    screw = mesh_object("Black oxide Phillips pan head", vertices, faces, steel)
    for face in screw.data.polygons:
        face.use_smooth = len(face.vertices) == 4
    return screw


def export(path, objects):
    bpy.ops.object.select_all(action="DESELECT")
    for obj in objects:
        obj.select_set(True)
    bpy.ops.export_scene.gltf(
        filepath=str(path), export_format="GLB", export_yup=True,
        export_materials="EXPORT", export_normals=True, use_selection=True,
    )


def add_grain(mat, scale, distance, stretch=(1, 1, 1)):
    nodes = mat.node_tree.nodes
    links = mat.node_tree.links
    grain = nodes.new("ShaderNodeTexNoise")
    grain.inputs["Scale"].default_value = scale
    grain.inputs["Detail"].default_value = 2
    coords = nodes.new("ShaderNodeTexCoord")
    mapping = nodes.new("ShaderNodeVectorMath")
    mapping.operation = "MULTIPLY"
    mapping.inputs[1].default_value = stretch
    links.new(coords.outputs["Object"], mapping.inputs[0])
    links.new(mapping.outputs["Vector"], grain.inputs["Vector"])
    bump = nodes.new("ShaderNodeBump")
    bump.inputs["Distance"].default_value = distance
    bump.inputs["Strength"].default_value = 0.32
    links.new(grain.outputs["Fac"], bump.inputs["Height"])
    links.new(bump.outputs["Normal"], nodes.get("Principled BSDF").inputs["Normal"])


def preview_faceplate(spec, texture_dir):
    panel = spec["faceplate_meters"]
    x, y = panel["width"] / 2, panel["height"] / 2
    mat = material("Verification silkscreen", (0.013, 0.014, 0.016, 1), 0.22, 0.5)
    bpy.ops.mesh.primitive_plane_add(size=2, location=(0, 0, PANEL_Z))
    plate = bpy.context.object
    plate.name = "Verification faceplate"
    plate.scale = (x, y, 1)
    plate.data.materials.append(mat)
    shader = mat.node_tree.nodes.get("Principled BSDF")
    shader.inputs["Specular IOR Level"].default_value = 0.23
    for name, socket, color_space in (("albedo", "Base Color", "sRGB"),
                                      ("roughness", "Roughness", "Non-Color")):
        path = texture_dir / f"panel_{name}.png"
        if path.is_file():
            texture = mat.node_tree.nodes.new("ShaderNodeTexImage")
            texture.image = bpy.data.images.load(str(path))
            texture.image.colorspace_settings.name = color_space
            mat.node_tree.links.new(texture.outputs["Color"], shader.inputs[socket])
    add_grain(mat, 8800, 0.000012)


def aim(obj, target):
    obj.rotation_euler = (Vector(target) - obj.location).to_track_quat("-Z", "Y").to_euler()


def softbox(name, position, target, power, size, color):
    data = bpy.data.lights.new(name, "AREA")
    data.energy = power
    data.color = color
    data.shape = "RECTANGLE"
    data.size, data.size_y = size
    obj = bpy.data.objects.new(name, data)
    bpy.context.collection.objects.link(obj)
    obj.location = position
    aim(obj, target)
    return obj


def render(scene, camera, path, resolution, position, target, scale, shift_y=0):
    scene.render.resolution_x, scene.render.resolution_y = resolution
    scene.render.filepath = str(path)
    camera.location = position
    aim(camera, target)
    camera.data.ortho_scale = scale
    camera.data.shift_y = shift_y
    bpy.ops.render.render(write_still=True)


def compose_inset(hero_path, inset_path, output_path):
    hero = bpy.data.images.load(str(hero_path))
    inset = bpy.data.images.load(str(inset_path))
    width, height = hero.size
    inset_w, inset_h = inset.size
    hero_pixels = np.empty(width * height * 4, dtype=np.float32)
    inset_pixels = np.empty(inset_w * inset_h * 4, dtype=np.float32)
    hero.pixels.foreach_get(hero_pixels)
    inset.pixels.foreach_get(inset_pixels)
    composite = hero_pixels.reshape(height, width, 4)
    x, y, border = width - inset_w - 28, 22, 1
    composite[y - border:y + inset_h + border, x - border:x + inset_w + border] = (
        0.46, 0.49, 0.52, 1.0
    )
    composite[y:y + inset_h, x:x + inset_w] = inset_pixels.reshape(inset_h, inset_w, 4)
    hero.pixels.foreach_set(hero_pixels)
    hero.filepath_raw = str(output_path.resolve())
    hero.save()


def render_verification(spec, screw, texture_dir, output_path, device):
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 96
    scene.cycles.use_denoising = True
    if device != "CPU":
        prefs = bpy.context.preferences.addons["cycles"].preferences
        prefs.compute_device_type = device
        prefs.refresh_devices()
        devices = [d for d in prefs.devices if d.type == device]
        if not devices:
            raise RuntimeError(f"No Cycles {device} device found")
        for available in prefs.devices:
            available.use = available in devices
        scene.cycles.device = "GPU"

    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGB"
    scene.render.resolution_percentage = 100
    scene.view_settings.view_transform = "AgX"
    scene.world = bpy.data.worlds.new("Soft studio ambient")
    background = scene.world.node_tree.nodes.get("Background")
    background.inputs["Color"].default_value = (0.45, 0.49, 0.55, 1)
    background.inputs["Strength"].default_value = 0.23

    preview_faceplate(spec, texture_dir)
    svg = spec["faceplate_svg_bounds"]
    positions = []
    for i, (sx, sy) in enumerate(spec["screws"]):
        seated = screw if i == 0 else screw.copy()
        if i:
            bpy.context.collection.objects.link(seated)
        x = (sx - svg["cx"]) * spec["scale_m_per_unit"]
        y = (svg["cy"] - sy) * spec["scale_m_per_unit"]
        seated.location = (x, y, PANEL_Z)
        seated.rotation_euler.z = 0.22 + (i * 0.317) % 1.2
        positions.append((x, y))

    ground = material("Graphite studio surface", (0.056, 0.063, 0.074, 1), 0.04, 0.55)
    bpy.ops.mesh.primitive_plane_add(size=200, location=(0, 0, -spec["enclosure_meters"]["depth"]))
    bpy.context.object.data.materials.append(ground)
    softbox("Warm overhead key", (-0.12, -0.20, 0.32), (0, 0, 0), 8,
            (0.43, 0.20), (1.0, 0.91, 0.80))
    softbox("Cool rear strip", (-0.035, 0.17, 0.28), (0, 0.055, -0.01), 8,
            (0.64, 0.055), (0.78, 0.87, 1.0))
    softbox("Right end cheek strip", (0.37, 0.02, 0.095), (0.16, 0, -0.025), 3.5,
            (0.17, 0.095), (0.88, 0.94, 1.0))
    softbox("Front fill", (0.06, -0.29, 0.075), (0, 0, -0.025), 1.5,
            (0.43, 0.10), (1.0, 0.96, 0.90))
    bpy.ops.object.camera_add()
    camera = bpy.context.object
    camera.data.type = "ORTHO"
    camera.data.clip_start = 0.001
    scene.camera = camera

    with TemporaryDirectory(prefix="ms20-chassis-") as staging:
        hero = Path(staging) / "studio.png"
        inset = Path(staging) / "corner.png"
        render(scene, camera, hero, (960, 540), (0.17, -0.53, 0.38), (0, 0, -0.023),
               0.525, shift_y=-0.078)
        x, y = positions[3]
        render(scene, camera, inset, (334, 154), (x + 0.012, y - 0.018, 0.032),
               (x + 0.003, y + 0.001, 0.0002), 0.0275)
        compose_inset(hero, inset, output_path)


def main():
    blender_dir = Path(__file__).resolve().parent
    root = Path(os.environ.get("MS20_ROOT", blender_dir.parent))
    spec_dir = root if "MS20_ROOT" in os.environ else blender_dir
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--spec", type=Path, default=spec_dir / "spec.json")
    parser.add_argument("--texture-dir", type=Path, default=root / "textures")
    parser.add_argument("--output-dir", type=Path)
    parser.add_argument("--device", choices=("CPU", "CUDA", "OPTIX"), default="CPU")
    args = sys.argv[1:] if Path(sys.argv[0]).name == Path(__file__).name else []
    if "--" in sys.argv:
        args = sys.argv[sys.argv.index("--") + 1:]
    options = parser.parse_args(args)
    spec = json.loads(options.spec.read_text())
    asset_dir = options.output_dir or root / "assets"
    render_dir = options.output_dir or root / "renders"
    asset_dir.mkdir(parents=True, exist_ok=True)
    render_dir.mkdir(parents=True, exist_ok=True)

    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    steel = material("Powder-coated charcoal steel", (0.025, 0.026, 0.029, 1), 0.35, 0.44)
    aluminum = material("Brushed anodized aluminum", (0.032, 0.034, 0.038, 1), 0.72, 0.32)
    rubber = material("Matte rubber", (0.014, 0.015, 0.016, 1), 0.0, 0.81)
    oxide = material("Black oxide machined steel", (0.038, 0.040, 0.044, 1), 0.85, 0.28)

    chassis = build_chassis(spec, steel, aluminum, rubber)
    screw = build_screw(spec, oxide)
    export(asset_dir / "chassis.glb", chassis)
    export(asset_dir / "screw_phillips.glb", [screw])

    # Cycles microfinish uses scene-scale procedural bumps.
    add_grain(steel, 4900, 0.000025)
    add_grain(aluminum, 11500, 0.000012, (1, 0.15, 1))
    add_grain(oxide, 22000, 0.000006)
    render_verification(spec, screw, options.texture_dir, render_dir / "chassis_closeup.png",
                        options.device)


if __name__ == "__main__":
    main()
