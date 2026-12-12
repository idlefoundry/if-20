"""IF-20 model board. Run with Blender in background mode after prepare.py."""

import json
import random
import sys
from math import atan2, cos, hypot, pi, radians, sin
from pathlib import Path

import bpy
from mathutils import Vector

BASE = Path(__file__).resolve().parent
sys.path[:0] = [str(BASE), str(BASE.parent)]
from drawing import drawing as spec
from layers import atlas, expose, shadow, arguments

work, layer, samples = arguments()
W, H = spec["face"]["w"], spec["face"]["h"]
u = spec["scale_m_per_unit"]
rng = random.Random(2020)
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.render.engine = "CYCLES"
prefs = bpy.context.preferences.addons["cycles"].preferences
prefs.compute_device_type = "METAL"
prefs.refresh_devices()
for d in prefs.devices:
    d.use = d.type == "METAL"
devices = [d.name for d in prefs.devices if d.use]
assert devices, "Metal GPU required"
print("Metal only", devices, flush=True)
scene.cycles.device = "GPU"
scene.cycles.samples = samples
scene.cycles.max_bounces = 5
scene.cycles.diffuse_bounces = 2
scene.cycles.glossy_bounces = 3
scene.cycles.transmission_bounces = 4
scene.cycles.use_denoising = True
scene.cycles.denoiser = "OPENIMAGEDENOISE"
scene.cycles.use_adaptive_sampling = False
scene.cycles.sample_clamp_indirect = 4
scene.cycles.filter_width = 1.18
scene.render.resolution_percentage = 100
scene.render.image_settings.file_format = "PNG"
scene.render.image_settings.color_mode = "RGB"
scene.render.image_settings.compression = 25
scene.view_settings.view_transform = "AgX"
scene.view_settings.look = "AgX - Medium High Contrast"
scene.view_settings.exposure = -0.3
scene.world = bpy.data.worlds.new("Studio")
scene.world.node_tree.nodes.get("Background").inputs[0].default_value = (
    0.22,
    0.25,
    0.28,
    1,
)
scene.world.node_tree.nodes.get("Background").inputs[1].default_value = 0.54
M = {}


def srgb(h):
    def f(k):
        return k / 12.92 if k < 0.04045 else ((k + 0.055) / 1.055) ** 2.4

    return [f(v / 255) for v in bytes.fromhex(h)] + [1]


def material(name, col, metal=0, rough=0.35, coat=0, grain=0, glow=None, trans=0):
    m = M[name] = bpy.data.materials.new(name)
    nt = m.node_tree
    p = nt.nodes.get("Principled BSDF")
    b = p.inputs
    for key, val in [
        ("Base Color", srgb(col)),
        ("Roughness", rough),
        ("Metallic", metal),
        ("Coat Weight", coat),
        ("Coat Roughness", 0.19),
        ("Transmission Weight", trans),
    ]:
        b[key].default_value = val
    if glow:
        b["Emission Color"].default_value = srgb(glow[0])
        b["Emission Strength"].default_value = glow[1]
        m.cycles.emission_sampling = "NONE"
    if grain:
        noise = nt.nodes.new("ShaderNodeTexNoise")
        noise.inputs["Scale"].default_value = 1900
        noise.inputs["Detail"].default_value = 3
        nt.links.new(
            nt.nodes.new("ShaderNodeNewGeometry").outputs["Position"], noise.inputs[0]
        )
        bump = nt.nodes.new("ShaderNodeBump")
        bump.inputs["Strength"].default_value = 0.38
        bump.inputs["Distance"].default_value = grain * u
        nt.links.new(noise.outputs["Fac"], bump.inputs["Height"])
        nt.links.new(bump.outputs["Normal"], b["Normal"])
    return nt, b


