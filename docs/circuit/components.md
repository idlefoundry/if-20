# Device models and their qualification

The parameters are typed data in `crates/ms20-circuit/src/devices.rs`; the lab generates
cards in `crates/ms20-lab/src/models.rs`. These cards are qualified in isolation. The voice
blocks are switched after the lead merges both workers' branches. The models run at 25 C
from settled, ideal supplies. There are no behavioural power-on activation functions.

DS means a data-sheet specification or a value derived from it. DC means a value derived
from a typical curve. GS means generic or assumed. FIT means fitted to measured results;
none of these cards is fitted to recordings. A sheet's typical value is not a production
limit. Where only a typical value exists, the tests state a numerical reproduction budget:
2 % for capacitance and bias; 5 % for loaded gain, bandwidth, output drive and comparator
saturation; 3 % for slew; 10 % for the comparator response approximation. Those budgets
are model targets, not tolerances attributed to the manufacturer. Published minima and
maxima are enforced separately, without added slack. Curve-reading intervals and generic
assumption checks are identified explicitly below and in their test names.

All measurement targets and fixture choices are independent test literals or per-part
tables in `crates/ms20-lab/tests/devices.rs`, with source file, page, table and conditions
cited in comments. No target reads the production model's numeric fields. GS checks are
named assumption regressions, including generic diode capacitance, inward TL08x/CA3140
bias direction, the Korg35's assumed 2SK94 X2 rank, protection current, null coupling,
optical response and comparator saturation with a shifted common and 15 V supply.

The cached sources are identified by URL and SHA-256 in `sources/manifest.tsv`. The offline
fetch check verified all 25 sources before modelling. No vendor SPICE card is copied.
The owner's GPL precedents are the TR-808's `<tr808>/src/devices.rs` and
`tr808-lab/src/models.rs`, and the SY-1's `<sy1>/src/devices.rs`. The transistor structures,
Q2SC945 parameters, amplifier dominant-pole method and bounded comparator sink are reused
from them. Changes needed by the cached MS-20 sheets are disclosed here.

## Bipolar transistors

Gummel-Poon cards expose IS, BF, BR, VAF, IKF, RB, RE, RC, CJE, VJE, MJE, CJC, VJC, MJC,
TF and TR. All junction potentials are GS 0.75 V and grading coefficients GS 0.33. All
cards have TNOM 25 C. No collector or emitter breakdown, thermal network, noise spectrum
or rank-dependent VCA selection is claimed. The Bjt field `bv_eb` is infinite for all these
cards; the noise junction's separate avalanche diode is described below.

