# ESP band-pass response

The boundary is IC7.b's output to the J17 jack, including both resistive dividers.
A cable from J17 can modulate a filter or an oscillator at audio rate, so both
magnitude and phase matter. The preamplifier, envelope and frequency converter
are outside this measurement.

## From the circuit to the sampled poles

Use the OA4558 follower's first-order response
`F(s) ≈ 1 − ε − τs`, where `ε = 1/A₀` and `τ = 1/(2π GBW)`. This keeps the
dominant effect of finite gain and bandwidth. It neglects the output resistance
and slew. The existing soft rail limits still apply after each section.

In IC6.b and IC5.a, write the series resistors as R1 and R2, the feedback
capacitor as Cf and the grounded capacitor as Cg. The denominator is

```text
1 + s (R1 + R2) Cg + s² R1 R2 Cf Cg + (1 − F) s R1 Cf.
```

For IC6.a, Rf and Rg include the LOW CUT tracks, and Rt is R55 in parallel
with R56. Its denominator is

```text
1 + s [Rf (C10 + C12) + Rt C12] + s² Rf (Rg + Rt) C10 C12
  + (1 − F) s Rg C10 (1 + s Rt C12).
```

The last term gives a cubic. Divide out the fast factor `1 + s t` to first
order, with `t = τ Rg Rt / (Rf (Rg + Rt))`. Include its delay in the numerator.
For each remaining quadratic, map both analog poles p to `exp(p T)` at sample
interval T. The two integrators in each section carry their states across knob
changes. The high-pass retains its two zeros at DC and its leading coefficient
in s². The low-passes retain their DC gains.

## Matching the numerator

Let `x = s T`, `q = exp(−x)` and `r = p T`. Each discrete pole factor satisfies

```text
1 − exp(r) q = exp((r − x)/2) (x − r) sinhc((x − r)/2),
sinhc(u) = sinh(u) / u.
```

The six poles and two DC zeros leave a factor of q². After normalising the
gain, expand the remaining factor about DC as `1 + a x + b x²`. For each pole
use the first three terms of `log(sinhc(u/2))`,
`u²/24 − u⁴/2880 + u⁶/181440`, at `u = x − r`. Subtract the two zero terms
at `u = x` and include the delay of the three followers and the fast factor.
Exponentiating adds `a²/2` to the quadratic coefficient.

The two low-pass readouts together realise
`q² [1 + a (q⁻¹ − q)/2 + b (q⁻¹ − 2 + q)]` using the existing states.
All powers of q are positive. This needs no lookahead or additional sample
buffer. Below 32 kHz the widest sections go beyond the expansion's design
range, so those rates retain the original prewarp. The CV smoother keeps its
original design at every rate.

## Checks

Run `REQUIRE_NGSPICE=1 cargo test -p ms20 --release --test hi_esp -- --nocapture`
with ngspice 47. The complex-response test divides J17 by IC7.b in the lab's
full AC deck. It transforms a half-second impulse through the public processor
at those same 600 logarithmic frequencies between 20 Hz and 20 kHz. Each
setting, rate and C5 reading must pass separately. The error in dB is
`10 log10(sum |DSP − SPICE|² / sum |SPICE|²)`, with no alignment or fitted gain.
The −50 dB limit applies to the sweep as a whole. It is not a per-bin bound.
Increasing all four HIGH CUT resistances by 1% in the processor alone must fail
the limit at the top of the controls' travel.

For cost, build `cargo build --release -p ms20 --example esp_cost` on Linux.
Run the executable under the exclusive timing lock, pinned with `taskset` to
one logical CPU. Each row starts from a copy of the same warmed state. Timings
exclude preparation and sleeps. The example checks allocations in each render
interval and solver caps on the voice. The self-oscillation cases close both
mixer inputs. The other voice cases use ring modulation, sync, FM and five
patch cables, including J17 to TOTAL and LP CV.
