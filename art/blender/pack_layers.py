"""Render and verify one native IF-20 pack at a time. Run with python -B."""
import argparse
import json
import os
import runpy
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from PIL import Image

ROOT = Path(__file__).resolve().parent
PACK = ROOT.parents[1] / "crates/if20-plugin/vst-pack"
SLUG = {"deco": "if20-deco-waterfall-radio", "subway": "if20-subway-interlocking"}


def read(path):
    return json.loads(path.read_text())


def layout(theme, sprites):
    deco = theme == "deco"
    drawing = runpy.run_path(str(ROOT / theme / "drawing.py"))["drawing"]
    controls, rail, jacks = {}, {}, {}
    main, output = [read(PACK / (prefix + "manifest.json")) for prefix in ("", "output-")]
    readouts = {r["id"] for r in output["readouts"]}

    def add(name, pos, size, radius=0, sprite=""):
        assert name not in controls and (not sprite or sprite in sprites), name
        controls[name] = dict(pos=pos, size=size, radius=radius, sprite=sprite)

    for c in drawing["controls"]:
        name, kind = c["id"], c["kind"]
        pos = [c["x"], c["y"]] if deco else c["pos"]
        x, y = pos
        if kind in ("key", "button"):
            w, h = (c["w"], 104) if deco else (c["width"], c["height"])
            assert name not in rail
            rail[name] = [x - w/2, y - h/2, x + w/2, y + h/2]
        elif kind in ("knob", "dial"):
            r = c["r"] if deco else c["width"] / 2
            labels = c.get("choices" if deco else "ticks", [])
            style = c["finish" if deco else "style"]
            sprite = style + {0: "", 4: "-det", 3: "-three", 2: "-two"}[len(labels)]
            assert sprites[sprite][1] == (len(labels) or 49)
            targets = c.get("targets" if deco else "buttons")
            if targets:
                # Each stop is a host button. Group the sectors into one physical dial.
                assert len(targets) == len(labels)
                w = r * 2 / len(targets)
                for i, key in enumerate(targets):
                    add(key, [x - r + (i + 0.5) * w, y], [w, 2*r], r, sprite)
                    controls[key]["stop"] = dict(center=pos, index=i)
            else:
                add(name, pos, [2*r, 2*r], r, sprite)
        elif kind in ("pilot", "lamp", "jack"):
            r = c["r"] if deco else c["width"] / 2
            if kind == "jack":
                jacks[name] = c["output"] if deco else c["direction"] == "OUT"
            add(name, pos, [2*r, 2*r], r, "" if kind == "jack" else "lit-" + c["color"])
        elif kind == "scope":
            add(name, pos, [416, 106] if deco else [418, 41])
        else:
            assert kind in ("lever", "slide", "paddle")
            key = "horizontal" if kind == "slide" else "trigger" if name == "trig_sw" else "switch"
            size = [190, 94] if key == "horizontal" else [116, 148]
            if deco and key != "horizontal":
                size = [84, 136] if key == "trigger" else [106, 174]
            add(name, pos, size, sprite=key)
        if name in readouts:
            add(name + "_readout", [x, 3134 if deco else 2310], [124, 36])

    expected = [c["id"] for panel in (main, output)
                for group in ("knobs", "buttons", "switches", "leds", "jacks")
                for c in panel.get(group, [])]
    expected += [r + "_readout" for r in readouts] + ["trig_sw", "stereo_scope"]
    assert sorted(expected) == sorted(controls), set(expected) ^ controls.keys()
    assert rail.keys() == output["bar"].keys() | {"save", "quality_lo", "quality_hi"}
    assert len(jacks) == 37 and jacks == {c["id"]: c["out"] for c in main["jacks"]}
    signals = [dict(pos=[x, y], radius=r, sprite="lit-" + tint, size=[2*r, 2*r])
               for x, y, r, tint in drawing.get("signals", [])]
    assert len(signals) == (0 if deco else 20)
    return dict(scale=1, main_h=2624 if deco else 1780, native_h=drawing["face"]["h"],
                rail=rail, signals=signals, controls=controls, sprites=sprites)


def save(im, path):
    # Round RGB to the nearest four code values. Never quantize alpha.
    lut = [min(255, round(i/4)*4) for i in range(256)] * 3
    if im.mode == "RGBA":
        lut.extend(range(256))
    im.info.clear()
    im.point(lut).save(path, compress_level=8)


def pack(theme, work, out):
    data = layout(theme, read(work / "sprites.json"))
    out.mkdir(exist_ok=True, parents=True)
    face = Image.open(work / "face.png").convert("RGB")
    assert face.size == (3840, data["native_h"])
    # Store the pressed key bank below the native elevation. The two taller
    # shared drawers paint over this area. The keys never enter the visible plate.
    sheet = Image.new("RGB", (3840, data["main_h"] + 1016))
    sheet.paste(face)
    keys = Image.open(work / "keys.png").convert("RGB")
    assert keys.size == (3840, 128)
    sheet.paste(keys, (0, face.height))
    save(sheet, out / "plate.png")
    save(Image.open(work / "atlas.png").convert("RGBA"), out / "strip.png")
    (out / "layout.json").write_text(json.dumps(data, indent=2) + "\n")


def verify(theme, out):
    data = read(out / "layout.json")
    assert data == layout(theme, data["sprites"])
    for name in ("plate", "strip"):
        path = out / (name + ".png")
        raw = path.read_bytes()
        i = 8
        while i < len(raw):
            assert raw[i+4:i+8] in (b"IHDR", b"IDAT", b"IEND")
            i += 12 + int.from_bytes(raw[i:i+4], "big")
        assert i == len(raw)
    plate, strip = (Image.open(out / (f + ".png")) for f in ("plate", "strip"))
    assert plate.mode == "RGB" and plate.size == (3840, data["main_h"] + 1016)
    assert strip.mode == "RGBA" and strip.width == 1600
    plate.verify()
    clearance, index = 80, 0
    for key, (start, n) in data["sprites"].items():
        assert start == index
        for j in range(start, start + n):
            x, y = j % 10 * 160, j // 10 * 160
            alpha = strip.crop((x, y, x+160, y+160)).getchannel("A")
            l, t, r, b = alpha.getbbox()
            clearance = min(clearance, l, t, 160-r, 160-b)
            assert clearance >= 2, (key, j)
            index += 1
    assert strip.height == (index + 9) // 10 * 160
    size = sum((out / file).stat().st_size for file in ("layout.json", "plate.png", "strip.png"))
    print(f"{theme}: {len(data['controls'])} mappings including 37 jacks, 11 rail controls, "
          f"{index} cells, {clearance}px clear, {size} bytes")


def render(theme, work):
    folder = ROOT / theme
    for tool in (["engrave", "veneer"] if theme == "deco" else ["prepare"]):
        subprocess.run([sys.executable, "-B", folder / (tool + ".py"), work], check=True)
    for layer, samples in [("plate", "48"), ("strip", "32")]:
        subprocess.run([os.environ.get("BLENDER", "blender"), "-b", "--factory-startup",
                        "-t", "4", "--python-exit-code", "1", "-P", folder / "model.py",
                        "--", work, layer, samples], check=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("theme", choices=SLUG)
    parser.add_argument("--render", action="store_true")
    args = parser.parse_args()
    directory = PACK / "wave4" / SLUG[args.theme]
    if args.render:
        with TemporaryDirectory() as tmp:
            render(args.theme, Path(tmp))
            pack(args.theme, Path(tmp), directory)
            verify(args.theme, directory)
    else:
        verify(args.theme, directory)
