"""IF-20 | Waterfall. Parametric foundry, cabinet and copy stand for Blender 5.1."""

import json
import random
import sys
from math import cos, pi, radians, sin
from pathlib import Path

import bpy
from mathutils import Vector

root = Path(__file__).resolve().parent
sys.path[:0] = [str(root), str(root.parent)]
from drawing import drawing as sp
from layers import atlas, expose, shadow, arguments

folder, layer, samples = arguments()
W, H = sp["face"]["w"], sp["face"]["h"]
U = sp["scale_m_per_unit"]
rnd = random.Random(1938)
bpy.ops.wm.read_factory_settings(use_empty=True)
S = bpy.context.scene
S.render.engine = "CYCLES"
pref = bpy.context.preferences.addons["cycles"].preferences
pref.compute_device_type = "METAL"
pref.get_devices()
for dev in pref.devices:
    dev.use = dev.type == "METAL"
gpu = [dev.name for dev in pref.devices if dev.use]
assert gpu and all("M4 Pro" in n for n in gpu), gpu
print("Metal devices", gpu, flush=True)
S.cycles.device = "GPU"
S.cycles.samples = int(samples)
S.cycles.use_adaptive_sampling = False
S.cycles.use_denoising = True
S.cycles.denoiser = "OPENIMAGEDENOISE"
S.cycles.max_bounces = 5
S.cycles.diffuse_bounces = 2
S.cycles.glossy_bounces = 3
S.cycles.transmission_bounces = 5
S.cycles.transparent_max_bounces = 6
S.cycles.sample_clamp_indirect = 5
S.cycles.filter_width = 1.12
S.cycles.seed = 38
S.cycles.use_auto_tile = False
S.render.resolution_x = W
S.render.resolution_y = H
S.render.resolution_percentage = 100
S.render.image_settings.file_format = "PNG"
S.render.image_settings.color_mode = "RGB"
S.render.image_settings.compression = 22
S.render.use_persistent_data = True
S.view_settings.view_transform = "AgX"
S.view_settings.look = "AgX - Medium High Contrast"
S.view_settings.exposure = -0.30
S.world = bpy.data.worlds.new("Portrait studio")
S.world.node_tree.nodes["Background"].inputs[0].default_value = (0.34, 0.31, 0.28, 1)
S.world.node_tree.nodes["Background"].inputs[1].default_value = 0.37


def rgb(code):
    return tuple(((int(code[i : i + 2], 16) / 255 + 0.055) / 1.055) ** 2.4 for i in (0, 2, 4)) + (1,)


