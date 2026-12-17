# Power task report

Completed on the Linux workstation, 2026-10-07, on w/power. No downloads, pushes, merges or changes to protected files were made.
The TR-808 shape now supplies Part, Kind, Parts, four boards, eighteen sections, panel controls, trims, node namespaces and generated netlists and tables.
Only the supply is filled. Unfilled sections fail explicitly; Korg35 instances retain separate local names and drawing references.
All fifteen drawn supply items are typed: twelve electrical parts and the fuse, switch and transformer as excluded boundary records.
The drawing, archive second reading, aggregate parts list and cached regulator-sheet hashes were checked; the generated table is tested part for part.

The drawing labels the reservoir +18 V and gives no secondary RMS voltage. The bench infers 13.5 V RMS per half, rather than treating +18 V DC as 18 V RMS.
The lead's first voice operating-point snapshot supplies the 84 mA, 12 mA and 3 mA resistive loads. This worker did not re-run or touch the voice builders.
All four cases, 50 and 60 Hz with C23 at 1000 and 10000 uF, settled by 400 ms and were measured for the further 200 ms.
Outputs are about +15.002 V and -15.003 V. Positive raw ripple is 0.676 to 0.806 V peak to peak at 1000 uF, and 0.069 to 0.082 V at 10000 uF.
Full DC, ripple amplitudes, troughs, headroom, provenance and netlist hashes are in docs/circuit/power.md and power-results.json.
C23 remains open. The 50 Hz, 1000 uF positive trough is 17.485 V, below the sheet's 17.5 V line-test range; ripple rejection also extrapolates beyond its positive sheet bias range.
The lead should review the secondary inference and merge the eight numbered assumptions. The regulated ideal rails are supported for this model load; raw ripple's VCO effect remains unqualified.

The initial clipped pass-current source failed DC stepping because its limiting branch had no useful output slope. A series pass element and finite current-limiting resistance fixed that cause.
The positive foldback model with a 1.5 A ideal constant-current DC fixture could select its low-output branch. A nominal-output nodeset selects regulation; the resistive supply bench needs no hint.
The initial guard also mishandled binary-rounded 600 ms and later rejected the shared parser's valid AC real components. Endpoint arithmetic and validation of both real and complex vectors were fixed.
Solver tolerances were never tightened. No unresolved convergence failure remains.

Eight separate positive-regulator mutations failed the named sheet assertions and were restored individually, using fresh caches.
The voltage mutation gave 16.003973 V outside 14.4 to 15.6 V; the dropout mutation gave 1.506093 V outside 1.98 to 2.02 V.
The line mutation gave 40 mV outside 3.92 to 4.08 mV; the load mutation gave 120 mV outside 11.76 to 12.24 mV.
The ripple mutation gave 40.075652 dB outside 69.8 to 70.2 dB; the peak-current mutation gave 3.385333 A outside 2.352 to 2.448 A.
The short-circuit mutation gave 1.600015 A outside 1.176 to 1.224 A; the quiescent-current mutation gave 9 mA above the 8 mA maximum.

Final debug checks passed: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; REQUIRE_NGSPICE=1 cargo test --workspace.
Cargo ran offline with four build jobs, this worktree's target directory, nice 19 and idle I/O priority. All 25 existing device tests and nine power tests passed.
A fresh-cache reproduction of all four cases on 2026-10-07 matched the checked-in JSON byte for byte. Source images and raw simulation caches remain outside git.

Commit 7ec527f adds the typed foundation, supply transcription, regulator models, bench and initial qualification tests.
Commit 1558680 records the results, source and model limits, strengthened guards, readable generated table and mutation evidence.
The commit containing this report records the final validation and handoff; the branch is left clean for the lead's review.
