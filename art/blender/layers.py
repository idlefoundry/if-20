"""Shared Cycles passes. Keep the light rig and native pixel scale fixed."""
import json
import sys
from math import radians
from pathlib import Path

import bpy
from mathutils import Matrix, Vector


def arguments():
    dest, layer, samples = sys.argv[sys.argv.index("--") + 1:]
    return Path(dest).resolve(), layer, int(samples)


def shadow(scene, make, item):
    start = len(scene.collection.objects)
    make(item)
    for ob in list(scene.collection.objects)[start:]:
        ob.visible_camera = False
        ob.visible_glossy = False


def expose(scene, dest, w, h, scale, rail=None, strip=False):
    cam = scene.camera
    cam.data.type = "ORTHO"
    cam.data.sensor_fit = "HORIZONTAL"
    cam.data.ortho_scale = w * scale
    cam.location = (0, 0, 1)
    cam.rotation_euler = (0, 0, 0)
    r = scene.render
    r.resolution_x, r.resolution_y = w, h
    if rail:
        r.use_border = r.use_crop_to_border = True
        r.border_min_y = 1 - (rail + 64) / h
        r.border_max_y = 1 - (rail - 64) / h
    r.film_transparent = strip
    r.image_settings.color_mode = "RGBA" if strip else "RGB"
    r.filepath = str(dest / ("keys.png" if rail else "atlas.png" if strip else "face.png"))
    bpy.ops.render.render(write_still=True)


def atlas(scene, dest, scale, pos, knob, lever, revision, lamp, deco):
    """Rotate linked copies of each casting about its spindle under fixed lights."""
    from drawing import drawing
    for ob in scene.objects:
        if ob.type not in ("CAMERA", "LIGHT"):
            ob.hide_render = True
    groups = {}
    cells = []
    x, y = drawing["face"]["w"] / 2, drawing["face"]["h"] / 2
    origin = Vector(pos(x, y, 0))
    assert origin.length < 1e-6

    def bank(name, draw, items, angles=(0,)):
        start = len(cells)
        for item in items:
            at = len(scene.collection.objects)
            draw(item)
            items3d = list(scene.collection.objects)[at:]
            assert items3d, name
            for ob in items3d:
                ob.hide_render = True
            cells.extend((items3d, a) for a in angles)
        groups[name] = (start, len(cells) - start)

    def rotary(style, n):
        span = ({49: 280, 4: 144, 3: 90, 2: 76} if deco else
                {49: 274, 4: 138.88, 3: 112, 2: 74})[n]
        name = style + {49: "", 4: "-det", 3: "-three", 2: "-two"}[n]
        item = dict(x=x, y=y, pos=[x, y], r=72, width=144, angle=0,
                    id="spindle", style=style, finish=style)
        bank(name, knob, [item], [span * (i / (n - 1) - 0.5) for i in range(n)])

    for style in (["red", "black", "amber"] if deco else ["red", "black", "oxblood"]):
        rotary(style, 49)
    for n in (4, 3, 2):
        rotary("amber" if deco else "paddle", n)
    if deco:
        rotary("black", 4)
    for key, make in (("switch", lever), ("trigger", lever), ("horizontal", revision)):
        if make:
            bank(key, make, [dict(id="trig_sw" if key == "trigger" else "switch",
                                  x=x, y=y, pos=[x, y], color="red", on=v,
                                  state=not v if key == "trigger" else v) for v in (False, True)])
    for color in (["ruby", "amber"] if deco else ["red", "green", "amber"]):
        bank("lit-" + color, lamp, [dict(x=x, y=y, r=52, color=color)])
    bpy.context.view_layer.update()
    w, h = 1600, 160 * ((len(cells) + 9) // 10)
    for index, (objects, angle) in enumerate(cells):
        dx = (index % 10 + 0.5) * 160 - w / 2
        dy = h / 2 - (index // 10 + 0.5) * 160
        transform = Matrix.Translation((dx * scale, dy * scale, 0)) @ Matrix.Rotation(-radians(angle), 4, 'Z')
        for source in objects:
            copy = source.copy()
            copy.hide_render = False
            copy.matrix_world = transform @ source.matrix_world
            scene.collection.objects.link(copy)
    (dest / "sprites.json").write_text(json.dumps(groups))
    expose(scene, dest, w, h, scale, strip=True)