def material(
    name,
    color,
    metal=0,
    rough=0.36,
    *,
    coat=0,
    ink="",
    glow=0,
    grain=0,
    wood=False,
    stripe=0,
    light="",
    brushed=0,
):
    m = bpy.data.materials.new(name)
    nt = m.node_tree
    node = nt.nodes.new

    def link(a, b):
        nt.links.new(a, b)

    bs = nt.nodes["Principled BSDF"].inputs
    bs["Base Color"].default_value = rgb(color)
    bs["Metallic"].default_value = metal
    bs["Roughness"].default_value = rough
    bs["Coat Weight"].default_value = coat
    bs["Coat Roughness"].default_value = 0.175
    geo = node("ShaderNodeNewGeometry").outputs["Position"]

    def vector(v, scale, offset=(0, 0, 0)):
        a = node("ShaderNodeVectorMath")
        a.operation = "MULTIPLY_ADD"
        link(v, a.inputs[0])
        a.inputs[1].default_value = scale
        a.inputs[2].default_value = offset
        return a.outputs[0]

    def texture(f):
        n = node("ShaderNodeTexImage")
        n.image = bpy.data.images.load(str(folder / (f + ".png")), check_existing=True)
        n.image.colorspace_settings.name = "Non-Color"
        n.extension = "EXTEND"
        link(vector(geo, (1 / (U * W), 1 / (U * H), 0), (0.5, 0.5, 0)), n.inputs[0])
        return n.outputs[0]

    def ramp(v, colors):
        a = node("ShaderNodeValToRGB")
        link(v, a.inputs[0])
        for i, (pos, col) in enumerate(colors):
            el = a.color_ramp.elements[i] if i < 2 else a.color_ramp.elements.new(pos)
            el.position = pos
            el.color = rgb(col)
        return a.outputs[0]

    def scatter(scale):
        a = node("ShaderNodeTexNoise")
        link(vector(geo, scale), a.inputs[0])
        a.inputs["Scale"].default_value = 1
        a.inputs["Detail"].default_value = 3
        a.inputs["Roughness"].default_value = 0.6
        return a.outputs[0]

    normal = None

    def bump(v, height):
        nonlocal normal
        a = node("ShaderNodeBump")
        a.inputs["Distance"].default_value = U * height
        link(v, a.inputs["Height"])
        if normal:
            link(normal, a.inputs["Normal"])
        normal = a.outputs[0]
        link(normal, bs["Normal"])

    if grain:
        n = scatter((550, 8500, 2300) if brushed else (3390, 3390, 3390))
        bump(n, grain)
        a = node("ShaderNodeMath")
        a.operation = "MULTIPLY_ADD"
        link(n, a.inputs[0])
        a.inputs[1].default_value = 0.26
        a.inputs[2].default_value = rough - 0.13
        link(a.outputs[0], bs["Roughness"])
    if name.startswith("Catalin"):
        # Striations live in object coordinates so the grain follows the spindle.
        grain = node("ShaderNodeTexNoise")
        link(node("ShaderNodeTexCoord").outputs["Object"], grain.inputs[0])
        grain.inputs["Scale"].default_value = 160
        grain.inputs["Distortion"].default_value = 3.4
        grain.inputs["Detail"].default_value = 5
        link(ramp(grain.outputs[0], [(0.32, "4c1604"), (0.72, "aa5515"), (0.53, "742908")]),
             bs["Base Color"])
        bs["Transmission Weight"].default_value = 0.13
    if wood:
        v = texture("walnut_albedo")
        link(
            ramp(v, [(0, "270e09"), (1, "be814a"), (0.30, "401c10"), (0.56, "602c17"), (0.78, "8b4623")]),
            bs["Base Color"],
        )
        link(texture("walnut_roughness"), bs["Roughness"])
        bump(texture("walnut_bump"), 0.85)
    if stripe:
        v = scatter((14, 978, 89) if stripe == 1 else (995, 22, 41))
        link(
            ramp(v, [(0.18, "100806"), (0.78, "8d4d27"), (0.49, "441a08"), (0.57, "52250f")]),
            bs["Base Color"],
        )
        bump(v, 0.29)
    if ink:
        v = texture("etch_albedo")
        mix = node("ShaderNodeMixRGB")
        mix.inputs[1].default_value = rgb(color)
        mix.inputs[2].default_value = rgb(ink)
        link(v, mix.inputs[0])
        link(mix.outputs[0], bs["Base Color"])
        mix = node("ShaderNodeMixRGB")
        mix.inputs[1].default_value = (rough, rough, rough, 1)
        mix.inputs[2].default_value = (0.29, 0.29, 0.29, 1)
        link(texture("etch_roughness"), mix.inputs[0])
        link(mix.outputs[0], bs["Roughness"])
        bump(texture("etch_bump"), 2.7)
        if glow:
            a = node("ShaderNodeMath")
            a.operation = "MULTIPLY"
            link(v, a.inputs[0])
            a.inputs[1].default_value = glow
            link(a.outputs[0], bs["Emission Strength"])
            bs["Emission Color"].default_value = rgb(light or ink)
    elif glow:
        bs["Emission Strength"].default_value = glow
        bs["Emission Color"].default_value = rgb(light or color)
    if name == "Amber | scale well":
        delta = vector(geo, (1 / (U * 505), 1 / (U * 505), 0), (0, -960 / 505, 0))
        dist = node("ShaderNodeVectorMath")
        dist.operation = "LENGTH"
        link(delta, dist.inputs[0])
        glowband = ramp(
            dist.outputs[1],
            [
                (0, "7c2a00"),
                (1, "ff9609"),
                (0.45, "501900"),
                (0.70, "a63a00"),
                (0.83, "6b1c00"),
                (0.94, "a74600"),
            ],
        )
        add = node("ShaderNodeMixRGB")
        add.blend_type = "ADD"
        add.inputs[0].default_value = 1
        mult = node("ShaderNodeVectorMath")
        mult.operation = "SCALE"
        link(glowband, mult.inputs[0])
        mult.inputs[3].default_value = 0.55
        link(mult.outputs[0], add.inputs[1])
        lit = node("ShaderNodeVectorMath")
        lit.operation = "SCALE"
        lit.inputs[0].default_value = (3, 1.65, 0.46)
        link(v, lit.inputs[3])
        link(lit.outputs[0], add.inputs[2])
        link(add.outputs[0], bs["Emission Color"])
        for edge in list(bs["Emission Strength"].links):
            nt.links.remove(edge)
        bs["Emission Strength"].default_value = 1
    if glow:
        m.cycles.emission_sampling = "NONE"
    return m


wal = material("Bookmatched walnut | nitro lacquer", "824322", rough=0.34, wood=True, coat=0.31)
zebra = material("Zebrano | quartersawn", "733416", rough=0.29, stripe=1, coat=0.4)
rib = material("Zebrano | rift", "732e13", rough=0.29, stripe=2, coat=0.4)
ebony = material("Macassar edging", "21100b", rough=0.26, grain=0.17, coat=0.34)
dark = material("Blackened inside", "070504", rough=0.63)
brass = material("Drawn brass", "dca059", 0.84, 0.26, grain=0.23, brushed=1)
gold = material("Burnished lip", "f1bd6e", 0.88, 0.19, grain=0.10)
nickel = material("White nickel", "dfd8c8", 0.91, 0.21, grain=0.11)
chrome = material("Bright chromium", "f2eeeb", 0.96, 0.14)
old = material("Antiqued brass", "8d5527", 0.76, 0.32, grain=0.37)
gun = material("Oil rubbed bronze", "392317", 0.74, 0.32, grain=0.38)
cloth = material("Woven copper warp", "955528", 0.4, 0.46, grain=0.8)
silk = material("Silk weft", "c7995e", 0.15, 0.46, grain=0.9)
green = material(
    "Bottle green vitreous enamel", "142927", 0.20, 0.38, coat=0.12, ink="ffe4ae", glow=0.25, grain=0.50
)
bronze = material(
    "Patinated patch plate", "51321c", 0.53, 0.41, ink="ffe4ac", glow=0.34, grain=0.48, brushed=1
)
inkblack = material("Japanned brass", "1e1510", 0.28, 0.34, ink="fff1cc", glow=0.18, grain=0.26)
crest = material("Cut brass | black wax", "d59748", 0.6, 0.34, ink="140701", grain=0.35, brushed=1)
amber = material(
    "Tungsten glass reverse paint", "3f1807", 0.29, 0.34, ink="ffc873", light="ff961c", glow=3.2, grain=0.24
)
dial = material(
    "Amber | scale well", "492008", 0.32, 0.38, ink="ffe196", light="ffab3c", glow=3.1, grain=0.4
)
lamp = material("Lamp filament", "ffc359", 0.18, 0.25, glow=3.6, light="ff920e")
candle = material("Tungsten graduations", "ffdf99", 0.3, 0.28, glow=2.6, light="ffb43e")
rose = material("Red graduations", "fb4d11", 0.22, 0.31, glow=2.0, light="ff4607")
plastic = {
    "red": material("Oxblood Bakelite", "510803", rough=0.245, grain=0.1, coat=0.36),
    "black": material("Coffee Bakelite", "1b0c08", rough=0.23, grain=0.08, coat=0.29),
    "amber": material("Catalin | caramel", "682908", rough=0.239, grain=0.12, coat=0.48),
}
ivory = material("Ivory phenolic", "ffe4ac", rough=0.24, coat=0.3)
ivorykey = material("Piano keys | resin", "e6c58a", rough=0.26, ink="170c06", coat=0.25)
redkey = material("Piano keys | pressed", "831308", rough=0.23, ink="ffe4b3", glow=0.35, coat=0.33)
rubber = material("Hard rubber", "100b08", rough=0.59, grain=0.48)
floor = material("Studio grey sweep", "11141b", rough=0.81, grain=0.26)