def enamel(finish, metal):
    nt, b = material(finish, "292f2c", metal, 0.47, 0.12)
    vec = nt.nodes.new("ShaderNodeVectorMath")
    vec.operation = "MULTIPLY_ADD"
    vec.inputs[1].default_value = (1 / (W * u), 1 / (H * u), 0)
    vec.inputs[2].default_value = (0.5, 0.5, 0)
    nt.links.new(
        nt.nodes.new("ShaderNodeNewGeometry").outputs["Position"], vec.inputs[0]
    )
    for name, slot in [
        ("albedo", "Base Color"),
        ("roughness", "Roughness"),
        ("bump", "Normal"),
    ]:
        tex = nt.nodes.new("ShaderNodeTexImage")
        tex.image = bpy.data.images.load(
            str(work / f"panel_{name}.png"), check_existing=True
        )
        if name != "albedo":
            tex.image.colorspace_settings.name = "Non-Color"
        nt.links.new(vec.outputs[0], tex.inputs["Vector"])
        out = tex.outputs["Color"]
        if name == "bump":
            node = nt.nodes.new("ShaderNodeBump")
            node.inputs["Strength"].default_value = 0.42
            node.inputs["Distance"].default_value = 1.35 * u
            nt.links.new(out, node.inputs["Height"])
            out = node.outputs["Normal"]
        nt.links.new(out, b[slot])


enamel("print", 0.08)
enamel("engraved", 0.55)
material("cast", "2b302e", 0.38, 0.39, 0.16, 2.4)
material("blacksteel", "252829", 0.78, 0.32, 0.15, 0.48)
material("black", "201c19", 0.09, 0.32, 0.30, 0.32)
material("red", "941e0b", 0.05, 0.25, 0.35, 0.27)
material("oxblood", "63170f", 0.05, 0.29, 0.35, 0.27)
material("optical", "fcfaf6", 0, 0.085, 0.36, 0, None, 1)
material("ebony", "100f0d", 0.12, 0.3, 0.23, 0.18)
material("steel", "b3b0a4", 0.93, 0.25, 0, 0.28)
material("chrome", "dfdfda", 0.97, 0.15, 0, 0.11)
material("nickel", "8c8b7d", 0.86, 0.29, 0, 0.45)
material("brass", "c18e49", 0.86, 0.29, 0.12, 0.38)
material("gold", "ebc17e", 0.75, 0.28, 0.08, 0.23)
material("copper", "835323", 0.84, 0.38, 0, 0.65)
material("bore", "050505", 0.05, 0.69)
material("floor", "111415", 0, 0.84, 0, 1.5)
for n, h in {
    "bone": "fce9bd",
    "jade": "5ca983",
    "ochre": "e2a133",
    "oxide": "c24324",
    "blue": "5199b5",
}.items():
    material(n, h, 0.10, 0.28, 0.3, 0.25)
for col, base, lit, white in [
    ("green", "004938", "00fa80", "97ffe4"),
    ("amber", "903500", "ff8703", "ffdb47"),
    ("red", "7d0300", "ff0900", "ff6832"),
]:
    material(col + " lens", base, 0.03, 0.14, 0.52, 0, (lit, 0.055), 0.32)
    material(col + " filament", lit, 0.04, 0.20, 0.23, 0, (lit, 1.8))
    material(col + " off", base, 0.12, 0.2, 0.45, 0, None, 0.18)
    material(col + " core", white, 0.04, 0.19, 0.26, 0, (white, 7.5))
    material(col + " prism", base, 0.12, 0.16, 0.4, 0, (lit, 1.35), 0.26)


def pos(x, y, z):
    return Vector(((x - W / 2) * u, (H / 2 - y) * u, z * u))


def mesh(name, vertices, faces, mat, bevel=0, smooth=False):
    data = bpy.data.meshes.new(name)
    data.from_pydata(vertices, [], faces)
    data.materials.append(M[mat])
    obj = bpy.data.objects.new(name, data)
    scene.collection.objects.link(obj)
    if smooth:
        data.polygons.foreach_set("use_smooth", [True] * len(faces))
    if bevel:
        b = obj.modifiers.new("Machined edge", "BEVEL")
        b.width = bevel * u
        b.segments = 4
        b.harden_normals = True
        b.use_clamp_overlap = False
        b.angle_limit = 0.47
        n = obj.modifiers.new("Face weighted normals", "WEIGHTED_NORMAL")
        n.keep_sharp = True
    return obj


