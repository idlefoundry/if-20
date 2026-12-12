# Wave 4 layered export

The five approved scenes use panel units, measured from the top left. The
orthographic camera covers 3840 pixels across. The moving parts share the
plate's shader library, world, exposure and light rig. The plate retains knob
skirts and inscriptions. Patch leads and plugs belong to the editor.

Run `python -B art/blender/wave4/verify.py` in the checkout with Pillow. It
compares the host controls and jack directions against the scene, then projects
the mesh extents of each 160-pixel cell. This check can run without Blender.

On a single L4 with Blender 5.1.2 at `/content/blender/blender`, put these
scripts and scene files directly under `/content`. With Pillow and Matplotlib
available in the system Python, run `python -u export.py 4 5 6 7 8` there.
The script checks the OptiX backend, renders one plate and one atlas per
scene and rejects cell borders with nonzero alpha. Each ZIP contains a
metadata-free plate, transparent strip and the matching layout. The printed
SHA-256 covers the ZIP. Use the directory named by the scene's slug under
`crates/if20-plugin/vst-pack/wave4` for its three files.

The stack reserves 116 rows for the live preset rail. Its lower 900 rows use
the same transform for the output hardware and its control bounds. ARP and LFO
reuse the existing drawers at the new origin. The 37 jack positions are in
the main section, so changing drawers never moves them.

The Rust example accepts `bench`, `verify DIR` or `video`. For example, use
`cargo run --release -p if20-plugin --example wave4 -- bench`. It excludes
initial decode and first paint, includes patch changes and dirty conversion
to the output buffer, and reports nearest-rank percentiles. The video mode
uses deterministic input at 60 frames per second and writes raw BGRA pixels
to standard output.
