# Real-time fidelity

## REV 1 filter cost-first candidate, 2026-11-08

**Status: rejected at the cost gate.** This is a fixed-panel prototype, not an accepted HI
quality mode. Its circuit reduction and measured cost are in [cost.md](cost.md#hi-the-rev-1-filters).
The results below qualify one native-rate smoke comparison only.

The reference is ngspice 47 on omarchy, through the lab's `filters::deck_with` for HP, LP and
the default VCA, at `Build::REFERENCE_2026_11_06` and `Trims::REFERENCE_2026_11_06`. The bench's
input is replaced by the calibration's repeating drive, as `filter_drive` does. The period
fixture and provenance are in `crates/ms20/tests/fixtures/rt-filter-hi-period.*`.

The case is HP CUTOFF 0, HP PEAK 0, LP CUTOFF 7, LP PEAK 7, VOLUME 10, drive scale 1, with the
VCA held at 5 V. Both runs last 0.45 s. The last 0.2 s, excluding 0.1 ms at either end, is
interpolated at 400 kHz and measured with a Hann window at harmonics 1 to 20 of 259.8415 Hz.
This follows `scripts/realtime/compare_drive.py`; the Rust test independently implements the
measurement. The candidate is measured at 192 kHz before decimation. The drive's own error
shows the comparison's interpolation floor; it has not been subtracted from either output.

| Measure | Found | Regression ceiling | Named test or gate |
|---|---:|---:|---|
| Drive, largest absolute harmonic error | 0.020945131 dB | 0.024 dB | `lp_seven_peak_seven_drive_one_has_bounded_harmonic_error_against_ngspice` |
| LP OUT, largest absolute harmonic error | 0.036142209 dB | 0.041 dB | Same test. |
| SIGNAL OUT, largest absolute harmonic error | 0.033465167 dB | 0.038 dB | Same test. |
| Capped solves in that comparison | 0 | 0 | Same test, including the rounds counter. |
| Selected nonlinear devices' Jacobians, largest scaled entry error | 4.846501e-6 | 6e-6 | `selected_device_jacobians_match_central_differences` |
| Both CUTOFFs and PEAKs 10, drive 2, capped solves | 1 | 0 required | Failed. `high_cutoff_peak_ten_is_rejected_at_the_solver_cap` enforces rejection, not acceptance. |

The Jacobian test uses central differences at the operating point and with both controls
shifted by +/-20 mV, with a 10 uV difference step. It divides each error by the larger of the
analytic entry's magnitude and a 1e-10 S or 1e-17 F floor. These are device Jacobians; a separate
finite-difference check of the kit's assembled Newton matrix has not been added here.
`filter_fidelity_measurements_reject_short_nonfinite_and_silent_inputs` checks the scorer's
failure paths and a known sine. Missing ngspice is fatal with `REQUIRE_NGSPICE=1`; version 47,
finite complete vectors, window coverage and zero accepted solver caps are required.

The resonance frequency/level matrix at CUTOFF 0, 2, 4, 6, 8 and 10 and PEAK 0, 7 and 10,
self-oscillation pitch, the VCA gain sweep, other drive levels, the complete decimated
response, and moving EG2/MG controls remain unqualified. No Reference resonance, pitch or
linear-network tolerance is claimed. Control changes currently require a new preparation;
state-preserving control-rate updates and their cost are unfinished. Bias/buffer linearisation
and algebraic folding of fast modes are explicit approximations, not certified exact networks.

## Checks and evidence

Fmt and `cargo clippy --offline --workspace --all-targets -- -D warnings` pass. All nine
`ms20` tests pass in debug with `REQUIRE_NGSPICE=1`. The required
`REQUIRE_NGSPICE=1 cargo test --offline --workspace` exits 101 at
`retained_manual_gate_records_match_every_current_deck_and_complete_all_14_runs`:
the retained deck hash is `240d4b35975c5f9300fbde917ab1f943a8e41285387c3723362cd289ab341e00`,
but the current deck hashes to `e3adf0d676f44c7df318031c6a83e85ecbeb0d3429c719991fc7b99bc7096130`.
Cargo stops there after 135 passes, one failure and one existing ignored test; later binaries
are not certified by this run. The test, its inputs and the two reference crates are unchanged
from this task's base `430ffb4`. The failure is outside this worker's scope; no reference
evidence or tolerance was changed. See [the retained evidence](rt-filter-hi/README.md).

Reproduce the new fidelity checks with:

```sh
REQUIRE_NGSPICE=1 cargo test --offline -p ms20 --test hi_filter -- --nocapture
```

The [private listening page](https://[tailnet-host-redacted]:8443/rt-filter-hi.html) has a
labelled diagnostic A/B at this one setting, using the same native outputs. The files repeat
fifty measured periods to three seconds, remove DC, resample to 48 kHz and apply one shared
gain and end fades. They are not whole voice or production-decimator renders. The page,
records and both audio files were fetched and their hashes and PCM headers checked from
the Windows machine, `DESKTOP-KHN6H8K`, after staging with `scripts/publish-listening.sh`.