def block(name, x, y, z, w, h, d, mat, b=0, angle=0):
    verts = [
        Vector((a * w * u / 2, q * h * u / 2, r * d * u / 2))
        for r in (-1, 1)
        for a, q in [(-1, -1), (1, -1), (1, 1), (-1, 1)]
    ]
    faces = [(3, 2, 1, 0), (4, 5, 6, 7)] + [
        (j, (j + 1) % 4, (j + 1) % 4 + 4, j + 4) for j in range(4)
    ]
    obj = mesh(name, verts, faces, mat, b)
    obj.location = pos(x, y, z)
    obj.rotation_euler.z = -radians(angle)
    return obj


def turn(name, x, y, profile, mat, n=64, flutes=0, angle=0, smooth=True, bevel=0):
    # Walk the cross-section from the underside to the outside then back to the axis.
    verts = []
    faces = []
    for j, data in enumerate(profile):
        r, z, *relief = data
        for i in range(n):
            a = i * pi * 2 / n
            R = (r + (relief[0] if relief else 0) * cos(flutes * a)) * u
            verts.append((R * cos(a), R * sin(a), z * u))
            if j:
                k = (j - 1) * n + i
                l = (j - 1) * n + (i + 1) % n
                faces.append((k, l, l + n, k + n))
    if profile[0][:2] != profile[-1][:2]:
        faces.append(tuple(reversed(range(n))))
        faces.append(tuple(range(len(verts) - n, len(verts))))
    ob = mesh(name, verts, faces, mat, bevel, smooth)
    ob.location = pos(x, y, 0)
    ob.rotation_euler.z = -radians(angle)
    if smooth and len(faces) > (len(profile) - 1) * n:
        ob.data.polygons[-1].use_smooth = False
        ob.data.polygons[-2].use_smooth = False
    return ob


def disc(x, y, z, r, d, mat, b=1, n=48):
    b = min(b, 0.44 * d)
    return turn(
        mat,
        x,
        y,
        [
            (r - b, z),
            (r, z + b),
            (r, z + d - b),
            (r - 0.3 * b, z + d - 0.2 * b),
            (r - b, z + d),
            (r - 1.5 * b, z + d),
        ],
        mat,
        n,
    )


def ring(x, y, z, ro, ri, h, mat, b=1, n=64):
    b = min(b, 0.44 * h, (ro - ri) * 0.4)
    return turn(
        mat,
        x,
        y,
        [
            (ro - b, z),
            (ro, z + b),
            (ro, z + h - b),
            (ro - 0.25 * b, z + h - 0.25 * b),
            (ro - b, z + h),
            (ri + b, z + h),
            (ri, z + h - b),
            (ri, z + b),
            (ri + b, z),
            (ro - b, z),
        ],
        mat,
        n,
    )


def bar(x, y, X, Y, z, w, d, mat, b=1):
    return block(
        "Bar",
        (x + X) / 2,
        (y + Y) / 2,
        z,
        hypot(X - x, Y - y),
        w,
        d,
        mat,
        b,
        atan2(Y - y, X - x) * 180 / pi,
    )


def screw(x, y, z=0, r=13, mat="steel", hexhead=False):
    ring(x, y, z - 0.1, 1.30 * r, 0.83 * r, r * 0.22, "blacksteel", 1.3, 36)
    ring(x, y, z + 1, 1.11 * r, 0.69 * r, r * 0.24, "nickel", 1.1, 36)
    a = rng.randrange(175)
    z += 0.25 * r
    if hexhead:
        turn(
            "Cast hex bolt",
            x,
            y,
            [(r, z), (r, z + r * 0.52)],
            mat,
            6,
            angle=a,
            smooth=False,
            bevel=1.9,
        )
    else:
        disc(x, y, z, r, r * 0.46, mat, r * 0.20, 32)
    # Two machined half crowns leave an actual driver slot.
    gap = r * 0.095
    for side in (-1, 1):
        pts = (
            [(side * gap, -0.84 * r)]
            + [
                (side * r * 0.86 * cos(i * pi / 22), r * 0.86 * sin(i * pi / 22))
                for i in range(-10, 11)
            ]
            + [(side * gap, 0.84 * r)]
        )
        if side < 0:
            pts.reverse()
        m = len(pts)
        ob = mesh(
            "Split screw crown",
            [(i * u, j * u, k * u) for k in (0.37 * r, 0.69 * r) for i, j in pts],
            [tuple(reversed(range(m))), tuple(range(m, 2 * m))]
            + [(i, (i + 1) % m, (i + 1) % m + m, i + m) for i in range(m)],
            mat,
            r * 0.064,
        )
        ob.location = pos(x, y, z)
        ob.rotation_euler.z = -radians(a)
    block("Slot floor", x, y, z + r * 0.51, 1.62 * r, r * 0.18, r * 0.05, "bore", 0, a)


