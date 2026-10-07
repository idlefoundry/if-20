//! Literal mapping to the reviewed voice, with T4/T7/T10/T12/T13, D15 and D35 named.
//! The Korg35 definition is expanded once for each chip. No parameter tolerance
//! waives a value or connection change; pot endpoint differences are D16/T12.
use ms20_circuit::{
    Panel, Trims, circuit,
    part::{Board, Kind, Part},
};
use ms20_lab::{filters, netlist};
use std::collections::{BTreeMap, BTreeSet};

// Fixture scope, element, section, chip instance (- for board), printed part,
// pot half, finding. Deleted helpers and added T4 loads have explicit rows.
const MAPPING: &str = r"hp	R105	hp	-	R105	-	=
hp	R103	hp	-	R103	-	=
hp	Xcore	hp	-	IC9	-	D15,T12
hp	Rp3_ground	hp	-	-	-	T12
hp	R100	hp	-	R100	-	=
hp	R104	hp	-	R104	-	=
hp	C15	hp	-	C15	-	=
hp	C26	hp	-	C26	-	=
hp	R107	hp	-	R107	-	=
hp	R106	hp	-	R106	-	=
hp	C27	hp	-	C27	-	=
hp	Xgain	hp	-	IC8.b	-	D15,T12
hp	R99	hp	-	R99	-	=
hp	Dlimit1	hp	-	D9	-	D15,T12
hp	Dlimit2	hp	-	D10	-	D15,T12
hp	C16	hp	-	C16	-	=
hp	R101	hp	-	R101	-	=
hp	C14	hp	-	C14	-	=
hp	R92	hp	-	R92	-	=
hp	R19_hi	hp	-	VR19	u	T12
hp	R19_lo	hp	-	VR19	l	T12
hp	R93	hp	-	R93	-	=
hp	R96	hp	-	R96	-	=
hp	R98	hp	-	R98	-	=
hp	Xcontrol	hp	-	IC12.a	-	D15,T12
hp	R20_hi	hp	-	VR20	u	T12
hp	R20_lo	hp	-	VR20	l	T12
hp	R91	hp	-	R91	-	=
hp	Rfctrim_hi	hp	-	VR7	u	T12
hp	Rfctrim_lo	hp	-	VR7	l	T12
hp	R76	hp	-	R76	-	=
hp	R17_hi	hp	-	VR17	u	T12
hp	R17_lo	hp	-	VR17	l	T12
hp	R78	hp	-	R78	-	=
hp	R18_hi	hp	-	VR18	u	T12
hp	R18_lo	hp	-	VR18	l	T12
hp	R79	hp	-	R79	-	=
lp	R115	lp	-	R115	-	=
lp	R112	lp	-	R112	-	=
lp	Xcore	lp	-	IC10	-	D15,T12
lp	Rp3_signal	lp	-	-	-	T12
lp	C28	lp	-	C28	-	=
lp	C29	lp	-	C29	-	=
lp	R111	lp	-	R111	-	=
lp	R113	lp	-	R113	-	=
lp	C30	lp	-	C30	-	=
lp	Xgain	lp	-	IC11.a	-	D15,T12
lp	R117	lp	-	R117	-	=
lp	Dlimit1	lp	-	D21	-	D15,T12
lp	Dlimit2	lp	-	D20	-	D15,T12
lp	C31	lp	-	C31	-	=
lp	R116	lp	-	R116	-	=
lp	C32	lp	-	C32	-	=
lp	R127	lp	-	R127	-	=
lp	R22_hi	lp	-	VR22	u	T12
lp	R22_lo	lp	-	VR22	l	T12
lp	R94	lp	-	R94	-	=
lp	R95	lp	-	R95	-	=
lp	R97	lp	-	R97	-	=
lp	Xcontrol	lp	-	IC12.b	-	D15,T12
lp	R21_hi	lp	-	VR21	u	T12
lp	R21_lo	lp	-	VR21	l	T12
lp	R129	lp	-	R129	-	=
lp	Rfctrim_hi	lp	-	VR8	u	T12
lp	Rfctrim_lo	lp	-	VR8	l	T12
lp	R128	lp	-	R128	-	=
lp	R24_hi	lp	-	VR24	u	T12
lp	R24_lo	lp	-	VR24	l	T12
lp	R130	lp	-	R130	-	=
lp	R23_hi	lp	-	VR23	u	T12
lp	R23_lo	lp	-	VR23	l	T12
lp	R131	lp	-	R131	-	=
vca	R123	vca	-	R123	-	=
vca	R121	vca	-	R121	-	=
vca	Q19	vca	-	Q19	-	D15,T12
vca	X11b	vca	-	IC11.b	-	D15,T12
vca	D22	vca	-	D22	-	D15,T12
vca	R124	vca	-	R124	-	=
vca	R125	vca	-	R125	-	=
vca	R122	vca	-	R122	-	=
vca	R120	vca	-	R120	-	=
vca	C35	vca	-	C35	-	T12
vca	R118	vca	-	R118	-	=
vca	C34	vca	-	C34	-	=
vca	C33	vca	-	C33	-	=
vca	R119	vca	-	R119	-	=
vca	Rvolume_hi	vca	-	VOLUME_UNNUMBERED	u	T12
vca	Rvolume_lo	vca	-	VOLUME_UNNUMBERED	l	T12
vca	Vphones_port	vca	-	-	-	T12
eg1	R158	eg1	-	R158	-	=
eg1	D24	eg1	-	D24	-	D15,T12
eg1	D23	eg1	-	D23	-	D15,T12
eg1	Q20	eg1	-	Q20	-	D15,T12
eg1	R157	eg1	-	R157	-	=
eg1	R156	eg1	-	R156	-	=
eg1	R155	eg1	-	R155	-	=
eg1	RVR27	eg1	-	VR27	-	T12
eg1	D25	eg1	-	D25	-	D15,T12
eg1	R194	eg1	-	R194	-	=
eg1	C39	eg1	-	C39	-	=
eg1	R167	eg1	-	R167	-	=
eg1	R166	eg1	-	R166	-	=
eg1	X19	eg1	-	IC19	-	D15,T12
eg1	R159	eg1	-	R159	-	=
eg1	R160	eg1	-	R160	-	=
eg1	RVR29	eg1	-	VR29	-	T12
eg1	RVR28	eg1	-	VR28	-	T12
eg1	C38	eg1	-	C38	-	=
eg1	X18a	eg1	-	IC18.a	-	D15,T12
eg1	X18b	eg1	-	IC18.b	-	D15,T12
eg1	R163	eg1	-	R163	-	=
eg1	R162	eg1	-	R162	-	=
eg1	R164	eg1	-	R164	-	=
eg1	R165	eg1	-	R165	-	=
eg2	R193	eg2	-	R193	-	=
eg2	R187	eg2	-	R187	-	=
eg2	R186	eg2	-	R186	-	=
eg2	R185	eg2	-	R185	-	=
eg2	D31	eg2	-	D31	-	D15,T12
eg2	D27	eg2	-	D27	-	D15,T12
eg2	Q22	eg2	-	Q22	-	D15,T12
eg2	X23a	eg2	-	IC23.a	-	D15,T12
eg2	X23b	eg2	-	IC23.b	-	D15,T12,T13
eg2	X23c	eg2	-	IC23.c	-	D15,T12
eg2	X23d	eg2	-	IC23.d	-	D15,T12
eg2	X23e	eg2	-	IC23.e	-	D15,T12
eg2	X23f	eg2	-	IC23.f	-	D15,T12
eg2	RVR34	eg2	-	VR34	-	T12
eg2	C42	eg2	-	C42	-	=
eg2	D30	eg2	-	D30	-	D15,T12
eg2	D28	eg2	-	D28	-	D15,T12
eg2	D29	eg2	-	D29	-	D15,T12
eg2	R190	eg2	-	R190	-	=
eg2	R188	eg2	-	R188	-	=
eg2	R189	eg2	-	R189	-	=
eg2	C45	eg2	-	C43	-	T10
eg2	R191	eg2	-	R191	-	=
eg2	R192	eg2	-	R192	-	=
eg2	R180	eg2	-	R180	-	=
eg2	R179	eg2	-	R179	-	=
eg2	RVR33	eg2	-	VR33	-	T12
eg2	R169	eg2	-	R169	-	D35
eg2	R168	eg2	-	R168	-	=
eg2	Rsustain_hi	eg2	-	VR31.SUSTAIN	u	T12
eg2	Rsustain_lo	eg2	-	VR31.SUSTAIN	l	T12
eg2	R178	eg2	-	R178	-	=
eg2	RVR32	eg2	-	VR32	-	T12
eg2	RVR31	eg2	-	VR31.RELEASE	-	T12
eg2	C40	eg2	-	C40	-	=
eg2	X22	eg2	-	IC22	-	D15,T12
eg2	X21	eg2	-	IC21	-	D15,T12
eg2	Q21	eg2	-	Q21	-	D15,T12
eg2	R181	eg2	-	R181	-	=
eg2	R176	eg2	-	R176	-	=
eg2	R182	eg2	-	R182	-	=
eg2	R184	eg2	-	R184	-	=
eg2	R200	eg2	-	R200	-	=
eg2	R183	eg2	-	R183	-	=
eg2	C41	eg2	-	C41	-	=
eg2	D26	eg2	-	D26	-	D15,T12
eg2	X20a	eg2	-	IC20.a	-	D15,T12
eg2	X20b	eg2	-	IC20.b	-	D15,T12
eg2	R171	eg2	-	R171	-	=
eg2	R172	eg2	-	R172	-	=
eg2	R177	eg2	-	R177	-	=
eg2	R173	eg2	-	R173	-	=
eg2	R174	eg2	-	R174	-	=
eg2	R175	eg2	-	R175	-	=
eg2	R161	eg2	-	R161	-	=
eg2	R170	eg2	-	R170	-	=
eg1dist	R1	eg1	-	R1	-	=
eg1dist	R2	eg1	-	R2	-	=
eg1dist	R19	eg1	-	R19	-	=
eg1dist	R18	eg1	-	R18	-	=
eg1dist	R20	eg1	-	R20	-	=
eg1dist	R21	eg1	-	R21	-	=
mg	J17	mg	-	Q17	-	D15,T12
mg	J18	mg	-	Q18	-	D15,T12
mg	X14	mg	-	IC14	-	D15,T12
mg	X15a	mg	-	IC15.a	-	D15,T12
mg	X15b	mg	-	IC15.b	-	D15,T12
mg	R26_hi	mg	-	VR26	u	T12
mg	R26_lo	mg	-	VR26	l	T12
mg	C22	mg	-	C22	-	=
mg	R149	mg	-	R149	-	=
mg	R150	mg	-	R150	-	=
mg	R151	mg	-	R151	-	=
mg	R153	mg	-	R153	-	=
mg	R147	mg	-	R147	-	=
mg	R25_hi	mg	-	VR25	u	T12
mg	R25_lo	mg	-	VR25	l	T12
mg	R148	mg	-	R148	-	=
mg	R154	mg	-	R154	-	=
mg	R144	mg	-	R144	-	=
mg	D14	mg	-	D14	-	D15,T12
mg	Dled	mg	-	LED1	-	D15,T12
mg	R145	mg	-	R145	-	=
mg	R146	mg	-	R146	-	=
mg	R152	mg	-	R152	-	=
hp_core	R1	hp	ic9	R1	-	=
hp_core	R2	hp	ic9	R2	-	=
hp_core	R3	hp	ic9	R3	-	=
hp_core	Q1	hp	ic9	Q1	-	D15,T12
hp_core	Ranchor	hp	ic9	-	-	T12
hp_core	Q2	hp	ic9	Q2	-	D15,T12
hp_core	Q3	hp	ic9	Q3	-	D15,T12
hp_core	R4	hp	ic9	R4	-	=
hp_core	J4	hp	ic9	Q4	-	D15,T12
hp_core	Q5	hp	ic9	Q5	-	D15,T12
hp_core	R5	hp	ic9	R5	-	=
hp_core	R6	hp	ic9	R6	-	=
lp_core	R1	lp	ic10	R1	-	=
lp_core	R2	lp	ic10	R2	-	=
lp_core	R3	lp	ic10	R3	-	=
lp_core	Q1	lp	ic10	Q1	-	D15,T12
lp_core	Ranchor	lp	ic10	-	-	T12
lp_core	Q2	lp	ic10	Q2	-	D15,T12
lp_core	Q3	lp	ic10	Q3	-	D15,T12
lp_core	R4	lp	ic10	R4	-	=
lp_core	J4	lp	ic10	Q4	-	D15,T12
lp_core	Q5	lp	ic10	Q5	-	D15,T12
lp_core	R5	lp	ic10	R5	-	=
lp_core	R6	lp	ic10	R6	-	=
top	R110	hp	-	R110	-	=
top	C25	hp	-	C25	-	T12
top	R108	hp	-	R108	-	=
top	R109	hp	-	R109	-	=
top	RJ14_normal	hp	-	J14.normal	-	T12
top	RJ21_normal	lp	-	J21.normal	-	T12
top	RJ22_normal	hp	-	-	-	T7
top	RJ27_normal	eg2	-	J27.normal	-	T12
top	RJ20_normal	eg1	-	J20.normal	-	T12
-	-	vca	-	R42	-	T4
-	-	vca	-	R47	-	T4";