def crystal():
    m = bpy.data.materials.new("Pressed crown glass")
    nt = m.node_tree
    p = nt.nodes["Principled BSDF"]
    p.inputs["Roughness"].default_value = 0.019
    p.inputs["Transmission Weight"].default_value = 1
    p.inputs["IOR"].default_value = 1.47
    p.inputs["Base Color"].default_value = (1, 0.98, 0.92, 1)
    return m


glass = crystal()


def pos(x, y, z):
    return ((x - W / 2) * U, (H / 2 - y) * U, z * U)


def radial(x, y, d, a):
    return (x + sin(radians(a)) * d, y - cos(radians(a)) * d)


def mesh(name, verts, faces, mat, b=0, smooth=False):
    me = bpy.data.meshes.new(name)
    me.from_pydata([pos(*v) for v in verts], [], faces)
    me.materials.append(mat)
    if smooth:
        me.polygons.foreach_set("use_smooth", [True] * len(faces))
    me.update()
    o = bpy.data.objects.new(name, me)
    S.collection.objects.link(o)
    if b:
        mod = o.modifiers.new("Rolled edge", "BEVEL")
        mod.width = b * U
        mod.segments = 10 if b > 16 else 5
        mod.harden_normals = True
        mod.angle_limit = 0.41
        mod = o.modifiers.new("Plane normals", "WEIGHTED_NORMAL")
        mod.keep_sharp = True
    return o


def slab(name, points, base, top, m, b=0):
    n = len(points)
    if sum(x * y1 - y * x1 for (x, y), (x1, y1) in zip(points, points[1:] + points[:1])) > 0:
        points = points[::-1]
    v = [(x, y, z) for z in (base, top) for x, y in points]
    f = [tuple(reversed(range(n))), tuple(range(n, n * 2))]
    f.extend((i, (i + 1) % n, (i + 1) % n + n, i + n) for i in range(n))
    return mesh(name, v, f, m, b)


def rr(x, y, w, h, r, steps=14):
    r = min(r, w * 0.499, h * 0.499)
    if r <= 0:
        return [(x + dx * w / 2, y + dy * h / 2) for dx, dy in [(-1, -1), (1, -1), (1, 1), (-1, 1)]]
    return [
        (
            x + i * (w / 2 - r) + r * cos((k + t / steps) * pi / 2),
            y + j * (h / 2 - r) + r * sin((k + t / steps) * pi / 2),
        )
        for k, (i, j) in enumerate(((1, 1), (-1, 1), (-1, -1), (1, -1)))
        for t in range(steps + 1)
    ]


def box(name, x, y, w, h, z, t, m, b=0, r=0, a=0):
    p = rr(x, y, w, h, r)
    if a:
        c, s = cos(radians(a)), sin(radians(a))
        p = [(x + (i - x) * c - (j - y) * s, y + (i - x) * s + (j - y) * c) for i, j in p]
    return slab(name, p, z, t, m, b)


def tube(name, pts, r, m, closed=False, res=2):
    data = bpy.data.curves.new(name, "CURVE")
    data.dimensions = "3D"
    data.bevel_depth = r * U
    data.bevel_resolution = res
    data.use_fill_caps = True
    pl = data.splines.new("POLY")
    pl.points.add(len(pts) - 1)
    pl.points.foreach_set("co", [i for v in pts for i in (*pos(*v), 1)])
    pl.use_cyclic_u = closed
    data.materials.append(m)
    ob = bpy.data.objects.new(name, data)
    S.collection.objects.link(ob)
    return ob


def bead(name, x, y, w, h, z, r, rad, m):
    tube(name, [(a, b, z) for a, b in rr(x, y, w, h, rad, 16)], r, m, True)


def turn(name, x, y, profile, m, n=80, fl=0, phase=0, smooth=True, b=0):
    # A closed lathe section, from the inner bottom clockwise around the lip.
    v = []
    f = []
    for k in range(n):
        a = 2 * pi * k / n
        q = (0.5 + 0.5 * cos(a * fl + phase)) ** 1.65
        for pt in profile:
            r = max(0.04, pt[0] + (q * pt[2] if len(pt) > 2 else 0))
            v.append((x + r * cos(a), y - r * sin(a), pt[1]))
    stride = len(profile)
    for i in range(n):
        for j in range(stride):
            a = i * stride
            c = ((i + 1) % n) * stride
            k = (j + 1) % stride
            f.append((a + j, c + j, c + k, a + k))
    return mesh(name, v, f, m, b, smooth)


def ring(name, x, y, ri, ro, lo, hi, m, b=1.5, n=80):
    b = min(b, (ro - ri) * 0.45, (hi - lo) * 0.45)
    return turn(
        name,
        x,
        y,
        [
            (ri, lo),
            (ro - b, lo),
            (ro, lo + b),
            (ro, hi - b),
            (ro - 0.26 * b, hi - 0.29 * b),
            (ro - b, hi),
            (ri + b, hi),
            (ri + 0.26 * b, hi - 0.29 * b),
            (ri, hi - b),
        ],
        m,
        n,
    )


