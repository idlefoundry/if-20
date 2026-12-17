# The legato line, the keyboard at device level against ngspice (rt-vco-hi-2, 2026-11-09)

`sequence.txt` at portamento 0.3, after 1 s at rest (times from then): key 12 from rest, legato up
to 16, 19 and 24, down to 12, released, 36 from rest, legato down to 0, then 13 and 14 two
milliseconds apart. `l03.cir` (`examples/sequence_deck.rs`) ran on the Linux workstation (`scripts/ngspice.sh`);
the offline device-level run is `examples/keyboard_play.rs` on the Linux workstation. Compared by
`scripts/realtime/compare_line.py` (`device-vs-ngspice-linux.txt`).

ngspice's operating point leaves the floating C6 at -2.86 V at rest, the powered-up offline run
near 0 V; the difference decays only while J23 conducts, so the CV agrees within 1.36 mV from
1.0 s and within 0.06 mV by the end. The hold's releases agree within 0.5 to 5 us once C18's
100 ms memory of the start has decayed (87 and 12 us at the first two legato changes), the 138.75 ms
hold after the three-octave fall included; the trigger's edges within 0.24 us. The same deck on
the Windows machine gave the first trigger edge 55 us later (a different operating point at
rest); the record is the Linux workstation's.
