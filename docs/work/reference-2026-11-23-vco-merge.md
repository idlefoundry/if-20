# Task: merge `w/rt-vco-hi-2` into the reference-build line, then the VCO models on `REFERENCE_2026_11_23` (worker brief)

Branch `w/reference-2026-11-23-build`, worktree `~/Code/ms20-circuit-w-reference-2026-11-23-build` on the Linux workstation. This
continues from fc3ac54. The owner approved this merge on 2026-11-24 ("merge w/rt-vco-hi-2 in here"). It's a local
merge only: never push, never merge into any other branch, and don't touch `w/rt-vco-hi-2` itself.

## Read first

- the shared-machine rules and `docs/brief-realtime.md` (binding);
- `docs/work/reference-2026-11-23-realtime-report.md`: the real-time task before you. It made the build a
  parameter (`ms20::calibration::Calibration`) and added `hi::pw`, the PW reference from the build's parts;
- `w/rt-vco-hi-2`'s own reports and its part of `docs/realtime/` (read them with `git show w/rt-vco-hi-2:<path>`
  before merging). It holds 73 commits of VCO HI models, last 2026-11-09, from merge base 23c1133.

## Part 1: the merge

`git merge w/rt-vco-hi-2` into this branch. A trial merge shows the code merging cleanly and three conflicts:
`docs/realtime/cost.md`, `preview/listening/index.html` and `scripts/publish-listening.sh`.

- Resolve each by understanding both sides. Keeping both hunks is right for lists and tables of separate entries,
  and wrong for logic or one figure measured twice.
- For the listening page and its script, keep every entry both sides added, and make sure the script still runs.
  Don't publish anything for this part.
- After merging, look for things that now compete: two definitions of one model, two PW reference paths, or a
  VCO model that fixes a build or trims as a constant where this line now takes a `Calibration`.
- Commit the merge with a message that lists how each conflict was resolved.

## Part 2: the VCO models on the new build

1. **Route the VCO models' build through `Calibration`,** as the real-time task did for the filters and EG2, with
   no constants left.
2. **PW reference.** The real-time report says the VCO branch's PW reference reads R10, R11, VR9 and R12 directly.
   On `REFERENCE_2026_11_23` it must take the PWM IN normal (R10 402 kΩ, VR9's top at about 2.767 V) by calling
   `hi::pw` or reading `PwmIn.normal`. Without it, VR9's top sits near 0 V on the new build. Prove the 2026-11-06
   render is unchanged, bit-identical where the real-time task proved that for its blocks.
3. **Re-verify every VCO HI model against ngspice on both builds,** with the figures and tolerances of its own
   acceptance (D117–D120 and the branch's reports). The new build changes these parts for the VCOs:
   - R55 at 36 kΩ (VCO 2 PITCH range);
   - R69 at 19.8 kΩ (VCO 2 pulse);
   - the measured PW, PITCH and depth tapers;
   - the PW normal.

   Record any bounded shortfall with its evidence, the way the real-time report did.
4. **Cost.** Re-time any costed VCO path you change, under the exclusive timing lock with `uptime` before and
   after, and compare against cost.md.

## Out of scope

The KLM-307 VCA HI model and the default switch (the next task; the owner wants them together), the plug-in, a
user-facing PWM IN, the FM switch, `docs/decisions.md`, `docs/work/STATUS.md`, pushing, and listening-page
publishing.

## Limits, checks, stopping, delivery

the shared-machine rules and the real-time brief's rules are binding.

- Work at nice 19 under ionice with CARGO_BUILD_JOBS=4 and your own small CARGO_TARGET_DIR, deleted at the end.
  /home is near full, so check `df`.
- ngspice only through the slots. Run timing under the timing lock. Kill only your own PIDs. Open no audio device.
- Never search `~/Code` broadly, and never read, list or search `~/Code/DAW-v2`, `~/Code/daw-scratch` or
  `~/Code/daw-corpus-*`.
- The worktree's `target/` isn't yours. Note that the lab tests write their ngspice cache there; that's known.
- Checks: `cargo fmt --all -- --check`, clippy `-D warnings`, and `REQUIRE_NGSPICE=1 cargo test` in debug for `ms20`,
  `ms20-circuit` and `ms20-lab`. Report which tests failed only on the load guard.
- Two ms20 tests that share one ngspice deck can race on the cache (the last task fixed one case). If you see it,
  report it, don't loosen it.
- Every new check must be seen failing with its feature broken.
- Stuck rule: three experiments in a row with no identified cause, or two hours on one failure, means stop that
  part and write it up. If the merge itself turns out to need a decision (for instance, two incompatible VCO PW
  designs), stop before committing it, run `git merge --abort`, and write the question.

Write `docs/work/reference-2026-11-23-vco-merge-report.md`:

- the merge and each conflict's resolution;
- what competed and how it was settled;
- per VCO model: figures on both builds, and pass or bounded shortfall;
- cost changes;
- questions.

Finish with the commit hash, the exact check commands and their results, and the machines used.
