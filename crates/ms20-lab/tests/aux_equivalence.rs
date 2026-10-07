//! Literal archive-to-typed mapping; every fixture element is consumed once.
//! Pot halves and the D15 optical internals map to one typed package/track.
//! Removed contacts/anchors map to the part carrying the corrected connectivity.
use ms20_circuit::{
    Panel, Trims, circuit,
    part::{Kind, Part},
};
use ms20_lab::{aux, netlist};
use std::collections::{BTreeMap, BTreeSet};
// Columns: block, legacy element, typed section, part, pot half, action, findings.
const MAPPING: &str = r"top	C128_C3	noise	C3	-	line	=
top	C128_C4	noise	C4	-	line	=
noise	R31	noise	R31	-	line	=
noise	C5	noise	C5	-	line	=
noise	R32	noise	R32	-	line	=
noise	QTR3	noise	TR3	-	line	D15,T12
noise	Rnoise_anchor	noise	HELPER.collector_anchor	-	line	T12
noise	DTR3av	noise	HELPER.avalanche	-	line	D15,T12
noise	C6	noise	C6	-	line	=
noise	QTR2	noise	TR2	-	line	D15,T12
noise	R34	noise	R34	-	line	=
noise	R33	noise	R33	-	line	=
noise	C7	noise	C7	-	line	=
noise	C8	noise	C8	-	line	=
noise	R36	noise	R36	-	line	=
noise	RVR3	noise	VR3	-	line	T12
noise	X4a	noise	IC4.b	-	line	T11,D15,T12
noise	X4b	noise	IC4.a	-	line	T11,D15,T12
noise	R37	noise	R37	-	line	=
noise	R35	noise	R35	-	line	=
noise	R28	noise	R28	-	line	=
noise	C2	noise	C2	-	line	=
noise	R30	noise	R30	-	line	=
noise	Vnoise_random	noise	HELPER.avalanche	-	noise	T12,D15
noise	Bav_noise	noise	HELPER.avalanche	-	noise	T12,D15
sample	R10	sh	R10	-	line	=
sample	R5	sh	R5	-	line	=
sample	X2a	sh	IC2.a	-	line	D15,T12
sample	R4	sh	R4	-	line	T3
sample	R3	sh	R3	-	line	=
sample	JF1	sh	F1	-	line	D15,T12
sample	D1	sh	D1	-	line	D15,T12
sample	X1	sh	IC1	-	line	D15,T12
sample	C1	sh	C1	-	line	=
sample	R1_hi	sh	VR1	u	line	T12
sample	R1_lo	sh	VR1	l	line	T12
sample	R11	sh	R11	-	line	=
sample	R7	sh	R7	-	line	=
sample	R38	sh	R38	-	line	=
sample	R13	sh	R13	-	line	=
sample	R8	sh	R8	-	line	=
sample	R6	sh	R6	-	line	=
sample	R9	sh	R9	-	line	=
sample	X2b	sh	IC2.b	-	line	D15,T12
mvca	R17	mvca	R17	-	line	=
mvca	R15	mvca	R15	-	line	=
mvca	R16	mvca	R16	-	line	=
mvca	X3a	mvca	IC3.a	-	line	D15,T12
mvca	X3b	mvca	IC3.b	-	line	D15,T12
mvca	R14	mvca	R14	-	line	T2
mvca	R12	mvca	R12	-	line	T2
mvca	RVR2	mvca	VR2	-	line	T2,T12
mvca	R23	mvca	R23	-	line	=
mvca	R22	mvca	R22	-	line	=
mvca	R25	mvca	R25	-	line	=
mvca	R26	mvca	R26	-	line	=
mvca	R27	mvca	R27	-	line	=
mvca	R24	mvca	R24	-	line	=
mvca	Q1	mvca	TR1	-	line	D15,T12
mvca	D2	mvca	D2	-	line	D15,T12
mvca	Vsense	mvca	PHOTO	-	photo	T12,D15,T2
mvca	Dphotoled	mvca	PHOTO	-	photo	T12,D15,T2
mvca	Bphotocharge	mvca	PHOTO	-	photo	T12,D15,T2
mvca	Rphotomemory	mvca	PHOTO	-	photo	T12,D15,T2
mvca	Cphotomemory	mvca	PHOTO	-	photo	T12,D15,T2
mvca	Bphoto	mvca	PHOTO	-	photo	T12,D15,T2
top	Rwheel_upper_half	wheel	WHEEL.upper_half	-	line	T12
top	Rwheel_lower_hi	wheel	WHEEL.lower	u	line	T12
top	Rwheel_lower_lo	wheel	WHEEL.lower	l	line	T12
top	Rbutton_numerical_anchor	wheel	HELPER.button_anchor	-	line	T12
top	RJ15_normal	mvca	R22	-	removed	T7
esp	R51	esp	R51	-	line	=
esp	R7_hi	esp	VR7	u	line	T12,T5
esp	R7_lo	esp	VR7	l	line	T12
esp	R53	esp	R53	-	line	=
esp	C17	esp	C17	-	line	=
esp	X7a	esp	IC7.a	-	line	D15,T12
esp	X7b	esp	IC7.b	-	line	D15,T12
esp	C15	esp	C16	-	line	T11
esp	C16	esp	C15	-	line	T11
esp	Rcoupling_anchor	esp	VR7	-	removed	T5
esp	R50	esp	R50	-	line	=
esp	R49	esp	R49	-	line	=
esp	R47	esp	R47	-	line	=
esp	R46	esp	R46	-	line	=
esp	RJ9normal	esp	R46	-	removed	T7
esp	R55	esp	R55	-	line	=
esp	R56	esp	R56	-	line	=
esp	C12	esp	C12	-	line	=
esp	C10	esp	C10	-	line	=
esp	R52	esp	R52	-	line	=
esp	RVR6hp_feedback	esp	VR6.hp_feedback	-	line	T12
esp	R45	esp	R45	-	line	=
esp	RVR6hp_ground	esp	VR6.hp_ground	-	line	T12
esp	X6a	esp	IC6.a	-	line	D15,T12
esp	R44	esp	R44	-	line	=
esp	RVR5one_first	esp	VR5.one_first	-	line	T12
esp	RVR5one_second	esp	VR5.one_second	-	line	T12
esp	R42	esp	R42	-	line	=
esp	C8	esp	C8	-	line	=
esp	C9	esp	C9	-	line	=
esp	X6b	esp	IC6.b	-	line	D15,T12
esp	R43	esp	R43	-	line	=
esp	RVR5two_first	esp	VR5.two_first	-	line	T12
esp	RVR5two_second	esp	VR5.two_second	-	line	T12
esp	R41	esp	R41	-	line	=
esp	C5	esp	C5	-	line	T6
esp	C7	esp	C7	-	line	=
esp	X5a	esp	IC5.a	-	line	D15,T12
esp	R39	esp	R39	-	line	=
esp	R40	esp	R40	-	line	=
esp	D4	esp	D4	-	line	D15,T12
esp	X1a	esp	IC1.a	-	line	D15,T12
esp	X1b	esp	IC1.b	-	line	D15,T12
esp	D1	esp	D1	-	line	D15,T12
esp	Dtrigger_LED	esp	LED.trigger	-	line	D15,T12
esp	Dpeak_LED	esp	LED.peak	-	line	D15,T12
esp	QTR5	esp	TR5	-	line	D15,T12
esp	R48	esp	R48	-	line	=
esp	C1	esp	C1	-	line	=
esp	R3	esp	R3	-	line	=
esp	R4	esp	R4	-	line	=
esp	R2	esp	R2	-	line	=
esp	R11	esp	R11	-	line	=
esp	R35	esp	R35	-	line	=
esp	R20	esp	R20	-	line	=
esp	R1	esp	R1	-	line	=
esp	R3_hi	esp	VR3	u	line	T12
esp	R3_lo	esp	VR3	l	line	T12
esp	R21	esp	R21	-	line	=
esp	R19	esp	R19	-	line	=
esp	R9	esp	R9	-	line	=
esp	R34	esp	R34	-	line	=
esp	R8	esp	R8	-	line	=
esp	R7	esp	R7	-	line	=
esp	R5	esp	R5	-	line	=
esp	R6	esp	R6	-	line	=
esp	R33	esp	R33	-	line	=
esp	R30	esp	R30	-	line	=
esp	R29	esp	R29	-	line	=
esp	R28	esp	R28	-	line	=
esp	R31	esp	R31	-	line	=
esp	X2a	esp	IC2.a	-	line	D15,T12
esp	X2b	esp	IC2.b	-	line	D15,T12
esp	C3	esp	C3	-	line	=
esp	C4	esp	C4	-	line	=
esp	R13	esp	R13	-	line	=
esp	R15	esp	R15	-	line	=
esp	D2	esp	D2	-	line	D15,T12
esp	D3	esp	D3	-	line	D15,T12
esp	QTR2	esp	TR2	-	line	D15,T12
esp	R12	esp	R12	-	line	=
esp	R14	esp	R14	-	line	=
esp	R10	esp	R10	-	line	=
esp	C2	esp	C2	-	line	=
esp	R16	esp	R16	-	line	=
esp	R23	esp	R23	-	line	=
esp	R17	esp	R17	-	line	=
esp	R24	esp	R24	-	line	=
esp	RVR2	esp	VR2	-	line	T12
esp	R25	esp	R25	-	line	=
esp	R26	esp	R26	-	line	=
esp	X2c	esp	IC2.c	-	line	D15,T12
esp	X2d	esp	IC2.d	-	line	D15,T12
esp	R27	esp	R27	-	line	=
esp	R32	esp	R32	-	line	=
esp	X4_0	esp	IC4.a	-	line	D15,T12
esp	X4_1	esp	IC4.b	-	line	D15,T12
esp	X4_2	esp	IC4.c	-	line	D15,T12
esp	X4_3	esp	IC4.d	-	line	D15,T12
esp	X4_4	esp	IC4.e	-	line	D15,T12
esp	X4_5	esp	IC4.f	-	line	D15,T12
esp	R37	esp	R37	-	line	=
esp	RVR6cv_first	esp	VR6.cv_first	-	line	T12
esp	RVR6cv_second	esp	VR6.cv_second	-	line	T12
esp	R54	esp	R54	-	line	=
esp	C11	esp	C11	-	line	=
esp	C6	esp	C6	-	line	=
esp	X3	esp	IC3	-	line	D15,T12
esp	R1_hi	esp	VR1	u	line	T12
esp	R1_lo	esp	VR1	l	line	T12
esp	R22	esp	R22	-	line	=
esp	R36	esp	R36	-	line	=
esp	R38	esp	R38	-	line	=
esp	R4_hi	esp	VR4	u	line	T12
esp	R4_lo	esp	VR4	l	line	T12
esp	C13	esp	C13	-	line	=
esp	C14	esp	C14	-	line	=";
// One consistent node renaming, including T2/T7's corrected shared tip.
const NODES: &str = r"esp	0	0
esp	esp_amplifier	esp_amplifier
esp	esp_amplifier_out	esp_amplifier_out
esp	esp_coupling_mid	esp_coupling_mid
esp	esp_cv_after	esp_cv_after
esp	esp_cv_before	esp_cv_before
esp	esp_cv_bottom	esp_cv_bottom
esp	esp_cv_drive	esp_cv_drive
esp	esp_cv_mid	esp_cv_mid
esp	esp_cv_null1	esp_cv_null1
esp	esp_cv_null5	esp_cv_null5
esp	esp_cv_null_wiper	esp_cv_null_wiper
esp	esp_cv_out	esp_cv_out
esp	esp_cv_plus	esp_cv_plus
esp	esp_cv_top	esp_cv_top
esp	esp_edge_one	esp_edge_one
esp	esp_edge_one_diode	esp_edge_one_diode
esp	esp_edge_two	esp_edge_two
esp	esp_edge_two_diode	esp_edge_two_diode
esp	esp_envelope_out	esp_envelope_out
esp	esp_envelope_raw	esp_envelope_raw
esp	esp_envelope_sum	esp_envelope_sum
esp	esp_filter_out	esp_filter_out
esp	esp_first	esp_first
esp	esp_first_sum	esp_first_sum
esp	esp_fv_base	esp_fv_base
esp	esp_fv_pulse	esp_fv_pulse
esp	esp_fv_reference	esp_fv_reference
esp	esp_fv_storage	esp_fv_storage
esp	esp_fv_threshold	esp_fv_threshold
esp	esp_fv_trim_mid	esp_fv_trim_mid
esp	esp_hp_feed	esp_hp_feed
esp	esp_hp_feedback_r	esp_hp_feedback_r
esp	esp_hp_ground_r	esp_hp_ground_r
esp	esp_hp_mid	esp_hp_mid
esp	esp_hp_out	esp_hp_out
esp	esp_hp_plus	esp_hp_plus
esp	esp_input	esp_input
esp	esp_inverted_out	esp_inverted_out
esp	esp_logic_10	esp_logic_10
esp	esp_logic_12	esp_logic_12
esp	esp_logic_2	esp_logic_2
esp	esp_logic_4	esp_logic_4
esp	esp_logic_6	esp_logic_6
esp	esp_logic_8	esp_logic_8
esp	esp_logic_input	esp_logic_input
esp	esp_lp_one	esp_lp_one
esp	esp_lp_one_after	esp_lp_one_after
esp	esp_lp_one_before	esp_lp_one_before
esp	esp_lp_one_mid	esp_lp_one_mid
esp	esp_lp_one_plus	esp_lp_one_plus
esp	esp_lp_two	esp_lp_two
esp	esp_lp_two_after	esp_lp_two_after
esp	esp_lp_two_before	esp_lp_two_before
esp	esp_lp_two_mid	esp_lp_two_mid
esp	esp_lp_two_plus	esp_lp_two_plus
esp	esp_peak	esp_peak
esp	esp_peak_base	esp_peak_base
esp	esp_peak_collector	esp_peak_collector
esp	esp_peak_led_cathode	esp_peak_led_cathode
esp	esp_preamp_feed	esp_preamp_feed
esp	esp_rectifier	esp_rectifier
esp	esp_second_feed	esp_second_feed
esp	esp_second_sum	esp_second_sum
esp	esp_threshold	esp_threshold
esp	esp_threshold_bottom	esp_threshold_bottom
esp	esp_threshold_top	esp_threshold_top
esp	esp_threshold_wiper	esp_threshold_wiper
esp	esp_trigger_diode	esp_trigger_diode
esp	esp_trigger_drive	esp_trigger_drive
esp	esp_trigger_led_cathode	esp_trigger_led_cathode
esp	esp_trigger_out	esp_trigger_out
esp	esp_zero_minus	esp_zero_minus
esp	esp_zero_out	esp_zero_out
esp	esp_zero_plus	esp_zero_plus
esp	vn	vn
esp	vp	vp
mvca	0	0
mvca	mvca_base	mvca_base
mvca	mvca_collector	mvca_collector
mvca	mvca_control	eg1_mvca
mvca	mvca_drive	mvca_drive
mvca	mvca_emitter	mvca_emitter
mvca	mvca_first_drive	mvca_first_drive
mvca	mvca_first_plus	mvca_first_plus
mvca	mvca_first_sum	mvca_first_sum
mvca	mvca_input	mvca_input
mvca	mvca_led_anode	mvca_led_anode
mvca	mvca_led_cathode	mvca_led_cathode
mvca	mvca_light_memory	mvca_light_memory
mvca	mvca_light_output	mvca_second_sum
mvca	mvca_output	mvca_output
mvca	mvca_second_sum	mvca_second_sum
mvca	vn	vn
mvca	vp	vp
noise	0	0
noise	avalanche_emitter	noise_emitter
noise	avalanche_unused_collector	noise_unused_collector
noise	noise_ac	noise_ac
noise	noise_base	noise_base
noise	noise_collector	noise_collector
noise	noise_random	noise_random
noise	noise_supply	noise_supply
noise	pink	pink
noise	pink_drive	noise_pink_drive
noise	pink_sum	noise_pink_sum
noise	vn	vn
noise	vp	vp
noise	white	white
noise	white_drive	noise_white_drive
noise	white_sum	noise_white_sum
sample	0	0
sample	sh_buffer	sh_buffer
sample	sh_buffer_input	sh_buffer_input
sample	sh_buffered	sh_buffered
sample	sh_clock	sh_clock
sample	sh_clock_drive	sh_clock_drive
sample	sh_clock_reference	sh_clock_reference
sample	sh_comparator_plus	sh_comparator_plus
sample	sh_gate	sh_gate
sample	sh_input	sh_input
sample	sh_null1	sh_null1
sample	sh_null5	sh_null5
sample	sh_null_wiper	sh_null_wiper
sample	sh_output	sh_output
sample	sh_source	sh_source
sample	sh_storage	sh_storage
sample	vn	vn
sample	vp	vp
top	0	0
top	button	button
top	eg1_mvca	eg1_mvca
top	mvca_control	eg1_mvca
top	vn	vn
top	vp	vp
top	wheel	wheel";
const SPECIALS: &[(&str, &str, &str)] = &[
    (
        "noise",
        "Vnoise_random",
        r"Vnoise_random noise_random 0 PWL(0 0 ... seeded noise knots removed for review ...)",
    ),
    (
        "noise",
        "Bav_noise",
        r"Bav_noise 0 avalanche_emitter I={4.000000000000e-7*v(noise_random)*min(1,max(0,v(vp)/8))}",
    ),
    ("mvca", "Vsense", r"Vsense vp mvca_led_anode 0"),
    (
        "mvca",
        "Dphotoled",
        r"Dphotoled mvca_led_anode mvca_led_cathode MS_LED_ASSUMED",
    ),
    (
        "mvca",
        "Bphotocharge",
        r"Bphotocharge 0 mvca_light_memory I={i(Vsense)}",
    ),
    (
        "mvca",
        "Rphotomemory",
        r"Rphotomemory mvca_light_memory 0 1",
    ),
    (
        "mvca",
        "Cphotomemory",
        r"Cphotomemory mvca_light_memory 0 .02",
    ),
    (
        "mvca",
        "Bphoto",
        r"Bphoto mvca_first_drive mvca_light_output I={v(mvca_first_drive,mvca_light_output)*(1e-8+pow(MS_PHOTOPOS(v(mvca_light_memory))/.001,.7)/3000)}",
    ),
    (
        "top",
        "RJ15_normal",
        r"RJ15_normal eg1_mvca mvca_control 1.000000000000e-3",
    ),
    (
        "esp",
        "Rcoupling_anchor",
        r"Rcoupling_anchor esp_coupling_mid 0 1.000000000000e15",
    ),
    (
        "esp",
        "RJ9normal",
        r"RJ9normal esp_amplifier_out 0 1.000000000000e-3",
    ),
];
const MODELS: &[(&str, &str)] = &[
    ("MS4558", "OA4558"),
    ("MSCA3140NULL", "CA3140_NULL"),
    ("MSTL081NULL", "TL081_NULL"),
    ("MS_N_ASSUMED", "Q2SC644R"),
    ("MS_1685S_ASSUMED", "Q2SC1685S"),
    ("MS_JGR_ASSUMED", "J2SK30AGR"),
    ("MS_D_ASSUMED", "D1S1555"),
    ("MS_AVALANCHE_ASSUMED", "DAVALANCHE"),
    ("MS_LED_ASSUMED", "DLED"),
    ("MS339", "UPC339"),
    ("MS4069", "CD4069"),
];
fn fixture_elements() -> BTreeMap<(String, String), String> {
    let mut result = BTreeMap::new();
    let mut block = "top".to_string();
    for line in include_str!("fixtures/reviewed-voice.cir").lines() {
        let c: Vec<_> = line.split_whitespace().collect();
        let Some(id) = c.first() else { continue };
        if *id == ".subckt" {
            block = c[1].strip_prefix("MS_BLOCK_").unwrap_or("other").into();
            continue;
        }
        if *id == ".ends" {
            block = "top".into();
            continue;
        }
        if (["noise", "sample", "mvca"].contains(&block.as_str())
            && "RCQDJXVB".contains(id.chars().next().expect("id")))
            || (block == "top"
                && [
                    "C128_C3",
                    "C128_C4",
                    "Rwheel_upper_half",
                    "Rwheel_lower_hi",
                    "Rwheel_lower_lo",
                    "Rbutton_numerical_anchor",
                    "RJ15_normal",
                ]
                .contains(id))
        {
            assert!(
                result
                    .insert((block.clone(), (*id).into()), line.into())
                    .is_none()
            );
        }
    }
    for line in include_str!("fixtures/archive-esp.cir").lines() {
        if !line.is_empty() && !line.starts_with('*') && !line.starts_with('.') {
            let id = line.split_whitespace().next().expect("id");
            assert!(
                result
                    .insert(("esp".into(), id.into()), line.into())
                    .is_none()
            );
        }
    }
    result
}
fn fixture_patch() -> (Panel, Trims) {
    (
        Panel {
            wheel: 0.5,
            esp_low_cut: 0.0,
            esp_high_cut: 1.0,
            esp_cv_adjust: 1.0,
            ..Default::default()
        },
        Trims {
            noise: 0.7625066394028,
            sample_hold_null: 0.328125,
            modulation_vca: 0.359375,
            ..Default::default()
        },
    )
}
fn compare(parts: &[Part]) -> Result<(), String> {
    let mut old = fixture_elements();
    if old.len() != 188 {
        return Err("legacy inventory changed".into());
    }
    let nodes: BTreeMap<_, _> = NODES
        .lines()
        .map(|l| {
            let c: Vec<_> = l.split_whitespace().collect();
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
    let mut packages = BTreeSet::new();
    for row in MAPPING.lines() {
        let c: Vec<_> = row.split_whitespace().collect();
        let legacy = old
            .remove(&(c[0].into(), c[1].into()))
            .ok_or_else(|| format!("missing legacy {row}"))?;
        let before: Vec<_> = legacy.split_whitespace().collect();
        let part = parts
            .iter()
            .find(|p| p.section.id() == c[2] && p.refdes == c[3])
            .ok_or_else(|| format!("missing typed {row}"))?;
        used.insert((part.section, part.refdes.clone()));
        let findings = c[6];
        if c[5] != "line" {
            let exact = SPECIALS
                .iter()
                .find(|(b, id, _)| *b == c[0] && *id == c[1])
                .ok_or("missing special evidence")?
                .2;
            if legacy != exact {
                return Err(format!("changed special helper {row}"));
            }
            match c[5] {
                "photo" => {
                    if !findings.contains("D15")
                        || !findings.contains("T2")
                        || part.kind
                            != (Kind::Subcircuit {
                                model: "HTV_PHOTO",
                                terminals: 4,
                            })
                        || part.nodes
                            != [
                                "vp",
                                "mvca_led_cathode",
                                "mvca_first_drive",
                                "mvca_second_sum",
                            ]
                    {
                        return Err("changed optical package".into());
                    }
                    if packages.insert("photo") {
                        lines
                            .remove(netlist::element(part).as_str())
                            .ok_or("missing optical package")?;
                    }
                }
                "noise" => {
                    if !findings.contains("D15")
                        || part.kind != Kind::D("DAVALANCHE")
                        || part.nodes != ["noise_junction", "noise_emitter"]
                    {
                        return Err("changed noise-series junction".into());
                    }
                    let s = aux::noise_voltage(0.005)?;
                    if !s.starts_with("v_noise_series noise_junction 0 PWL(")
                        || s.contains("filesource")
                    {
                        return Err("changed source representation".into());
                    }
                }
                "removed" => {
                    let (finding, expected): (&str, &[&str]) = match (c[0], c[1]) {
                        ("top", "RJ15_normal") => ("T7", &["eg1_mvca", "mvca_base"]),
                        ("esp", "Rcoupling_anchor") => (
                            "T5",
                            &["esp_coupling_mid", "esp_first_sum", "esp_preamp_feed"],
                        ),
                        ("esp", "RJ9normal") => ("T7", &["esp_amplifier_out", "0"]),
                        _ => return Err("unlisted removal".into()),
                    };
                    if !findings.contains(finding) || part.nodes != expected {
                        return Err("changed corrected contact/anchor".into());
                    }
                }
                _ => return Err("unlisted action".into()),
            }
            continue;
        }
        let id = netlist::element(part) + if c[4] == "-" { "" } else { c[4] };
        let after = lines
            .remove(id.as_str())
            .ok_or_else(|| format!("missing or reused emitted {id}"))?;
        let letter = before[0].chars().next().expect("letter");
        if !after[0].starts_with(letter.to_ascii_lowercase()) {
            return Err(format!("changed kind {row}"));
        }
        let n = match letter {
            'R' | 'C' | 'D' => 2,
            'J' | 'Q' => 3,
            'X' => before.len() - 2,
            _ => return Err("unknown element".into()),
        };
        let mut renamed: Vec<&str> = before[1..=n]
            .iter()
            .map(|name| {
                nodes
                    .get(&(c[0], *name))
                    .copied()
                    .ok_or_else(|| format!("unmapped {row} {name}"))
            })
            .collect::<Result<_, _>>()?;
        if letter == 'X' && before[n + 1] != "MS4069" {
            renamed.swap(2, 4);
            renamed.swap(3, 4);
        }
        match (c[0], c[1]) {
            ("mvca", "R14") => {
                if !findings.contains("T2") {
                    return Err("unnamed T2".into());
                }
                renamed[1] = "mvca_feedback";
            }
            ("mvca", "R12" | "RVR2") => {
                if !findings.contains("T2") {
                    return Err("unnamed T2".into());
                }
                renamed[1] = "mvca_feedback";
            }
            ("noise", "DTR3av") => {
                if !findings.contains("D15") || !findings.contains("T12") {
                    return Err("unnamed series noise".into());
                }
                renamed[0] = "noise_junction";
            }
            ("esp", "R7_hi") => {
                if !findings.contains("T5") {
                    return Err("unnamed T5".into());
                }
                renamed[0] = "esp_coupling_mid";
            }
            ("esp", "C15") => {
                if !findings.contains("T11") {
                    return Err("unnamed T11".into());
                }
                renamed.swap(0, 1);
            }
            _ => (),
        }
        if after[1..=n] != renamed {
            return Err(format!("nodes {row}: {:?} != {renamed:?}", &after[1..=n]));
        }
        if letter == 'R' || letter == 'C' {
            let old_value = before[n + 1].parse::<f64>().map_err(|e| e.to_string())?;
            let actual = after[n + 1].parse::<f64>().map_err(|e| e.to_string())?;
            let mut target = old_value;
            if c[0] == "sample" && c[1] == "R4" {
                if !findings.contains("T3") || old_value != 4700.0 {
                    return Err("changed T3 evidence".into());
                }
                target = 470.0;
            }
            if c[0] == "esp" && c[1] == "C5" {
                if !findings.contains("T6") || old_value != 15e-9 {
                    return Err("changed T6 evidence".into());
                }
                target = 150e-9;
            }
            match part.kind {
                Kind::Rheostat { r, pos, taper } => {
                    let (track, letter) = match (c[0], c[1]) {
                        ("noise", "RVR3") => (100000.0, ms20_circuit::part::Taper::B),
                        ("mvca", "RVR2") => (22000.0, ms20_circuit::part::Taper::B),
                        ("esp", "RVR2") => (100000.0, ms20_circuit::part::Taper::B),
                        ("esp", _) if c[1].starts_with("RVR5") || c[1].starts_with("RVR6") => {
                            (100000.0, ms20_circuit::part::Taper::C)
                        }
                        _ => return Err("unknown track".into()),
                    };
                    if r != track
                        || taper != letter
                        || (old_value - (track * pos).max(0.001)).abs() > track * 1e-12
                        || !findings.contains("T12")
                    {
                        return Err(format!("changed track {row}"));
                    }
                    target = old_value.max(0.1);
                }
                Kind::Pot { r, pos, .. } | Kind::Trim { r, pos } => {
                    let upper = (r * (1.0 - pos)).max(0.001);
                    let lower = (r * pos).max(0.001);
                    if (old_value - if c[4] == "u" { upper } else { lower }).abs() > r * 1e-12
                        || !findings.contains("T12")
                    {
                        return Err(format!(
                            "changed pot track/fraction {row}: {old_value}, {r}, {pos}"
                        ));
                    }
                    let lo = (r * pos).clamp(0.1, r - 0.1);
                    target = if c[4] == "u" { r - lo } else { lo };
                }
                _ => (),
            }
            if !actual.is_finite()
                || !target.is_finite()
                || (target - actual).abs() > target.abs() * 1e-12
            {
                return Err(format!("value {row}: {actual} != {target}"));
            }
        } else {
            if !findings.contains("D15") {
                return Err("unnamed model change".into());
            }
            let expected = MODELS
                .iter()
                .find(|(m, _)| *m == before[n + 1])
                .ok_or("unknown old model")?
                .1;
            if after[n + 1] != expected {
                return Err(format!("changed model {row}"));
            }
        }
    }
    if !old.is_empty() || !lines.is_empty() || used.len() != parts.len() {
        return Err(format!(
            "unmapped old {:?}, new {:?}, used {} of {}",
            old.keys(),
            lines.keys(),
            used.len(),
            parts.len()
        ));
    }
    Ok(())
}
#[test]
fn reviewed_auxiliary_and_archive_esp_elements_map_both_ways_with_named_fixes() {
    let (panel, trims) = fixture_patch();
    let p = circuit::parts(&aux::SECTIONS, &panel, &trims).expect("parts");
    compare(&p).expect("equivalence");
}
#[test]
fn auxiliary_equivalence_rejects_mutated_values_nodes_models_helpers_and_inventory() {
    let (panel, trims) = fixture_patch();
    let p = circuit::parts(&aux::SECTIONS, &panel, &trims).expect("parts");
    for (section, id) in [
        ("noise", "R31"),
        ("sh", "R4"),
        ("mvca", "R14"),
        ("esp", "C5"),
    ] {
        let mut bad = p.clone();
        let part = bad
            .iter_mut()
            .find(|p| p.section.id() == section && p.refdes == id)
            .expect("part");
        part.kind = match part.kind {
            Kind::R(v) => Kind::R(v * 1.01),
            Kind::C(v) => Kind::C(v * 1.01),
            _ => panic!("passive"),
        };
        assert!(compare(&bad).is_err());
    }
    for id in ["PHOTO", "R12", "VR7", "HELPER.avalanche"] {
        let mut bad = p.clone();
        bad.iter_mut().find(|p| p.refdes == id).expect("part").nodes[0] = "wrong".into();
        assert!(compare(&bad).is_err());
    }
    let mut bad = p.clone();
    bad.iter_mut()
        .find(|p| p.section.id() == "esp" && p.refdes == "IC2.a")
        .expect("comparator")
        .kind = Kind::Comparator("wrong");
    assert!(compare(&bad).is_err());
    let mut bad = p.clone();
    bad.pop();
    assert!(compare(&bad).is_err());
    let mut bad = p;
    let mut extra = bad[0].clone();
    extra.refdes = "EXTRA".into();
    bad.push(extra);
    assert!(compare(&bad).is_err());
}
