#!/usr/bin/env bash
# Remakes the desktop application's icons in scripts/standalone from the IF-20's own art: the
# large knob at its middle position (frame 24 of crates/if20-plugin/vst-pack/knob-large-atlas.png,
# a 288-pixel cell whose knob is centred at 112, 112), cropped square and resized. No new
# artwork. Needs ImageMagick 7 (magick) and Python 3; the results are committed, so neither the
# build nor the packaging needs them.
#
#   com.idlefoundry.if20.png  256 by 256, the Linux desktop entry's icon
#   IF-20.ico                 16 to 256 pixels, the Windows application's icon
#   IF-20.icns                16 to 512 pixels (PNG entries), the macOS application's icon
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
atlas="$root/crates/if20-plugin/vst-pack/knob-large-atlas.png"
tmp="$(mktemp -d "${TMPDIR:-/tmp}/if20-icons.XXXXXX")"
trap 'rm -rf "$tmp"' EXIT

# Frame 24 is row 3, column 3 of the seven-by-seven atlas; the knob and its shadow fill the
# 208-pixel square from 8, 8 of the cell.
magick "$atlas" -crop 288x288+864+864 +repage -crop 208x208+8+8 +repage \
    -background none -gravity center -extent 208x208 "$tmp/source.png"
for size in 16 24 32 48 64 128 256 512; do
    magick "$tmp/source.png" -filter Lanczos -resize "${size}x${size}" \
        -define png:color-type=6 "$tmp/$size.png"
done

cp "$tmp/256.png" "$here/com.idlefoundry.if20.png"
magick "$tmp/16.png" "$tmp/24.png" "$tmp/32.png" "$tmp/48.png" "$tmp/64.png" \
    "$tmp/128.png" "$tmp/256.png" "$here/IF-20.ico"

# ICNS: the "icns" header, then each image as a four-letter type, its length and its PNG.
python3 - "$tmp" "$here/IF-20.icns" <<'PY'
import os
import struct
import sys

tmp, out = sys.argv[1:]
entries = [
    (b"icp4", 16), (b"icp5", 32), (b"ic11", 32), (b"icp6", 64), (b"ic12", 64),
    (b"ic07", 128), (b"ic08", 256), (b"ic13", 256), (b"ic09", 512), (b"ic14", 512),
]
body = b""
for kind, size in entries:
    with open(os.path.join(tmp, f"{size}.png"), "rb") as f:
        data = f.read()
    body += kind + struct.pack(">I", 8 + len(data)) + data
with open(out, "wb") as f:
    f.write(b"icns" + struct.pack(">I", 8 + len(body)) + body)
PY
echo "Made the icons in $here"
