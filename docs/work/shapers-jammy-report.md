# VCO shaper references on Ubuntu 22.04

Both failures from Linux job 146318421588 reproduce on legion in the Ubuntu 22.04 container.
The container uses the MG lane's ngspice 47 build, made with GCC 11.4.0, `CFLAGS="-m64 -O2"`,
`LDFLAGS="-m64"`, `--with-x` and `--enable-cider`. Legion's native Arch ngspice 47
is the second build. Both builds select SPARSE 1.3 by default.

## Where the transient stops

| Test | Deck | Original `tran` arguments in seconds | Jammy failure |
|---|---|---|---|
| `shapers_match_ngspice` | 2026-11-06 VCO 1, C-3, two ladder sections, PW 0.5, CV 4.191404469946773 V. | `9.550374e-7 1.022921 1.0 9.550374e-7` | Q1 (`j_vco1_q1`, J2SK30AGR), at 0.405466 s, after cutting to 1.1938 × 10⁻¹⁸ s. |
| `ref23_vco1_at_c4_with_pw_half_matches_ngspice` | 2026-11-23 VCO 1, C-4, one ladder section, PW 0.5, CV 8.379586329380327 V. | `2.399446e-7 1.005759 1.0 2.399446e-7` | Q5 (`j_vco1_q5`, J2SK30AO), at 0.305191 s, after cutting to 2.99931 × 10⁻¹⁹ s. |

Both decks begin at an operating point, get the same short current kick at 1 µs, and score
a settled period after 1 s. To locate the failure in the cycle, I changed only which nodes
and times the decks save. Both Jammy transients stop on the rising edge of the regenerative
reset, with the ramp at about 8.15 V. Its slope reaches 190 V/µs shortly before that point.
That edge couples through Q1's gate at the ramp and through R15 into Q5's drain. The C-3
trace's accepted steps shrink from 30 ps to 9.6 ps immediately before the final retries.
The C-4 trace reaches two accepted intervals below 1 fs. Both abort before the scoring
window. The failing test therefore has no waveform to compare.

Arch completes both original decks. In its C-4 trace the ramp rises from 7.51 V to 13.49 V,
with a minimum accepted interval of about 3 ps over that reset. Raising Jammy's transient
Newton iteration limit from 10 to 50 leaves the C-4 abort identical. The sensitivity to the
linear solver, at otherwise identical integration settings, isolates the problem to numerical
convergence through the reset. The specific rounding differences between the builds remain
undetermined.

## Resolution and convergence

Halving the maximum step with SPARSE let both Jammy decks finish. At one quarter of the
original cap, C-3 aborted again at Q1 at 0.978497 s with a step of 2.98449 × 10⁻¹⁹ s.
On Arch, the half-cap C-4 deck stopped at Q5 at 0.159304 s with a step of 1.49965 × 10⁻¹⁹ s.
The half-cap Jammy C-4 pulse also came within 0.0002 dB of its 0.1 dB comparison ceiling.
These results rule out halving the step cap as the cross-platform fix.

The two affected decks now explicitly select KLU, ngspice's alternative sparse linear solver.
They keep the original `tran` arguments and Gear integration settings, and they use the same
circuit, start, and comparison ceilings. KLU solved the stiff reset at the original cap and
at half that cap in Jammy.

The table gives the maximum absolute change for each harmonic comparison. I used the test's
settled-period integration and included harmonics through the twentieth below 20 kHz if they
were within 60 dB of the strongest harmonic in either reference. The saw, triangle and pulse
ceilings are 0.02, 1.25 and 0.17 dB for C-3 and 0.02, 2.9 and 0.1 dB for C-4.

| Deck and reference comparison | Saw | Triangle | Pulse | Pitch |
|---|---:|---:|---:|---:|
| C-3, original Arch SPARSE to Jammy KLU | 0.000001 dB | 0.000023 dB | 0.000406 dB | 0.000001 cent |
| C-3, Jammy KLU to half cap at 477.5187 ns | 0.000027 dB | 0.000304 dB | 0.003445 dB | 0.005182 cent |
| C-4, original Arch SPARSE to Jammy KLU | 0.000000 dB | 0.000007 dB | 0.000090 dB | 0.000003 cent |
| C-4, Jammy KLU to half cap at 119.9723 ns | 0.000030 dB | 0.000485 dB | 0.016650 dB | 0.006011 cent |

The table below gives the maximum model-to-reference differences measured by the Rust tests
in dB, in saw, triangle and pulse order. The original Jammy decks aborted before producing
a score.

