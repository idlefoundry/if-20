"""Build the individual K-2 controls and a Cycles inspection render.

Run with Blender 5.0.1's Python module:
  python build_controls.py --spec spec.json --output-dir .
The output directory receives assets/ and renders/.
"""

import argparse
import json
import os
from math import cos, pi, radians, sin, sqrt, tau
from pathlib import Path

import bpy
from mathutils import Vector
from mathutils.geometry import delaunay_2d_cdt


MM = 0.001
BLENDER_DIR = Path(__file__).resolve().parent
ROOT = Path(os.environ.get("MS20_ROOT", BLENDER_DIR.parent))
SPEC = (ROOT if "MS20_ROOT" in os.environ else BLENDER_DIR) / "spec.json"
STUDIO_ORDER = (
    ("jack_35mm", -41),
    ("slide_switch_bezel", -30),
    ("slide_switch_cap", -21),
    ("midi_din", -7),
    ("led_dome", 8),
    ("trig_button_bezel", 18),
    ("trig_button_cap", 29),
    ("patch_plug", 41),
)


def material(name, color, roughness, metal=0, coat=0):
    mat = bpy.data.materials.new(name)
    mat.diffuse_color = (*color, 1)
    mat.use_nodes = True
    shader = mat.node_tree.nodes.get("Principled BSDF")
    shader.inputs["Base Color"].default_value = mat.diffuse_color
    shader.inputs["Metallic"].default_value = metal
    shader.inputs["Roughness"].default_value = roughness
    shader.inputs["Coat Weight"].default_value = coat
    shader.inputs["Coat Roughness"].default_value = 0.16
    return mat


class PartMesh:
    """Join matching counterclockwise contours into an indexed mesh in mm."""

    def __init__(self, *materials):
        self.materials = materials
        self.vertices = []
        self.faces = []
        self.styles = []

    def loop(self, points, z):
        indices = list(range(len(self.vertices), len(self.vertices) + len(points)))
        self.vertices.extend((x, y, z) for x, y in points)
        return indices

    def face(self, indices, material_index=0, smooth=False):
        self.faces.append(tuple(indices))
        self.styles.append((material_index, smooth))

    def bridge(self, start, end, material_index=0, smooth=True):
        z = self.vertices[start[0]][2]
        smooth = smooth and any(self.vertices[i][2] != z for i in (*start, *end))
        for i, first in enumerate(start):
            j = (i + 1) % len(start)
            self.face((first, start[j], end[j], end[i]), material_index, smooth)

    def revolution(self, profile, count, *, close=False, caps=False, knurl=0):
        # Each entry assigns the material of the band leading to the next entry.
        loops = [self.loop(circle(r, count, knurl=knurl * grip), z)
                 for r, z, _, grip in profile]
        ends = loops[1:] + ([loops[0]] if close else [])
        for i, (start, end) in enumerate(zip(loops, ends)):
            self.bridge(start, end, profile[i][2])
        if caps:
            self.face(loops[0][::-1], profile[0][2])
            self.face(loops[-1], profile[-1][2])
        return loops

    def plate(self, outer, holes, z):
        """Fill a planar contour with real holes and reuse its boundary vertices."""
        boundaries = [outer, *holes]
        indices = [index for boundary in boundaries for index in boundary]
        coords = [Vector(self.vertices[i][:2]) for i in indices]
        contours = []
        start = 0
        for boundary in boundaries:
            contours.append(list(range(start, start + len(boundary))))
            start += len(boundary)
        verts, _, faces, vert_sources, _, face_sources = delaunay_2d_cdt(
            coords, [], contours, 0, 1e-5,
        )
        mapped = []
        for (x, y), sources in zip(verts, vert_sources):
            if sources:
                mapped.append(indices[sources[0]])
            else:
                mapped.append(len(self.vertices))
                self.vertices.append((x, y, z))
        for face, sources in zip(faces, face_sources):
            if set(sources) == {0}:
                self.face([mapped[i] for i in face])

    def object(self, name):
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata([tuple(v * MM for v in p) for p in self.vertices], [], self.faces)
        for mat in self.materials:
            mesh.materials.append(mat)
        for face, (index, smooth) in zip(mesh.polygons, self.styles):
            face.material_index = index
            face.use_smooth = smooth
        # Split the normals at abrupt changes in slope. Curved walls and the
        # shallow transitions on machined edges still shade continuously.
        neighbors = {}
        for poly in mesh.polygons:
            for edge in poly.edge_keys:
                if edge in neighbors:
                    neighbors[edge] = poly.normal.dot(neighbors[edge]) < cos(radians(41))
                else:
                    neighbors[edge] = poly.normal.copy()
        for edge in mesh.edges:
            edge.use_edge_sharp = neighbors[edge.key] is True
        mesh.update()
        obj = bpy.data.objects.new(name, mesh)
        bpy.context.collection.objects.link(obj)
        return obj