def plate(name, x, y, r, lo, hi, m, b=2, n=80):
    return ring(name, x, y, 0.02, r, lo, hi, m, b, n)


def arc(name, x, y, r, a1, a2, z, t, m):
    n = max(30, int(abs(a2 - a1) * r * 0.0017))
    tube(name, [(*radial(x, y, r, a1 + (a2 - a1) * i / n), z) for i in range(n + 1)], t, m)


def radialbar(name, x, y, z, rr1, rr2, w, t, a, m, b):
    box(name, *radial(x, y, (rr1 + rr2) / 2, a), w, rr2 - rr1, z, z + t, m, b, 0, a)


def screw(x, y, z, r=13):
    ring("Countersink", x, y, r * 0.59, r * 1.24, z - 0.3, z + 3, gun, 1, 32)
    # Two machined cheeks form the slot. Its recessed floor remains
    # visible between the rolled edges at the oblique camera angle.
    plate("Slot floor", x, y, r, z, z + 2.4, gun, 0.65, 36)
    angle = rnd.uniform(-75, 70)
    for side in (-1, 1):
        profile = [radial(x, y, 0.956 * r, angle + side * (84 - i * 7)) for i in range(25)]
        if side < 0:
            profile = [(2 * x - i, 2 * y - j) for i, j in profile]
        slab("Slotted brass fastener", profile, z + 2, z + 6, brass, 1.25)


# Cabinet. A waterfall return on each cheek and three successive crown shoulders.
def casepath(inset):
    x = 80 + inset
    y = 228 + inset
    r = 407 - inset
    bottom = 3237 - inset
    side = [(x, bottom), (x, y + r)]
    for i in range(1, 51):
        t = pi / 2 * i / 50
        side.append((x + r - r * cos(t), y + r - r * sin(t)))
    side.append((1220, y))
    # Tangent reverse curve where the arch meets the shoulders.
    for i in range(1, 65):
        t = i / 64
        side.append((1220 + 700 * t, y - 187 * (1 - cos(pi * t)) * 0.5))
    return side + [(W - a, b) for a, b in reversed(side[:-1])]


def cabinet():
    for inset, z, t, m, b in [
        (14, -476, -424, ebony, 18),
        (0, -435, -98, rib, 36),
        (4, -109, -88, ebony, 7),
        (4, -92, -72, brass, 5),
        (0, -75, -16, wal, 21),
        (35, -19, -5, ebony, 6),
        (49, -9, 1, wal, 4),
    ]:
        slab("Waterfall carcase", casepath(inset), z, t, m, b)
    for i, z, r, m in [(39, -2, 6, gold), (54, 2, 4, brass), (80, 2, 3, ebony), (89, 3, 2, gold)]:
        tube("Crown stringing", [(x, y, z) for x, y in casepath(i)], r, m)
    for s in [-1, 1]:
        x = 1920 + s * 1761
        # Ribbed, rounded pilasters run into the waterfall at each shoulder.
        for k in [-1, 0, 1]:
            box("Fluted stile", x + 23 * k, 1930, 20, 2490, 0, 18, ebony if k else rib, 8, 9)
        for y in (697, 3144):
            for offset, h in [(-30, 11), (0, 32), (30, 11)]:
                box("Stile collar", x, y + offset, 79, h, 1, 24, gold if offset else brass, 4, 5)
        for i in range(3):
            # Trim wraps all the way around the case to its back.
            y = 772 + 31 * i
            box(
                "Waterfall side band",
                1920 + s * 1840,
                y,
                12,
                17,
                -430,
                -40,
                brass if i != 1 else nickel,
                5,
                3,
            )
        for y in [1025, 2815]:
            box("Reeded end block", 1920 + s * 1838, y, 26, 320, -390, -140, ebony, 10, 12)
            for j in range(8):
                box("End vent", 1920 + s * 1853, y - 130 + j * 37, 9, 14, -360, -165, brass, 4, 5)
    for i, (width, y, h, z, m, b) in enumerate(
        [
            (3658, 3201, 54, 28, ebony, 12),
            (3650, 3225, 18, 32, gold, 5),
            (3690, 3256, 60, 52, zebra, 15),
            (3725, 3288, 19, 58, brass, 5),
            (3756, 3311, 35, 72, ebony, 12),
            (3778, 3339, 37, 85, zebra, 12),
            (3758, 3364, 21, 73, ebony, 8),
        ]
    ):
        box("Plinth moulding", 1920, y, width, h, -483, z, m, b, min(h * 0.42, 26))
    for x in [430, 3410]:
        for y in [588, 3020]:
            plate("Isolation foot", x, y, 98, -517, -469, rubber, 12)
    box("Portrait sweep", 1920, 1700, 20000, 20000, -592, -517, floor)


def weave(x, y, w, h):
    for direction, mat in [(0, cloth), (1, silk)]:
        v = []
        f = []
        length, width = (w, h) if direction == 0 else (h, w)
        pitch = 8
        for row in range(int(width / pitch) + 1):
            for col in range(int(length / pitch) + 1):
                a = (col - int(length / pitch) * 0.5) * pitch
                d = (row - int(width / pitch) * 0.5) * pitch
                z = 10 + (-1 if (row + col + direction) % 2 else 1) * 1.72
                i = len(v)
                for k in range(6):
                    b = d + 2.88 * cos(k * pi / 3)
                    v.append(
                        (x + a, y + b, z + 2 * sin(k * pi / 3))
                        if not direction
                        else (x + b, y + a, z - 2 * sin(k * pi / 3))
                    )
                if col:
                    for k in range(6):
                        n = (k + 1) % 6
                        f.append((i + k - 6, i + k, i + n, i + n - 6))
        # Build each warp and weft as a single mesh.
        mesh("Basket weave", v, f, mat, smooth=True)