def cabinet():
    block("Cast housing", W / 2, H / 2, -155, W - 26, H - 26, 208, "cast", 50)
    block("Shoulder", W / 2, H / 2, -86, W - 36, H - 36, 89, "cast", 33)
    # Ventilation ribs on the front return, visible under the controls in perspective.
    block("Bronze return", W / 2, H - 17, -83, W - 162, 24, 17, "copper", 6)
    block("Toe rail", W / 2, H - 19, -219, W - 180, 21, 32, "blacksteel", 7)
    for bank in range(6):
        for j in range(12):
            x = 207 + bank * 588 + j * 44
            block("Vent shadow", x, H - 12, -150, 25, 8, 91, "bore", 3.8)
            block("Cast louvre", x + 5, H - 7, -150, 14, 14, 93, "cast", 6)
    for x in (111, 737, 1325, 1913, 2501, 3089, 3729):
        ob = disc(x, H - 11, -12, 16, 24, "nickel", 3, 6)
        ob.location.z = -151 * u
        ob.rotation_euler.x = pi / 2
    block("Blackened reveal", W / 2, H / 2, -62, W - 111, H - 111, 58, "blacksteel", 17)
    block("Rubber bed", W / 2, H / 2, -54, W - 134, H - 134, 60, "bore", 12)
    # Seal strips sit proud of the mechanical backing, below the deck.
    for x in (48, W - 48):
        block("Jamb", x, H / 2, -20, 43, H - 65, 94, "cast", 11)
    for y in (48, H - 48):
        block("Transom", W / 2, y, -20, W - 65, 43, 94, "cast", 11)
    for x in (47, W - 47):
        for y in (49, 635, 1225, 1897, H - 49):
            screw(x, y, 26, 19, "nickel", True)
    for y in (47, H - 47):
        for x in (910, 1920, 2680):
            screw(x, y, 26, 17, "nickel", True)
    for x, y, X, Y, color in spec["panels"]:
        if y == 246 or color == "field":
            continue
        block(
            "Folded enamel " + color,
            (x + X) / 2,
            (y + Y) / 2,
            -18,
            X - x,
            Y - y,
            36,
            "print",
            9,
        )
    for name, mat, pts, faces in json.loads((work / "milled.json").read_text()):
        mesh(
            name,
            [pos(*p) for p in pts],
            faces,
            mat,
            0.95 if name.startswith("Vitreous") else 0.7,
        )
    # Insulating fishplates and black directional inlays at each block.
    for x, y in [
        (380, 421),
        (380, 556),
        (939, 457),
        (1150, 457),
        (1344, 457),
        (1604, 457),
        (1856, 457),
        (2134, 457),
        (2354, 457),
        (2620, 457),
        (2948, 457),
        (3174, 457),
        (3496, 382),
        (3496, 532),
    ]:
        for k in (-1, 1):
            block("Block joint", x + k * 4, y, 8, 3, 32, 4, "blacksteel", 1)
            disc(x, y + 13 * k, 9, 2.4, 2, "gold", 0.8, 20)
    for x, y in [
        (914, 457),
        (1293, 457),
        (1788, 457),
        (2290, 457),
        (2846, 457),
        (3210, 457),
        (3368, 382),
        (3368, 532),
    ]:
        for k in (-1, 1):
            bar(x - 9, y + k * 7, x + 5, y, 9.5, 5, 3, "blacksteel", 0.6)
    for x, y, w, h, t, style in spec["plates"]:
        light = style in ("title", "red", "gold")
        block("Gasket " + t, x, y, 2, w + 15, h + 15, 11, "bore", 5)
        block(
            "Rolled edge " + t,
            x,
            y,
            7,
            w + 9,
            h + 9,
            13,
            "brass" if light else "nickel",
            5.2,
        )
        block(
            t, x, y, 12, w - 3, h - 3, 10, "engraved" if style == "gold" else "print", 4
        )
        for k in [-1, 1]:
            screw(
                x + k * (w / 2 - (22 if light else 16)),
                y,
                17,
                8 if light else 6.1,
                "brass" if light else "steel",
            )
    for x, y, X, Y, col in spec["panels"]:
        if y < 240:
            continue
        for a in (x + 25, X - 25):
            for b in (y + 25, Y - 25):
                if y == 644 and x == 897 and b < 800:
                    continue
                if (
                    b == Y - 25
                    and y in (644, 1238)
                    and (x == 1500 or x == 1143 or x == 1686)
                ):
                    b -= 42
                screw(a, b, 0, 10.5, "nickel")