D38 gave the former generic family RB 200 ohm, RE 0.3 ohm, RC 1 ohm and
IKF 0.4 A. The named GENERIC_NPN_D38 and GENERIC_PNP_D38 bases now retain
those exact values for Q2SC1685S, Q2SA564S and Q2SC644R, independently of the
Korg35 cards revised under D48. These values are **GS for those target devices**, borrowed from the
Q2SC945 proxy rather than measured on them. The cached NEC
[2SC945 sheet](https://www.es.co.th/Schemetic/PDF/2SC945-NEC.PDF), printed pages
259 and 260, supplies that proxy's gain and noise curves; its emitter and collector
resistances are themselves GS. The cached file is `~/.cache/808-sources/datasheets/nec_2SC945.pdf`,
SHA256 `98cfb80b291fe50e3eb1fc81e7441e923ebfd908a8909b1da8d49265f3580899`.
D38 accepted that retention; [the experiment](../work/bjt-ohmic/README.md)
records the before and after evidence. Every non-Korg35 model retains identical text.
The frozen NPN base has IS 1e-14 A, BF 200, BR 4, VAF 100 V, CJE 6 pF,
CJC 4 pF, TF 0.3 ns and TR 10 ns; its junction potentials are 0.75 V and
grading coefficients 0.33. The frozen PNP base changes polarity, BF to 150,
VAF to 80 V and TF to 0.4 ns. All these base values remain GS.

| Part and card | Parameters and provenance | Confidence and qualification |
|---|---|---|
| Selected VCA 2SC945; `Q2SC945`. | Reused TR-808 C1, NEC class P proxy: IS 3.31e-14 A (DS, VBE 0.62 V at 1 mA and VCE 6 V); BF 283 (DS, class P geometric mean); VAF 55 V (DS, output admittance); IKF 0.4 A and RB 200 ohm (DC, high-current gain and noise curves). CJC 6.2 pF (DS, Cob 3 pF at VCB 6 V); CJE 10 pF (GS); TF 0.6 ns (DS, fT anchor). BR 5, RE 0.3 ohm, RC 1 ohm and TR 50 ns are GS. | Medium for the reused class P proxy; low for the MS-20's selected colour rank. `q2sc945_gain_vbe_and_cob` enforces hFE 200 to 400 at IC 1 mA, VCE 6 V, the curve's 0.60 to 0.64 V interval, and Cob 3 pF. It does not authenticate the selected rank or fT curve. |
| Matched VCO 2SC1583 G; `Q2SC1583`, `Q2SC1583PAIR`. | Reused SY-1 C3: IS 8.8e-14 A (DC, VBE about 0.60 V at 1 mA); BF 570 (DS rank constraint); CJC 5.2 pF (DS, Cob 2.5 pF at VCB 6 V); TF 0.8 ns (DC, transit-frequency context). VAF 110 V, IKF 0.1 A, RB 100 ohm, RE 0.5 ohm, RC 5 ohm, CJE 8 pF, BR 5 and TR 60 ns are GS. The package exposes b1, c1, common emitter, c2, b2. | Medium at the tested operating point. `q2sc1583_gain_vbe_cob_and_pair_matching` enforces G hFE 400 to 800 at IC 1 mA and VCE 6 V, VBE 0.58 to 0.62 V from the coarse page 2 curve, Cob 2.5 pF, pair VBE mismatch at most 10 mV and gain ratio 0.8 to 1.0. Identical halves and common fixed temperature are assumptions; the typical mismatch is not reproduced. |
| Reset and switching 2SC1685 S; `Q2SC1685S`. | `2SC1685Q.pdf` page 1 supplies S hFE 290 to 460 at IC 2 mA, VCE 10 V, and Cob 3.5 pF at VCB 10 V, IE 0, 1 MHz. BF 340 is GS, retained from the archive inside the rank bounds. CJC 8.428 pF is DS, scaled from the Cob test point. IS 1e-14 A, BR 4, VAF 100 V, IKF 0.4 A, RB 200 ohm, RE 0.3 ohm, RC 1 ohm, CJE 6 pF, TF 0.3 ns and TR 10 ns are GS; the experimental ohmic and knee values are borrowed as described above. | Medium for rank and capacitance anchors; low elsewhere. The recovered sheet lacks a maker imprint. `q2sc1685s_rank_vbe_assumption_and_cob` enforces rank and Cob; VBE 0.60 to 0.70 V at 1 mA is an assumption regression because the sheet gives no VBE figure. |
| Keyboard and VCO 2SA564 or 2SA564A S; `Q2SA564S`. | `2SA564-original.pdf` page 1 supplies S hFE 260 to 520 at IC -2 mA and VCE -5 V, and Cob 3.5 pF at VCB -10 V. BF 360 is GS within that rank; CJC 8.428 pF is DS. The rest is the Korg35 PNP's GS set below. | Medium for rank and Cob; low for untested behaviour. `q2sa564s_rank_vbe_assumption_and_cob` enforces those points and checks an assumed VBE magnitude of 0.60 to 0.70 V at 1 mA. Page 2's VBE curve is too coarse at 1 mA for a stronger claim. Non-A and A breakdown differences remain unmodelled. |
| Korg35 Q1 to Q3, 2SC1623; `Q2SC1623`. | NEC `2SC1623.pdf`, TC-1481C, pages 1 to 3. IS 3.07e-14 A and BF 180 are DS-derived for VBE 0.62 V and hFE 200 at IC 1 mA, VCE 6 V. Proposed L5 rank, 135 to 270, includes that typical gain without assuming Korg's selection. VAF 44 V is DC from hoe about 20 uS at hfe 200; IKF 0.3 A is DC from the high-current gain rolloff. CJC 6.2 pF is DS-derived from Cob 3 pF at VCB 6 V; CJE 21 pF is DC from Cib about 20 pF at VEB 0.1 V. TF 0.54 ns is DS-derived from fT 250 MHz at IE 10 mA. RB 7.5 ohm and RC 0.73 ohm jointly reproduce VBE(sat) 0.86 V and VCE(sat) 0.15 V at IC 100 mA, IB 10 mA, conditional on GS RE 0.3 ohm and BR 4. TR 10 ns and junction shape remain GS. | Medium at the tested anchors; low for rank and the underdetermined resistance decomposition. `q2sc1623_sheet_gain_charge_bandwidth_and_saturation` enforces the proposed rank, nominal gain, VBE bounds, both saturation voltages and limits, fT, Cob, Cib, output admittance, high-current gain ratio and cutoff-current ceilings. `korg35_reverse_gain_assumption_regression` preserves GS reverse beta. |
| Korg35 Q5, 2SA812; `Q2SA812`. | NEC `2SA812.pdf`, D17119EJ2V0DS00, pages 1 to 3. IS 2.92e-14 A and BF 170 are DS-derived for magnitude VBE 0.62 V and hFE 200 at magnitude IC 1 mA, VCE 6 V. Proposed M5 rank, 135 to 270, includes the typical gain; Korg's rank is unknown. VAF 29.7 V is DS-derived from hoe 28 uS at magnitude IE 1 mA; IKF 0.2 A is DC from gain rolloff. CJC 10.83592058 pF is DS-derived from Cob 4.5 pF at magnitude VCB 10 V; TF 0.84 ns is DS-derived from fT 180 MHz at magnitude IE 10 mA. RC 1 ohm reproduces magnitude VCE(sat) 0.18 V conditional on GS RE 0.3 ohm and BR 4. RB 7.5 ohm also meets the saturation VBE curve, but its separate value remains GS. CJE 6 pF, TR 10 ns and junction shape remain GS. | Medium at the tested anchors; low for rank and separate contact values. `q2sa812_sheet_gain_charge_bandwidth_and_saturation` enforces the proposed rank, nominal gain, VBE bounds, saturation limit and typical, saturation VBE curve interval, fT, Cob, output admittance, high-current gain ratio and cutoff-current ceilings. `korg35_reverse_gain_assumption_regression` preserves GS reverse beta. |
| Auxiliary noise 2SC644 R; `Q2SC644R`. | Identity from the service manual; the forward card uses the unchanged GENERIC_NPN_D38 set. The separately assumed emitter-base avalanche law uses `DAVALANCHE`. | Low. `q2sc644r_generic_assumptions` checks the generic card only. Stochastic current, seed and noise spectrum remain the noise block's responsibility. |

The new NEC sheets were read as zoomed crops, not copied as SPICE models. Both give
VCBO magnitude 60 V, VCEO 50 V and VEBO 5 V, but these BJT cards do not model
breakdown; `bv_eb` remains infinite. The cutoff-current tests enforce the 0.1 uA
ceilings at magnitude VCB 60 V and VEB 5 V, not avalanche behaviour. NEC's PNP VBE
row omits the minus sign on VCE; its feature and transfer curve establish PNP bias.
The proposed L5/M5 choices require the lead's acceptance and do not identify Korg's ranks.
Typical hFE, fT and saturation voltage use 5 percent reproduction budgets; VBE uses
2 percent. Curve intervals are stated in the tests. No budget is a production tolerance.
IS and BF include the Early effect and the finite ohmic drops at the stated bias.
CJC is Cob times (1 + magnitude VCB / 0.75 V) to the power 0.33; TF includes the
junction-charge contribution to short-circuit current gain, rather than equating it to
1 / (2 pi fT). The saturation figures constrain combinations of RB, RE, RC and BR,
not their individual physical values. See [the derivation evidence](../work/korg35-devices-evidence/README.md).
`all_sections_outside_korg35_chips_keep_byte_identical_netlists` compares every section's
elements and every other model definition with hashes captured at block-chain commit
48ac382 before editing. It also proves only IC9 and IC10 use the three changed cards.
The common library still includes unused model definitions in every deck; those three
unused lines necessarily change there too, without changing other sections' devices.

## JFETs

The method is the TR-808's J2SK30AY square-law channel, adapted for the MS-20's ranks.
The sheet's IDSS is taken at VDS 10 V, so BETA includes the assumed channel-length factor
there: the zero-series-resistance relation is IDSS = BETA times VTO squared times
(1 + LAMBDA times 10 V). The two 2SK30A cards now have GS RD 1 ohm and RS 1 ohm,
so their measured IDSS includes the small terminal drops. D48 gives 2SK94 the same
GS RD 1 ohm and RS 1 ohm, without changing its other parameters.
IS 1e-14 A is GS. The gate-charge potential PB is assumed; capacitance values are
scaled from each sheet's actual bias with C = C0 / sqrt(1 - Vgate / PB). This corrects the
archive's subtraction of capacitances measured at different biases. It establishes two
anchors, not the entire charge law, subthreshold behaviour or temperature dependence.

| Part and card | Parameters and provenance | Confidence and qualification |
|---|---|---|
| 2SK30A O; `J2SK30AO`. | Toshiba's `2SK30A.pdf` pages 1 and 2: O IDSS 0.60 to 1.40 mA (DS); nominal about 0.97 mA and VTO -1 V (DC, cutoff-versus-IDSS curve); BETA 0.8837 mA/V² (DS-derived). LAMBDA 0.01 /V and PB 2 V are GS. CGS 1.8313267 pF and CGD 6.3686733 pF are DS-derived from Ciss 8.2 pF at VGS 0, VDS 0 and Crss 2.6 pF at VGD -10 V, VDS 0, both 1 MHz. RD 1 ohm, RS 1 ohm and IS 1e-14 A per junction are GS. Gate-leakage magnitude at most 1 nA at VGS -30 V, VDS 0 and 25 C is DS. | Medium at the anchors; low for original die, charge curve and contacts. `j2sk30ao_rank_admittance_and_capacitances` enforces O IDSS, cutoff magnitude 0.4 to 5 V at ID 0.1 uA and VDS 10 V, forward admittance at least 1.2 mS at VGS 0 and 1 kHz, and both capacitances separately. `j2sk30ao_reverse_gate_leakage_limit` enforces the sheet's independent ceiling. `j2sk30ao_terminal_ohmic_assumptions` measures each contact resistance against a literal 1 ohm target. `j2sk30ao_forward_gate_assumption` checks the assumed forward law at 1 mA gate current, both channel terminals grounded. |
| 2SK30A GR; `J2SK30AGR`. | The same source, charge and ohmic parameters, with VTO -2.21 V (DC) and BETA 0.858 mA/V² (DS-derived) for nominal zero-resistance IDSS 4.61 mA in GR's 2.6 to 6.5 mA interval. | Medium at the anchors, low for contacts and the forward gate law. `j2sk30agr_rank_admittance_and_capacitances` measures the same figures with GR's rank limits. The named `j2sk30agr_reverse_gate_leakage_limit`, `j2sk30agr_terminal_ohmic_assumptions` and `j2sk30agr_forward_gate_assumption` tests qualify the added figures independently. O for the modulation generator is still an assignment inference; neither card authenticates that inference. |
| Korg35 Q4, 2SK94; `J2SK94`. | `2SK94-NEC.pdf` page 1 supplies IDSS, cutoff, admittance and charge anchors. VTO -0.42 V and BETA 13.5 mA/V² retain their original DS derivation, before contact drops: IDSS 2.50 mA, forward admittance 5.32 mS at ID 0.5 mA and 11.91 mS at zero gate bias. RD 1 ohm and RS 1 ohm are GS under D48. X2's 1 to 3 mA rank is assumed; the selected Korg rank is unknown. LAMBDA 0.005 /V and PB 1 V are GS. CGS 11.11283566 pF and CGD 8.27463514 pF are DS-derived, including the finite contacts, to give Ciss 13 pF and Crss 2.6 pF at VDS 10 V, VGS -0.1 V and 1 MHz. | Medium at the family anchors; low for rank selection and original die. `j2sk94_rank_admittance_and_capacitances` enforces assumed X2 IDSS, cutoff magnitude 0.13 to 1.5 V at ID 10 uA, admittance at least 4 mS at both stated current conditions and both capacitances. `j2sk94_terminal_ohmic_assumptions` measures each contact against a literal 1 ohm target. The archive's approximately 2 mS / 4 pF / 2 pF card is replaced. |

Toshiba gives no separate ohmic-resistance figure, typical reverse leakage or
forward-gate characteristic. Page 2's unranked low-voltage drain-current curve
does not separate contacts from channel shape or identify the nominal O and GR
parts. Its adjacent dashed RS 1 to 10 kOhm lines are external source resistors.
The finite 1 ohm contacts are therefore GS, not values derived from those lines.
They are associated with those two cards in `J2SK30A_OHMIC`. NEC's 2SK94 sheet,
printed pages 442 and 443, also gives total channel resistance rather than separate
contact values; `J2SK94_OHMIC` therefore uses the same GS values. Its pre-existing
rank, cutoff, admittance and capacitance assertions are unchanged. The ngspice level 1 gate law fixes
the emission coefficient at one; its documented parameter list has no `N`.
The assumed forward target is 0.63345 V at 1 mA, with a 0.1 percent numerical
reproduction budget. Each contact uses a 0.01 percent numerical budget.
Neither budget is a manufacturer's tolerance. The leakage limit is enforced
without slack; numerical minimum conductance contributes to that measured current.
Breakdown, noise and power/temperature ratings remain unqualified.

On Linux workstation with ngspice 47 on 2026-10-07, the eight 2SK30A tests pass.
The revised O and GR IDSS are 0.970168 and 4.590102 mA; zero-gate
admittances are 1.938421 and 4.144984 mS. Each terminal resistance measures
1 ohm. The assumed forward voltage is 0.633444 V. The historical collapse
evidence and the single revised-card retest are in
[the JFET report](../work/jfet/README.md); these tests do not claim a solver remedy.

## Amplifiers, null ports and comparator

Amplifiers use the TR-808 / SY-1 transconductance, dominant-pole capacitor, bounded smooth
current drive and finite output resistance. The soft clamp avoids diode-clamp dependence
on forward current. Internal gm 1 mS, clamp conductance 10 mS and 10 mV smoothing are GS
simulation choices. RX = A0 / gm, CX = gm / (2 pi GBW), and maximum capacitor drive is
SR times CX times (1 + ROUT / RL). The last factor refers SR to the terminal at the 2 kOhm
qualification load; without it, ROUT reduces the measured ramp by 3.6 %. There are no
power-on multipliers. There is no claim for input offset, overload, common-mode faults,
supply-current accounting, noise, extra poles, output-current limit or short-circuit recovery.

| Part and card | Parameters and provenance | Confidence and qualification |
|---|---|---|
| NEC uPC4558; `OA4558`. | Reused TR-808 OA4558, corrected to NEC's outward bias. `upc4558.pdf` page 3: A0 100,000 (DS), SR 1 V/us (DS), output headroom 1 V (DS, typical 14 V at 10 kOhm), outward IB 60 nA (DS, PNP input note). GBW 3 MHz is DC from its gain curve; ROUT 75 ohm is GS. | Medium at the family anchors, not proof of the original die. `oa4558_gain_bandwidth_slew_swing_and_outward_bias` enforces loaded gain at least 20,000 at output -10 and +10 V, output at least 10 V magnitude at 2 kOhm, at least 12 V positive at 10 kOhm, IB at most 500 nA with correct direction, and typical gain, GBW and both slew directions. |
| Classic TL081 and TL082; `OATL081`, `OATL082`. | Reused SY-1 OATL082 with the cached classic figures corrected. `tl081.pdf` printed pages 14 and 16: A0 200,000 (DS), GBW 3 MHz for classic NS/PS packages (DS), SR 20 V/us (DS), headroom 1.5 V (DS, typical swing at 10 kOhm), IB magnitude 65 pA (DS); positive bias direction and ROUT 75 ohm are GS. H versions and the alternative 5.25 MHz package figures are excluded. | Medium at the chosen proxy's anchors; original package/die equivalence is unproven. The named `oatl081_gain_bandwidth_slew_swing_and_bias` and `oatl082_gain_bandwidth_slew_swing_and_bias` tests enforce C-grade gain at least 25,000, swing at least 10 V at 2 kOhm, IB at most 200 pA and slew at least 8 V/us, as well as the typical targets. The slew fixture is a 10 V step, 2 kOhm, 100 pF. |
| CA3140; `OACA3140`. | `ca3140.pdf` printed pages 3 and 4: A0 100,000, GBW 4.5 MHz, SR 9 V/us, IB magnitude 10 pA and ROUT 60 ohm are DS. Internal headroom 1.61 V positive and 0.168 V negative is DS-derived to reproduce terminal swing about +13 and -14.4 V into 2 kOhm. Positive bias direction is GS. | Medium at the anchors. `oaca3140_gain_bandwidth_slew_asymmetric_swing_and_bias` enforces gain at least 20,000 between -14 and +12 V, positive swing at least 12 V, negative magnitude at least 14 V, IB at most 50 pA and the typical targets. Short-circuit source/sink currents, CI 4 pF and the strobe pin are not modelled or claimed. |
| TL081 and CA3140 null wrappers; `TL081_NULL`, `CA3140_NULL`. | All GS, retained from the archive: two 5 kOhm internal legs to Vminus + 1 V; differential null voltage multiplied by 0.0125 into the effective non-inverting input. Pin order extends the amplifier with null1, null5. | Low. `tl081_null_ports_retained_assumptions` and `ca3140_null_ports_retained_assumptions` check 1.25 mV output correction for 0.1 V differential null voltage. These do not establish equivalence of the two dies' null circuits. |
| NEC uPC339; `UPC339`. | Classic TI LM339 proxy, adapted from the TR-808 AN6912 method. `lm339.pdf` classic electrical and switching sections: outward IB 25 nA (DS), saturation about 150 mV at 4 mA (DS); maximum sink scale 16 mA (DS typical current at VOL 1.5 V), saturation scale 0.588 V (DS-derived in the bounded tanh law). Input decision width 1 mV, state time constant 0.43 us, Cin 3 pF, Cout 5 pF and output leakage resistance 1 TOhm are GS. Common-mode upper headroom 1.5 V is DS; the state forced low outside that range is GS. | Medium for the tested proxy; low for original NEC behaviour. `upc339_proxy_response_saturation_sink_and_bias` enforces VOL at most 400 mV at 4 mA, sink at least 6 mA at VOL 1.5 V, outward IB at most 250 nA, and typical anchors. Response uses VCC 5 V, 5.1 kOhm pull-up, total load 15 pF, 100 mV step and 5 mV overdrive; the measured rising crossing of 1.4 V is compared with the 1.3 us typical. Negative-common operation is also tested. The 0.3 us TTL-step response and temperature behaviour are not claimed. |

The comparator's internal state is written in Norton form: a 430 ohm resistor
from `s` to common, a 1 nF capacitor across it, and a behavioural current of
target / 430 flowing into `s`. This retains the equation
1 nF times dV(s,common)/dt = (target - V(s,common)) / 430 at full source
strength. The resistor is a model element, not an additional board part.
Its conductance remains during source stepping, where the previous behavioural
feedback conductance could disappear. The processor's 5 ms run no longer reports
a singular state node, although both gmin methods still fail before source stepping
completes. The processor's diagnostic policy is recorded in [esp.md](esp.md).

On Linux workstation with ngspice 47 on 2026-10-07, all 25 device tests pass before and
after this change. The comparator response remains 1.387794 us, sink current
15.806479 mA and outward bias 25 nA. Saturation at 4 mA differs by only
2.8e-17 V, one floating-point rounding unit; the other measured figures are
unchanged. Temporarily setting the card's state time constant to 1 us makes
`upc339_proxy_response_saturation_sink_and_bias` fail at 3.162837 us against
its unchanged 1.17 to 1.43 us response bounds. Restoring 0.43 us passes.

## CMOS gates and array

The cached TI parts are proxies for MC14007, MC14069B and uPD4011C. The CD4007 card
preserves the six transistors and all fourteen package positions from its printed pin
schematic. The 4011 uses the archive's NAND plus two inverter stages; that internal
arrangement is GS. The 4069 is one unbuffered complementary pair. There are no power-on
functions. VDD and VSS carry the actual transistor currents, and bulk nodes use their rails.

All three have GS symmetric VTO +/-1.5 V and LAMBDA 0.01 /V. KP 0.36 mA/V² is DS-derived
from the common 15 V, 1.5 V-from-rail, 6.8 mA typical drive point. Two series NAND channels
use twice KP each (GS). W and L 1 um and TOX 100 nm are GS numerical geometry, with less
than 0.001 pF intrinsic gate loading; they are not asserted die dimensions. Explicit gate
capacitors carry the input load. Input protection uses the sheet's rail-diode topology and
1 kOhm series resistance (DS for CD4007's 1 to 5 kOhm range; GS for the others). Diode
IS 1e-14 A, N 1, RS 10 ohm and zero junction charge are GS. CD4007's exposed channel pads
also have rail diodes; their resistance, substrate coupling and charge are unqualified.
Output and internal-node capacitors 3 pF and 1 TOhm leakage resistors are GS.
MOS1 GAMMA remains zero, so body effect is absent. A30 retains an assumed
CJO 2.5 pF per CD4007 channel-pad rail diode, solely the value that makes the
EG2 fixture converge. D99's derivation from MC14007UB/D's typical 5 pF Cin was
incorrect: Cin measures a gate and its protection, not the channel diffusions.
The sheet's NMOS-only pins 5 and 9 have a diffusion junction to VSS; the VDD
diode on those pads is a modelling choice. Terminal capacitance versus voltage
at the actual EG2 biases, especially with both channels off, would settle this.
The input protection's CJO remains zero; explicit Cin carries the input load.
The named assumption regression `cd4007_channel_pad_charge_is_an_explicit_assumption`
keeps the value and pad topology, without claiming data-sheet qualification.

The historical zero-charge frozen-bias measurement in
`docs/work/eg2-node-qualification-report.md` (D72) predates this assumption;
it is not a measurement of a real chip. The source review and retained-state
addendum remain in `docs/work/eg2-cmos-review-evidence/`.

| Card | Data-sheet anchors | Named test |
|---|---|---|
| `CD4007`. | `cd4007ub.pdf` printed pages 3-14 and 3-15: Cin 10 pF typical, 15 pF maximum; input low at most 2.5 V and high at least 12.5 V at VDD 15 V; source and sink at least 3.4 mA at 1.5 V from the rail. | `cd4007_15v_thresholds_drive_loading_and_protection`. |
| `CD4069`. | `cd4069ub.pdf` sections 6.5 and 6.6: the same Cin, threshold and drive anchors. | `cd4069_15v_thresholds_drive_loading_and_protection`. |
| `CD4011`. | `cd4011b.pdf` printed pages 3-27 and 3-28: Cin 5 pF typical, 7.5 pF maximum; input low at most 4 V and high at least 11 V; the same drive anchors. | `cd4011_15v_thresholds_drive_loading_protection_and_truth_table`. |

Each test checks the specified low/high input states, unloaded output voltage limits,
capacitance at 1 MHz, source and sink currents, and assumed protection conduction to each
rail. The 4011 test checks all four input combinations. Confidence is medium for pin
functions and tested static anchors, low for original die, protection curves and dynamic
charge. Published propagation and transition times, ESD survival and temperature variation
are not claimed. Protection topology is represented; protection behaviour is not qualified
against a curve. The sheet's 4011 typical input load is 5 pF, not 10 pF.

## Generic diodes and optical element

No cached sheet establishes the following electrical parameters. Every value in this
section is GS with low confidence; the tests are assumption regressions.

| Card | Parameters | Named test |
|---|---|---|
| `D1S1555`. | IS 2 nA, N 1.8, RS 1 ohm, CJO 4 pF, TT 5 ns; reverse breakdown omitted. | `d1s1555_drop_and_capacitance_assumption_regression` checks forward drop 0.60 to 0.65 V at 1 mA and assumed zero-bias capacitance 4 pF. |
| `DLED`, GD4-203RD electrical proxy. | IS 1 pA, N 2.5, RS 10 ohm, CJO 5 pF, TT 0, BV 5 V and IBV 10 uA. | `gd4_203rd_led_drop_and_capacitance_assumption_regression` checks forward drop 1.30 to 1.38 V at 1 mA and assumed zero-bias capacitance 5 pF. No light-output or breakdown accuracy is claimed. |
| `DAVALANCHE`, noise emitter-base junction. | IS 1e-14 A, N 1.2, RS 100 kOhm, CJO 4 pF, TT 0, BV 7 V and IBV 1 uA, retained from the archive. | `avalanche_breakdown_and_capacitance_assumption_regression` checks the assumed forward drop and avalanche voltage at 1 uA, and assumed zero-bias capacitance 4 pF. Capacitance is measured at 1 kHz so the large series resistance does not obscure the junction anchor. |
| `HTV_PHOTO`, HTV-P873-G35-201B proxy. | DLED electrical load; 100 MOhm dark resistance; added conductance (LED current / 1 mA)^0.7 / 3 kOhm, with 20 ms first-order light memory. A 1 pA-equivalent smooth positive light state prevents an undefined derivative at darkness. | `htv_photocoupler_retained_light_and_memory_assumptions` checks dark and illuminated conductance and the state after 20 ms. No historical curves establish this law, attack/release asymmetry or optical spectrum. |

The supply regulators, transformer and rectifiers belong to the separately checked supply
block. Their typed cards, cached sheet figures, named qualification tests and limits are
recorded in [power.md](power.md). They are not voice-device claims made by this task. The Korg35 topology itself
remains the filter block's transcription; these cards supply its individual devices.

## Evidence and reproduction

On Linux workstation, ngspice 47, 2026-10-06, the 25 named tests passed in debug with
`REQUIRE_NGSPICE=1`. Representative results are hFE 310 for the reused 2SC945, 373 for
2SA564 S and 365 for 2SC1685 S; 2SK94 IDSS 2.500 mA, admittance 5.324 mS at 0.5 mA and
11.907 mS at VGS 0; 4558 slew 1.000 V/us with outward 60 nA bias; TL08x slew 19.981 V/us;
CA3140 slew 9.000 V/us with output about +13.03 and -14.43 V into 2 kOhm; CMOS source and
sink about 6.988 mA; comparator saturation 0.150 V and response 1.388 us. This qualifies
only the stated anchors. The unavailable sheets and unmeasured original-die effects remain
limitations, not passing data-sheet claims.

The lead's review exposed self-referenced typical-value checks; their targets are now
independent. Seven separate source mutations fail the named assertions in
`docs/work/devices-report.md`, with no simulation cache. Every mutation was restored
before the next, and the original device parameters remain unchanged.

`measurement_guards_reject_nonfinite_missing_and_short_results` injects NaN, missing plots,
missing AC vectors, unequal sample lengths and an early-ending trace and requires failure.
All real and complex vectors are checked before measurement; sweeps require their full
point counts and transients their endpoints. Only machine-rounding of a terminal time by
at most eight floating-point epsilons is accepted. Each simulation uses its own run
folder, the shared runner's slots and timing lock, nice 19 and idle I/O priority.

Run `REQUIRE_NGSPICE=1 CARGO_BUILD_JOBS=4 CARGO_TARGET_DIR="$PWD/target/devices/build"
ionice -c3 cargo test --offline -p ms20-lab --test devices -- --test-threads=1` from a nice
19 shell. Optional `MS20_DEVICES_CACHE` names a cache keyed by complete netlist, analyses,
ngspice version and machine; `complete` is written only after all analyses parse and pass
finite/length checks. Unset the variable for a fresh run. A missing or wrong-version
ngspice fails through `plugin-kit-spice::for_test` whenever `REQUIRE_NGSPICE=1` is set.

On Linux workstation with ngspice 47 on 2026-11-04, the revised 2SK94 measures IDSS
2.471075 mA, forward admittance 5.296218 mS at ID 0.5 mA and 11.697927 mS
at VGS 0. Its unchanged charge targets measure Ciss 13.000005 pF and Crss
2.600001 pF with both 1 ohm contacts. The new NEC cards measure hFE 201.4109
and 199.9463, VBE magnitude 0.619385 and 0.619391 V, fT 248.8943 and
179.6908 MHz, and VCE(sat) magnitude 0.149832 and 0.180349 V, respectively.
These are isolated qualification results, not a convergence guarantee.

## Experimental reset cards for the council pulse study

`vco2_pulse_study::{Q2SC1685S_SHEET_STUDY,Q2SA564S_SHEET_STUDY}` are
named lab variants, absent from the default library and the transcription.
The cached `2SC1685Q.pdf` page 1 and Panasonic `2SA564-original.pdf` printed
page 101 give S hFE 290 to 460 at 2 mA, 10 V and 260 to 520 at -2 mA, -5 V,
Cob 3.5 pF at magnitude VCB 10 V, and minimum fT 150 MHz at magnitude IE 2 mA,
VCB 10 V. BF 335 and 350 put hFE near the geometric rank centres after Early
and knee effects: measured 364.59 and 367.20. TF 0.82 ns represents the fT
lower limit, giving current gain 1.071 at 150 MHz for both. This is an assumed
choice within a bound, not a sheet typical. CJC remains 8.428 pF, derived
from the same Cob anchor. Both pass the sheet saturation maxima; the NPN
sheet's typical 0.3 V saturation is not fitted (the card gives 0.174 V).

IS, BR, VAF, IKF, RB, RE, RC, CJE, TR and junction shape retain the existing
generic assumptions; the sparse sheets do not uniquely identify them or
reset storage. The PNP's coarse VBE curve supplies no tighter 1 mA bound
than the existing assumption regression. Confidence is medium at the stated
anchors and low for reset dynamics. The named test
`experimental_reset_cards_meet_cached_sheet_rank_capacitance_and_frequency_limits`
enforces rank, Cob, minimum fT and saturation maxima. The pulse results test
sensitivity to one admissible pair, not every device consistent with the sheets.