def circle(radius, count, *, center=(0, 0), knurl=0):
    return [
        (center[0] + (radius - knurl * (i % 2)) * cos(tau * i / count),
         center[1] + (radius - knurl * (i % 2)) * sin(tau * i / count))
        for i in range(count)
    ]


def rounded_rect(width, height, radius, *, offset=(0, 0)):
    # Straight runs terminate in three-segment rounded corners.
    points = []
    for corner, (sx, sy) in enumerate(((1, 1), (-1, 1), (-1, -1), (1, -1))):
        for step in range(4):
            angle = (corner + step / 3) * pi / 2
            points.append((offset[0] + sx * (width / 2 - radius) + radius * cos(angle),
                           offset[1] + sy * (height / 2 - radius) + radius * sin(angle)))
    return points


def rectangular_profile(mesh, sections, *, offset=(0, 0)):
    loops = [mesh.loop(rounded_rect(w, h, r, offset=offset), z)
             for w, h, r, z, _ in sections]
    for i, (start, end) in enumerate(zip(loops, loops[1:])):
        mesh.bridge(start, end, sections[i][4])
    return loops


def jack(outer, chrome, bore, height, gunmetal, bright, black, contact):
    collar = PartMesh(gunmetal)
    collar.revolution([
        (outer - 0.11, 0, 0, 0), (outer, 0.23, 0, 1),
        (outer, 1.43, 0, 1), (outer - 0.27, 1.8, 0, 0),
        (chrome - 0.045, 1.8, 0, 0),
    ], 32, close=True, knurl=0.055)

    bushing = PartMesh(bright, black, contact)
    loops = bushing.revolution([
        (chrome - 0.03, 0, 0, 0), (chrome, height - 0.20, 0, 0),
        (chrome - 0.21, height, 0, 0), (bore + 0.21, height, 0, 0),
        (bore, height - 0.20, 1, 0), (bore, 0.14, 1, 0),
    ], 32, caps=True)

    # A spring contact emerges low on one wall and bends into the bore.
    spring = []
    for y, z in ((1.77, 0.28), (1.51, 0.43), (1.30, 0.72),
                 (1.26, 0.91), (1.33, 1.04), (1.56, 1.12)):
        section = [(0.47, y, z + 0.07), (-0.47, y, z + 0.07),
                   (-0.47, y + 0.075, z - 0.07), (0.47, y + 0.075, z - 0.07)]
        spring.append(list(range(len(bushing.vertices), len(bushing.vertices) + 4)))
        bushing.vertices.extend(section)
    for start, end in zip(spring, spring[1:]):
        bushing.bridge(start, end, 2)
    bushing.face(spring[0][::-1], 2)
    bushing.face(spring[-1], 2)
    return [collar.object("Jack_Collar"), bushing.object("Jack_Bushing")]


def slide_bezel(width, depth, metal, black):
    mesh = PartMesh(metal, black)
    loops = rectangular_profile(mesh, [
        (width - 0.10, depth - 0.10, 0.26, 0, 0),
        (width, depth, 0.31, 0.19, 0),
        (width, depth, 0.31, 0.77, 0),
        (width - 0.28, depth - 0.28, 0.20, 1.0, 0),
        (3.86, 9.16, 0.17, 1.0, 0),
        (3.70, 9.00, 0.13, 0.83, 1),
        (3.70, 9.00, 0.13, 0.18, 1),
        (3.52, 8.82, 0.12, 0.09, 1),
    ])
    mesh.face(loops[0][::-1])
    mesh.face(loops[-1], 1)
    return [mesh.object("Slide_Switch_Bezel")]


