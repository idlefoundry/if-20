//! Literal mapping from the cross-vendor fixture at 9a73c7e to the typed pitch side.
//! Pots map each resistor half to the same typed track. Names, pins, helper losses
//! and aliases are T12 metadata; the only electrical differences are T1, D15 and
//! D16's disclosed T12 contact/end-segment resistances. No tolerance is a waiver.
use ms20_circuit::{
    Panel, Trims, circuit,
    part::{Kind, Part},
};
use ms20_lab::{netlist, pitch};
use std::collections::{BTreeMap, BTreeSet};

// Columns: fixture block, fixture element, typed section, printed part/alias,
// emitted pot half (u/l or -), allowed finding. Every row is consumed exactly once.
const MAPPING: &str = r"keyboard	Rkey_low_shunt	keyboard	KEY_LOW_SHUNT	-	=
keyboard	Rkey_series00	keyboard	KEY_SERIES00	-	=
keyboard	Rkey_series01	keyboard	KEY_SERIES01	-	=
keyboard	Rkey_series02	keyboard	KEY_SERIES02	-	=
keyboard	Rkey_series03	keyboard	KEY_SERIES03	-	=
keyboard	Rkey_series04	keyboard	KEY_SERIES04	-	=
keyboard	Rkey_series05	keyboard	KEY_SERIES05	-	=
keyboard	Rkey_series06	keyboard	KEY_SERIES06	-	=
keyboard	Rkey_series07	keyboard	KEY_SERIES07	-	=
keyboard	Rkey_series08	keyboard	KEY_SERIES08	-	=
keyboard	Rkey_series09	keyboard	KEY_SERIES09	-	=
keyboard	Rkey_series10	keyboard	KEY_SERIES10	-	=
keyboard	Rkey_series11	keyboard	KEY_SERIES11	-	=
keyboard	Rkey_series12	keyboard	KEY_SERIES12	-	=
keyboard	Rkey_series13	keyboard	KEY_SERIES13	-	=
keyboard	Rkey_series14	keyboard	KEY_SERIES14	-	=
keyboard	Rkey_series15	keyboard	KEY_SERIES15	-	=
keyboard	Rkey_series16	keyboard	KEY_SERIES16	-	=
keyboard	Rkey_series17	keyboard	KEY_SERIES17	-	=
keyboard	Rkey_series18	keyboard	KEY_SERIES18	-	=
keyboard	Rkey_series19	keyboard	KEY_SERIES19	-	=
keyboard	Rkey_series20	keyboard	KEY_SERIES20	-	=
keyboard	Rkey_series21	keyboard	KEY_SERIES21	-	=
keyboard	Rkey_series22	keyboard	KEY_SERIES22	-	=
keyboard	Rkey_series23	keyboard	KEY_SERIES23	-	=
keyboard	Rkey_series24	keyboard	KEY_SERIES24	-	=
keyboard	Rkey_series25	keyboard	KEY_SERIES25	-	=
keyboard	Rkey_series26	keyboard	KEY_SERIES26	-	=
keyboard	Rkey_series27	keyboard	KEY_SERIES27	-	=
keyboard	Rkey_series28	keyboard	KEY_SERIES28	-	=
keyboard	Rkey_series29	keyboard	KEY_SERIES29	-	=
keyboard	Rkey_series30	keyboard	KEY_SERIES30	-	=
keyboard	Rkey_series31	keyboard	KEY_SERIES31	-	=
keyboard	Rkey_series32	keyboard	KEY_SERIES32	-	=
keyboard	Rkey_series33	keyboard	KEY_SERIES33	-	=
keyboard	Rkey_series34	keyboard	KEY_SERIES34	-	=
keyboard	Rkey_series35	keyboard	KEY_SERIES35	-	=
keyboard	Rkey_shunt01	keyboard	KEY_SHUNT01	-	=
keyboard	Rkey_shunt03	keyboard	KEY_SHUNT03	-	=
keyboard	Rkey_shunt05	keyboard	KEY_SHUNT05	-	=
keyboard	Rkey_shunt07	keyboard	KEY_SHUNT07	-	=
keyboard	Rkey_shunt09	keyboard	KEY_SHUNT09	-	=
keyboard	Rkey_shunt11	keyboard	KEY_SHUNT11	-	=
keyboard	Rkey_shunt13	keyboard	KEY_SHUNT13	-	=
keyboard	Rkey_shunt15	keyboard	KEY_SHUNT15	-	=
keyboard	Rkey_shunt17	keyboard	KEY_SHUNT17	-	=
keyboard	Rkey_shunt19	keyboard	KEY_SHUNT19	-	=
keyboard	Rkey_shunt21	keyboard	KEY_SHUNT21	-	=
keyboard	Rkey_shunt23	keyboard	KEY_SHUNT23	-	=
keyboard	Rkey_shunt25	keyboard	KEY_SHUNT25	-	=
keyboard	Rkey_shunt27	keyboard	KEY_SHUNT27	-	=
keyboard	Rkey_shunt29	keyboard	KEY_SHUNT29	-	=
keyboard	Rkey_shunt31	keyboard	KEY_SHUNT31	-	=
keyboard	Rkey_shunt33	keyboard	KEY_SHUNT33	-	=
keyboard	Rkey_shunt35	keyboard	KEY_SHUNT35	-	=
keyboard	Rkey_terminal	keyboard	KEY_TERMINAL	-	=
keyboard	Skey0	keyboard	KEY24	-	T12
keyboard	R34	keyboard	R34	-	=
keyboard	R35	keyboard	R35	-	=
keyboard	RVR4	keyboard	VR4	-	T12
keyboard	R33	keyboard	R33	-	=
keyboard	X4a	keyboard	IC4.a	-	D15,T12
keyboard	R30	keyboard	R30	-	=
keyboard	RVR10	keyboard	VR10	-	T12
keyboard	R31	keyboard	R31	-	=
keyboard	C7	keyboard	C7	-	=
keyboard	J23	keyboard	J23	-	D15,T12
keyboard	X5	keyboard	IC5	-	D15,T12
keyboard	C6	keyboard	C6	-	=
keyboard	R3_hi	keyboard	VR3	u	T12
keyboard	R3_lo	keyboard	VR3	l	T12
keyboard	R32	keyboard	R32	-	=
keyboard	R46	keyboard	R46	-	=
keyboard	R141	keyboard	R141	-	=
keyboard	R88	keyboard	R88	-	=
keyboard	R87	keyboard	R87	-	=
keyboard	X13a	keyboard	IC13.a	-	D15,T12
keyboard	R85	keyboard	R85	-	=
keyboard	C17	keyboard	C17	-	=
keyboard	R84	keyboard	R84	-	=
keyboard	R83	keyboard	R83	-	=
keyboard	X13b	keyboard	IC13.b	-	D15,T12
keyboard	D11	keyboard	D11	-	D15,T12
keyboard	R82	keyboard	R82	-	=
keyboard	R81	keyboard	R81	-	=
keyboard	R80	keyboard	R80	-	=
keyboard	Dkey_led	keyboard	LED2	-	D15,T12
keyboard	R89	keyboard	R89	-	=
keyboard	C21	keyboard	C21	-	=
keyboard	R142	keyboard	R142	-	=
keyboard	Q16	keyboard	Q16	-	D15,T12
keyboard	R140	keyboard	R140	-	=
keyboard	R143	keyboard	R143	-	=
keyboard	C20	keyboard	C20	-	=
keyboard	C19	keyboard	C19	-	=
keyboard	R139	keyboard	R139	-	=
keyboard	R137	keyboard	R137	-	=
keyboard	R135	keyboard	R135	-	=
keyboard	C18	keyboard	C18	-	=
keyboard	Q15	keyboard	Q15	-	D15,T12
keyboard	Q14	keyboard	Q14	-	D15,T12
keyboard	R138	keyboard	R138	-	=
keyboard	R136	keyboard	R136	-	=
keyboard	D13	keyboard	D13	-	D15,T12
keyboard	D12	keyboard	D12	-	D15,T12
keyboard	Dkey_detect	keyboard	D_HOLD_UNNUMBERED	-	D15,T12
keyboard	Q13	keyboard	Q13	-	D15,T12
keyboard	R86	keyboard	R86	-	=
keyboard	R133	keyboard	R133	-	=
keyboard	R134	keyboard	R134	-	=
keyboard	R132	keyboard	R132	-	=
one	R25	vco1	R25	-	=
one	R27	vco1	R27	-	=
one	Rrange_contact	vco1	SW-2.contact	-	T12
one	R26	vco1	R26	-	=
one	R24	vco1	R24	-	=
one	R23	vco1	R23	-	=
one	R22	vco1	R22	-	=
one	R21	vco1	R21	-	=
one	R20	vco1	R20	-	=
one	Rnull_factory_hi	vco1	VR2	u	T12
one	Rnull_factory_lo	vco1	VR2	l	T12
one	R29	vco1	R29	-	=
one	R203	vco1	R203	-	=
one	R201	vco1	R201	-	=
one	R202	vco1	R202	-	=
one	Xlog	vco1	IC3	-	D15,T12
one	Qlog	vco1	Q6.a	-	D15,T12
one	Qexponential	vco1	Q6.b	-	D15,T12
one	Dlog	vco1	D5	-	D15,T12
one	R28	vco1	R28	-	=
one	C5	vco1	C5	-	=
one	R1_hi	vco1	VR1	u	T12
one	R1_lo	vco1	VR1	l	T12
one	R19	vco1	R19	-	=
one	R18	vco1	R18	-	=
one	Jcascode	vco1	Q5	-	T1,D15,T12
one	Jbuffer	vco1	Q1	-	D15,T12
one	Qthreshold	vco1	Q2	-	D15,T12
one	Qreset	vco1	Q3	-	D15,T12
one	Qpullup	vco1	Q4	-	D15,T12
one	Dreset	vco1	D4	-	D15,T12
one	R15	vco1	R15	-	=
one	R14	vco1	R14	-	=
one	R17	vco1	R17	-	=
one	R16	vco1	R16	-	=
one	C2	vco1	C2	-	=
one	Rtiming_esr_assumed	vco1	TIMING_ESR_ASSUMED	-	=
one	C3	vco1	C3	-	=
one	C4	vco1	C4	-	=
one	C1	vco1	C1	-	=
one	R13	vco1	R13	-	=
one	R10	vco1	R10	-	=
one	R11	vco1	R11	-	=
one	R9_hi	vco1	VR9	u	T12
one	R9_lo	vco1	VR9	l	T12
one	R12	vco1	R12	-	=
one	X2a	vco1	IC2.a	-	D15,T12
one	R2	vco1	R2	-	=
one	R1	vco1	R1	-	=
one	R4	vco1	R4	-	=
one	D2	vco1	D2	-	D15,T12
one	D3	vco1	D3	-	D15,T12
one	X2b	vco1	IC2.b	-	D15,T12
one	R8	vco1	R8	-	=
one	R9	vco1	R9	-	=
one	R5	vco1	R5	-	=
one	R6	vco1	R6	-	=
one	R7	vco1	R7	-	=
one	RSW1signal	mixer	SW-1.signal	-	T12
two	R41	vco2	R41	-	=
two	R54	vco2	R54	-	=
two	R52	vco2	R52	-	=
two	R53	vco2	R53	-	=
two	Rrange_contact	vco2	SCALE2.contact	-	T12
two	R48	vco2	R48	-	=
two	R49	vco2	R49	-	=
two	R50	vco2	R50	-	=
two	R51	vco2	R51	-	=
two	Rnull_factory_hi	vco2	VR5	u	T12
two	Rnull_factory_lo	vco2	VR5	l	T12
two	R42	vco2	R42	-	=
two	R205	vco2	R205	-	=
two	R204	vco2	R204	-	=
two	R206	vco2	R206	-	=
two	Xlog	vco2	IC7	-	D15,T12
two	Qlog	vco2	Q7.a	-	D15,T12
two	Qexponential	vco2	Q7.b	-	D15,T12
two	Dlog	vco2	D6	-	D15,T12
two	R45	vco2	R45	-	=
two	C8	vco2	C8	-	=
two	R6_hi	vco2	VR6	u	T12
two	R6_lo	vco2	VR6	l	T12
two	R56	vco2	R56	-	=
two	R47	vco2	R47	-	=
two	R12_hi	vco2	VR2.PITCH	u	T9,T12
two	R12_lo	vco2	VR2.PITCH	l	T9,T12
two	R55	vco2	R55	-	=
two	Jcascode	vco2	Q8	-	T1,D15,T12
two	Jbuffer	vco2	Q12	-	D15,T12
two	Qthreshold	vco2	Q11	-	D15,T12
two	Qreset	vco2	Q10	-	D15,T12
two	Qpullup	vco2	Q9	-	D15,T12
two	Dreset	vco2	D7	-	D15,T12
two	R59	vco2	R59	-	=
two	R60	vco2	R60	-	=
two	R57	vco2	R57	-	=
two	R58	vco2	R58	-	=
two	C11	vco2	C11	-	=
two	Rtiming_esr_assumed	vco2	TIMING_ESR_ASSUMED	-	=
two	C10	vco2	C10	-	=
two	C9	vco2	C9	-	=
two	C12	vco2	C12	-	=
two	R61	vco2	R61	-	=
two	R70	vco2	R70	-	=
two	R69	vco2	R69	-	=
two	X6a	vco2	IC6.a	-	D15,T12
two	R63	vco2	R63	-	=
two	R64	vco2	R64	-	=
two	D1	ring	D1	-	D15,T12
two	D8	ring	D8	-	D15,T12
two	R3	ring	R3	-	=
two	R68	ring	R68	-	=
two	X1a	ring	IC1.a	-	D15,T12
two	X1b	ring	IC1.b	-	D15,T12
two	X1c	ring	IC1.c	-	D15,T12
two	X1d	ring	IC1.d	-	D15,T12
two	R65	ring	R65	-	=
two	R66	ring	R66	-	=
two	R67	ring	R67	-	=
two	RSW4signal	mixer	SW-4.signal	-	T12
pitch	R71	total	R71	-	=
pitch	R72	total	R72	-	=
pitch	X6b	total	IC6.b	-	D15,T12
pitch	X4b	total	IC4.b	-	D15,T12
pitch	R15_hi	total	VR15	u	T12
pitch	R15_lo	total	VR15	l	T12
pitch	R43	total	R43	-	=
pitch	R16_hi	total	VR16	u	T12
pitch	R16_lo	total	VR16	l	T12
pitch	R44	total	R44	-	=
pitch	R11_hi	total	VR11	u	T12
pitch	R11_lo	total	VR11	l	T12
pitch	R36	total	R36	-	=
pitch	R37	total	R37	-	=
pitch	R39	total	R39	-	=
pitch	R40	total	R40	-	=
pitch	R38	total	R38	-	=
mixer	R13_hi	mixer	VR13	u	T12
mixer	R13_lo	mixer	VR13	l	T12
mixer	R14_hi	mixer	VR14	u	T12
mixer	R14_lo	mixer	VR14	l	T12
mixer	R75	mixer	R75	-	=
mixer	R72_mixer	mixer	R77	-	T8
mixer	R90	mixer	R90	-	=
mixer	R73	mixer	R73	-	=
mixer	R74	mixer	R74	-	=
mixer	X8a	mixer	IC8.a	-	D15,T12
top	RJ26_normal	keyboard	J26.normal	-	T12
top	RJ24_normal	vco2	J24.normal	-	T12
top	RJ4_normal	total	J4.normal	-	T12
top	RJ6_normal	total	J6.normal	-	T12
top	RJ13_normal	mixer	J13.normal	-	T12
top	R207	keyboard	R207	-	=";
// Columns: fixture block, old node, new node. One renaming applies to all six sections.
const NODES: &str = r"keyboard	0	0
keyboard	key0	keyboard_key0
keyboard	key1	keyboard_key1
keyboard	key10	keyboard_key10
keyboard	key11	keyboard_key11
keyboard	key12	keyboard_key12
keyboard	key13	keyboard_key13
keyboard	key14	keyboard_key14
keyboard	key15	keyboard_key15
keyboard	key16	keyboard_key16
keyboard	key17	keyboard_key17
keyboard	key18	keyboard_key18
keyboard	key19	keyboard_key19
keyboard	key2	keyboard_key2
keyboard	key20	keyboard_key20
keyboard	key21	keyboard_key21
keyboard	key22	keyboard_key22
keyboard	key23	keyboard_key23
keyboard	key24	keyboard_key24
keyboard	key25	keyboard_key25
keyboard	key26	keyboard_key26
keyboard	key27	keyboard_key27
keyboard	key28	keyboard_key28
keyboard	key29	keyboard_key29
keyboard	key3	keyboard_key3
keyboard	key30	keyboard_key30
keyboard	key31	keyboard_key31
keyboard	key32	keyboard_key32
keyboard	key33	keyboard_key33
keyboard	key34	keyboard_key34
keyboard	key35	keyboard_key35
keyboard	key36	keyboard_key36
keyboard	key4	keyboard_key4
keyboard	key5	keyboard_key5
keyboard	key6	keyboard_key6
keyboard	key7	keyboard_key7
keyboard	key8	keyboard_key8
keyboard	key9	keyboard_key9
keyboard	key_buffer	keyboard_key_buffer
keyboard	key_buffered	keyboard_key_buffered
keyboard	key_channel	keyboard_key_channel
keyboard	key_detect	keyboard_key_detect
keyboard	key_detect_diode	keyboard_key_detect_diode
keyboard	key_detect_minus	keyboard_key_detect_minus
keyboard	key_detect_plus	keyboard_key_detect_plus
keyboard	key_edge_base	keyboard_key_edge_base
keyboard	key_edge_collector	keyboard_key_edge_collector
keyboard	key_edge_feed	keyboard_key_edge_feed
keyboard	key_hold_base	keyboard_key_hold_base
keyboard	key_hold_emitter	keyboard_key_hold_emitter
keyboard	key_hold_gate	keyboard_key_hold_gate
keyboard	key_led_cathode	keyboard_key_led_cathode
keyboard	key_null1	keyboard_key_null1
keyboard	key_null5	keyboard_key_null5
keyboard	key_null_wiper	keyboard_key_null_wiper
keyboard	key_p14_collector	keyboard_key_p14_collector
keyboard	key_p14_emitter	keyboard_key_p14_emitter
keyboard	key_p15_base	keyboard_key_p15_base
keyboard	key_p15_collector	keyboard_key_p15_collector
keyboard	key_p15_emitter	keyboard_key_p15_emitter
keyboard	key_plus	keyboard_key_plus
keyboard	key_pressed	key_pressed
keyboard	key_ratio_low	keyboard_key_ratio_low
keyboard	key_storage	keyboard_key_storage
keyboard	key_trigger_delay	keyboard_key_trigger_delay
keyboard	key_trigger_diode	keyboard_key_trigger_diode
keyboard	key_trigger_drive	keyboard_key_trigger_drive
keyboard	key_trigger_plus	keyboard_key_trigger_plus
keyboard	keyboard_bus	keyboard_keyboard_bus
keyboard	keyboard_cv	keyboard_cv
keyboard	keyboard_normal_trigger	keyboard_normal_trigger
keyboard	keyboard_trigger	keyboard_trigger
keyboard	portamento_feed	keyboard_portamento_feed
keyboard	vn	vn
keyboard	vp	vp
mixer	0	0
mixer	ext_signal	ext_signal
mixer	mix1	mixer_mix1
mixer	mix2	mixer_mix2
mixer	mix_plus	mixer_mix_plus
mixer	mix_sum	mixer_mix_sum
mixer	mixed	mixed
mixer	vn	vn
mixer	vp	vp
mixer	wave1	wave1
mixer	wave2	wave2
one	0	0
one	buffer	vco1_buffer
one	common	vco1_common
one	divider	vco1_divider
one	exp_control	exp_control
one	ladder1	vco1_ladder1
one	ladder2	vco1_ladder2
one	ladder3	vco1_ladder3
one	ladder4	vco1_ladder4
one	ladder5	vco1_ladder5
one	ladder6	vco1_ladder6
one	ladder7	vco1_ladder7
one	log_output	vco1_log_output
one	negative_rectifier	vco1_negative_rectifier
one	null1	vco1_null1
one	null5	vco1_null5
one	null_wiper	vco1_null_wiper
one	pitch_control	vco1_pitch_control
one	pitch_cv	vco1_cv
one	pitch_trim_wiper	vco1_pitch_trim_wiper
one	positive_rectifier	vco1_positive_rectifier
one	pullup_base	vco1_pullup_base
one	pulse	vco1_pulse
one	pulse_drive	pulse_drive
one	pw_low	vco1_pw_low
one	pw_reference	vco1_pw_reference
one	pw_wiper	vco1_pw_wiper
one	ramp	vco1_ramp
one	raw	raw
one	reset_collector	vco1_reset_collector
one	reset_drive	vco1_reset_drive
one	saw	vco1_saw
one	saw_wave	vco1_saw_wave
one	sink_drain	vco1_sink_drain
one	sink_source	vco1_sink_source
one	small_reference	vco1_small_reference
one	sum	vco1_sum
one	timing_terminal	vco1_timing_terminal
one	triangle	vco1_triangle
one	triangle_drive	vco1_triangle_drive
one	triangle_sum	vco1_triangle_sum
one	vn	vn
one	vp	vp
one	wave1	wave1
pitch	0	0
pitch	eg_wiper	total_eg_wiper
pitch	exp_control	exp_control
pitch	exp_output	total_exp_output
pitch	exp_plus	total_exp_plus
pitch	exp_sum	total_exp_sum
pitch	external_pitch	external_pitch
pitch	master_wiper	total_master_wiper
pitch	mg_wiper	total_mg_wiper
pitch	mod_plus	total_mod_plus
pitch	to_vcf	to_vcf
pitch	total_modulation	total_modulation
pitch	vn	vn
pitch	vp	vp
top	0	0
top	eg1_vco	eg1_vco
top	ext_signal	ext_signal
top	external_pitch	external_pitch
top	keyboard_cv	keyboard_cv
top	mg_triangle	mg_triangle
top	total_modulation	total_modulation
top	vco1_cv	vco1_cv
top	vco2_cv	vco2_cv
top	vp	vp
two	0	0
two	buffer	vco2_buffer
two	common	vco2_common
two	divider	vco2_divider
two	exp_control	exp_control
two	interval_wiper	vco2_interval_wiper
two	ladder1	vco2_ladder1
two	ladder2	vco2_ladder2
two	ladder3	vco2_ladder3
two	ladder4	vco2_ladder4
two	ladder5	vco2_ladder5
two	ladder6	vco2_ladder6
two	ladder7	vco2_ladder7
two	log_output	vco2_log_output
two	null1	vco2_null1
two	null5	vco2_null5
two	null_wiper	vco2_null_wiper
two	pitch_control	vco2_pitch_control
two	pitch_cv	vco2_cv
two	pitch_trim_wiper	vco2_pitch_trim_wiper
two	pullup_base	vco2_pullup_base
two	pulse_drive	pulse_drive
two	ramp	vco2_ramp
two	raw	raw
two	reset_collector	vco2_reset_collector
two	reset_drive	vco2_reset_drive
two	ring_a	ring_ring_a
two	ring_b	ring_ring_b
two	ring_first	ring_ring_first
two	ring_logic	ring_ring_logic
two	ring_lower	ring_ring_lower
two	ring_upper	ring_ring_upper
two	ring_wave	ring_wave
two	saw	vco2_saw
two	saw2	vco2_saw
two	sink_drain	vco2_sink_drain
two	sink_source	vco2_sink_source
two	small_reference	vco2_small_reference
two	sum	vco2_sum
two	timing_terminal	vco2_timing_terminal
two	vco2_comparator	vco2_comparator
two	vco2_pulse	vco2_vco2_pulse
two	vco2_reference	vco2_vco2_reference
two	vn	vn
two	vp	vp
two	wave2	wave2";
// D15 names a card change, never a changed external connection.
const MODELS: &[(&str, &str)] = &[
    ("MS4558", "OA4558"),
    ("MSTL081NULL", "TL081_NULL"),
    ("MSCA3140NULL", "CA3140_NULL"),
    ("MS_PAIR_ASSUMED", "Q2SC1583"),
    ("MS_JO_ASSUMED", "J2SK30AO"),
    ("MS_JGR_ASSUMED", "J2SK30AGR"),
    ("MS_1685S_ASSUMED", "Q2SC1685S"),
    ("MS_564S_ASSUMED", "Q2SA564S"),
    ("MS_D_ASSUMED", "D1S1555"),
    ("MS_LED_ASSUMED", "DLED"),
    ("MS4011", "CD4011"),
];