// One renaming per scoped node, including the direct wires removed by T12.
const NODES: &str = r"eg1	0	0
eg1	attack_terminal	eg1_attack_terminal
eg1	buffer	eg1_buffer
eg1	control	eg1_control
eg1	delay_cap	eg1_delay_cap
eg1	delay_cap_terminal	eg1_delay_cap_terminal
eg1	delay_gate	eg1_delay_gate
eg1	env	eg1_env
eg1	first	eg1_first
eg1	negative	eg1_negative
eg1	negative_sum	eg1_negative_sum
eg1	release_reference	eg1_release_reference
eg1	release_terminal	eg1_release_terminal
eg1	reverse	eg1_reverse
eg1	trigger	eg1_trigger
eg1	trigger_base	eg1_trigger_base
eg1	trigger_collector	eg1_trigger_collector
eg1	trigger_diode	eg1_trigger_diode
eg1	trigger_pullup	eg1_trigger_pullup
eg1	vn	vn
eg1	vp	vp
eg1dist	0	0
eg1dist	eg1_j12	eg1_j12
eg1dist	eg1_mvca	eg1_mvca
eg1dist	eg1_negative	eg1_negative
eg1dist	eg1_vco	eg1_vco
eg1dist	vp	vp
eg2	0	0
eg2	eg2_attack_gate	eg2_attack_gate
eg2	eg2_attack_gate_input	eg2_attack_gate_input
eg2	eg2_attack_reference	eg2_attack_reference
eg2	eg2_attack_terminal	eg2_attack_terminal
eg2	eg2_buffer	eg2_vca
eg2	eg2_c41_top	eg2_c41_top
eg2	eg2_comparator_base	eg2_comparator_base
eg2	eg2_comparator_collector	eg2_comparator_collector
eg2	eg2_decay_gate	eg2_decay_gate
eg2	eg2_decay_source	eg2_decay_source
eg2	eg2_decay_top	eg2_decay_top
eg2	eg2_env	eg2_env
eg2	eg2_hold_cap	eg2_hold_cap
eg2	eg2_hold_charge	eg2_hold_charge
eg2	eg2_hold_first_drive	eg2_hold_first_drive
eg2	eg2_hold_first_gate	eg2_hold_first_gate
eg2	eg2_hold_logic	eg2_hold_logic
eg2	eg2_hold_second_gate	eg2_hold_second_gate
eg2	eg2_positive	eg2_positive
eg2	eg2_release_sink	eg2_release_sink
eg2	eg2_reverse	eg2_reverse
eg2	eg2_reverse_drive	eg2_reverse_drive
eg2	eg2_shared	eg2_shared
eg2	eg2_sum	eg2_sum
eg2	eg2_sustain_top	eg2_sustain_top
eg2	eg2_sustain_wiper	eg2_sustain_wiper
eg2	eg2_trigger_ac	eg2_trigger_ac
eg2	eg2_trigger_base	eg2_trigger_base
eg2	eg2_trigger_collector	eg2_trigger_collector
eg2	eg2_trigger_diode	eg2_trigger_diode
eg2	eg2_trigger_pullup	eg2_trigger_pullup
eg2	eg2_trigger_pulse	eg2_trigger_pulse
eg2	eg2_trigger_pulse_inverted	eg2_trigger_pulse_inverted
eg2	eg2_vcf	eg2_vcf
eg2	eg2_vcf_drive	eg2_vcf_drive
eg2	eg2_vcf_sum	eg2_vcf_sum
eg2	trigger	eg2_trigger
eg2	vn	vn
eg2	vp	vp
hp	0	0
hp	atten	hp_atten
hp	buf	hp_buffer
hp	control_minus	hp_control_minus
hp	cutoff_wiper	hp_cutoff_wiper
hp	eg	hp_eg
hp	eg_wiper	hp_eg_wiper
hp	fc	hp_fc
hp	feedback	hp_feedback
hp	gain_ground	hp_gain_ground
hp	in	mixed
hp	mg_wiper	hp_mg_wiper
hp	modulation	to_vcf
hp	negative	hp_negative
hp	nrail	filter_negative
hp	out	hp_out
hp	p2	hp_p2
hp	p3	0
hp	p4	hp_p4
hp	p5	hp_p5
hp	peak_wiper	hp_peak_wiper
hp	raw	hp_gain_output
hp	sum	hp_sum
hp	trim_wiper	hp_trim_wiper
hp	vn	vn
hp	vp	vp
hp_core	0	0
hp_core	b1	hp_ic9_b1
hp_core	bias	hp_ic9_bias
hp_core	drain	hp_ic9_drain
hp_core	p1	hp_fc
hp_core	p2	hp_p2
hp_core	p3	0
hp_core	p4	hp_p4
hp_core	p5	hp_p5
hp_core	p6	filter_negative
hp_core	p7	hp_buffer
hp_core	p8	vp
hp_core	source	hp_ic9_source
hp_core	unused_emitter	hp_ic9_unused_emitter
lp	0	0
lp	buf	lp_buffer
lp	control_minus	lp_control_minus
lp	cutoff_wiper	lp_cutoff_wiper
lp	eg	lp_eg
lp	eg_wiper	lp_eg_wiper
lp	fc	lp_fc
lp	feedback	lp_feedback
lp	gain_ground	lp_gain_ground
lp	in	lp_input
lp	mg_wiper	lp_mg_wiper
lp	modulation	to_vcf
lp	negative	lp_negative
lp	nrail	filter_negative
lp	out	lp_out
lp	p2	lp_p2
lp	p3	lp_input
lp	p4	lp_p4
lp	p5	lp_p5
lp	peak_wiper	lp_peak_wiper
lp	raw	lp_gain_output
lp	sum	lp_sum
lp	trim_wiper	lp_trim_wiper
lp	vn	vn
lp	vp	vp
lp_core	0	0
lp_core	b1	lp_ic10_b1
lp_core	bias	lp_ic10_bias
lp_core	drain	lp_ic10_drain
lp_core	p1	lp_fc
lp_core	p2	lp_p2
lp_core	p3	lp_input
lp_core	p4	lp_p4
lp_core	p5	lp_p5
lp_core	p6	filter_negative
lp_core	p7	lp_buffer
lp_core	p8	vp
lp_core	source	lp_ic10_source
lp_core	unused_emitter	lp_ic10_unused_emitter
mg	0	0
mg	gate17	mg_gate17
mg	gate18	mg_gate18
mg	integration_sum	mg_integration_sum
mg	inverted_square	mg_inverted_square
mg	led_anode	mg_led_anode
mg	pulse	mg_pulse
mg	pulse_diode	mg_pulse_diode
mg	rate_feed	mg_rate_feed
mg	rate_high	mg_rate_high
mg	rate_low	mg_rate_low
mg	rate_wiper	mg_rate_wiper
mg	schmitt_plus	mg_schmitt_plus
mg	shape_bottom	mg_shape_bottom
mg	shape_top	mg_shape_top
mg	square_drive	mg_square_drive
mg	triangle	mg_triangle
mg	triangle_drive	mg_triangle_drive
mg	vn	vn
mg	vp	vp
top	0	0
top	eg1_trigger	eg1_trigger
top	eg2_trigger	eg2_trigger
top	eg2_vcf	eg2_vcf
top	hp_eg	hp_eg
top	hp_out	hp_out
top	initial	initial
top	keyboard_normal_trigger	keyboard_normal_trigger
top	lp_eg	lp_eg
top	lp_input	lp_input
top	nrail	filter_negative
top	vn	vn
vca	0	0
vca	base	vca_base
vca	collector	vca_collector
vca	control	vca_control
vca	emitter	vca_emitter
vca	envelope	eg2_vca
vca	initial	initial
vca	input	lp_out
vca	output	signal_output
vca	output_drive	vca_output_drive
vca	output_terminal	vca_output_terminal
vca	signal_output	signal_output
vca	sum	vca_sum
vca	vn	vn
vca	volume_top	vca_volume_top
vca	vp	vp";