def dial(c):
    x, y = c["pos"]
    r = c["width"] / 2
    a = c["angle"]
    color = c["style"]
    selector = color == "paddle"

    def sect(name, profile, m, n=96, lobes=0):
        return turn(
            name, x, y, [tuple(k * r for k in row) for row in profile], m, n, lobes, a
        )

    def radial(offset, z, w, h, d, m, b):
        return block(
            "Pointer",
            x + offset * r * sin(radians(a)),
            y - offset * r * cos(radians(a)),
            z * r,
            w * r,
            h * r,
            d * r,
            m,
            b * r,
            a,
        )

    ring(x, y, 0, r, 0.61 * r, 9, "blacksteel", 2.6)
    ring(x, y, 5, r * 0.99, r * 0.84, 7, "gold" if selector else "nickel", 1.5)
    sect(
        "Spun graduated skirt",
        [
            (0.78, 0.10),
            (0.93, 0.17),
            (0.94, 0.20),
            (0.94, 0.25),
            (0.91, 0.28),
            (0.80, 0.35),
            (0.69, 0.37),
            (0.16, 0.37),
        ],
        "brass" if selector else "blacksteel",
    )
    ring(x, y, 0.24 * r, 0.93 * r, 0.90 * r, 0.035 * r, "brass", 0.8)
    n = 16 if r < 75 else 20
    sect(
        "Fluted phenolic grip",
        [
            (0.52, 0.31),
            (0.71, 0.33),
            (0.76, 0.38, 0.035),
            (0.78, 0.44, 0.038),
            (0.78, 0.55, 0.043),
            (0.759, 1.03, 0.045),
            (0.75, 1.10, 0.043),
            (0.71, 1.18, 0.034),
            (0.68, 1.22, 0.015),
            (0.605, 1.255),
            (0.565, 1.27),
            (0.43, 1.27),
        ],
        "black" if selector else color,
        n * 10,
        n,
    )
    if not selector:
        sect(
            "Knurled grip skirt",
            [
                (0.91, 0.17),
                (0.955, 0.19, 0.016),
                (0.955, 0.25, 0.016),
                (0.91, 0.305, 0.010),
                (0.86, 0.32),
            ],
            "nickel",
            240,
            60,
        )
    ring(
        x,
        y,
        1.242 * r,
        0.603 * r,
        0.526 * r,
        0.043 * r,
        "blacksteel" if not selector else "brass",
        0.8,
    )
    disc(x, y, 1.235 * r, 0.54 * r, 0.053 * r, "ebony" if selector else color, 1.5)
    if selector:
        radial(0.05, 1.31, 0.44, 1.52, 0.24, "ebony", 0.09)
        radial(0.055, 1.46, 0.392, 1.44, 0.24, "bone", 0.096)
        radial(0.44, 1.58, 0.071, 0.49, 0.017, "red", 0.008)
        screw(x, y, 1.58 * r, 0.115 * r, "brass")
    else:
        # A pair of moulded lips stands above the recessed ivory inlay.
        radial(0.42, 1.286, 0.199, 0.876, 0.048, "ebony", 0.019)
        for s in (-1, 1):
            lip = radial(0.42, 1.317, 0.039, 0.866, 0.042, color, 0.015)
            lip.location += (
                Vector((cos(radians(a)), -sin(radians(a)), 0)) * s * 0.079 * r * u
            )
        radial(0.42, 1.307, 0.108, 0.804, 0.032, "bone", 0.012)
        radial(0.87, 0.315, 0.094, 0.135, 0.09, "bone", 0.014)
        ring(x, y, 1.285 * r, 0.19 * r, 0.13 * r, 0.025 * r, "blacksteel", 0.7)
        disc(x, y, 1.28 * r, 0.132 * r, 0.045 * r, "brass", 1.15, 36)
        ring(x, y, 1.316 * r, 0.105 * r, 0.077 * r, 0.016 * r, "gold", 0.4, 40)


