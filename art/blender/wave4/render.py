import os, sys, time, math, json
from pathlib import Path
import bpy
from mathutils import Vector
sys.path.insert(0, '/content')
from engine import configure
from geometry import mesh
from parts import build
from math import radians, sin, cos
assert os.getcwd() == '/content'
i = int(sys.argv[sys.argv.index('--') + 1])
spp = 40
spec, parts, art = build(i)
W, H = (spec['width'], spec['height'])
scale = 0.62 / W
bpy.ops.wm.read_factory_settings(use_empty=True)
sc, backend = configure(spp)
assert backend == 'OPTIX' and bpy.app.version_string == '5.1.2'
coll = sc.collection

def obj(name, data, loc=(0, 0, 0)):
    o = bpy.data.objects.new(name, data)
    coll.objects.link(o)
    o.location = loc
    return o

def point(x, y, z):
    return Vector(((x - W / 2) * scale, (H / 2 - y) * scale, z * scale))

def color(hex):
    return tuple(((int(hex[j:j + 2], 16) / 255) ** 2.2 for j in range(0, 6, 2))) + (1,)
palette = {'night': ('102536', 0.32, 0.51), 'blue': ('1354a2', 0.24, 0.31), 'jade': ('188567', 0.31, 0.19), 'azure': ('1683bc', 0.46, 0.17), 'teal': ('077a83', 0.16, 0.29), 'red': ('cf3718', 0.17, 0.27), 'gold': ('e5b46c', 0.92, 0.219), 'satin': ('f5b96d', 0.88, 0.33), 'bronze': ('97532b', 0.91, 0.31), 'chrome': ('d7e1ed', 1, 0.16), 'steel': ('aebac0', 0.88, 0.275), 'ivory': ('eee5cc', 0.095, 0.41), 'cream': ('f4e6c7', 0.12, 0.36), 'dark': ('182431', 0.48, 0.33), 'black': ('0b0e12', 0.18, 0.5), 'ebonite': ('251b19' if i == 5 else '202529', 0.12, 0.47 if i == 5 else 0.295), 'hole': ('030304', 0, 0.92), 'screen': ('081619', 0.09, 0.34), 'amber': ('ff780e', 0.19, 0.17), 'aqua': ('00e3dd', 0.2, 0.23), 'ruby': ('ed180b', 0.21, 0.16), 'alloy': ('9ca5a2', 0.46, 0.44), 'gun': ('263344', 0.58, 0.41), 'ochre': ('f6ad30', 0.19, 0.33), 'mustard': ('c57c25', 0.17, 0.35), 'glass': ('dcf6ff', 0, 0.016), 'wood': ('d69b66' if i == 1 else '783416', 0.04, 0.38)}
textures = []
for fname in ['engraving', 'roughness', 'relief']:
    im = bpy.data.images.load('/content/' + fname + '.png')
    if fname != 'engraving':
        im.colorspace_settings.name = 'Non-Color'
    assert im.size[0] >= 6144
    textures.append(im)
anchor = obj('Artwork datum', None, point(0, H, 0))
anchor.scale = (W * scale, H * scale, W * scale)
materials = {}