def grille(side):
    x = 1920 + side * 1156
    y = 593
    # The raised perimeter masks the ends of each run of wire.
    box("Speaker cavity", x, y, 973, 432, -2, 6, dark, 3, 55)
    weave(x, y, 955, 406)
    bead("Rebate", x, y, 971, 430, 15, 19, 42, ebony)
    bead("Grille fillet", x, y, 983, 442, 23, 6, 42, brass)
    # Stepped radio skyline. Each reed has its own polished metal face.
    for i in range(-8, 9):
        dx = 56 * i
        barx = x + dx
        drop = abs(i) * 23
        box("Carved walnut louver", barx, y, 27, 421, 4, 56, rib if i % 2 else wal, 10, 10)
        box("Pipe base", barx, y + 206 - (402 - drop) / 2, 14, 402 - drop, 47, 61, ebony, 5, 6)
        box("Polished reed", barx, y + 206 - (390 - drop) / 2, 7, 390 - drop, 58, 66, brass, 3, 3)
        if abs(i) % 2 == 0:
            box("Nickel collar", barx, y - 162 + drop, 25, 13, 53, 69, nickel, 3, 2)
    for k in range(3):
        track = [(x + dx, y + 112 - abs(dx) * 0.37 - k * 34, 69) for dx in (-450, 0, 450)]
        tube("Chevron fret", track, 8, ebony)
        tube("Chevron leading edge", [(a, b - 3, 77) for a, b, z in track], 4, brass)
    for j in (-1, 1):
        for k in range(3):
            y1 = y + j * (215 + k * 15)
            box("Speed line", x, y1, 982 - 52 * k, 10, 7, 32, gold if k == 0 else ebony, 4, 4)
    for k in range(3):
        y0 = 595 + k * 55
        inner = 1920 + side * 526
        outer = 1920 + side * (1055 - k * 100)
        slab(
            "Wing | nickel",
            [(inner, y0 - 28), (outer, y0 - 28), (outer - side * 44, y0 + 12), (inner, y0 + 12)],
            58,
            92,
            brass if k == 1 else nickel,
            7,
        )
        box(
            "Wing | flute",
            (inner + outer) / 2 - side * 20,
            y0 - 7,
            abs(outer - inner) - 71,
            8,
            87,
            95,
            gun,
            2,
            3,
        )


def deck(a, b, c, d, finish):
    x, y, w, h = (a + c) / 2, (b + d) / 2, c - a, d - b
    for ext, z, t, m, bev, rrad in [
        (8, 0, 13, ebony, 6, 56),
        (0, 9, 20, old, 5, 50),
        (-10, 14, 21, dark, 3, 43),
        (-14, 17, 24, {"teal": green, "bronze": bronze, "black": inkblack}[finish], 3, 40),
    ]:
        box("Instrument recess", x, y, w + ext * 2, h + ext * 2, z, t, m, bev, rrad)
    bead("Bezel", x, y, w - 9, h - 9, 25, 10, 45, zebra if finish == "bronze" else gun)
    bead("Inner reveal", x, y, w - 25, h - 25, 28, 4, 38, gold)
    bead("Bright edge", x, y, w - 3, h - 3, 28, 2.25, 50, brass)
    for i in [-1, 1]:
        for j in [-1, 1]:
            screw(x + i * (w / 2 - 39), y + j * (h / 2 - 39), 24, 12)


def emblem():
    for width, h, base, top, m, b in [
        (1198, 128, 2, 30, ebony, 9),
        (1180, 110, 28, 45, brass, 5),
        (1166, 96, 44, 50, gun, 2),
        (1156, 86, 49, 60, crest, 4),
    ]:
        a = width * 0.5
        c = h * 0.5
        slab(
            "Foundry tablet",
            [
                (1920 + i, 1407 + j)
                for i, j in [
                    (-a + 35, -c),
                    (a - 35, -c),
                    (a, -c + 30),
                    (a, c - 30),
                    (a - 35, c),
                    (-a + 35, c),
                    (-a, c - 30),
                    (-a, -c + 30),
                ]
            ],
            base,
            top,
            m,
            b,
        )
    for side in [-1, 1]:
        screw(1920 + side * 538, 1407, 60, 12)
        for i in [-1, 0, 1]:
            box("Maker separator", 1920 + side * (133 + 9 * i), 1407, 4, 58 - abs(i) * 19, 59, 64, gun, 1)
    box("Model cartouche", 1920, 1407, 244, 107, 58, 71, gold, 4, 14)
    box("Model cartouche | enamel", 1920, 1407, 233, 96, 68, 75, inkblack, 3, 11)


