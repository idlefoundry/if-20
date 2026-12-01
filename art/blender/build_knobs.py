"""Generate the two meter-scale knob GLBs and a Cycles verification image.

Run with Blender 5.0.1's Python module, or with blender -b -P build_knobs.py.
Pass --spec, --assets, or --renders after "--" when running through Blender.
"""

import argparse
import json
import os
import math
from pathlib import Path
import struct
import sys

import bpy  # Registers Blender's embedded modules when run through Python.
import bmesh
from mathutils import Vector


IVORY_RISE = 0.00018
SEGMENTS_PER_FLUTE = 12


def make_material(name, color, roughness, metallic=0.0, coat=0.0):
    material = bpy.data.materials.new(name)
    material.diffuse_color = color
    material.use_nodes = True
    shader = material.node_tree.nodes.get("Principled BSDF")
    shader.inputs["Base Color"].default_value = color
    shader.inputs["Roughness"].default_value = roughness
    shader.inputs["Metallic"].default_value = metallic
    if coat:
        shader.inputs["Coat Weight"].default_value = coat
        shader.inputs["Coat Roughness"].default_value = 0.14
    return material


def srgb_to_linear(channel):
    return ((channel / 255 + 0.055) / 1.055) ** 2.4


def molded_profile(size):
    """Return (crest radius, height, flute depth) rings from sole to cap."""
    base = size["base_radius"]
    shoulder = size["shoulder_radius"]
    cap = size["cap_radius"]
    height = size["height"]
    # The ivory and the cap together set the overall height in the spec.
    cap_top = height - IVORY_RISE
    depth = 0.105 * base
    return [
        (base - 0.00024, 0.0, 0.0),
        (base - 0.000075, 0.000085, 0.0),
        (base, 0.00027, 0.0),
        (base, 0.00049, 0.0),
        (base - IVORY_RISE, 0.00070, 0.0),
        (base - 0.00046, 0.00110, 0.08 * depth),
        (base - 0.00049, 0.00197, 0.82 * depth),
        (base - 0.00059, 0.0037, depth),
        (0.53 * base + 0.47 * shoulder, 0.53 * height, 0.98 * depth),
        (shoulder + 0.00013, 0.82 * height, 0.90 * depth),
        (shoulder, cap_top - 0.00135, 0.63 * depth),
        (shoulder - 0.000075, cap_top - 0.00079, 0.07 * depth),
        (shoulder - 0.00024, cap_top - 0.00052, 0.0),
        (cap + 0.00015, cap_top - 0.000055, 0.0),
        (cap, cap_top, 0.0),
        (cap - 0.00013, cap_top - 0.000095, 0.0),
        (0.72 * cap, cap_top - 0.000155, 0.0),
        (0.19 * cap, cap_top - 0.000195, 0.0),
    ]


def ring_xy(radius, depth, count, segments_per_flute, index):
    # Starting at twelve o'clock puts the pointer on the center of a rib.
    angle = math.tau * index / count
    phase = math.tau * index / segments_per_flute
    trough = (0.5 - 0.5 * math.cos(phase)) ** 1.2
    radius -= depth * trough
    return -radius * math.sin(angle), radius * math.cos(angle)


def mesh_object(name, vertices, faces, materials, face_materials=None):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(vertices, [], faces)
    if mesh.validate():
        raise ValueError(f"{name}: invalid mesh")
    for material in materials:
        mesh.materials.append(material)
    for polygon in mesh.polygons:
        polygon.use_smooth = True
        if face_materials is not None:
            polygon.material_index = face_materials[polygon.index]

    editable = bmesh.new()
    try:
        editable.from_mesh(mesh)
        bmesh.ops.recalc_face_normals(editable, faces=list(editable.faces))
        if any(not edge.is_manifold or not edge.is_contiguous for edge in editable.edges):
            raise ValueError(f"{name}: mesh has open or inconsistent edges")
        if any(face.calc_area() <= 1e-14 for face in editable.faces):
            raise ValueError(f"{name}: mesh has degenerate faces")
        if editable.calc_volume(signed=True) <= 0:
            raise ValueError(f"{name}: inward normals")
        editable.to_mesh(mesh)
    finally:
        editable.free()

    mesh.update()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    return obj