def make_mat(name, marked):
    key = (name, marked)
    if key in materials:
        return materials[key]
    mat = bpy.data.materials.new(name + ('.inscribed' if marked else ''))
    materials[key] = mat
    mat.use_nodes = True
    nt = mat.node_tree
    nodes = nt.nodes
    link = nt.links.new

    def new(kind):
        return nodes.new('ShaderNode' + kind)
    b = nodes.get('Principled BSDF')
    hex, metal, rough = palette[name]
    b.inputs['Base Color'].default_value = color(hex)
    b.inputs['Metallic'].default_value = metal
    b.inputs['Roughness'].default_value = rough
    if name == 'glass':
        b.inputs['Transmission Weight'].default_value = 1
        b.inputs['IOR'].default_value = 1.495
        return mat
    if name in ('amber', 'ruby', 'aqua'):
        b.inputs['Emission Color'].default_value = color(hex)
        b.inputs['Emission Strength'].default_value = 2.6
        b.inputs['Coat Weight'].default_value = 0.67
        return mat
    if name in ('jade', 'azure', 'blue', 'red', 'ebonite'):
        b.inputs['Coat Weight'].default_value = 0.034 if i == 5 and name == 'ebonite' else 0.23
    tex = new('TexCoord')
    tex.object = anchor
    coord = tex.outputs['Object']

    def multiply(vec, xyz):
        nd = new('VectorMath')
        nd.operation = 'MULTIPLY'
        nd.inputs[1].default_value = xyz
        link(vec, nd.inputs[0])
        return nd.outputs[0]
    wood = name == 'wood'
    grain = new('TexNoise')
    link(multiply(coord, (4, 74, 42) if wood else (125, 370, 140) if metal > 0.85 else (220, 210, 230)), grain.inputs['Vector'])
    grain.inputs['Scale'].default_value = 2.6 if name != 'alloy' else 1.15
    grain.inputs['Detail'].default_value = 4
    grain.inputs['Roughness'].default_value = 0.68
    grain.inputs['Distortion'].default_value = 2.8 if wood else 0.27
    metalwear = name in ('gun', 'alloy', 'steel') and i in (6, 7)

    def mix(f, a, c):
        m = new('MixRGB')
        link(f, m.inputs[0])
        for target, v in [(1, a), (2, c)]:
            if isinstance(v, tuple):
                m.inputs[target].default_value = v
            else:
                link(v, m.inputs[target])
        return m.outputs[0]

    def shade(v):
        return tuple((c * v for c in color(hex)[:3])) + (1,)
    if wood:
        cols = (color('b07542'), color('ffe2ae')) if i == 1 else (color('170907'), color('80361f'))
    else:
        cols = (shade(0.65 if metalwear else 0.86), shade(1.41 if metalwear else 1.13))
    base = mix(grain.outputs['Fac'], *cols)
    bump = new('Bump')
    bump.inputs['Strength'].default_value = 0.26 if metalwear else 0.15 if wood else 0.095
    bump.inputs['Distance'].default_value = 0.00013 if metalwear else 7.5e-05
    link(grain.outputs['Fac'], bump.inputs['Height'])
    normal = bump.outputs[0]
    if name == 'alloy' and i == 6:
        pits = new('TexVoronoi')
        pits.inputs['Scale'].default_value = 202
        link(multiply(coord, (1, 0.695, 1)), pits.inputs['Vector'])
        hammer = new('Bump')
        hammer.inputs['Strength'].default_value = 0.31
        hammer.inputs['Distance'].default_value = 0.000145
        link(pits.outputs['Distance'], hammer.inputs['Height'])
        link(normal, hammer.inputs['Normal'])
        normal = hammer.outputs[0]
        base = mix(pits.outputs['Distance'], base, shade(0.73))
    if name == 'ochre' and i == 7:
        chip = new('ValToRGB')
        chip.color_ramp.elements[0].position = 0.581
        chip.color_ramp.elements[1].position = 0.642
        link(grain.outputs['Fac'], chip.inputs[0])
        base = mix(chip.outputs[0], base, color('6a6761'))
    if name == 'gun' and i == 7:
        geo = new('NewGeometry')
        ramp = new('ValToRGB')
        ramp.color_ramp.elements[0].position = 0.53
        ramp.color_ramp.elements[1].position = 0.67
        link(geo.outputs['Pointiness'], ramp.inputs[0])
        flakes = new('ValToRGB')
        flakes.color_ramp.elements[0].position = 0.606
        flakes.color_ramp.elements[1].position = 0.694
        link(grain.outputs['Fac'], flakes.inputs[0])
        mul = new('Math')
        mul.operation = 'MULTIPLY'
        link(flakes.outputs[0], mul.inputs[0])
        link(ramp.outputs[0], mul.inputs[1])
        base = mix(mul.outputs[0], base, color('88929b'))
    if marked:
        maps = []
        for im in textures:
            nd = new('TexImage')
            nd.image = im
            nd.extension = 'CLIP'
            nd.interpolation = 'Linear'
            link(coord, nd.inputs['Vector'])
            maps.append(nd)
        ink, roughmap, depth = maps
        mask = ink.outputs['Alpha']
        base = mix(mask, base, ink.outputs[0])
        link(mix(mask, (rough, rough, rough, 1), roughmap.outputs[0]), b.inputs['Roughness'])
        link(mix(mask, (metal, metal, metal, 1), (0.09, 0.09, 0.09, 1)), b.inputs['Metallic'])
        relief = new('Bump')
        relief.inputs['Strength'].default_value = 0.36
        relief.inputs['Distance'].default_value = 0.00022
        link(normal, relief.inputs['Normal'])
        link(depth.outputs[0], relief.inputs['Height'])
        normal = relief.outputs[0]
        if name == 'screen':
            link(ink.outputs[0], b.inputs['Emission Color'])
            glow = new('Math')
            glow.operation = 'MULTIPLY'
            glow.inputs[1].default_value = 2.3
            link(mask, glow.inputs[0])
            link(glow.outputs[0], b.inputs['Emission Strength'])
    link(normal, b.inputs['Normal'])
    link(base, b.inputs['Base Color'])
    return mat
cache = {}