def lamp(x, y, r, col, active):
    def sect(name, profile, mat, n=80, lobes=0):
        return turn(
            name, x, y, [tuple(k * r for k in row) for row in profile], mat, n, lobes
        )

    ring(x, y, -8, r, 0.63 * r, 18, "blacksteel", 3)
    ring(x, y, 4, r * 0.955, r * 0.75, 11, "brass", 2.4)
    ring(x, y, 10, r * 0.841, r * 0.63, 11, "blacksteel", 2.4)
    ring(x, y, 15, r * 0.741, r * 0.66, 7, "gold", 1.25)
    if r > 34:
        for a in [-0.82, 0.82, 2.321, -2.321]:
            block(
                "Lens spanner notch",
                x + r * 0.89 * cos(a),
                y + r * 0.89 * sin(a),
                15,
                6.6,
                3.7,
                3,
                "blacksteel",
                0.7,
                a * 180 / pi,
            )
    disc(x, y, 5, r * 0.664, 8, col + (" filament" if active else " off"))
    for i in range(5):
        R = (0.652 - 0.10 * i) * r
        h = 19 + r * (0.045 + 0.065 * i)
        step = 0.104 * r
        turn(
            "Fresnel step",
            x,
            y,
            [
                (R - step, 12),
                (R, 12),
                (R, h - r * 0.08),
                (R - 0.38 * step, h),
                (R - 0.63 * step, h + 0.4),
                (R - step, h - r * 0.113),
                (R - step, 12),
            ],
            col + (" lens" if i % 2 == 0 else " prism") if active else col + " off",
            96,
        )
    disc(x, y, 11, 0.158 * r, 10 + 0.33 * r, col + (" core" if active else " off"), 3)
    sect(
        "Glass bullseye",
        [
            (0.19, 15 / r),
            (0.20, 19 / r + 0.28),
            (0.18, 19 / r + 0.38),
            (0.13, 19 / r + 0.425),
            (0.06, 19 / r + 0.44),
            (0.003, 19 / r + 0.443),
        ],
        col + (" core" if active else " off"),
    )
    sect(
        "Optical cover",
        [
            (0.085, 18 / r + 0.53),
            (0.175, 18 / r + 0.51),
            (0.385, 18 / r + 0.438),
            (0.54, 18 / r + 0.33),
            (0.61, 18 / r + 0.246),
            (0.64, 18 / r + 0.164),
            (0.642, 18 / r + 0.08),
            (0.666, 18 / r + 0.08),
            (0.656, 18 / r + 0.18),
            (0.61, 18 / r + 0.266),
            (0.54, 18 / r + 0.35),
            (0.385, 18 / r + 0.457),
            (0.175, 18 / r + 0.529),
            (0.085, 18 / r + 0.546),
        ],
        "optical",
    )
    if active and r >= 35:
        data = bpy.data.lights.new("Signal spill", "POINT")
        data.energy = 0.00011 * (r / 45) ** 2
        data.shadow_soft_size = r * u * 0.52
        data.color = {
            "green": (0.02, 1, 0.26),
            "amber": (1, 0.33, 0.01),
            "red": (1, 0.015, 0.003),
        }[col]
        ob = bpy.data.objects.new("Signal spill", data)
        ob.location = pos(x, y, r * 0.62 + 21)
        scene.collection.objects.link(ob)