fn fixture_elements() -> BTreeMap<(String, String), Vec<String>> {
    let mut elements = BTreeMap::new();
    let mut block = "top".to_string();
    for line in include_str!("fixtures/reviewed-voice.cir").lines() {
        let fields: Vec<_> = line.split_whitespace().map(String::from).collect();
        let Some(id) = fields.first() else { continue };
        if id == ".subckt" {
            block = fields[1]
                .strip_prefix("MS_BLOCK_")
                .unwrap_or("other")
                .into();
            continue;
        }
        if id == ".ends" {
            block = "top".into();
            continue;
        }
        if ["keyboard", "one", "two", "pitch", "mixer"].contains(&block.as_str()) {
            if "RCQDJXS".contains(id.chars().next().expect("id")) {
                assert!(
                    elements
                        .insert((block.clone(), id.clone()), fields)
                        .is_none()
                );
            }
        } else if block == "top"
            && [
                "RJ26_normal",
                "RJ24_normal",
                "RJ4_normal",
                "RJ6_normal",
                "RJ13_normal",
                "R207",
            ]
            .contains(&id.as_str())
        {
            assert!(
                elements
                    .insert((block.clone(), id.clone()), fields)
                    .is_none()
            );
        }
    }
    elements
}
fn fixture_patch() -> (Panel, Trims) {
    // These positions come from the literal reviewed deck, not new calibration.
    (
        Panel::default(),
        Trims {
            keyboard_ratio: 0.48486328125,
            keyboard_null: 0.241943359375,
            one_pitch: 0.389385714671,
            one_null: 0.0,
            two_pitch: 0.266937808247,
            two_null: 0.0,
            ..Trims::default()
        },
    )
}
fn compare(parts: &[Part]) -> Result<(), String> {
    let mut old = fixture_elements();
    let wire: Vec<_> = include_str!("fixtures/reviewed-voice.cir")
        .lines()
        .find(|l| l.starts_with("Vsaw2_port "))
        .ok_or("missing T12 wire")?
        .split_whitespace()
        .collect();
    if wire != ["Vsaw2_port", "saw2", "saw", "0"] {
        return Err("changed T12 ideal wire".into());
    }
    let nodes: BTreeMap<_, _> = NODES
        .lines()
        .map(|l| {
            let c: Vec<_> = l.split_whitespace().collect();
            ((c[0], c[1]), c[2])
        })
        .collect();
    let mut used = BTreeSet::new();
    let mut used_lines = BTreeSet::new();
    let generated = netlist::elements(parts)?;
    let mut lines: BTreeMap<_, _> = generated
        .lines()
        .filter(|l| !l.starts_with('.'))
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
    for row in MAPPING.lines() {
        let c: Vec<_> = row.split_whitespace().collect();
        let before = old
            .remove(&(c[0].into(), c[1].into()))
            .ok_or_else(|| format!("unmatched fixture {row}"))?;
        let p = parts
            .iter()
            .find(|p| p.section.id() == c[2] && p.refdes == c[3])
            .ok_or_else(|| format!("unmatched typed {row}"))?;
        used.insert((p.section, p.refdes.clone()));
        let id = netlist::element(p) + if c[4] == "-" { "" } else { c[4] };
        let after = lines
            .remove(id.as_str())
            .ok_or_else(|| format!("missing/duplicate generated {id}"))?;
        if !used_lines.insert(id.clone()) {
            return Err(format!("twice {id}"));
        }
        let kind = before[0].chars().next().expect("id");
        if !after[0].starts_with(kind.to_ascii_lowercase()) {
            return Err(format!("element kind changed {row}"));
        }
        let count = match kind {
            'R' | 'C' | 'D' => 2,
            'Q' | 'J' => 3,
            'S' => 4,
            'X' => before.len() - 2,
            _ => return Err("unknown element".into()),
        };
        let mut renamed: Vec<_> = before[1..=count]
            .iter()
            .map(|n| {
                nodes
                    .get(&(c[0], n.as_str()))
                    .copied()
                    .ok_or_else(|| format!("unmapped node {} {n}", c[0]))
            })
            .collect::<Result<_, _>>()?;
        if kind == 'X' && c[2] != "ring" {
            renamed.swap(2, 4);
            renamed.swap(3, 4);
        }
        if c[1] == "Jcascode" {
            if !c[5].contains("T1") || renamed[1] != format!("{}_sum", c[2]) {
                return Err("unexpected T1 before connection".into());
            }
            renamed[1] = "0";
        }
        if after[1..=count] != renamed {
            return Err(format!(
                "{row}: nodes {:?} != {renamed:?}",
                &after[1..=count]
            ));
        }
        match kind {
            'R' | 'C' => {
                let legacy = before[count + 1]
                    .parse::<f64>()
                    .map_err(|e| e.to_string())?;
                let actual = after[count + 1].parse::<f64>().map_err(|e| e.to_string())?;
                let target = match p.kind {
                    Kind::Link(_) => {
                        if !c[5].contains("T12") || legacy != 0.001 {
                            return Err("changed helper contact".into());
                        }
                        0.1
                    }
                    Kind::Rheostat { r, pos, .. } => {
                        if !c[5].contains("T12") {
                            return Err("unlisted rheostat".into());
                        }
                        let (drawn, position) = match c[1] {
                            "RVR4" => (100000.0, 0.48486328125),
                            "RVR10" => (2000000.0, 0.0),
                            _ => return Err("unknown rheostat".into()),
                        };
                        if r != drawn
                            || pos != position
                            || (legacy - (drawn * position).max(0.001)).abs() > 1e-8
                        {
                            return Err(format!("rheostat track changed {row}"));
                        }
                        legacy.max(0.1)
                    }
                    Kind::Pot { r, pos, .. } | Kind::Trim { r, pos } => {
                        // Legacy end clamps added 1 mOhm beyond the printed total;
                        // D16 preserves the printed total with 0.1 ohm segments.
                        let endpoint = pos == 0.0 || pos == 1.0;
                        let before_expected = if c[4] == "u" {
                            (r * (1.0 - pos)).max(0.001)
                        } else {
                            (r * pos).max(0.001)
                        };
                        if (legacy - before_expected).abs() > r * 1e-11 {
                            return Err(format!("legacy track value changed {row}"));
                        }
                        if endpoint && !c[5].contains("T12") {
                            return Err("unlisted endpoint change".into());
                        }
                        let lo = (r * pos).clamp(0.1, r - 0.1);
                        if c[4] == "u" { r - lo } else { lo }
                    }
                    _ => legacy,
                };
                if !legacy.is_finite()
                    || !actual.is_finite()
                    || (target - actual).abs() > target.abs() * 1e-12
                {
                    return Err(format!("value mismatch {row}: {actual} != {target}"));
                }
            }
            'S' => {
                if !matches!(p.kind, Kind::KeyContact)
                    || !c[5].contains("T12")
                    || before[5] != "MS_KEY_CONTACT"
                {
                    return Err("changed key contact".into());
                }
                let model = format!(".model {id}_model SW(Ron=0.1 Roff=1e15 Vt=2.5 Vh=0)");
                if !generated
                    .lines()
                    .any(|l| l.split(" $ ").next() == Some(model.as_str()))
                    || after[5] != format!("{id}_model")
                {
                    return Err("missing contact model".into());
                }
                if !include_str!("fixtures/reviewed-voice.cir")
                    .contains(".model MS_KEY_CONTACT SW(Ron=.001 Roff=1e15 Vt=2.5 Vh=0)")
                {
                    return Err("changed legacy contact model".into());
                }
            }
            _ => {
                if !c[5].contains("D15") {
                    return Err("unlisted device replacement".into());
                }
                let expected = MODELS
                    .iter()
                    .find(|m| m.0 == before[count + 1])
                    .ok_or("unmapped device")?
                    .1;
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
fn reviewed_pitch_elements_and_typed_parts_are_bijective_with_named_fixes() {
    let (panel, trims) = fixture_patch();
    let parts = circuit::parts(&pitch::SECTIONS, &panel, &trims).expect("parts");
    compare(&parts).expect("reviewed equivalence");
}
#[test]
fn equivalence_rejects_changed_values_nodes_models_missing_and_extra_parts() {
    let (panel, trims) = fixture_patch();
    let parts = circuit::parts(&pitch::SECTIONS, &panel, &trims).expect("parts");
    let mut bad = parts.clone();
    bad[0].kind = Kind::R(6801.0);
    assert!(compare(&bad).is_err());
    let mut bad = parts.clone();
    bad[0].nodes[0] = "wrong".into();
    assert!(compare(&bad).is_err());
    let mut bad = parts.clone();
    let p = bad.iter_mut().find(|p| p.refdes == "Q5").expect("Q5");
    p.nodes[1] = "vco1_sum".into();
    assert!(compare(&bad).is_err());
    let mut bad = parts.clone();
    let p = bad.iter_mut().find(|p| p.refdes == "IC3").expect("IC3");
    p.kind = Kind::Subcircuit {
        model: "wrong",
        terminals: 7,
    };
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
