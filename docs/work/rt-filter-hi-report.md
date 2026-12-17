The REV 1 filter candidate is rejected at the cost gate. The task stops here.
It is on w/rt-filter-hi, based on real-time commit 430ffb4, in this worker's checkout.
Commits 6761b4b and 182fbf4 add the prototype, benchmark and ngspice regression tests.
This report's commit adds the evidence, tighter Jacobian guard and listening preview.

The circuit data supplies every part, trim and device card. Nine devices remain nonlinear:
the four Korg35 signal transistors, four PEAK diodes and Q19, with their charges.
The remaining devices are linearised at the operating point; 20 of 43 modes are folded.
This reduced shared-engine prototype is not a completed solve using the circuit's structure.
Controls are held at preparation; moving controls and state transfer remain unfinished.

Two consecutive paced passes on the Linux workstation, 48 kHz and 256 frames, nice 19, idle I/O,
under the exclusive lock, give default medians 7.365 and 7.400 us a sample,
and LP 7/PEAK 7 medians 8.359 and 8.371 us, against the 1.2 us slice.
The larger medians are 6.17 and 6.98 times the slice; worst blocks are 3.126 and 3.472 ms.
Both CUTOFFs and PEAKs 10, drive 2, hits a Newton cap at 15.9375 ms and returns an error.
An earlier run with heavy DAW contention is excluded; background apps remained open.

At HP 0/PEAK 0 and LP 7/PEAK 7, drive 1, harmonics 1 to 20 against fresh ngspice 47
are within 0.036142209 dB at LP OUT and 0.033465167 dB at SIGNAL OUT, with regression guards.
The selected device Jacobians differ by at most 4.846501e-6, guarded at 6e-6.
The remaining resonance grid, self-oscillation, VCA law and moving controls are unqualified.
The measurements and their ceilings are in docs/realtime/fidelity.md and cost.md.

Fmt and workspace clippy pass. All nine ms20 tests pass in debug with REQUIRE_NGSPICE=1.
The required workspace test exits 101 at the untouched retained manual-patch deck-hash test:
135 passed, one failed, one ignored before Cargo stopped. Its failure and evidence are retained.
Changing that reference evidence is outside this task; no reference or solver tolerance moved.

The recommendation is to keep this candidate out of HI and review a new bounded brief for
a solve using the filter circuit's structure. These figures do not prove every model impossible.
A larger CPU slice alone would not qualify the approximations or the capped high-PEAK path.
The labelled diagnostic A/B is at https://[local-host]:8443/rt-filter-hi.html .
It was staged with publish-listening.sh and its page, hashes and audio checked from Windows.
No push, merge, download, audio device, other repository or machine setting was touched.

For the circuit-plugin skill: time only the output decimators the production path uses.
