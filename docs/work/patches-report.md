Completed on w/patches in the assigned worktree, on the Linux workstation, 2026-10-07.
The jack inventory covers J1 through J35, with crop coordinates in panel.md.
Typed cables remove exactly the nine drawn switched normals and join the tip nets
through D16 contacts. Connected auxiliary sections enter the voice transitively;
VCO1's noise selector also brings in the existing seeded noise section.
The permanent J9, J15 and J22 connections are retained, including EG1 to MVCA.

Fourteen manual patches retain all knob readings, chosen fractions, selectors,
cables and source pages. The ten sound charts, Normal Setting and three page 12
examples each completed a bounded 25 ms D28 gate with unchanged solver settings.
The first fourteen gates used 113.55959 analysis CPU seconds in total on the Linux workstation.
Their exact decks, logs and settings are retained in patches-gates; native rawfiles
remain local and ignored. The sample-and-hold gate was slowest, at 22.96290 CPU s.

Proposed A28 is a generic two-decade A-taper law, with 0.090909 at dial 5;
all fourteen patches depend on it. The lead should review and number it.
The Organ's +3 drawing conflicts with its +5 text; the S/H drawing conflicts
with its EG1/EXT text. The data follow the drawings and retain both disagreements.
The UFO's C6 is still -0.251427 V at 20 ms with PORTAMENTO 10, so convergence
does not establish its settled previous-note state or readiness for full rendering.

The reference plan lists 88 notes and each note's length and r T_i CPU formula.
It covers continuous controls, selectors, four C keys, the fourteen patches and
both momentary-trigger states. It explains default reuse and deferred coverage.
At r = 320, the illustrative total is 12.28 CPU hours; the 4 s allowance gives
31.29 CPU hours under that common rate. Patched rates and startup need measurement.

Formatting and clippy with warnings denied passed. REQUIRE_NGSPICE=1 debug
workspace tests passed: 129 passed, zero failed, one existing slow calibration
test ignored. patches-fmt.log, patches-clippy.log and patches-workspace.log record
the required checks' results.
The first workspace attempt refused Horn when load exceeded 24; its log is kept.
Tests now run or validate a machine/version/deck-addressed native cache, checking
logs, finite complete vectors, measurements and hashes; mutation guards pass.

For the circuit-plugin skill: on 2026-10-07, the UFO gate showed that maximum
portamento needs measured held-note settling beyond D28's fixed 20 ms start;
short convergence gates must retain C6 evidence before any reference-note claim.