def jack(c):
    x, y = c["pos"]
    cl = c["color"]
    if c["bank"] == "field":
        bar(x - 84, y - 32, x - 63, y - 32, 3, 9, 6, cl)
        bar(x - 66, y - 33, x - 31, y + 2, 3, 9, 6, cl)
        if c["direction"] == "IN":
            ring(x - 85, y - 32, 0, 9, 4, 7, cl)
        else:
            for k in (-1, 1):
                bar(x - 72, y - 32 + 10 * k, x - 85, y - 32, 5, 6, 6, cl)
    ring(x, y, 0, 54, 22, 10, "blacksteel", 3)
    ring(x, y, 8, 52.3, 48.5, 5, "nickel", 1)
    ring(x, y, 5, 51, 22, 11, cl, 3)
    ring(x, y, 15, 44, 18, 5, "nickel", 1)
    a = rng.randrange(-22, 22)
    turn(
        "Hex locknut",
        x,
        y,
        [(42, 19), (42, 29), (37, 35), (28, 35), (26, 30), (26, 19), (42, 19)],
        "steel",
        6,
        angle=a,
        smooth=False,
        bevel=1.3,
    )
    ring(x, y, 21, 26.5, 14, 14, "blacksteel", 2)
    for z in (32, 35, 38):
        ring(x, y, z, 23.5, 16, 3, "nickel", 1)
    ring(x, y, 40, 22.6, 13.4, 7, "chrome", 2.8)
    ring(x, y, -18, 14.1, 11.2, 61, "bore", 1)
    ring(x, y, 30, 13.8, 11.5, 10, "nickel", 0.6)
    disc(x, y, -22, 13, 4, "bore")


def handle(c):
    x, y = c["pos"]
    sg = 1 if c.get("state") else -1
    col = c["color"]
    if layer == "plate":
        block("Lever gasket", x, y, 5, 116, 148, 17, "bore", 8)
        for k in (-1, 1):
            block("Cast switch frame", x + k * 36, y, 16, 36, 140, 23, "nickel", 5)
            block("Slotted escutcheon", x + k * 32, y, 24, 28, 128, 16, "blacksteel", 4)
            block("Head rail", x, y + k * 62, 16, 53, 16, 23, "nickel", 4)
            block("Gate bridge", x, y + k * 57, 24, 42, 14, 16, "blacksteel", 3)
        block("Dark slot floor", x, y, 15, 37, 112, 4, "bore", 1)
        for k in (-1, 1):
            block("Gate cheek", x + k * 29, y, 38, 14, 115, 23, "brass", 5)
            for j in (-1, 1):
                screw(x + k * 43, y + j * 56, 27, 6.5, "steel")
        for k in (-1, 1):
            block("Stop", x, y + k * 53, 38, 45, 9, 16, "steel", 3)

        return

    # Main lever rises out of a narrow open clevis. The trunnion and roller run across it.
    def transverse(y, z, r, d, mat, b=3):
        ob = disc(x, y, -d / 2, r, d, mat, b)
        ob.location.z = z * u
        ob.rotation_euler.y = pi / 2
        return ob

    transverse(y, 45, 20, 53, "steel")
    ob = block("Inclined tongue", x, y + sg * 17, 79, 24, 23, 85, "chrome", 4)
    ob.rotation_euler.x = sg * radians(25)
    transverse(y + sg * 35, 116, 16, 96, "brass")
    transverse(y + sg * 35, 116, 24, 84, col, 6)
    for k in [-1, 1]:
        for j in (23, 29, 35):
            ob = transverse(y + sg * 35, 116, 25, 4, col, 1.5)
            ob.location.x += k * j * u