def slide_cap(width, depth, height, plastic, grip):
    mesh = PartMesh(plastic, grip)
    loops = rectangular_profile(mesh, [
        (width - 0.22, depth - 0.22, 0.23, 0, 0),
        (width, depth, 0.32, 0.24, 0),
        (width, depth, 0.32, height - 0.68, 0),
        (width - 0.34, depth - 0.34, 0.23, height - 0.38, 0),
    ])
    mesh.face(loops[0][::-1])
    mesh.face(loops[-1])
    for y in (-1.48, -0.74, 0, 0.74, 1.48):
        ridge = rectangular_profile(mesh, [
            (2.93, 0.44, 0.15, height - 0.44, 1),
            (2.82, 0.39, 0.13, height - 0.12, 1),
            (2.69, 0.26, 0.10, height, 1),
        ], offset=(0, y))
        mesh.face(ridge[0][::-1], 1)
        mesh.face(ridge[-1], 1)
    return [mesh.object("Slide_Switch_Cap")]


def keyed_circle(radius, notch_width, notch_reach):
    points = circle(radius, 48)
    half = notch_width / 2
    edge_y = sqrt(radius ** 2 - half ** 2)
    # Replace the three vertices about +Y with the four corners of the keyway.
    return points[:11] + [
        (half, edge_y), (half, edge_y + notch_reach),
        (-half, edge_y + notch_reach), (-half, edge_y),
    ] + points[14:]


def din_socket(outer, bore, height, metal, rim, black, pin):
    housing = PartMesh(metal, rim, black)
    shell = [
        (circle(outer - 0.18, 48), 0.0, 0),
        (circle(outer, 48), 0.20, 0),
        (circle(outer, 48), height - 0.25, 0),
        (circle(outer - 0.27, 48), height, 0),
        (keyed_circle(bore + 0.41, 1.69, 0.85), height, 1),
        (keyed_circle(bore, 1.40, 0.84), height - 0.31, 1),
        (keyed_circle(bore, 1.40, 0.84), 0.60, 2),
    ]
    # Add a vertex in the circular contours to match the four-corner keyway.
    for i in range(4):
        points, z, shade = shell[i]
        radius = max(x for x, _ in points)
        a = 11.5 * tau / 48
        points.insert(12, (radius * cos(a), radius * sin(a)))
        shell[i] = (points, z, shade)
    loops = [housing.loop(points, z) for points, z, _ in shell]
    for i, (start, end) in enumerate(zip(loops, loops[1:])):
        housing.bridge(start, end, shell[i][2])
    housing.face(loops[0][::-1])

    insert = PartMesh(black, pin)
    insert_z = 0.60
    face = insert.loop(keyed_circle(bore, 1.40, 0.84), insert_z)
    mouths = []
    for i in range(5):
        angle = -i * pi / 4
        xy = (3.2 * cos(angle), 3.2 * sin(angle))
        mouth = insert.loop(circle(0.63, 12, center=xy), insert_z)
        contact = insert.loop(circle(0.43, 12, center=xy), 0.45)
        bottom = insert.loop(circle(0.43, 12, center=xy), 0.08)
        insert.bridge(mouth, contact, 1)
        insert.bridge(contact, bottom, 1)
        insert.face(bottom)
        mouths.append(mouth)
    insert.plate(face, mouths, insert_z)
    return [housing.object("DIN_Flange"), insert.object("DIN_Pin_Insert")]


