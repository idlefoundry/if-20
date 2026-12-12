# Waterfall Radio and Subway Interlocking

These editor panels adapt the approved front elevations to the IF-20 host manifests.
The camera is an orthographic copy stand. One design unit is one pixel at native width.
The upper manual, 37 sockets, five pilots, preset rail and output drawer retain their
native registration. Both skins use the existing ARP and LFO drawers, settings, preset
browser and wheel controls. Patch cords are entirely live.

* Waterfall uses bookmatched walnut, striped veneer, oxblood and caramel resin, ivory
  piano keys and a double amber tuning scale. Two lances share a shaft. Each stops
  at its own engraved graduations. The stereo eye uses the output signal.
* Interlocking uses enameled steel, machined hex nuts, black phenolic, crimson handles
  and stepped glass lenses. Follow the two oscillator branches into the mixer, through
  the high and low passes to the amplifier, output and two monitoring sockets.

The plate keeps stationary contact shadows and unlit glass. The strip carries the
rotary hardware and switch travel. Live displays, lamps, indicators and all edits
belong to the software compositor.

## Build and inspect

The checked-in exports use Blender 5.1.2, an Apple M4 Pro Metal device, the macOS
system fonts, Python with Pillow, NumPy and Shapely 2.1, 48 samples for the plate
and key bank, and 32 for the strip. Set `BLENDER` to the Blender executable.
Run `python -B art/blender/pack_layers.py deco --render`, then repeat for
`subway`. Each invocation removes its work directory before returning. Omit
`--render` to validate existing layers without Blender.

The last 128 rows of artwork after the visible face hold a second exposure of the
pressed rail keys. The compositor extracts them on load. A 160-pixel cell uses a
72-pixel rotary radius, with 49 angles over the engraved travel or one angle per
selector position. RGB values are rounded to the nearest multiple of four and
clamped to 255. Alpha is preserved exactly.

## Exercise the editor

Select either cabinet with the example's environment filter. These commands
exercise the same software renderer and output conversion as the editor.

```sh
export IF20_THEME=if20-deco-waterfall-radio
cargo run --release -p if20-plugin --example wave4 -- bench
cargo run --release -p if20-plugin --example wave4 -- verify proof
cargo test --release -p if20-plugin --example wave4
```

Use `if20-subway-interlocking` for the other cabinet. The benchmark starts
after first paint and times 120 frames at 3840 and 1920 pixels wide. It
includes stereo analysis, display motion, dragging two loose leads, placing
and removing connections, painting and writing the scaled buffer. Verification
compares each native raster and each scaled buffer with a full repaint. The
example test covers both cabinets without saving images. The workspace also
checks the seven panels at six checkpoints each.

With a single cabinet selected, `video` writes eight seconds of raw 60 fps
BGRA to standard output. The radio measures 1920 by 1700 and the switchboard
1920 by 1200. The silent example uses repeatable control and signal sweeps.
In the editor the needles follow the cutoff settings, modulation offsets and
filter CV of an active voice. Each stereo spectrum bin takes the larger
channel magnitude. The track lights indicate activity from the gate, mixer
levels, drive, filter settings, envelope, peak and measured stereo output.
Intermediate lights are indicators derived from these values.