def knob(c):
    x, y, r, a = c["x"], c["y"], c["r"], c["angle"]
    m = plastic[c["finish"]]
    z = 24 if c["id"] not in ("hp_cut", "lp_cut") else 94
    q = r / 76

    def spun(name, points, m, n=80, fl=0):
        turn(name, x, y, [(p[0] * q, z + p[1] * q, *[s * q for s in p[2:]]) for p in points], m, n, fl)

    spun("Spindle nut", [(0, 0), (58, 0), (60, 3), (60, 10), (0, 10)], gun)
    spun("Skirt", [(0, 7), (69, 7), (75, 10), (76, 13), (76, 20), (74, 24), (63, 29), (0, 30)], m, 112)
    spun("Gilded skirt", [(66, 10), (75, 11), (77, 13), (77, 20), (74, 24), (70, 26), (65, 26)], gold, 112)
    spun(
        "Barrel | twenty flutes",
        [
            (0, 25),
            (57, 24, 5),
            (63, 29, 4),
            (64, 35, 4),
            (62, 68, 4),
            (60, 75, 4),
            (58, 79, 3),
            (53, 83, 1),
            (48, 85),
            (0, 86),
        ],
        m,
        240,
        20,
    )
    for j in range(20):
        a1 = j * 18
        # A knife edge on each flute picks up the strip lights.
        tube(
            "Finger rib",
            [
                (*radial(x, y, t * q, a1), z + h * q)
                for t, h in [(67, 31), (68, 35), (66, 68), (64, 75), (60, 80)]
            ],
            q * 2.3,
            m,
            res=2,
        )
    spun("Top chamfer", [(0, 81), (47, 81), (49, 84), (47, 87), (40, 88), (0, 88)], m)
    spun("Ivory hairline", [(41, 86), (45, 85), (45, 87), (44, 88), (41, 88)], brass)
    spun(
        "Medallion",
        [(0, 87), (32, 87), (34, 88), (34, 91), (32, 93), (0, 93)],
        brass if c["finish"] != "amber" else nickel,
    )
    for j in (23, 29, 32):
        ring(
            "Engine turning",
            x,
            y,
            (j - 0.7) * q,
            j * q,
            z + 92 * q,
            z + 93.55 * q,
            old if j == 29 else gold,
            0.17,
            64,
        )
    spun("Inset crown", [(0, 93), (21, 93), (20, 94), (17, 95), (0, 96)], m)
    for i in range(0, 360, 36):
        radialbar("Skirt knurl", x, y, z + 24 * q, 68 * q, 73 * q, 2.5 * q, 3 * q, i + a, brass, 0.6)
    radialbar("Sight | black keyway", x, y, z + 80 * q, 14 * q, 58 * q, 13 * q, 19 * q, a, gun, 2 * q)
    radialbar("Sight | ivory inlay", x, y, z + 96 * q, 16 * q, 56 * q, 8 * q, 4 * q, a, ivory, 1.8 * q)
    radialbar(
        "Sight | skirt continuation", x, y, z + 23 * q, 60 * q, 75 * q, 7 * q, 7 * q, a, ivory, 1.1 * q
    )


def jack(c):
    x, y, r = c["x"], c["y"], c["r"]
    q = r / 53
    m = brass if c["output"] else nickel

    def lathe(name, points, m, n=72, smooth=True, b=0):
        turn(name, x, y, [(p * q, 24 + h * q) for p, h in points], m, n, 0, 0, smooth, b)

    plate("Barrel | bottom", x, y, r * 0.6, 24, 25, dark)
    lathe(
        "Isolation washer",
        [(19, 0), (51, 0), (54, 3), (54, 9), (52, 12), (19, 12)],
        plastic["red"] if c["output"] else rubber,
    )
    lathe("Dress washer", [(18, 10), (49, 10), (51, 12), (51, 15), (49, 16), (18, 16)], m)
    lathe("Lock nut | six flats", [(24, 15), (47, 15), (47, 30), (24, 30)], m, 6, False, 2.3 * q)
    lathe("Turned lip", [(17, 14), (33, 14), (33, 34), (32, 38), (30, 41), (24, 41), (21, 39), (17, 36)], m)
    lathe("Jack | dark bore", [(15, 1), (21, 1), (21, 33), (20, 36), (17, 36), (15, 34)], dark)
    lathe("Spring contact", [(14, 9), (15, 8), (15, 17), (14, 17)], gun)
    lathe("Mouth | bright lip", [(24, 39), (29, 40), (28, 42), (25, 42)], chrome, 80)
    if c["output"]:
        ring("Red output index", x, y, 49 * q, 52 * q, 24 + 11 * q, 24 + 14 * q, plastic["red"], 0.6)


def paddle(c):
    x, y = c["x"], c["y"]
    on = c.get("on", False)
    q = 0.78 if c["id"] == "trig_sw" else 1
    s = -1 if on else 1

    def part(name, w, h, z, t, m, b, r, dy=0):
        box(name, x, y + dy * q, w * q, h * q, 24 + z * q, 24 + t * q, m, b * q, r * q)

    if layer == "plate":
        part("Switch escutcheon", 106, 175, 0, 13, gun, 6, 22)
        part("Switch brightwork", 98, 166, 9, 23, brass, 6, 18)
        part("Switch socket", 80, 144, 17, 26, dark, 4, 14)
        part("Shank", 26, 101, 22, 45, nickel, 5, 6)
        for i in [-1, 1]:
            box("Gate", x + 37 * i * q, y, 6 * q, 125 * q, 47, 55, chrome, 2, 3)
        return
    part("Paddle rim", 81, 71, 32, 64, nickel, 8, 14, 32 * s)
    part(
        "Paddle grip",
        76,
        63,
        58,
        88,
        plastic["red"] if on or c["id"] == "trig_sw" else plastic["black"],
        12,
        10,
        32 * s,
    )
    for i in [-1, 0, 1]:
        part("Grip moulding", 51, 4, 87, 90, ivory if not i else brass, 1.3, 1.5, 32 * s + i * 10)


def revision(c):
    x, y = c["x"], c["y"]
    if layer == "plate":
        for a, b, w, h, m in [
            (92, 110, 192, 94, brass),
            (104, 116, 177, 80, chrome),
            (110, 122, 165, 70, dark),
            (120, 128, 148, 45, gun),
        ]:
            box("Revision gate", x, y, w, h, a, b, m, 5, 16)
        return
    x += 84 if c["on"] else 0
    box("Revision stalk", x - 42, y, 39, 42, 119, 144, nickel, 5, 8)
    box("Revision knob", x - 42, y, 56, 70, 132, 160, plastic["black"], 11, 14)
    for i in (-1, 0, 1):
        box("Revision rib", x - 42 + i * 12, y, 5, 44, 159, 163, ivory if not i else brass, 1.8, 2)


