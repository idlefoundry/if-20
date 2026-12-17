# Brief: why ngspice stops the replayed filters, from its source

Written 2026-11-04 by the lead for one research worker. Read the shared-machine rules and the last records of
`docs/decisions.md` (D45 to D53) first.

## The question

The block chain's filter group (`w/block-chain`; the deck in `w/dyadic-grid`'s
`docs/work/dyadic-grid-evidence/` and `w/korg35-devices`'s
`docs/work/korg35-devices-evidence/cache/*/circuit.cir`) is driven by PWL replays with a knot
about every microsecond (audio) and every 10 us (control). At Gear order 2, reltol 1e-4, trtol 1
and a maximum step of 0.25 to 1 us, ngspice 47 stops with "Timestep too small ... trouble with
j2sk94-instance j_hp_ic9_q4". What is known:

- The collapse follows the simulated clock, not the circuit: delaying every replay by 20 ms left
  it at 125.03 ms (D51).
- On the decimal 1 MHz grid each collapse starts just after a power of two set by the maximum
  step: 62.62 ms at 0.25 us, 125.03 ms at 0.5 us, 250.01 ms at 1 us; at 2 us the run completes
  0.3 s.
- With every knot on an exact binary fraction (2^-20 s audio, 2^-17 s control), the 0.5 us case
  ran further and collapsed at 180.29 ms (D52).
- The reported step is always one-eighth of 1e-11 times the maximum step.
- ngspice's `filesource` failed the same way at tight tolerances in the TR-808 (its D20).

**Find the mechanism in ngspice 47's source**, `~/.cache/ms20-sources/ngspice-source/ngspice-47/`
(read only; never configure, build or install it): the transient loop (`src/spicelib/analysis/
dctran.c`), breakpoints (`cktsetbk.c`, `cktbkdum.c`), the PWL source's breakpoints and value
(`src/spicelib/devices/vsrc/`), the minimum step and how it is set, the order and step after a
breakpoint, and any comparison of times in units of least precision. Explain, with file and
line references, why the evidence above follows; say what you could not establish.

Then **propose cures within the project's control** (the deck, the options ngspice documents,
how the replays are written), ranked, each with the prediction it makes for the 0.5 us case. Not
a patch to ngspice, not a change to any part, card or tolerance.

You may confirm the mechanism with small synthetic decks (for example a resistor and capacitor
driven by a PWL source with knots every microsecond, run past a power of two), each under a
minute of CPU, only through `scripts/ngspice.sh` (it takes the machine's shared slots), at nice
19 under `ionice -c3`. Nothing heavier.

## Where

Your own checkout, on a new branch: `git switch -c w/ngspice-mechanism main`. Write
`docs/work/ngspice-mechanism-report.md` (at most 60 lines of plain prose, with the references)
and any synthetic decks under `docs/work/ngspice-mechanism/`; commit them. Don't touch anything
else, `main`, other branches, remotes, other repositories, the machine's settings or other
users' processes. No push, no merge, no download.
