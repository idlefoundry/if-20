"""Build the ink and relief textures on the render host."""
import os, sys, math
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
from functools import lru_cache
from parts import build
colors = dict(cream='fff1d4', dark='1a252d', ivory='f9f4dc', night='0d2236', blue='0b448d', red='d4331c', gold='fcc67d', teal='006861', mustard='934719', ochre='ffae23', black='0b0c0d', amber='ffae4e', aqua='46ffe5')

@lru_cache(None)
def font(style, sz):
    typ = {'serif': 'DejaVuSerif.ttf', 'matrix': 'DejaVuSansMono-Bold.ttf', 'number': 'DejaVuSansMono.ttf', 'italic': 'DejaVuSans-Bold.ttf'}.get(style, 'DejaVuSans-Bold.ttf')
    if sys.platform == 'darwin':
        face = {'arrow': 'Arial Bold', 'serif': 'Georgia', 'matrix': 'Courier New Bold', 'number': 'Courier New'}.get(style, 'Verdana Bold')
        return ImageFont.truetype('/System/Library/Fonts/Supplemental/' + face + '.ttf', sz)
    import matplotlib
    return ImageFont.truetype(str(Path(matplotlib.get_data_path()) / 'fonts' / 'ttf' / typ), sz)

def bake(i):
    spec, parts, art = build(i)
    width = 7680
    height = spec['native'][1] * 2
    scale = width / spec['width']
    surface = Image.new('RGBA', (width, height))
    for item in art:
        if item[0] == 'l':
            _, pts, w, color, _ = item
            ImageDraw.Draw(surface).line([(int(x * scale), int(y * scale)) for x, y in pts], fill='#' + colors[color], width=max(1, round(w * scale)), joint='curve')
        else:
            _, x, y, txt, s, w, color, style, ang, _ = item
            # Verdana and Georgia on macOS lack the signal-direction arrow.
            face = 'arrow' if '\u2192' in txt and sys.platform == 'darwin' else style
            f = font(face, round(scale * s * 2.4))
            for ch in set(txt):
                if not ch.isascii():
                    assert bytes(f.getmask(ch)) != bytes(f.getmask(chr(0xffff))), (face, ch)
            u, v, r, b = f.getbbox(txt)
            if r <= u or b <= v:
                continue
            mask = Image.new('L', (r - u, b - v))
            ImageDraw.Draw(mask).text((-u, -v), txt, 255, font=f)
            h = max(1, round(scale * s * 0.82))
            width1 = max(1, round(min(w * scale, mask.width * h / mask.height)))
            if style == 'italic':
                skew = 0.22
                mask = mask.transform((mask.width + round(mask.height * skew), mask.height), Image.Transform.AFFINE, (1, skew, -skew * mask.height, 0, 1, 0), Image.Resampling.BICUBIC)
            if style == 'matrix' and h >= 32:
                mm = mask.resize((max(1, round(width1 * 9 / h)), 9), Image.Resampling.LANCZOS)
                mask = Image.new('L', (mm.width * 8, 72))
                draw = ImageDraw.Draw(mask)
                for iy in range(9):
                    for ix in range(mm.width):
                        if mm.getpixel((ix, iy)) >= 76:
                            draw.ellipse((ix * 8, iy * 8, ix * 8 + 6, iy * 8 + 6), 255)
            mask = mask.resize((width1, h), Image.Resampling.LANCZOS)
            if ang:
                mask = mask.rotate(-ang, expand=True, resample=Image.Resampling.BICUBIC)
            layer = Image.new('RGBA', mask.size, '#' + colors[color])
            layer.putalpha(mask)
            surface.alpha_composite(layer, (round(scale * x - mask.width / 2), round(scale * y - mask.height / 2)))
    surface.save('engraving.png', compress_level=1)
    a = surface.getchannel('A')
    a.point(lambda v: 128 - 0.35 * v).save('relief.png', compress_level=1)
    a.point(lambda v: 142 - 0.28 * v).save('roughness.png', compress_level=1)
    print('Atlas', surface.size, 'vectors', len(art))
if __name__ == '__main__':
    bake(int(sys.argv[1]))