def led(bezel_radius, lens_radius, height, metal, epoxy):
    bezel = PartMesh(metal)
    bezel.revolution([
        (bezel_radius - 0.08, 0, 0, 0), (bezel_radius, 0.16, 0, 0),
        (bezel_radius, 0.64, 0, 0), (bezel_radius - 0.16, 0.9, 0, 0),
        (lens_radius + 0.095, 0.9, 0, 0), (lens_radius - 0.035, 0.70, 0, 0),
    ], 32, close=True)

    lens = PartMesh(epoxy)
    equator = height - lens_radius
    profile = [(lens_radius - 0.07, 0, 0, 0), (lens_radius, 0.14, 0, 0)]
    for i in range(8):
        angle = i * pi / 16
        profile.append((lens_radius * cos(angle), equator + lens_radius * sin(angle), 0, 0))
    loops = lens.revolution(profile, 32)
    lens.face(loops[0][::-1])
    tip = len(lens.vertices)
    lens.vertices.append((0, 0, height))
    for i, start in enumerate(loops[-1]):
        lens.face((start, loops[-1][(i + 1) % 32], tip), smooth=True)
    return [bezel.object("LED_Bezel"), lens.object("LED_Lens")]


def button_bezel(size, cap_size, metal, black):
    opening = cap_size + 0.24
    mesh = PartMesh(metal, black)
    loops = rectangular_profile(mesh, [
        (size - 0.12, size - 0.12, 0.39, 0, 0),
        (size, size, 0.44, 0.15, 0),
        (size, size, 0.44, 0.65, 0),
        (size - 0.20, size - 0.20, 0.38, 0.8, 0),
        (opening + 0.12, opening + 0.12, 0.31, 0.8, 0),
        (opening, opening, 0.27, 0.70, 1),
        (opening, opening, 0.27, 0, 1),
    ])
    mesh.bridge(loops[-1], loops[0], 1, smooth=False)
    return [mesh.object("Trig_Button_Bezel")]


def button_cap(size, height, plastic):
    mesh = PartMesh(plastic)
    loops = rectangular_profile(mesh, [
        (size - 0.19, size - 0.19, 0.34, 0, 0),
        (size, size, 0.40, 0.24, 0),
        (size, size, 0.40, height - 0.49, 0),
        (size - 0.16, size - 0.16, 0.36, height - 0.22, 0),
        (size - 0.52, size - 0.52, 0.32, height - 0.035, 0),
        (size - 0.77, size - 0.77, 0.31, height, 0),
        (3.36, 3.36, 0.39, height - 0.040, 0),
        (2.16, 2.16, 0.49, height - 0.087, 0),
        (1.08, 1.08, 0.43, height - 0.108, 0),
    ])
    mesh.face(loops[0][::-1])
    mesh.face(loops[-1])
    return [mesh.object("Trig_Button_Cap")]


def patch_plug(radius, grip_end, cable_radius, chrome, dark_metal, rubber, boot_mat):
    shoulder = PartMesh(chrome, dark_metal)
    shoulder.revolution([
        (radius - 0.32, 0, 0, 0), (radius - 0.18, 0.18, 0, 0),
        (radius - 0.18, 0.59, 0, 0), (radius, 0.78, 0, 0),
        (radius, 2.88, 1, 0), (radius - 0.12, 3.02, 1, 0),
        (radius - 0.12, 3.19, 0, 0), (radius, 3.31, 0, 0),
        (radius, 4.76, 0, 0), (radius - 0.23, 5.0, 0, 0),
    ], 20, caps=True)

    grip = PartMesh(rubber)
    grip.revolution([
        (radius - 0.25, 5, 0, 0), (radius, 5.33, 0, 0),
        (radius, 6.44, 0, 0), (radius - 0.17, 6.66, 0, 0),
        (radius - 0.17, 7.10, 0, 0), (radius, 7.31, 0, 1),
        (radius, 19.38, 0, 1), (radius - 0.18, 19.69, 0, 0),
        (radius, 20.12, 0, 0), (radius, grip_end - 0.38, 0, 0),
        (radius - 0.27, grip_end, 0, 0),
    ], 20, caps=True, knurl=0.21)

    boot = PartMesh(boot_mat)
    profile = [(radius - 0.29, grip_end, 0, 0), (2.88, grip_end + 0.33, 0, 0)]
    for i in range(4):
        z = grip_end + 0.8 + i * 1.23
        crest = 2.83 - i * 0.22
        root = max(cable_radius + 0.12, crest - 0.32)
        profile.extend(((root, z, 0, 0), (root, z + 0.36, 0, 0),
                        (crest, z + 0.63, 0, 0), (crest - 0.035, z + 0.95, 0, 0)))
    profile.extend(((cable_radius + 0.16, 28.06, 0, 0),
                    (cable_radius, 29, 0, 0)))
    boot.revolution(profile, 16, caps=True)
    return [shoulder.object("Plug_Chrome_Shoulder"), grip.object("Plug_Grip"),
            boot.object("Plug_Boot")]