// Drawing total and reviewed electrical fraction, independently literal targets.
const TRACKS: &[(&str, &str, f64, f64, char)] = &[
    ("hp", "VR19", 10000.0, 0.0, 'p'),
    ("hp", "VR20", 100000.0, 0.0, 'p'),
    ("hp", "VR7", 100000.0, 0.515991210938, 'p'),
    ("hp", "VR17", 100000.0, 0.0, 'p'),
    ("hp", "VR18", 100000.0, 0.0, 'p'),
    ("lp", "VR22", 10000.0, 0.0, 'p'),
    ("lp", "VR21", 100000.0, 1.0, 'p'),
    ("lp", "VR8", 100000.0, 0.516015625, 'p'),
    ("lp", "VR24", 100000.0, 0.0, 'p'),
    ("lp", "VR23", 100000.0, 0.0, 'p'),
    ("vca", "VOLUME_UNNUMBERED", 10000.0, 0.1, 'p'),
    ("eg1", "VR27", 2000000.0, 0.0, 'r'),
    ("eg1", "VR29", 2000000.0, 0.0, 'r'),
    ("eg1", "VR28", 2000000.0, 0.0, 'r'),
    ("eg2", "VR34", 2000000.0, 0.0, 'r'),
    ("eg2", "VR33", 2000000.0, 0.0, 'r'),
    ("eg2", "VR31.SUSTAIN", 10000.0, 1.0, 'p'),
    ("eg2", "VR32", 1000000.0, 0.0, 'r'),
    ("eg2", "VR31.RELEASE", 1000000.0, 0.0, 'r'),
    ("mg", "VR26", 1000000.0, 0.5, 'p'),
    ("mg", "VR25", 10000.0, 0.5, 'p'),
];

