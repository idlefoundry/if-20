The block chain is implemented on w/block-chain, but the reference remains incomplete.
All runs were made on the Linux workstation with ngspice 47, Gear order 2, nice 19 and idle I/O priority through plugin-kit-spice.
The four groups retain all thirteen voice sections, the ring's internal loading, the shared filter rail and headphone loads.
Every cut is an ideal inline PWL source with every accepted upstream point, and an explicit drawn passive load upstream.
The exact netlist and replay hashes, solver, machine and simulator version identify each cache entry.
Completed caches revalidate the executable deck, log and native plot; failed decks are retained without rerunning.
Group construction, native replay, D40 comparison, cache validation, diagnostic WAV export and CLI commands are supplied.
docs/circuit/block-chain.md records every cut, source impedance, passive load and omitted active branch.
docs/circuit/convergence.md contains the current tables and preserves the first two studies as history.
Compact records and logs are in docs/work/block-chain-study; dense decks and rawfiles remain in its ignored local cache.
Control envelope timing chooses L1, reltol 1e-3, trtol 7, maximum step 2 us, with a passing 1 us proof.
Its largest baseline error is 0.022767 percent and half-step error 0.012401 percent, below 0.1 percent.
Oscillators choose L3 for preview, reltol 1e-4, trtol 1, maximum step 2 us, with passing start guards.
Their residual is -56.591 dB; no independent reference candidate reaches -60 dB, so no half-step proof was added.
The default L1 filter run collapsed at 251.535 ms, as did single-VCO L1 and L3, without an identified cause.
The three-experiment stop rule was enacted; no tolerance, part, trim or device card was changed in response.
The driver had already advanced to its next prescribed pair before the worker observed the third failure.
L3q also collapsed at 70.3806 ms; L3h was cancelled at 22:11:09 UTC after exact own-PID checks.
L3e, L5 and L6 filters were not started; every output rung lacks a complete native filter input.
The lead should preserve this stop and commission a bounded investigation of the filter replay failure before further runs.
Both whole L1 runs completed, but whole and chain L1 oscillators fail start guards, confounding loading and reset jitter.
VCO period differences are 359.106 and 1063.709 ppm for default and 348.835 and 178.147 ppm for single VCO, above 58 ppm.
Envelope time differences are at most 0.047223 percent, within 0.1 percent.
Single-VCO mixed-stage harmonics differ by at most 0.076125 dB, with -20.035274 dB residual; final-output measures are unavailable.
The exponential-control cut omits matched-pair base current and shifts 5.341 uV across its 98.08 ohm source resistance.
The implied 54.5 nA agrees with the default range-current estimate of 55.2 nA; its approximately 208 ppm current effect exceeds D40.
A derived linear base-current load is proposed for the lead; no correction was simulated.
Control and oscillator preview constants record only the available choices; CUTS_VALIDATED remains false.
The selected-settings chain note command remains a gap; the normal 0.5 s held note and 1 s tail were not run, and no WAV exists.
Debug fmt, clippy with warnings denied, and REQUIRE_NGSPICE=1 cargo test --offline --workspace pass.
There are 154 passing tests, including seven new chain tests; one pre-existing full factory-calibration rederivation test is ignored.
An initial recording-provenance failure was corrected without changing measurement calculations or recording files; exact regeneration passes.
Nothing was pushed or merged; parts, cards, trims and lead-owned records are untouched.
For the circuit-plugin skill: native accepted-point replay can still collapse when isolated analytic fixtures solve; whole-chain validation and start guards remain necessary.
