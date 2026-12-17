The D47 continuation stopped on the fresh three-experiment rule; no further simulation was launched.
D47 is provisional pending the owner: VCO-containing outputs use -55 dB residual; all other D40 targets stay unchanged.
The lead attributes the prior -56 to -58 dB grid floor and -56.590509 dB solver residual to oscillator reset-timing noise.
The previous D40-only results, stop ledger and report are archived separately, without losing terminated-run records.
All evidence uses Linux workstation, ngspice 47, nice 19 and idle I/O priority through the kit's slots and shared timing lock.
Parts, device cards, trims and lead-owned records are unchanged; nothing is pushed or merged.
Native traces are integrated into centered uniform interval means, written as PWL with round-trip precision.
Control and audio replay rates are independent; each proof doubles only its cut while holding the other input fixed.
The derived exponential load remains 55.1592105 nA at default CV and ranges, through 98.08 ohm, about 5.409 microvolts.
Its derivation and every cut's passive load and native input-stage fixture are in docs/circuit/block-chain.md.
The chosen 100 kHz control grid passes against 200 kHz at oscillator L3 under provisional D47.
Maximum period error is 18.957163 ppm, harmonic error 0.015061 dB and residual -56.867741 dB.
The local mixer cut passes against its actual high-pass input stage at the same tight oscillator setting.
Maximum period error is 5.107817 ppm, harmonic error 0.015160 dB and residual -56.869660 dB.
The model and actual-stage native runs complete for 0.3 s in 73.682 and 126.405 analysis CPU seconds.
The filter audio pair uses the same recorded oscillator trace, 100 kHz control and the L3e receiving solver.
Its 1 MHz member collapses at 62.62 ms and its 2 MHz member at 62.85 ms, both naming high-pass Q4.
Their analysis CPU times are 23.793 and 48.088 seconds; neither supplies a complete grid comparison.
The prescribed filter ladder at 100 kHz control and 1 MHz audio completes L1 and L3 for 0.3 s.
Those runs take 207.165 and 207.760 analysis CPU seconds but cannot qualify against the failed L3e baseline.
L3h collapses at 250.01 ms, naming low-pass Q4, after 151.777 analysis CPU seconds.
L3q collapses at 125.03 ms, naming high-pass Q4, after 48.642 analysis CPU seconds.
The fresh ledger's three failures since the passing mixer check are the 2 MHz member, L3h and L3q.
These device names locate the failures; no cause is established, and failed numerical identities are not rerun.
L5, L6, half-step proofs, the filter-to-output grid pair, output ladder and remaining VCA cuts are unrun under the stop rule.
Neither a filter nor an output reference or preview is qualified; the 1 MHz audio grid is not approved.
The earlier pitch fixture collapse at 0.578063 ms remains retained; pitch and exponential load approval is still missing.
The cutoff-control fixture retains its D40 pass: envelope error 0.000007690 percent and modulation period error 1.386031 ppm.
Its maximum harmonic error is 0.000957 dB and residual -87.520314 dB; D47 does not relax this non-VCO cut.
Corrected control timing retains its L1 and 1 us proof, with maximum errors 0.023359 and 0.021811 percent.
The default control prefix is complete for 1.570014 s, with 0.5 s hold and a full 1 s release, and remains reusable.
No chain note, voltage WAV or DC-removed listening copy with 5 ms fades is produced because the stop blocks them.
Full logs, hashes, measurements and bounded failures are in docs/work/block-chain-uniform-study; convergence.md is regenerated.
Debug fmt, clippy with warnings denied and REQUIRE_NGSPICE=1 cargo test --offline --workspace pass: 161 tests, one pre-existing ignored.
CUTS_VALIDATED remains false; no full-chain reference is promoted and D47 remains for the owner's decision.
For the circuit-plugin skill: a passing load fixture and a passing replay grid prove separate boundaries; incomplete receiving traces approve neither.