def add(n, part):
    sh, m, x, y, z, args, a, marked, group = part
    pos = point(x, y, z)
    q = None
    if sh == 'rod':
        target = point(*args[:3])
        vec = pos - target
        q = vec.to_track_quat('Z', 'Y')
        sh = 'cyl'
        args = (args[-1], vec.length / scale, 32, 0.15)
    key = (sh, m, str(args), marked)
    if key not in cache:
        vertices, faces = mesh(sh, args)
        data = bpy.data.meshes.new(sh + '-' + m)
        data.from_pydata([(u * scale, v * scale, w * scale) for u, v, w in vertices], [], faces)
        data.update()
        for p in data.polygons:
            p.use_smooth = len(p.vertices) == 4 and (sh in ['orb', 'track', 'rail', 'ribbon'] or (abs(p.normal.z) < 0.9999 and (not (sh in ('ring', 'cyl') and args[-2] == 6))))
        data.materials.append(make_mat(m, marked))
        cache[key] = data
    o = obj(f'{group}__{n:05d}', cache[key], pos)
    if q:
        o.rotation_mode = 'QUATERNION'
        o.rotation_quaternion = q
    else:
        o.rotation_euler[2] = -a
for n, p in enumerate(parts):
    add(n, p)
for control in spec['controls']:
    if 'element' not in control:
        continue
    found = bpy.data.objects.get(control['element'])
    assert found and found.type == 'MESH', control
assert sum((o.type == 'MESH' for o in sc.objects)) == len(parts)
floor = obj('Backdrop', bpy.data.meshes.new('Floor'), (0, 0, -0.058))
floor.data.from_pydata([(-6, -6, 0), (6, -6, 0), (6, 6, 0), (-6, 6, 0)], [], [(0, 1, 2, 3)])
floor.data.materials.append(make_mat('dark', False))
sc.world = bpy.data.worlds.new('Studio')
sc.world.use_nodes = True
bg = sc.world.node_tree.nodes.get('Background')
bg.inputs['Color'].default_value = (0.45, 0.52, 0.64, 1)
bg.inputs['Strength'].default_value = 0.58

def light(name, loc, w, h, power, tint):
    l = bpy.data.lights.new(name, 'AREA')
    l.shape = 'RECTANGLE'
    l.size = w
    l.size_y = h
    l.energy = power
    l.color = tint
    u = obj(name, l, loc)
    u.rotation_euler = (-u.location).to_track_quat('-Z', 'Y').to_euler()
light('Key', (-0.39, 0.45, 0.54), 0.41, 0.22, 9.8, (1, 0.947, 0.862))
light('Fill', (0.41, -0.116, 0.57), 0.46, 0.52, 3.3, (0.81, 0.91, 1))
light('Ribbon', (0.02, 0.57, 0.215), 0.86, 0.08, 4.6, (1, 0.86, 0.68))
light('Strip', (-0.57, -0.23, 0.28), 0.074, 0.49, 3.2, (1, 1, 1))
sc.view_settings.exposure = -0.62
cam = obj('Camera', bpy.data.cameras.new('Studio lens'))
sc.camera = cam
cam.data.clip_start = 0.01
cam.data.clip_end = 25
cam.data.sensor_fit = 'HORIZONTAL'
cam.location = (0, 0, 1.7)
cam.rotation_euler = (0, 0, 0)
cam.data.type = 'ORTHO'

def shoot(name, w, h):
    cam.data.ortho_scale = w * W * scale / 3840
    sc.render.resolution_x = w
    sc.render.resolution_y = h
    sc.render.filepath = f'/content/{name}.png'
    t = time.monotonic()
    bpy.ops.render.render(write_still=True)
    print('RENDERED', i, name, backend, sc.cycles.samples, time.monotonic() - t, flush=True)
shoot('face', *spec['native'])
for o in list(sc.objects):
    if o.type == 'MESH':
        bpy.data.objects.remove(o, do_unlink=True)
sc.render.film_transparent = True
sc.render.image_settings.color_mode = 'RGBA'
sc.cycles.samples = 32
from atlas import make_cells
sprites, cells = make_cells(spec, i)
cols = 10
rows = math.ceil(len(cells) / cols)
serial = 0
for k, cell in enumerate(cells):
    dx = W / 2 + (k % cols + 0.5 - cols / 2) * 160 * W / 3840
    dy = H / 2 + (k // cols + 0.5 - rows / 2) * 160 * W / 3840
    for sh, m, x, y, z, args, a, marked, group in cell:
        if sh == 'rod':
            args = (args[0] + dx, args[1] + dy, *args[2:])
        add(serial, (sh, m, x + dx, y + dy, z, args, a, False, group))
        serial += 1
shoot('atlas', cols * 160, rows * 160)
Path('sprites.json').write_text(json.dumps(sprites))
