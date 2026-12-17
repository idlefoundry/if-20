# Device models report

Completed on the Linux workstation, 2026-10-06, on w/devices.
Typed BJT, diode, JFET, amplifier, comparator, CMOS, null-port and optical data generate the cards.
The voice blocks were untouched; TR-808 and SY-1 precedents are reused and cited in components.md.
Activation functions are absent, the 4558 bias flows outward, and CMOS protection is represented.
The review fix replaces all self-referenced targets with independent test literals or per-part tables.
Comments cite each sheet figure by file, page, table or curve, and conditions; fixture polarity is independent.
GS checks explicitly name assumption regressions, including diode capacitance and the assumed 2SK94 X2 rank.
components.md records the assumptions and original-die limitations; production parameters are unchanged.

Each following source mutation ran alone in the named test with --exact and REQUIRE_NGSPICE=1.
All seven exited 101 at the stated numerical assertion on the Linux workstation with ngspice 47 and no simulation cache.
OA4558.sr = 2e6: oa4558_gain_bandwidth_slew_swing_and_outward_bias failed "opamp typical slew": 1.9999999770959318e6 outside [9.7e5, 1.03e6].
OATL082.gbw = 6e6: oatl082_gain_bandwidth_slew_swing_and_bias failed "opamp gain bandwidth": 5.783132527498984e6 outside [2.85e6, 3.15e6].
OACA3140.ib = 100e-12: oaca3140_gain_bandwidth_slew_asymmetric_swing_and_bias failed "opamp bias magnitude": 1e-10 outside [0e0, 5e-11].
CD4007.cin = 20e-12: cd4007_15v_thresholds_drive_loading_and_protection failed "CMOS Cin maximum": 1.9689741185407508e-11 outside [0e0, 1.5e-11].
J2SK94.beta = 20e-3: j2sk94_rank_admittance_and_capacitances failed "2SK94 X2 IDSS rank assumption regression": 3.7044000100099994e-3 outside [1e-3, 3e-3].
Q2SC945.bf = 500.0: q2sc945_gain_vbe_and_cob failed "2SC945 P hFE": 5.476727297071149e2 outside [2e2, 4e2].
UPC339.tau = 1e-6: upc339_proxy_response_saturation_sink_and_bias failed "LM339 proxy 100 mV step / 5 mV overdrive response": 3.1628365429312325e-6 outside [1.17e-6, 1.43e-6].
Each mutation was restored before the next; all original source bytes were restored after the last.
Detailed per-mutation logs and results.json are in the ignored target/devices/mutations directory on the Linux workstation.

After restoration, all 25 named device tests and workspace tests passed in debug with REQUIRE_NGSPICE=1.
cargo fmt --all -- --check and cargo clippy --workspace --all-targets -- -D warnings passed offline.
Builds used a private target, four jobs, nice 19 and idle I/O; plugin-kit-spice owned all slots and timing locks.
Named measurement guards reject NaN, missing analyses/vectors and short results; typical budgets are explicit.
No qualified anchor misses its sheet limits; comparator response remains 1.388 us versus a 1.3 us typical.
The Korg35 2SC1623 and 2SA812 remain low-confidence generic parts with assumed reverse beta 4.
VCA colour rank, diode curves, protection curves, null ports, optical behaviour and historical dies remain unqualified.

Wanted: 2SC1623.pdf, https://www.alldatasheet.com/datasheet-pdf/pdf/5852/NEC/2SC1623.html.
The advertised 60.97 Kbytes, six-page NEC scan would constrain Korg35 Q1 to Q3 gain and charge.
Wanted: 2SA812.pdf, https://www.alldatasheet.com/datasheet-pdf/pdf/5833/NEC/2SA812.html.
The advertised 241.88 Kbytes, four-page NEC scan would constrain Korg35 Q5 PNP behaviour.
Sizes are search-index estimates and hashes unknown; no source was downloaded, and acquisition needs lead approval.

Implementation commits are 06cf56d and 42bbbc0; provenance is 6cda99a and the review fix is 5683745.
This report records the review evidence. Nothing was pushed or merged.
