# Proposal: observe rejected solver iterations

Prepared 2026-11-05 after the joined-startup audit through e113cc2.
Status: approved by the owner on 2026-11-05 ("yes, proceed"), as D67 records.
The limits below are the approved scope; the worker brief is solver-observation.md.

## Why the previous observation cannot answer the remaining question

The single permitted saved-state diagnostic reproduced every original accepted
voltage and time bit for bit. Q17 entered inverse cutoff near 2.4 us, long before
the 0.578 ms collapse. At tiny steps its integrated charge currents become
roundoff-sensitive. These are observed facts; the first cause of contraction
remains unknown because rejected Newton iterations are not saved in the rawfile.
The approved source exposes compile-time STEPDEBUG, but the audit found no
runtime switch for the needed native JFET rejected-iteration history.

## Requested exception and exact limits

Permit temporary diagnostic builds from the already approved cached ngspice 47
source. Work only in a separate copy under ~/.cache/ms20-solver-observation.
The approved source cache and installed simulator remain untouched. No downloads,
packages, installation, system settings or changes to the reference simulator.
Retain the source provenance, build configuration, compiler flags and binary hashes.
If a required dependency is absent, stop rather than installing it.

Build an unmodified baseline and a twin with observation-only logging. Commit the
logging diff before using it. The diff may report the existing Newton/truncation
rejection branches, iteration number, step/order/Gear coefficients, nonconvergence
and limiter flags, predicted/evaluated currents and existing error thresholds.
It must not change electrical equations, state updates, return values, comparisons,
tolerances, iteration limits or the deck's circuit, startup and solver settings.
Log the first rejection and following contractions, not only the final abort.

Allow at most two diagnostic transients: one with the unmodified research build,
then one with its logging twin if the baseline reproduces the retained failure.
Both run the unchanged retained joined-L3 deck via scripts/ngspice.sh with its
existing NGSPICE executable override, four slots and shared timing lock. Builds
and runs use nice 19, idle I/O and at most four build jobs on the Linux workstation.

Require the research baseline and observed run to preserve the retained accepted
time/state sequence and failure. A build or logging mismatch stops the study;
it does not justify more trials. Separate compiler/build effects from device
behaviour. No missing measurement or zero process exit may be called a pass.

The report must identify the initiating rejection path and distinguish it from
later cancellation, or state why the evidence remains inconclusive. No numerical
fix, new model, full note, accepted reference or audio export is authorized.
The lead reviews the evidence and any proposed remedy. No automatic retries.
