"""Check meshes and host mappings without a Blender installation."""
from functools import cache
from pathlib import Path
import json
import math
import os

from PIL import Image

import atlas
import parts
from export import layout
from geometry import mesh


@cache
def vertices(shape, args):
    return mesh(shape, args)[0]


def extent(item):
    shape, _, x, y, _, args, angle, _, _ = item
    if shape == "rod":
        return max(abs(x), abs(y), abs(args[0]), abs(args[1])) + args[3]
    c, s = math.cos(angle), math.sin(angle)
    return max(max(abs(x + c*u + s*v), abs(y + s*u - c*v))
               for u, v, _ in vertices(shape, args))


def verify(index, main, output):
    data, _ = layout(index)
    controls = data["controls"]
    expected = {c["id"] for panel in (main, output)
                for group in ("jacks", "knobs", "buttons", "leds", "switches")
                for c in panel.get(group, [])}
    expected |= {r["id"] + "_readout" for r in output["readouts"]}
    expected |= {"trig_sw", "stereo_scope"}
    assert expected == controls.keys(), expected ^ controls.keys()

    spec, _, _ = parts.build(index)
    jacks = {q["id"].split(".")[-1]: q["out"] for q in spec["controls"]
             if q["kind"] == "jack"}
    assert len(jacks) == 37
    assert jacks == {j["id"]: j["out"] for j in main["jacks"]}
    sprites, cells = atlas.make_cells(spec, index)
    for name, control in controls.items():
        sprite = control["sprite"]
        if sprite:
            assert sprites[sprite][1] == (4 if sprite.endswith("-det") else 49), name
    clearance = 80 - data["scale"] * max(extent(q) for cell in cells for q in cell)
    assert clearance > 2, (spec["slug"], clearance)
    folder = Path("../../../crates/if20-plugin/vst-pack/wave4") / spec["slug"]
    data["sprites"] = sprites
    assert json.loads((folder / "layout.json").read_text()) == data
    with Image.open(folder / "plate.png") as plate:
        assert plate.size == (3840, data["main_h"] + 1016)
        assert plate.mode == "RGB" and not plate.info
        plate.verify()
    with Image.open(folder / "strip.png") as strip:
        assert strip.mode == "RGBA" and not strip.info
        for j in range(len(cells)):
            x, y = j % 10 * 160, j // 10 * 160
            a = strip.crop((x, y, x + 160, y + 160)).getchannel("A")
            l, t, r, b = a.getbbox()
            assert min(l, t, 160 - r, 160 - b) >= 2, (spec["slug"], j)
    print(f'{spec["slug"]}  {len(controls)} controls, {len(jacks)} jacks, '
          f'{len(cells)} cells, {clearance:.2f}px minimum mesh clearance')


if __name__ == "__main__":
    os.chdir(Path(__file__).resolve().parent)
    pack = Path("../../../crates/if20-plugin/vst-pack")
    for i in range(4, 9):
        verify(i, *(json.loads((pack / f"{prefix}manifest.json").read_text(encoding="utf-8"))
                    for prefix in ("", "output-")))