def build_body(name, profile, flutes, plastic, cap):
    segments = flutes * SEGMENTS_PER_FLUTE
    vertices = [
        (*ring_xy(radius, depth, segments, SEGMENTS_PER_FLUTE, index), z)
        for radius, z, depth in profile
        for index in range(segments)
    ]
    faces = [tuple(reversed(range(segments)))]
    face_materials = [0]
    for ring in range(len(profile) - 1):
        outer = ring * segments
        inner = (ring + 1) * segments
        for index in range(segments):
            next_index = (index + 1) % segments
            faces.append((outer + index, outer + next_index, inner + next_index, inner + index))
            face_materials.append(int(ring >= len(profile) - 3))
    faces.append(tuple(range(len(vertices) - segments, len(vertices))))
    face_materials.append(1)
    return mesh_object(name, vertices, faces, (plastic, cap), face_materials)


def front_y(radius, depth, count, x):
    """Intersect a strip sample with the faceted body ring at its actual X."""
    last_x, last_y = 0.0, radius
    for step in range(1, count // 4 + 1):
        sample_x, sample_y = ring_xy(radius, depth, count, SEGMENTS_PER_FLUTE, -step)
        if sample_x >= abs(x):
            fraction = (abs(x) - last_x) / (sample_x - last_x)
            return last_y + fraction * (sample_y - last_y)
        last_x, last_y = sample_x, sample_y
    raise ValueError("Pointer is wider than the body ring")


def pointer_stations(profile, size):
    """Trace the crown and rib, with two extra stations for the rounded tip."""
    tip_y = size["pointer_start_y"]
    inside, edge = profile[-1], profile[-2]
    tip_length = size["pointer_width"] * 0.48
    for offset, width, lift in [(0.0, 0.38, 0.62), (0.26, 0.79, 0.91), (1.0, 1.0, 1.0)]:
        radius = tip_y + offset * tip_length
        fraction = (radius - inside[0]) / (edge[0] - inside[0])
        z = inside[1] + fraction * (edge[1] - inside[1])
        yield radius, z, 0.0, 0.0, 1.0, width, lift

    for index in range(len(profile) - 2, 3, -1):
        radius, z, depth = profile[index]
        if index >= len(profile) - 4:
            normal_y, normal_z = 0.0, 1.0
        elif index == 4:
            normal_y, normal_z = 1.0, 0.0
        else:
            lower_r, lower_z, _ = profile[index - 1]
            upper_r, upper_z, _ = profile[index + 1]
            dy, dz = upper_r - lower_r, upper_z - lower_z
            length = math.hypot(dy, dz)
            normal_y, normal_z = dz / length, -dy / length
        width = 0.88 if index == 4 else 1.0
        yield radius, z, depth, normal_y, normal_z, width, 1.0


def build_pointer(name, profile, size, ivory):
    half_width = size["pointer_width"] / 2
    segments = size["flute_count"] * SEGMENTS_PER_FLUTE
    # Closed beveled section. Its foot is buried below the black surface.
    section = [
        (-1.0, -0.00009), (1.0, -0.00009),
        (1.0, 0.000095), (0.92, 0.000150), (0.79, IVORY_RISE),
        (0.0, IVORY_RISE),
        (-0.79, IVORY_RISE), (-0.92, 0.000150), (-1.0, 0.000095),
    ]
    vertices = []
    stations = list(pointer_stations(profile, size))
    for radius, z, depth, normal_y, normal_z, width, lift in stations:
        for across, relief in section:
            x = across * half_width * width
            y = max(size["pointer_start_y"], front_y(radius, depth, segments, x))
            vertices.append((x, y + normal_y * relief * lift, z + normal_z * relief * lift))

    sides = len(section)
    faces = [tuple(reversed(range(sides)))]
    for row in range(len(stations) - 1):
        lower = row * sides
        upper = (row + 1) * sides
        for col in range(sides):
            next_col = (col + 1) % sides
            faces.append((lower + col, lower + next_col, upper + next_col, upper + col))
    faces.append(tuple(range(len(vertices) - sides, len(vertices))))
    return mesh_object(name, vertices, faces, (ivory,))


def export_knob(name, size, materials, directory):
    profile = molded_profile(size)
    plastic, cap, ivory = materials
    body = build_body(name, profile, size["flute_count"], plastic, cap)
    pointer = build_pointer("Ivory indicator", profile, size, ivory)

    bpy.ops.object.select_all(action="DESELECT")
    body.select_set(True)
    pointer.select_set(True)
    bpy.context.view_layer.objects.active = body
    # Use a common origin and one mesh node for instancing the knob in Three.js.
    bpy.ops.object.join()
    body.data.calc_loop_triangles()
    triangles = len(body.data.loop_triangles)
    path = directory / f"{name}.glb"
    result = bpy.ops.export_scene.gltf(
        filepath=str(path), export_format="GLB", export_yup=True,
        export_materials="EXPORT", export_normals=True, use_selection=True,
    )
    if result != {"FINISHED"}:
        raise RuntimeError(f"GLB export failed for {name}")
    report_glb(path, size, len(body.data.vertices), triangles)
    return body


def report_glb(path, size, mesh_vertices, mesh_triangles):
    data = path.read_bytes()
    magic, version, length, json_size, chunk = struct.unpack_from("<4sIII4s", data)
    if (magic, version, length, chunk) != (b"glTF", 2, len(data), b"JSON"):
        raise ValueError(f"{path.name}: invalid GLB header")
    gltf = json.loads(data[20:20 + json_size])
    if len(gltf["nodes"]) != 1 or len(gltf["meshes"]) != 1:
        raise ValueError(f"{path.name}: expected a single knob mesh node")
    node = gltf["nodes"][0]
    if any(key in node for key in ("translation", "rotation", "scale", "matrix")):
        raise ValueError(f"{path.name}: exported mesh transform must be identity")

    primitives = gltf["meshes"][0]["primitives"]
    accessors = gltf["accessors"]
    positions = [accessors[primitive["attributes"]["POSITION"]] for primitive in primitives]
    if any("NORMAL" not in primitive["attributes"] for primitive in primitives):
        raise ValueError(f"{path.name}: missing smooth normals")
    minimum = [min(axis) for axis in zip(*(position["min"] for position in positions))]
    maximum = [max(axis) for axis in zip(*(position["max"] for position in positions))]
    vertices = sum(position["count"] for position in positions)
    triangles = sum(accessors[primitive["indices"]]["count"] // 3 for primitive in primitives)
    radius = size["base_radius"]
    expected = [-radius, 0, -radius, radius, size["height"], radius]
    if any(abs(actual - target) > 1e-7 for actual, target in zip(minimum + maximum, expected)):
        raise ValueError(f"{path.name}: unexpected glTF bounds {minimum} to {maximum}")
    if triangles != mesh_triangles or not 3000 <= triangles <= 6500:
        raise ValueError(f"{path.name}: unexpected triangle count {triangles}")

    pointer = next(
        primitive for primitive in primitives
        if gltf["materials"][primitive["material"]]["name"] == "Ivory inlay"
    )
    pointer_bounds = accessors[pointer["attributes"]["POSITION"]]
    if (
        abs(pointer_bounds["min"][2] + size["pointer_end_y"]) > 1e-7
        or abs(pointer_bounds["max"][2] + size["pointer_start_y"]) > 1e-7
        or abs(pointer_bounds["max"][0] - pointer_bounds["min"][0] - size["pointer_width"]) > 1e-7
    ):
        raise ValueError(f"{path.name}: pointer orientation or dimensions changed in export")

    print(
        f"{path.name}: {len(data):,} bytes, {vertices:,} exported vertices "
        f"({mesh_vertices:,} mesh vertices), {triangles:,} triangles; "
        f"Y-up bounds in meters {minimum} to {maximum}",
        flush=True,
    )


def aim(obj, target):
    obj.rotation_euler = (Vector(target) - obj.location).to_track_quat("-Z", "Y").to_euler()


def area_light(name, position, target, watts, width, length, color):
    light = bpy.data.lights.new(name, type="AREA")
    light.energy = watts
    light.shape = "RECTANGLE"
    light.size = width
    light.size_y = length
    light.color = color
    obj = bpy.data.objects.new(name, light)
    bpy.context.collection.objects.link(obj)
    obj.location = position
    aim(obj, target)


def render_closeup(large, small, filepath):
    large.location = (0.0115, -0.0030, 0.0)
    small.location = (-0.0115, 0.0022, 0.0)
    large.rotation_euler.z = math.radians(13)
    small.rotation_euler.z = math.radians(-13)

    panel = make_material("Matte powder-coated panel", (0.018, 0.019, 0.021, 1.0), 0.71)
    nodes = panel.node_tree.nodes
    links = panel.node_tree.links
    noise = nodes.new("ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value = 5400
    noise.inputs["Detail"].default_value = 2
    bump = nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.24
    bump.inputs["Distance"].default_value = 0.000040
    links.new(nodes.new("ShaderNodeNewGeometry").outputs["Position"], noise.inputs["Vector"])
    links.new(noise.outputs["Fac"], bump.inputs["Height"])
    links.new(bump.outputs["Normal"], nodes.get("Principled BSDF").inputs["Normal"])
    bpy.ops.mesh.primitive_plane_add(size=0.4, location=(0, 0, -0.000015))
    bpy.context.object.name = "Studio panel"
    bpy.context.object.data.materials.append(panel)

    scene = bpy.context.scene
    camera = bpy.data.objects.new("Macro camera", bpy.data.cameras.new("Macro camera"))
    bpy.context.collection.objects.link(camera)
    camera.location = (0.029, 0.065, 0.072)
    aim(camera, (0.001, 0.0, 0.0074))
    camera.data.type = "ORTHO"
    camera.data.ortho_scale = 0.053
    camera.data.clip_start = 0.001
    scene.camera = camera

    target = (0.0, 0.0, 0.008)
    area_light("Key softbox", (0.041, 0.025, 0.061), target, 0.092, 0.025, 0.053,
               (1.0, 0.94, 0.86))
    area_light("Fill softbox", (-0.040, 0.036, 0.023), target, 0.048, 0.016, 0.033,
               (0.86, 0.91, 1.0))
    area_light("Rim strip", (0.011, -0.050, 0.033), target, 0.080, 0.057, 0.012,
               (0.91, 0.95, 1.0))

    scene.world = bpy.data.worlds.new("Studio world")
    scene.world.use_nodes = True
    background = scene.world.node_tree.nodes.get("Background")
    background.inputs["Color"].default_value = (0.19, 0.20, 0.23, 1.0)
    background.inputs["Strength"].default_value = 0.22
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 40
    scene.cycles.use_denoising = True
    scene.view_settings.view_transform = "AgX"
    scene.render.resolution_x = 800
    scene.render.resolution_y = 500
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGB"
    scene.render.filepath = str(filepath)
    bpy.ops.render.render(write_still=True)


def main():
    blender_dir = Path(__file__).resolve().parent
    root = Path(os.environ.get("MS20_ROOT", blender_dir.parent))
    spec_dir = root if "MS20_ROOT" in os.environ else blender_dir
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--spec", type=Path, default=spec_dir / "spec.json")
    parser.add_argument("--assets", type=Path, default=root / "assets")
    parser.add_argument("--renders", type=Path, default=root / "renders")
    argv = []
    if "--" in sys.argv:
        argv = sys.argv[sys.argv.index("--") + 1:]
    elif Path(sys.argv[0]).resolve() == Path(__file__).resolve():
        argv = sys.argv[1:]
    args = parser.parse_args(argv)

    dimensions = json.loads(args.spec.read_text())["part_dimensions_meters"]
    args.assets.mkdir(parents=True, exist_ok=True)
    args.renders.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    black = (0.022, 0.023, 0.026, 1.0)
    ivory_color = tuple(map(srgb_to_linear, (244, 241, 232))) + (1.0,)
    materials = (
        make_material("Satin molded black", black, 0.24, metallic=0.04, coat=0.28),
        make_material("Dark satin cap", black, 0.34, metallic=0.04, coat=0.28),
        make_material("Ivory inlay", ivory_color, 0.26),
    )
    large, small = [
        export_knob(name, dimensions[name], materials, args.assets)
        for name in ("knob_large", "knob_small")
    ]
    render_closeup(large, small, args.renders / "knobs_closeup.png")


if __name__ == "__main__":
    main()
