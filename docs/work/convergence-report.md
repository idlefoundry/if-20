Main is merged at ca06896, including the lead's converter decision D39.
The converter test now asserts the six fixture points through 1000 Hz, the highest passing candidate among 1000, 1050 and 1100 Hz.
The 1 mV guard, 200 ms wait, integer-cycle windows of at least 100 ms and three cycles, cards, parts, trims and options are unchanged.
The new test is esp_converter_tracks_settled_points_below_the_manual_cv_ceiling; the expected pulse counts and other guards stay intact.
It no longer asserts 1150 Hz or the earlier 99% coverage of the manual's voltage ceiling. No point is dynamically omitted at runtime.

The 1000 Hz mean changes by 0.416106 mV between the final windows and passes.
The 1050 and 1100 Hz probes complete normally but miss the same guard, changing by -1.049800 and 1.805920 mV.
Both new traces use the Linux workstation's ngspice 47 through the kit, with a 600 CPU-second limit, nice 19 and ionice class 3.
They cost 61.491 and 58.483 child CPU seconds, accepting 322925 and 327873 points. The 1000 Hz trace is reused and revalidated.
Their decks, logs, means, extrema, cache keys, hashes and CPU accounting are in docs/work/esp-d39/.
These probes select a fixture endpoint; no continuous physical tracking limit is inferred.

The 1150 Hz result is reported as a finding in docs/circuit/esp.md using the existing two-second trace.
Its later means range from 8.413430680 to 8.423010787 V; adjacent 100 ms windows differ by up to 8.176168 mV and still by 2.027549 mV at the end.
The 308.325 CPU-second trace and its 22.824536 percent rejected fraction remain documented in docs/work/esp-settling/.
The current asserted table in esp.md now uses D38's measured values, and the higher missed probes are explicit.

Formatting and Clippy pass. REQUIRE_NGSPICE=1 cargo test --offline --workspace --no-fail-fast passes in debug: 107 passes, zero failures, zero ignored.
All 31 device tests, the actual D28 voice gate, every other suite and both doc-test targets pass.
The wrapper preserves existing lower CPU limits, including the voice gate's 120 seconds; it caps other simulator processes at 600 seconds.
The full log and check record are in docs/work/esp-d39/. The worktree is committed and clean; work stops here.
Calibration and the convergence study's restart remain the lead's next work after the calibration merge.