ruby = material("Garnet crystal", "8b0100", rough=0.21, coat=0.33, glow=1.12, light="ff0300")
honey = material("Amber crystal", "bf4802", rough=0.23, coat=0.4, glow=1.55, light="ff7700")
for glass_mat, tint in [(ruby, "ee1707"), (honey, "ff8503")]:
    bs = glass_mat.node_tree.nodes["Principled BSDF"].inputs
    bs["Transmission Weight"].default_value = 0.78
    bs["Roughness"].default_value = 0.10
    bs["Base Color"].default_value = rgb(tint)
    bs["Emission Strength"].default_value = 0.33 if layer == "strip" else 0
    bs["IOR"].default_value = 1.54


def jewel(c):
    x, y, r = c["x"], c["y"], c["r"]
    z = 24
    red = c["color"] == "ruby"
    ring("Jewel | cup", x, y, r * 0.56, r, z, z + r * 0.30, gun, 3)
    ring("Jewel | bezel", x, y, r * 0.63, r * 0.93, z + r * 0.20, z + r * 0.48, brass, r * 0.11)
    ring("Jewel | bead", x, y, r * 0.55, r * 0.75, z + r * 0.46, z + r * 0.52, gold, 1)
    plate("Pilot bulb", x, y, r * 0.6, z + 0.27 * r, z + 0.50 * r, (rose if red else lamp) if layer == "strip" else dark)
    n = 16
    v = []
    f = []
    for j, (rad, h) in enumerate([(0.67, 0.45), (0.61, 0.70), (0.46, 0.89), (0.27, 0.99), (0.001, 1.028)]):
        for i in range(n):
            v.append((*radial(x, y, rad * r, (i + (j % 2) * 0.5) * 360 / n), z + r * h))
            if j:
                a = j * n + i
                b = j * n + (i + 1) % n
                f.extend([(b - n, a, a - n), (b, a, b - n)])
    obj = mesh("Pressed jewel | facets", v, f, ruby if red else honey)
    obj.visible_shadow = False
    if layer == "plate":
        return
    plate("Jewel | filament", x, y, 0.26 * r, z + 0.48 * r, z + 0.62 * r, candle, 2, 32)
    for i in range(16):
        radialbar(
            "Reflector flute",
            x,
            y,
            z + 0.50 * r,
            0.27 * r,
            0.60 * r,
            r * 0.09,
            r * 0.11,
            i * 22.5,
            brass if i % 2 else gold,
            0.65,
        )
    data = bpy.data.lights.new("Pilot spill", "POINT")
    data.energy = 0.000109 * (r / 45) ** 2
    data.color = (1, 0.006, 0.001) if red else (1, 0.16, 0.002)
    data.shadow_soft_size = r * U * 0.35
    ob = bpy.data.objects.new(data.name, data)
    ob.location = pos(x, y, z + 1.5 * r)
    S.collection.objects.link(ob)


def key(c):
    x, y, w = c["x"], c["y"], c["w"]
    pressed = False
    display = c["id"] == "preset_box"
    box("Key well", x, y, w + 3, 111, 24, 40, gun, 5, 10)
    box("Key edge", x, y, w - 4, 105, 37, 50, brass, 5, 9)
    box("Key clearance", x, y, w - 10, 99, 46, 54, dark, 3, 7)
    if display:
        box("Station indicator", x, y, w - 21, 90, 53, 57, amber, 1, 5)
        box("Indicator glass", x, y, w - 19, 90, 60, 68, glass, 3, 6)
    else:
        box("Push key", x, y, w - 19, 88, 49, 76 if pressed else 97, redkey if pressed else ivorykey, 10, 8)


def scope(c):
    x, y, w, h = c["x"], c["y"], c["w"], c["h"]
    for i, (off, z, t, m) in enumerate(
        [(6, 24, 43, gun), (0, 40, 60, brass), (-9, 55, 63, gold), (-16, 60, 65, amber)]
    ):
        box("Stereo eye", x, y, w + off * 2, h + off * 2, z, t, m, 2, 43 + off)
    for i in range(-9, 10):
        dx = i * 21.3
        box("Meter ruled line", x + dx, y, 2, 98, 65, 68, old, 0.6)
    for i in (-1, 1):
        box("Meter rule", x, y + 57 * i, 399, 2, 65, 68, brass, 0.5)
    box("Stereo glass", x, y, w - 27, h - 27, 75, 86, glass, 3, 32)
    bead("Scope rim", x, y, w - 18, h - 18, 78, 9, 36, brass)