const INTERFACES: &[&str] = &[
    "Xhp vp vn nrail mixed hp_out hp_eg to_vcf MS_BLOCK_hp",
    "Xlp vp vn nrail lp_input lp_out lp_eg to_vcf MS_BLOCK_lp",
    "Xvca vp vn lp_out eg2_vca initial output MS_BLOCK_vca",
    "Xeg1 vp vn eg1_trigger eg1_negative eg1_reverse MS_BLOCK_eg1",
    "Xeg1dist vp eg1_negative eg1_vco eg1_j12 eg1_mvca MS_BLOCK_eg1dist",
    "Xeg2 vp vn eg2_trigger eg2_vca eg2_vcf eg2_reverse MS_BLOCK_eg2",
    "Xmg vp vn mg_triangle mg_pulse MS_BLOCK_mg",
];
fn fixture_elements() -> BTreeMap<(String, String), Vec<String>> {
    let mut result = BTreeMap::new();
    let mut block = "top".to_string();
    for line in include_str!("fixtures/reviewed-voice.cir").lines() {
        let f: Vec<_> = line.split_whitespace().map(String::from).collect();
        let Some(id) = f.first() else { continue };
        if id == ".subckt" {
            block = if f[1] == "KORG35" {
                "core".into()
            } else {
                f[1].strip_prefix("MS_BLOCK_").unwrap_or("other").into()
            };
            continue;
        }
        if id == ".ends" {
            block = "top".into();
            continue;
        }
        if block == "core" && "RCQDJSXV".contains(id.chars().next().expect("id")) {
            for scope in ["hp_core", "lp_core"] {
                assert!(
                    result
                        .insert((scope.into(), id.clone()), f.clone())
                        .is_none()
                );
            }
        } else if (["hp", "lp", "vca", "eg1", "eg2", "eg1dist", "mg"].contains(&block.as_str())
            && "RCQDJSXV".contains(id.chars().next().expect("id")))
            || (block == "top"
                && [
                    "R110",
                    "C25",
                    "R108",
                    "R109",
                    "RJ14_normal",
                    "RJ21_normal",
                    "RJ22_normal",
                    "RJ27_normal",
                    "RJ20_normal",
                ]
                .contains(&id.as_str()))
        {
            assert!(result.insert((block.clone(), id.clone()), f).is_none());
        }
    }
    result
}
fn fixture_patch() -> (Panel, Trims) {
    let mut panel = Panel::default();
    panel.high_pass.cutoff = 0.0;
    panel.low_pass.cutoff = 1.0;
    panel.volume = 0.1;
    panel.eg2.sustain = 1.0;
    (
        panel,
        Trims {
            high_pass_cutoff: 0.515991210938,
            low_pass_cutoff: 0.516015625,
            ..Default::default()
        },
    )
}
fn compare(parts: &[Part]) -> Result<(), String> {
    let fixture = include_str!("fixtures/reviewed-voice.cir");
    for line in INTERFACES {
        if !fixture.lines().any(|l| l == *line) {
            return Err(format!("changed block interface {line}"));
        }
    }
    if !fixture
        .lines()
        .any(|l| l == ".ic v(xmg.triangle_drive)=.001")
    {
        return Err("changed reviewed T12 MG initialisation".into());
    }
    let mut old = fixture_elements();
    let nodes: BTreeMap<_, _> = NODES
        .lines()
        .map(|row| {
            let c: Vec<_> = row.split_whitespace().collect();
            ((c[0], c[1]), c[2])
        })
        .collect();
    let generated = netlist::elements(parts)?;
    let mut lines: BTreeMap<_, _> = generated
        .lines()
        .map(|l| {
            let c: Vec<_> = l
                .split(" $ ")
                .next()
                .expect("line")
                .split_whitespace()
                .collect();
            (c[0], c)
        })
        .collect();
    let mut used = BTreeSet::new();
    for row in MAPPING.lines() {
        let c: Vec<_> = row.split_whitespace().collect();
        let before = if c[0] == "-" {
            None
        } else {
            Some(
                old.remove(&(c[0].into(), c[1].into()))
                    .ok_or_else(|| format!("unmatched old {row}"))?,
            )
        };
        // These are literal, exhaustively named removals, not general exclusions.
        if c[4] == "-" {
            let before = before.ok_or("removal without old part")?;
            let expected: &[&str] = match (c[0], c[1], c[6]) {
                ("hp", "Rp3_ground", "T12") => &["Rp3_ground", "p3", "0", "1.000000000000e-3"],
                ("lp", "Rp3_signal", "T12") => &["Rp3_signal", "in", "p3", "1.000000000000e-3"],
                ("vca", "Vphones_port", "T12") => &["Vphones_port", "signal_output", "output", "0"],
                ("hp_core" | "lp_core", "Ranchor", "T12") => {
                    &["Ranchor", "unused_emitter", "0", "1e15"]
                }
                ("top", "RJ22_normal", "T7") => {
                    &["RJ22_normal", "0", "initial", "1.000000000000e-3"]
                }
                _ => return Err(format!("unnamed removal {row}")),
            };
            if before != expected {
                return Err(format!("changed removed helper {row}"));
            }
            continue;
        }
        let instance = if c[3] == "-" { "" } else { c[3] };
        let p = parts
            .iter()
            .find(|p| p.section.id() == c[2] && p.instance == instance && p.refdes == c[4])
            .ok_or_else(|| format!("missing typed {row}"))?;
        used.insert((p.section, p.instance.clone(), p.refdes.clone()));
        let id = netlist::element(p) + if c[5] == "-" { "" } else { c[5] };
        let after = lines
            .remove(id.as_str())
            .ok_or_else(|| format!("missing or reused generated {id}"))?;
        let Some(before) = before else {
            if c[6] != "T4"
                || !["R42", "R47"].contains(&c[4])
                || p.board != Board::Klm128
                || p.kind != Kind::R(4700.0)
                || after[1..] != ["signal_output", "0", "4.7e3"]
            {
                return Err(format!("changed T4 phones load {row}"));
            }
            continue;
        };
        let k = before[0].chars().next().ok_or("empty element")?;
        let count = match k {
            'R' | 'C' | 'D' => 2,
            'Q' | 'J' => 3,
            'X' => before.len() - 2,
            _ => return Err("unexpected element kind".into()),
        };
        let mut renamed = before[1..=count]
            .iter()
            .map(|n| {
                nodes
                    .get(&(c[0], n.as_str()))
                    .copied()
                    .ok_or_else(|| format!("unmapped node {row} {n}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        if k == 'X' && matches!(p.kind, Kind::OpAmp(_)) {
            renamed.swap(2, 4);
            renamed.swap(3, 4);
        }
        if (c[0], c[1]) == ("vca", "C35") || (c[0], c[1]) == ("top", "C25") {
            // T12 records the source polarity in Ce; ideal capacitance is symmetric.
            if !c[6].contains("T12") {
                return Err("unlisted capacitor terminal order".into());
            }
            renamed.swap(0, 1);
        }
        if after[1..=count] != renamed {
            return Err(format!(
                "{row}: nodes {:?} != {renamed:?}",
                &after[1..=count]
            ));
        }
        if c[1] == "Xcore" {
            if c[6] != "D15,T12"
                || p.board != Board::Klm127Old
                || p.pins != "1,2,3,4,5,6,7,8"
                || !matches!(p.kind, Kind::Boundary { terminals: 8, .. })
                || before[count + 1] != "KORG35"
            {
                return Err("changed Korg35 package".into());
            }
            continue;
        }
        if !after[0].starts_with(k.to_ascii_lowercase()) {
            return Err(format!("element kind changed {row}"));
        }
        match k {
            'R' | 'C' => {
                let raw = &before[count + 1];
                let legacy = if let Some(kilo) = raw.strip_suffix('k') {
                    kilo.parse::<f64>().map_err(|e| format!("{row}: {e}"))? * 1000.0
                } else {
                    raw.parse::<f64>().map_err(|e| format!("{row}: {e}"))?
                };
                let actual = after[count + 1].parse::<f64>().map_err(|e| e.to_string())?;
                let target = if let Some(&(_, _, r, pos, kind)) =
                    TRACKS.iter().find(|t| t.0 == c[2] && t.1 == c[4])
                {
                    if !c[6].contains("T12") {
                        return Err("unnamed track fix".into());
                    }
                    match (kind, &p.kind) {
                        (
                            'r',
                            Kind::Rheostat {
                                r: drawn,
                                pos: fraction,
                                ..
                            },
                        ) if *drawn == r && *fraction == pos => (),
                        (
                            'p',
                            Kind::Pot {
                                r: drawn,
                                pos: fraction,
                                ..
                            }
                            | Kind::Trim {
                                r: drawn,
                                pos: fraction,
                            },
                        ) if *drawn == r && *fraction == pos => (),
                        _ => return Err(format!("track total or fraction changed {row}")),
                    }
                    let expected = if kind == 'r' || c[5] == "l" {
                        (r * pos).max(0.001)
                    } else {
                        (r * (1.0 - pos)).max(0.001)
                    };
                    if (legacy - expected).abs() > r * 1e-11 {
                        return Err(format!("reviewed track changed {row}"));
                    }
                    if kind == 'r' {
                        (r * pos).max(0.1)
                    } else {
                        let lo = (r * pos).clamp(0.1, r - 0.1);
                        if c[5] == "l" { lo } else { r - lo }
                    }
                } else if matches!(p.kind, Kind::Link(_)) {
                    if c[6] != "T12" || legacy != 0.001 {
                        return Err("changed contact".into());
                    }
                    0.1
                } else if c[6] == "D35" {
                    // The owner's R169 erratum: printed 43K in the reviewed netlist, 4.3k here.
                    if c[4] != "R169" || legacy != 43000.0 {
                        return Err(format!("unnamed D35 change {row}"));
                    }
                    4300.0
                } else {
                    legacy
                };
                if !legacy.is_finite()
                    || !actual.is_finite()
                    || (target - actual).abs() > target.abs() * 1e-12
                {
                    return Err(format!("value changed {row}: {actual} != {target}"));
                }
            }
            _ => {
                if !c[6].contains("D15") {
                    return Err("unnamed device replacement".into());
                }
                let expected = match before[count + 1].as_str() {
                    "MS4558" => "OA4558",
                    "MSTL081" if c[2] == "eg1" => "OATL082",
                    "MSTL081" => "OATL081",
                    "MS4069" => "CD4069",
                    "MS4007" => "CD4007",
                    "MS_1685S_ASSUMED" => "Q2SC1685S",
                    "MS_N_ASSUMED" => "Q2SC945",
                    "MS_JO_ASSUMED" => "J2SK30AO",
                    "MS_D_ASSUMED" => "D1S1555",
                    "MS_LED_ASSUMED" => "DLED",
                    "K35_N" => "Q2SC1623",
                    "K35_P" => "Q2SA812",
                    "K35_J_ASSUMED" => "J2SK94",
                    _ => return Err(format!("unmapped model {row}")),
                };
                if after[count + 1] != expected {
                    return Err(format!("model mismatch {row}"));
                }
            }
        }
    }
    if !old.is_empty() || !lines.is_empty() || used.len() != parts.len() {
        return Err(format!(
            "not bijective: old={:?}, emitted={:?}, used={} parts={}",
            old.keys(),
            lines.keys(),
            used.len(),
            parts.len()
        ));
    }
    Ok(())
}
#[test]
fn reviewed_filter_vca_envelope_mg_elements_and_typed_parts_are_bijective() {
    let (panel, trims) = fixture_patch();
    let parts = circuit::parts(&filters::SECTIONS, &panel, &trims).expect("parts");
    compare(&parts).expect("reviewed equivalence");
}
#[test]
fn filter_equivalence_rejects_changed_values_nodes_models_missing_and_extra_parts() {
    let (panel, trims) = fixture_patch();
    let parts = circuit::parts(&filters::SECTIONS, &panel, &trims).expect("parts");
    compare(&parts).expect("mutation baseline");
    let mut bad = parts.clone();
    bad[0].kind = Kind::R(471.0);
    assert!(compare(&bad).is_err());
    let mut bad = parts.clone();
    bad[0].nodes[0] = "wrong".into();
    assert!(compare(&bad).is_err());
    let mut bad = parts.clone();
    bad.iter_mut()
        .find(|p| p.refdes == "Q1" && p.instance == "ic9")
        .expect("Q1")
        .nodes[2] = "hp_p2".into();
    assert!(compare(&bad).is_err());
    let mut bad = parts.clone();
    bad.iter_mut()
        .find(|p| p.refdes == "IC18.a")
        .expect("IC18.a")
        .kind = Kind::OpAmp("OATL081");
    assert!(compare(&bad).is_err());
    let mut bad = parts.clone();
    bad.pop();
    assert!(compare(&bad).is_err());
    let mut bad = parts;
    let mut extra = bad[0].clone();
    extra.refdes = "EXTRA".into();
    bad.push(extra);
    assert!(compare(&bad).is_err());
}
