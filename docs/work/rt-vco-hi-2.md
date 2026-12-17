# Worker brief: the VCO cores with the reset as an event, then the pitch path

Written 2026-11-08 by the lead. Read the shared-machine rules, `docs/brief-realtime.md`, the last records of
`docs/decisions.md` (D100 to D116), `docs/work/rt-vco-hi.md` (the first brief, whose scope and
figures stand) and on `w/rt-vco-hi` its report and `docs/realtime/rt-vco-hi/` first. Then the
CA-72 (`~/Code/ca-72`, `git show github/main:`): `docs/circuit/numerics.md` ("Real-time
oscillator") and its oscillator code, for how the core's events are exact in time. The
transcription: `docs/circuit/vco1.md`, `vco2.md`, `keyboard.md`; D38 (the reset's resistances and
its 1.3 us discharge).

## The task

1. **VCO 1's core first:** the ramp in closed form between resets (its capacitor charged by the
   converter's current); the threshold crossing found within a sample from the closed form; the
   reset as an event whose duration and end state come from a **prepared map** (a fine offline
   solve of the reset devices as `w/rt-vco-hi`'s subtotal reads them, over the range of currents
   and conditions the keyboard and scales reach, made once a process or at build time), checked
   against ngspice's reset at several currents. No solve of the reset network while playing.
   Then the band-limited output (the CA-72's way, or cheaper and measured against it). Measure
   pitch against ngspice at C-1 to C-4 at every scale: **within 0.1 cent** (the brief).
2. **If that holds:** VCO 2's core the same way; then the exponential converters, the keyboard's
   CV, trigger and portamento, the waveshapers, PW, PITCH, the scales and MASTER TUNE, as
   `docs/work/rt-vco-hi.md` describes, with its fidelity matrix and guarded figures.
3. **The cost:** the whole pitch path within **0.6 us a 48 kHz sample**, worst block within 34 %,
   paced under the exclusive lock at a low load; a listening comparison on the local-network listening page.

Stop if VCO 1's core cannot reach 0.1 cent with the map, after finding why; or by the stop rule.
Count every attempt, the first included, in the three-experiment tally.

## Branch and rules

`git fetch origin && git switch -c w/rt-vco-hi-2 origin/w/rt-vco-hi` (keep its evidence). Your own
`CARGO_TARGET_DIR` (`~/.cache/ms20-target-rt-vco-hi-2`), nice 19, `ionice -c3`,
`CARGO_BUILD_JOBS=4`, ngspice only through the lab's runner, `TMPDIR` on your own scratch if `/tmp`
is short; the lead's files, parts, trims, cards, reference netlists, plugin-kit, `main`, other
branches and remotes untouched; no push, merge, download or audio device. Done when the path's
fidelity is tabulated and guarded, its cost measured and its listening comparison published, or
at the stop; fmt, clippy and `REQUIRE_NGSPICE=1 cargo test --workspace --no-fail-fast` in debug
pass (load-gated refusals said). Report in `docs/work/rt-vco-hi-2-report.md`, at most 40 lines.
Do not end your turn while a run you need is still going.