def tuning():
    x, y, r = sp["dial"]
    plate("Crown back", x, y, r + 32, 0, 11, ebony, 5, 256)
    ring("Burl cockbead", x, y, 563, 622, 26, 64, wal, 18, 256)
    ring("Silver outside", x, y, 587, 606, 48, 84, nickel, 8, 256)
    ring("Outer rolled brass", x, y, 548, 590, 32, 115, brass, 11, 256)
    ring("Reverse ogee", x, y, 528, 563, 32, 121, gun, 10, 256)
    ring("Polished rehaut", x, y, 513, 542, 28, 140, gold, 10, 256)
    ring("Crystal seal", x, y, 508, 519, 25, 119, ebony, 4, 256)
    for i in range(12):
        a = i * 30 + 15
        screw(*radial(x, y, 573, a), 115, 11)
    plate("Station card", x, y, 515, 11, 35, dial, 3, 256)
    for j, (rad, inner) in enumerate([(497, 391), (367, 248)]):
        arc("Band | light pipe", x, y, rad + 3, -93, 93, 44, 4.5, lamp if not j else rose)
        arc("Band | edge", x, y, inner, -93, 93, 41, 2.6, brass)
        arc("Band | foil", x, y, inner + 7, -92, 92, 41, 1.4, candle)
        for i in range(101):
            a = -89 + 178 * i / 100
            length = 34 if not i % 10 else 27 if not i % 5 else 14
            radialbar(
                "Station graduation",
                x,
                y,
                36,
                rad - length - 6,
                rad - 7,
                6 if not i % 10 else 3,
                7,
                a,
                candle if not j else lamp,
                1,
            )
    for i in range(31):
        a = -90 + i * 6
        length = 219 if i % 2 == 0 else 161
        p = [radial(x, y, 59, a - 2.8), radial(x, y, length, a), radial(x, y, 59, a + 2.8)]
        slab("Sunburst | ray", p, 36, 48, gold if i % 2 == 0 else old, 1.3)
    for rr1 in (87, 96, 109):
        arc("Halo", x, y, rr1, -90, 90, 51, 2.5, candle)
    for rr1, z, m in [
        (73, 85, gun),
        (65, 92, gold),
        (57, 97, plastic["red"]),
        (37, 102, brass),
        (24, 106, gold),
    ]:
        plate("Coaxial arbor", x, y, rr1, 44, z, m, 4)
    screw(x, y, 106, 17)
    # Spherical cap, with an extruded rim and a back surface. The lower
    # sector is covered by a crescent carrying the cutoff controls.
    profile = [(509 * i / 48, 98 + 29 * (1 - (i / 48) ** 2)) for i in range(49)]
    lens = turn(
        "Domed crystal",
        x,
        y,
        profile + [(509, 109), (508, 113), (505, 116)] + [(r * 0.99, z + 16) for r, z in reversed(profile)],
        glass,
        240,
    )
    lens.visible_shadow = False
    # A solid lower segment in front of the crown glass.
    pts = [radial(x, y, 512, 106 + 148 * i / 130) for i in range(131)]
    slab("Bridge | tuning controls", pts, 81, 149, inkblack, 5)
    tube("Bridge | satin trim", [(pts[0][0], pts[0][1], 151), (pts[-1][0], pts[-1][1], 151)], 5, brass)
    arc("Bridge rim", x, y, 507, 107, 253, 150, 4, brass)
    for s in [-1, 1]:
        for j in range(3):
            box("Tuning flourish", x + 306 * s, 839 + j * 9, 164 - 39 * j, 4, 41, 51, gold, 1, 1)
        screw(x + s * 431, 928, 149, 10)
    for i in range(3):
        arc("Bridge speed marks", x, y, 457 + i * 12, 166 + i * 2, 194 - i * 2, 153, 2.7, gold)
    # The escutcheon stands 55 units forward of the keybed.
    for c in sp["controls"]:
        if c["id"] in ("hp_cut", "lp_cut", "ftype"):
            count = len(S.collection.objects)
            (revision if c["id"] == "ftype" else fixed_knob)(c)
            for o in list(S.collection.objects)[count:]:
                o.location.z += 55 * U


def fixed_knob(c):
    shadow(S, knob, dict(c, angle=0))


def build():
    cabinet()
    for side in (-1, 1):
        grille(side)
    for row in sp["panels"]:
        deck(*row)
    for a, b, c, d in sp["dividers"]:
        tube("Section break", [(a, b, 25), (c, d, 25)], 2.2, brass)
    emblem()
    tuning()
    for c in sp["controls"]:
        if c["id"] in ["hp_cut", "lp_cut", "ftype"]:
            continue
        {"knob": fixed_knob, "lamp": jewel, "jack": jack, "paddle": paddle, "key": key, "scope": scope}[
            c["kind"]
        ](c)
        if c.get("readout"):
            xx = c["x"]
            box("Meter mount", xx, 3134, 131, 42, 24, 32, brass, 3, 9)
            box("Meter | glass ink", xx, 3134, 124, 36, 31, 36, amber, 2, 7)


def light(name, xyz, power, w, h, color):
    data = bpy.data.lights.new(name, "AREA")
    data.energy = power
    data.color = color
    data.shape = "RECTANGLE"
    data.size = w
    data.size_y = h
    ob = bpy.data.objects.new(name, data)
    S.collection.objects.link(ob)
    ob.location = xyz
    ob.rotation_euler = (-ob.location).to_track_quat("-Z", "Y").to_euler()


def studio():
    light("Silk | key", (-0.64, 0.52, 0.44), 17.9, 0.33, 0.16, (1, 0.86, 0.69))
    light("East window", (0.51, -0.20, 0.53), 4.1, 0.43, 0.14, (0.76, 0.89, 1))
    light("Top kicker", (0.16, 0.54, 0.17), 5.6, 0.47, 0.055, (1, 0.92, 0.76))
    light("White card", (-0.19, -0.57, 0.29), 2.1, 0.49, 0.06, (1, 0.86, 0.74))
    light("Reflection strip", (-0.13, 0.42, 0.88), 1.7, 0.40, 0.060, (1, 1, 1))
    data = bpy.data.cameras.new("Copy stand")
    ob = bpy.data.objects.new(data.name, data)
    S.collection.objects.link(ob)
    S.camera = ob
    data.clip_start = 0.01
    return ob


camera = studio()
if layer == "plate":
    build()
    expose(S, folder, W, H, U)
    for ob in S.objects:
        if ob.name.startswith("Push key"):
            ob.data.materials[0] = redkey
            ob.location.z -= 21 * U
    expose(S, folder, W, H, U, rail=2641)
else:
    atlas(S, folder, U, pos, knob, paddle, revision, jewel, deco=True)
