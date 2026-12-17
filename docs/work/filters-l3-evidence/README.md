D53's bounded study runs on the Linux workstation with ngspice 47, nice 19 and idle I/O priority.
Every simulator launch goes through scripts/ngspice.sh, which owns the four shared
slots and the shared timing lock. There is no CPU cap, fixed pause or time chunking.
The build target is ~/.cache/ms20-target-filters-l3, with four Cargo jobs.

The example filters_l3 prepares the two L3 decimal audio grids and the L3h window
from the retained D49 executable. It verifies that the current builder reproduces
every original body byte, including the source replays, cards and trims.
The 2 MHz member changes only the mixed source. The half-step member retains all
0.3 s replay knots and changes only the analysis endpoint and maximum step.
The default note reuses the complete retained control prefix and its exact setup.
Only its oscillator and filter groups are run, at L3 and the decimal replay rates.

The Python driver accepts only the five briefed cases in order and refuses repeats.
It records wait4 child CPU separately from the simulator's analysis-time counter,
and wall time includes slot admission. Each fixture, executable, log and raw plot
has its SHA-256 retained. Dense circuit decks and raw plots stay in ignored cache/.
The sources/ records retain original identities, logs, hashes and private cache paths.

The read-only example compares both hp_out and lp_out with the existing D40 code:
mid-swing rising-crossing periods, ten harmonics, and the period-aligned residual.
The ten harmonics use twenty cycles from 130.014 ms. The residual and period
measurements use 130.014 to 185.014 ms, as the original single-VCO study does.
Each output's own measured period is used for alignment and harmonic analysis.
D47's -55 dB residual, D40's 58 ppm and 0.1 dB targets apply without adjustment.
Envelope times belong to the unchanged upstream generators under D40; no filter
output envelope timing is claimed. A 240 ms proof does not prove the whole note.

RawValidationTests.test_raw_gate_rejects_nan_short_missing_nonmonotone_and_excessive_steps
rejects NaN, short files, incomplete endpoints, missing files, nonmonotonic times,
wrong vector counts and steps above the selected ceiling. Rust readback also
rechecks the tool, all file hashes, D31's log gate, every saved node and time step.
The note's oscillator readiness must pass before the filter fixture can be built.
No output-stage or VCA study, WAV export, solver promotion or full-chain reference
is included in this task.