| Deck | Original Arch SPARSE | Patched Arch KLU | Patched Jammy KLU |
|---|---:|---:|---:|
| C-3 | 0.0055 / 1.1833 / 0.1551 | 0.0055 / 1.1833 / 0.1548 | 0.0055 / 1.1833 / 0.1547 |
| C-4 | 0.0151 / 2.7547 / 0.0832 | 0.0151 / 2.7547 / 0.0833 | 0.0151 / 2.7547 / 0.0833 |

On both builds, `cargo test --offline -p ms20 --release --test shapers -- --nocapture`
passed all three tests with `REQUIRE_NGSPICE=1` and `IF20_NO_TIMING_LIMITS=1`. The same
test target passed all three in debug on Arch. Arch also passed `cargo fmt --all -- --check`
and `cargo clippy --offline --workspace --all-targets -- -D warnings`.

## The same reset in the pitch matrix

The Jammy sweep also exposed `vco1_pitch_from_its_cv_matches_ngspice_at_every_scale`.
The 2026-11-06 VCO 1 pitch deck for C-3 with one ladder section uses CV
4.191404469946773 V and `tran 4.784533e-7 0.5114829 0.5 4.784533e-7`. SPARSE stopped
at Q5 at 0.109584 s with a step of 5.98067 × 10⁻¹⁹ s. Saving that reset showed the ramp
rising through 8.15094 V while its last accepted step fell to 7.3 fs. The byte-identical
Arch SPARSE deck finished with 46,666 saved points and a measured pitch of
1,045.026090694 Hz.

This pitch deck also selects KLU. The original-cap Jammy KLU run finished with a pitch of
1,045.026093745 Hz, 0.000005 cent above the Arch SPARSE reference. Halving the cap to
239.2267 ns gave 1,045.022648243 Hz, a change of 0.005708 cent from the original-cap KLU
reference. The comparison against the model retains its 0.05 cent ceiling.

The complete pitch test target had three passes and one failure on unpatched Jammy.
It now passes all four on Jammy and Arch via
`cargo test --offline -p ms20 --release --test vco_pitch -- --nocapture`. The changed case's
model error is +0.01322 cent on Arch and +0.01321 cent on Jammy. The four tests also pass
in debug on Arch.

## Manual-patch deck hashes

The `ms20-lab` sweep found a different Jammy-only failure in
`retained_manual_gates_match_current_decks_with_only_inactive_esp_metadata_changed`.
The seeded Gaussian source uses the system C library's transcendental functions. Comparing
glibc 2.35 on Jammy with the native Arch build's glibc 2.44 showed that `steam`,
`sample-hold` and `pink-audio` differ at four of their 4,803 PWL knot voltages, by at most
8.674 × 10⁻¹⁹ V. All knot times and every other deck byte agree. Arch matches the retained
digests. The other manual patch decks exactly match across the two machines.

Each of the three Jammy decks reached 25 ms under the original settings and passed the
lab's patch gate, with complete native vectors. The test still compares the noise-free
deck hash against its previous value and requires an exact, evidenced full-deck digest on
GNU/Linux. The two allowed digests are the archived deck and the measured Jammy variant.

The container also lacked `python3`, which caused the synthetic recordings driver test to
fail before running its script. Hosted Linux CI already runs Python for the notices check.
I made legion's existing standalone Python 3.12.16 available inside the lane container.
The recordings target then passed all 15 tests with
`cargo test --offline -p ms20-lab --release --test recordings -- --nocapture`.

## ESP converter at 1 kHz

The `esp_converter_tracks_settled_points_below_the_manual_cv_ceiling` test failed at
1 kHz with `tran 5u 400m 0 5u`. The input was the original 0.4 V peak sinusoid.
The Jammy deck ran to 0.4 s with 200 timing pulses per 100 ms window, but the shortest
pulse was 250.14 µs in the earlier window and 254.58 µs in the later window. The
IC2.c timing pulse drives the CV smoother. Its changed duty moved the mean CV from
7.342845760 V to 7.344761677 V, a 1.915917 mV settling difference against the existing
1 mV limit. Arch's original deck moved by 0.416106 mV.

A 0.3125 µs maximum step at 1 kHz resolves the timing pulses. The input, output time
step, circuit, 100 ms windows and 1 mV guard are unchanged. The Rust test measured
a final mean of 7.345003045 V and a settling difference of −0.450373 mV on Arch.
Jammy measured 7.345342334 V and +0.144618 mV. A further Jammy refinement to
0.15625 µs measured 7.344805763 V and −0.064727 mV, within 0.537 mV of the
patched test's final mean. All 200 pulses remain present per window.

`cargo test --offline -p ms20-lab --release --test esp -- --nocapture` passed all
eight tests on both hosts. The `patches` target also passed all 13 on both hosts.
