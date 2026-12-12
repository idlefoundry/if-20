import os, json, zipfile, hashlib, sys, subprocess as sp
from pathlib import Path
from PIL import Image
from parts import build

def layout(i):
    d, p, a = build(i)
    scale = 3840 / d['width']
    split = round([554, 700, 555, 541, 529][i - 4] * scale)
    base = round([598, 707, 596, 582, 575][i - 4] * scale)
    f = 900 / (d['native'][1] - base)
    controls = {}
    for c in d['controls']:
        full = c['id']
        k = full.split('.')[-1] + ('_readout' if full.startswith('readout.') else '')
        assert k not in controls
        x = c['x'] * scale
        y = c['y'] * scale
        out = c['surface'] == 'output'
        if out:
            y = (y - base) * f + split + 116
        assert y < split or (out and split + 116 <= y < split + 1016), (full, y)
        w, h = (c['w'] * scale, c['h'] * scale)
        sprite = ''
        r = 0
        if full in d['motion']:
            r, m, sel = d['motion'][full]
            r *= scale
            sprite = m + ('-det' if sel else '')
        if c['kind'] == 'display':
            w, h = ((w or 50 * 3840 / 1360) * 0.96, (h or 25 * 3840 / 1360) * 0.92)
        if c['kind'] == 'scope':
            w, h = (w or (493 if i == 7 else 474) * scale, h or 39 * scale)
        controls[k] = dict(pos=[round(x, 3), round(y, 3)], size=[round(w, 3), round(h * f if out else h, 3)], radius=round(r, 2), sprite=sprite)
    assert len(controls) == 110
    return (dict(scale=scale, main_h=split, controls=controls), base)

def pack(i):
    d, base = layout(i)
    d['sprites'] = json.loads(Path('sprites.json').read_text())
    face = Image.open('face.png').convert('RGB')
    top = d['main_h']
    out = Image.new('RGB', (3840, top + 1016))
    out.paste(face.crop((0, 0, 3840, top)))
    out.paste(face.crop((0, base, 3840, face.height)).resize((3840, 900), Image.Resampling.LANCZOS), (0, top + 116))
    out.save('plate.png', compress_level=7)
    atlas = Image.open('atlas.png').convert('RGBA')
    clean = Image.new('RGBA', atlas.size)
    for key, (at, n) in d['sprites'].items():
        for j in range(at, at + n):
            x = j % 10 * 160
            y = j // 10 * 160
            crop = atlas.crop((x, y, x + 160, y + 160))
            a = crop.getchannel('A')
            l, t, r, b = a.getbbox()
            assert min(l, t, 160 - r, 160 - b) >= 2, (key, j, l, t, r, b)
            clean.paste(crop, (x, y))
    clean.save('strip.png', compress_level=7)
    Path('layout.json').write_text(json.dumps(d, indent=2) + '\n')
    name = f'wave{i}.zip'
    with zipfile.ZipFile(name, 'w') as z:
        for file in ['plate.png', 'strip.png', 'layout.json']:
            z.write(file)
    print(name, Path(name).stat().st_size, hashlib.sha256(Path(name).read_bytes()).hexdigest(), flush=True)
if __name__ == '__main__':
    blender = os.environ.get('BLENDER', 'blender')
    for i in map(int, sys.argv[1:]):
        sp.run([sys.executable, 'engrave.py', str(i)], check=True)
        sp.run([blender, '-b', '--factory-startup', '--python-exit-code', '1', '-P', 'render.py', '--', str(i)], check=True)
        pack(i)
    print('DONE', flush=True)