def button(c):
    x, y = c["pos"]
    w, h = c["width"], c["height"]
    read = c["style"] == "display"
    block("Socket", x, y, 6, w + 11, h + 14, 22, "blacksteel", 7)
    block("Return rim", x, y, 14, w + 5, h + 8, 14, "brass" if read else "nickel", 5)
    block("Return travel", x, y, 18, w - 3, h, 12, "bore", 5)
    block(
        "Keycap",
        x,
        y,
        20 if read else 31,
        w - 8,
        h - 6,
        12 if read else 40,
        "print",
        5 if read else 9,
    )
    if c["id"] in ("prev", "next"):
        for k in [-1, 1]:
            s = 1 if c["id"] == "next" else -1
            bar(x - 9 * s, y + k * 18, x + 9 * s, y, 53, 6, 6, "bone")


def scope(c):
    x, y = c["pos"]
    w, h = c["width"], c["height"]
    block("Instrument flange", x, y, 7, w + 32, h + 32, 29, "blacksteel", 12)
    block("Instrument trim", x, y, 20, w + 17, h + 17, 20, "brass", 9)
    block("Inner surround", x, y, 27, w + 4, h + 4, 15, "black", 7)
    block("Stereo graticule", x, y, 34, w - 10, h - 10, 7, "print", 3)
    for j in range(-8, 9):
        X = x + j * 24
        ring(X, y, 37, 10, 6, 5, "blacksteel")
        disc(
            X, y, 39, 7, 6, "ebony", 2, 24
        )


def assemble():
    cabinet()
    for signal in spec["signals"]:
        lamp(*signal, False)
    for c in spec["controls"]:
        k = c["kind"]
        if k == "dial":
            shadow(scene, dial, dict(c, angle=0))
        elif k == "pilot":
            lamp(*c["pos"], c["width"] / 2, c["color"], False)
        else:
            {
                "jack": jack,
                "lever": handle,
                "button": button,
                "scope": scope,
            }[k](c)


def light(name, loc, power, size, tint):
    data = bpy.data.lights.new(name, "AREA")
    data.energy = power
    data.shape = "RECTANGLE"
    data.size, data.size_y = size
    data.color = tint
    obj = bpy.data.objects.new(name, data)
    scene.collection.objects.link(obj)
    obj.location = loc
    obj.rotation_euler = (-Vector(loc)).to_track_quat("-Z", "Y").to_euler()


def studio():
    block("Studio sweep", W / 2, H / 2, -307, 30000, 30000, 90, "floor", 4)
    light("Key", (-0.61, 0.48, 0.57), 14.7, (0.36, 0.22), (1, 0.88, 0.72))
    light("Fill", (0.52, -0.24, 0.55), 3.3, (0.56, 0.19), (0.74, 0.88, 1))
    light("Rim", (0.26, 0.51, 0.17), 3.5, (0.51, 0.055), (1, 0.96, 0.82))
    light(
        "Front edge strip", (-0.06, -0.55, 0.015), 1.26, (0.59, 0.032), (0.76, 0.87, 1)
    )
    data = bpy.data.cameras.new("Copy stand")
    cam = bpy.data.objects.new("Camera", data)
    scene.collection.objects.link(cam)
    scene.camera = cam
    data.clip_start = 0.005
    data.clip_end = 10
    data.sensor_fit = "HORIZONTAL"
    data.sensor_width = 36
    return cam


camera = studio()
if layer == "plate":
    assemble()
    expose(scene, work, W, H, u)
    # Latched buttons sit 14 pixels lower. Preserve the original ink mask
    # and tint only the dark resin, leaving the engraved lettering ivory.
    pressed = M["print"].copy()
    nt = pressed.node_tree
    slot = nt.nodes["Principled BSDF"].inputs["Base Color"]
    source = slot.links[0].from_socket
    tint = nt.nodes.new("ShaderNodeValToRGB")
    tint.color_ramp.elements[0].color = srgb("b13313")
    tint.color_ramp.elements[1].color = srgb("fff2ce")
    nt.links.new(source, tint.inputs[0])
    nt.links.new(tint.outputs[0], slot)
    for ob in scene.objects:
        if ob.name.startswith("Keycap"):
            ob.data.materials[0] = pressed
            ob.location.z -= 14 * u
    expose(scene, work, W, H, u, rail=155)
else:
    def lit(c):
        lamp(c["x"], c["y"], c["r"], c["color"], True)

    atlas(scene, work, u, pos, dial, handle, None, lit, deco=False)