def build_parts(spec):
    d = {part: {key: value / MM for key, value in values.items()}
         for part, values in spec["part_dimensions_meters"].items()}
    gunmetal = material("Anodized_Gunmetal", (0.057, 0.058, 0.061), 0.32, 0.84)
    chrome = material("Machined_Chrome", (0.66, 0.65, 0.61), 0.16, 0.96)
    cavity = material("Matte_Black_Cavity", (0.009, 0.010, 0.012), 0.79)
    brass = material("Nickel_Brass_Contact", (0.46, 0.32, 0.15), 0.26, 0.89)
    satin = material("Satin_Blackened_Metal", (0.043, 0.047, 0.053), 0.35, 0.78)
    abs_black = material("Satin_Black_ABS", (0.019, 0.021, 0.024), 0.36)
    switch_grip = material("Molded_Grip_Ridges", (0.022, 0.024, 0.027), 0.43)
    brushed = material("Brushed_Dark_Chrome", (0.122, 0.130, 0.141), 0.34, 0.94)
    barrel = material("DIN_Barrel_Rim", (0.073, 0.078, 0.085), 0.23, 0.92)
    tin = material("Tin_Plated_Pin_Contacts", (0.34, 0.33, 0.29), 0.24, 0.86)
    epoxy = material("LED_Lens_Mat", (0.49, 0.265, 0.070), 0.10, coat=0.30)
    plug_grip = material("Plug_Black_Grip", (0.015, 0.017, 0.020), 0.51)
    boot = material("Plug_Boot_Mat", (0.025, 0.028, 0.031), 0.60)

    jack_d = d["jack_35mm"]
    slide_d = d["slide_switch"]
    din_d = d["midi_din"]
    led_d = d["led_dome"]
    button_d = d["trig_button"]
    plug_d = d["patch_plug"]
    return {
        "jack_35mm": jack(jack_d["outer_radius"], jack_d["chrome_ring_outer"],
                         jack_d["bore_radius"], jack_d["protrusion"], gunmetal, chrome, cavity, brass),
        "slide_switch_bezel": slide_bezel(slide_d["bezel_width"], slide_d["bezel_height"], satin, cavity),
        "slide_switch_cap": slide_cap(slide_d["actuator_width"], slide_d["actuator_height"],
                                     slide_d["actuator_protrusion"], abs_black, switch_grip),
        "midi_din": din_socket(din_d["outer_radius"], din_d["bore_radius"],
                              din_d["protrusion"], brushed, barrel, cavity, tin),
        "led_dome": led(led_d["bezel_radius"], led_d["lens_radius"], led_d["protrusion"], satin, epoxy),
        "trig_button_bezel": button_bezel(button_d["bezel_size"], button_d["cap_size"], satin, cavity),
        "trig_button_cap": button_cap(button_d["cap_size"], button_d["protrusion"], abs_black),
        "patch_plug": patch_plug(plug_d["barrel_radius"], plug_d["barrel_length"],
                                 plug_d["cable_radius"], chrome, gunmetal, plug_grip, boot),
    }


def export_parts(parts, output):
    for name, objects in parts.items():
        bpy.ops.object.select_all(action="DESELECT")
        for obj in objects:
            obj.select_set(True)
        bpy.context.view_layer.objects.active = objects[0]
        status = bpy.ops.export_scene.gltf(
            filepath=str(output / f"{name}.glb"), export_format="GLB", export_yup=True,
            export_materials="EXPORT", export_normals=True, use_selection=True,
        )
        if status != {"FINISHED"}:
            raise RuntimeError(f"GLB export failed for {name}: {status}")


