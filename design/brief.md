# Wave 4 animated panels

Use the five approved orthographic IF-20 scenes for Brass Orrery, Exchange
Switchboard, Eastern Bloc v2, Deep-Space Freighter and Ligne Claire. Preserve
their materials, panel inscriptions and control locations. Derive sprites and
hit targets from the same scene coordinates. Keep the 37 physical jack IDs,
directions and host parameter bindings fixed across skin changes.

Integrate into the CPU editor with live patch cords, trigger, lamps, knobs,
switches, modulation, envelope and meter motion. Settings must remember the
panel. Reuse the live preset rail, menu, MIDI learn, ARP and LFO drawers.
Measure 120 animated frames per skin at 3840 and 1920 pixels wide. Target
p95 below 5 and 3 milliseconds respectively. Keep all animation off the
audio thread and use no per-frame workers.
