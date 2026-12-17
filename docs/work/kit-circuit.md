# Worker brief: the TR-808's circuit engine moves into plugin-kit as `plugin-kit-circuit`

Written 2026-11-07 by the MS-20's lead (D102). One bounded task of at most a working day, in a
worktree of `~/Code/plugin-kit` on a branch of its own.

## The task and why

The owner: "make sure you're not building the same tooling that might exist in our other emulator
projects", and, asked where shared real-time circuit tooling should live, "a)": a new plugin-kit crate.
Three plug-ins each keep a private solver; the most complete is the TR-808's engine, which turns a
transcription's typed parts into a real-time model (the network's node equations, the operating point,
the state space and its reduction, the stepped and live engines). Move it into the kit, **unchanged but
for its names and its boundary with the circuit**, as the kit moved its other pieces (read
`docs/decisions.md` K1, K-POOL and K-SKIN-PACK: "its code unchanged but for its name"). The MS-20 will be
its first new user; the TR-808 switches to it in a later task, which proves it bit-identical.

## Read first

- plugin-kit: `README.md`, `docs/decisions.md` (K1, K2, K-POOL, K-SKIN-PACK), the workspace's
  `Cargo.toml`, an existing crate for the house layout (`crates/plugin-kit-pool`).
- The source to move, read only: `~/Code/<tr808-plugin>` at branch `plugin`, commit `a1a0a9c` (the TR-808
  plug-in; its newest engine, with the performance rounds of its D131 to D136):
  `crates/<tr808-plugin-engine>/src/{la,dev,net,dc,ss,red,run,fast,live,over}.rs` and `crates/<tr808-plugin-engine>/src/live/`, and
  what they take from `crates/<tr808-plugin-circuit>` (`part.rs`'s parts, kinds and tapers, `devices.rs`'s
  parameter types, `sim.rs`'s helpers). `<tr808-lab>/crates/<tr808-old>` is the older copy: don't use it.
  The TR-808's `docs/decisions.md` and `docs/realtime/` explain the engine.
- The skill `circuit-plugin`: `references/realtime-model.md`, `references/repo.md`, `references/conduct.md`.

## What to do

1. A crate `crates/plugin-kit-circuit` in the kit's workspace, GPL-3.0-or-later like the rest, holding
   the engine's generic modules from the engine crate: the linear algebra, the devices' equations, the network,
   the operating point, the state space, the reduction, the stepped and fast runs, the live engine, the
   oversampling. Keep each module's code as it is; change only what the boundary below needs and the
   crate's own names. Keep the `prof` feature and any run-time CPU dispatch the engine has.
2. **The boundary.** The engine must not depend on any instrument's crate. Move into the kit, as the
   engine's own types, what it reads from `<tr808-plugin-circuit>`: the parts and their kinds and tapers, the
   device parameter types (BJT, diode, JFET, op-amp, OTA, Schmitt trigger, comparator) and the helpers
   in `sim.rs`; generalise only what names one instrument (for example a section enum: a string or a type
   parameter), and say in the record how an instrument converts its parts. Where a constant or helper is
   the TR-808's own circuit, leave it out and say so. The MS-20's `crates/ms20-circuit/src/part.rs` and
   `devices.rs` (in `~/Code/ms20-circuit`, read only) follow the same format: check that they convert
   without loss and note any field they lack or add.
3. Move the engine's own unit tests with it (those that don't need the TR-808's circuit), and add a test
   that builds a small generic network (an RC, a diode clipper, a BJT stage) through the moved pipeline
   and checks it against its analytic or closed-form result.
4. A record `K-CIRCUIT` drafted in your report (the lead writes it into `docs/decisions.md`), in the
   kit's style: what moved, from which commit, what changed and why, what was left out, how an
   instrument uses it, what was tested and what not.
5. `README.md`'s table gains the crate's line.

## Done when

- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and
  `cargo test -p plugin-kit-circuit --all-targets` in debug pass in your worktree.
- A diff of each moved module against its engine-crate source shows only names and the boundary
  (`docs/work` doesn't exist in the kit: put the diff summary in your report).
- Your report, at most 40 lines of plain prose (what was done, the evidence, what failed, the commits,
  and proposals, including what the TR-808's switch and the MS-20's first use will need, and the draft
  K-CIRCUIT), written to `~/Code/ms20-circuit-w-realtime/.lead/kit-circuit/report.md` (the lead's working
  folder, outside git; the only file you write outside your worktree) and repeated as your final message.
  Nothing of the report goes into the kit's repository.

## Rules

- **Commit as you go** on your branch; nothing left uncommitted at the end.
- **Don't touch** plugin-kit's `main`, `docs/decisions.md` (draft K-CIRCUIT in the report), other branches,
  any remote (no push, no pull request, no merge), and no other repository: `<tr808-plugin>`, `<tr808-lab>`,
  `ms20-circuit`, the CA-72, the SY-1 are read only.
- **The machine is shared:** `nice -n 19 ionice -c3`, `CARGO_BUILD_JOBS=4`, your own `CARGO_TARGET_DIR`
  (`~/.cache/target-plugin-kit-circuit`); kill only your own processes, by exact PID, after reading their
  command lines. No ngspice is needed for this task. Never spin a thread; open no audio device.
- **Don't read** `~/Code/DAW-v2`, `~/Code/daw-scratch` or `~/Code/daw-corpus-*`.
- **The stop rule, strictly:** three experiments in a row without an identified cause, or two hours on one
  failure, or anything outside this task: stop, commit, and write the report.
- **Write plainly:** whole sentences, no run-together numbers or abbreviations, no invented acronyms. The
  kit is public: no trademarks beyond the instruments' names as facts, no private paths in its files.