def point_at(obj, target):
    obj.rotation_euler = (Vector(target) - obj.location).to_track_quat("-Z", "Y").to_euler()


def softbox(name, place, target, watts, size, size_y, color):
    data = bpy.data.lights.new(name, "AREA")
    data.energy = watts
    data.shape = "RECTANGLE"
    data.size = size
    data.size_y = size_y
    data.color = color
    obj = bpy.data.objects.new(name, data)
    bpy.context.collection.objects.link(obj)
    obj.location = place
    point_at(obj, target)


def render_studio(parts, path, threads):
    for name, x in STUDIO_ORDER:
        for obj in parts[name]:
            obj.location.x = x * MM

    panel = material("Charcoal_Powder_Coat", (0.014, 0.0145, 0.015), 0.78)
    nodes = panel.node_tree.nodes
    links = panel.node_tree.links
    shader = nodes.get("Principled BSDF")
    shader.inputs["Specular IOR Level"].default_value = 0.23
    coords = nodes.new("ShaderNodeTexCoord")
    grain = nodes.new("ShaderNodeTexNoise")
    grain.inputs["Scale"].default_value = 5400
    grain.inputs["Detail"].default_value = 1.5
    bump = nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.30
    bump.inputs["Distance"].default_value = 0.000040
    links.new(coords.outputs["Object"], grain.inputs["Vector"])
    links.new(grain.outputs["Fac"], bump.inputs["Height"])
    links.new(bump.outputs["Normal"], shader.inputs["Normal"])

    bpy.ops.mesh.primitive_plane_add(size=0.45, location=(0, 0, -0.000015))
    bpy.context.object.name = "Charcoal_Panel"
    bpy.context.object.data.materials.append(panel)

    scene = bpy.context.scene
    scene.world.use_nodes = True
    background = scene.world.node_tree.nodes.get("Background")
    background.inputs["Color"].default_value = (0.30, 0.34, 0.43, 1)
    background.inputs["Strength"].default_value = 0.21
    softbox("Front_Softbox", (-0.028, -0.056, 0.076), (0, 0, 0), 0.82,
            0.116, 0.037, (1, 0.92, 0.80))
    softbox("Rear_Strip", (0.009, 0.048, 0.043), (0, 0, 0), 0.61,
            0.118, 0.022, (0.82, 0.90, 1))
    softbox("Right_Softbox", (0.090, -0.007, 0.043), (0.013, 0, 0), 0.24,
            0.055, 0.036, (0.92, 0.96, 1))

    camera = bpy.data.cameras.new("Inspection_Camera")
    camera.type = "ORTHO"
    camera.ortho_scale = 0.100
    camera.clip_start = 0.001
    view = bpy.data.objects.new("Inspection_Camera", camera)
    bpy.context.collection.objects.link(view)
    view.location = (0.005, -0.095, 0.138)
    point_at(view, (0, 0, 0.006))
    scene.camera = view

    scene.render.engine = "CYCLES"
    scene.cycles.samples = 40
    scene.cycles.use_denoising = True
    if threads:
        scene.render.threads_mode = "FIXED"
        scene.render.threads = threads
    scene.render.resolution_x = 1000
    scene.render.resolution_y = 460
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGB"
    scene.render.filepath = str(path)
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.exposure = -1.35
    bpy.ops.render.render(write_still=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--spec", type=Path, default=SPEC)
    parser.add_argument("--output-dir", type=Path, default=ROOT)
    parser.add_argument("--threads", type=int, default=0)
    args = parser.parse_args()
    spec = json.loads(args.spec.read_text())
    if spec["units"] != "meters":
        raise ValueError("The control dimensions must be specified in meters")

    assets = args.output_dir.resolve() / "assets"
    renders = args.output_dir.resolve() / "renders"
    assets.mkdir(parents=True, exist_ok=True)
    renders.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    scene.world = bpy.data.worlds.new("Studio_World")
    parts = build_parts(spec)
    export_parts(parts, assets)
    render_studio(parts, renders / "controls_closeup.png", args.threads)


if __name__ == "__main__":
    main()
