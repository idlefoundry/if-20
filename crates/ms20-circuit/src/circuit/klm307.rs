//! The later production's filters: Korg's KLM-307 drawing (`KLM-307.GIF`, D93), the LM13600 high-pass
//! and low-pass with their panel-side controls as that drawing shows them (FILTER TYPE REV 2 on the
//! hardware reference). Read at the GIF's full 3247 by 2083 pixels; cross-checked against the low-pass
//! that `MS20_study.pdf` (figure 2) redraws from the same drawing. Every reading and assumption is in
//! `docs/circuit/klm307.md`. The board's VCA (Q3, Q4, IC-5) is transcribed there, not here: the
//! voice keeps the early VCA until the owner says whether FILTER TYPE switches it.
use crate::{
    Panel, Trims, devices as dv,
    part::{Board, Kind, MeasuredLaw, Part, Parts, Section, Taper},
};

/// An LM13600 section's pins as the drawing uses them: amplifier bias, inputs, output, buffer.
struct Ota<'a> {
    abc: &'a str,
    minus: &'a str,
    plus: &'a str,
    out: &'a str,
    buffer_in: &'a str,
    buffer_out: &'a str,
}

/// One LM13600 section from TI's LM13700 equivalent circuit (figure 16, SNOSBW2F): the Q1, Q2, D1
/// bias mirror, the Q4, Q5 input pair, the Q6, Q7, D4 and Q10, Q11, D6 mirrors to V+, the Q8, Q9, D5
/// mirror to V-, and the Q12, Q13 Darlington buffer. The linearising diodes (pins 2 and 15) are left
/// out: the KLM-307 leaves their bias pins open.
fn lm13600(section: Section, instance: &str, o: &Ota) -> Vec<Part> {
    let mut p = Parts::in_package(section, instance, Board::Lm13600);
    p.block("LM13600 section, TI's LM13700 equivalent circuit");
    p.q("Q1", dv::QLM13600N, o.abc, "q1_base", "@vn");
    p.q("Q2", dv::QLM13600N, "tail", o.abc, "q1_base");
    p.d("D1", dv::DLM13600N, "q1_base", "@vn");
    p.q("Q4", dv::QLM13600N, "c4", o.minus, "tail");
    p.q("Q5", dv::QLM13600N, "c5", o.plus, "tail");
    p.d("D4", dv::DLM13600P, "@vp", "m4");
    p.q("Q6", dv::QLM13600P, "c4", "m4", "@vp");
    p.q("Q7", dv::QLM13600P, "sink", "c4", "m4");
    p.d("D6", dv::DLM13600P, "@vp", "m6");
    p.q("Q10", dv::QLM13600P, "c5", "m6", "@vp");
    p.q("Q11", dv::QLM13600P, o.out, "c5", "m6");
    p.d("D5", dv::DLM13600N, "m5", "@vn");
    p.q("Q8", dv::QLM13600N, "sink", "m5", "@vn");
    p.q("Q9", dv::QLM13600N, o.out, "sink", "m5");
    p.q("Q12", dv::QLM13600N, "@vp", o.buffer_in, "darlington");
    p.q("Q13", dv::QLM13600N, "@vp", "darlington", o.buffer_out);
    p.note("The LM13700's buffer; the LM13600's input bias follows IABC instead, which the proxy does not model (sources.md).");
    p.finish()
}

fn on(board: Board, parts: Vec<Part>) -> Vec<Part> {
    parts
        .into_iter()
        .map(|mut p| {
            p.board = board;
            p
        })
        .collect()
}

/// The panel-side cutoff sum into the exponential pair's base (node 5 or 9), as the KLM-307 drawing
/// shows the later KLM-127 inside its dashed boxes: values and tapers printed, no designators. The
/// pots keep the early drawing's numbers (VR7 and VR8 trims; VR17 to VR24 knobs) so the
/// panel reads the same; the resistors are named by role.
fn control(
    section: Section,
    filter: &crate::panel::Filter,
    trim: f64,
    sum: super::Klm307CutoffSum,
    tapers: super::Tapers,
) -> Vec<Part> {
    let hp = section == Section::HighPass;
    let mut p = Parts::new(section);
    p.block("cutoff sum, the later KLM-127 (KLM-307 drawing)");
    let [vtrim, vmg, vcut, veg] = if hp {
        ["VR7", "VR18", "VR20", "VR17"]
    } else {
        ["VR8", "VR23", "VR21", "VR24"]
    };
    p.trim(vtrim, 100000.0, trim, "@vp", "trim_wiper", "@vn");
    if hp {
        p.note("FCA ADJ 100KB; its lower end reads + on the scan, taken as - as on the low-pass (klm307.md, reading 1).");
    }
    p.r("RFCA_SUM", 1000000.0, "trim_wiper", "sum");
    p.note("1M, undesignated on the KLM-307 drawing.");
    p.pot(
        vmg,
        100000.0,
        if hp { Taper::B } else { Taper::A },
        filter.modulation_depth,
        "@to_vcf",
        "mg_wiper",
        "0",
    );
    p.note("FROM T.EXT (printed T.TEX): 100KB on the high-pass, 100KA on the low-pass, as printed. The low-pass's EG pot has no printed value; 100KA as the high-pass's.");
    p.r("RMG_SUM", 47000.0, "mg_wiper", "sum");
    let cutoff_taper = if hp {
        tapers.pick(Taper::B, MeasuredLaw::Klm307HpCutoff)
    } else {
        tapers.pick(Taper::B, MeasuredLaw::Klm307LpCutoff)
    };
    p.pot(
        vcut,
        100000.0,
        cutoff_taper,
        filter.cutoff,
        "@vp",
        "cutoff_wiper",
        "@vn",
    );
    p.r("RCUT_SUM", sum.ohms(hp), "cutoff_wiper", "sum");
    if sum != super::Klm307CutoffSum::Drawing {
        p.note("Not the drawing's 270K: fitted to the hardware reference's REV 2 dial (D97).");
    }
    let eg = if hp { "@hp_eg" } else { "@lp_eg" };
    p.pot(
        veg,
        100000.0,
        Taper::A,
        filter.eg_depth,
        eg,
        "eg_wiper",
        "0",
    );
    p.r("REG_SUM", 47000.0, "eg_wiper", "sum");
    if hp {
        p.link("J14.normal", "@eg2_vcf", "@hp_eg");
    } else {
        p.link("J21.normal", "@eg2_vcf", "@lp_eg");
    }
    p.note("EXT CUTOFF FREQ jack's normal from EG2, as on the early drawing; 0.1 ohm contact under D16/T12.");
    on(Board::Klm127New, p.finish())
}

/// The exponential converter: the 2SA798 pair's reference half held at R16's (R35's) 32 uA by IC-2's
/// (IC-4's) servo half; the output half's collector feeds both LM13600 sections' bias pins.
fn exponential(p: &mut Parts, n: &[&str; 7], ic: &str) {
    let [r_base, r_emitter, r_ref, r_sum, d, c, q] = *n;
    p.r(r_sum, 2200.0, "sum", "0");
    p.q(
        &format!("{q}.A"),
        dv::Q2SA798,
        "out_collector",
        "out_base",
        "emitters",
    );
    p.q(
        &format!("{q}.B"),
        dv::Q2SA798,
        "ref_collector",
        "sum",
        "emitters",
    );
    p.note("A798F dual PNP, emitters joined; the A half's collector to the OTAs, the B half's to the servo.");
    p.r(r_base, 2200.0, "out_base", "0");
    p.d(d, dv::D1S1555, "0", "emitters");
    p.note("Diode type not printed; the boards' 1S1555 assumed.");
    p.r(r_emitter, 4700.0, "emitters", "servo_out");
    p.oa(
        &format!("{ic}.b"),
        dv::OA4558,
        "0",
        "ref_collector",
        "servo_out",
        "@vp",
        "@vn",
        "5,6,7,8,4",
    );
    p.c(c, 1e-9, "servo_out", "ref_collector");
    p.r(r_ref, 470000.0, "ref_collector", "@vn");
}

/// The PEAK amplifier: IC-2's (IC-4's) other half, non-inverting, its gain 1 + R11 / (R12 + VR1)
/// (R30, R31, VR2) limited by two antiparallel strings of three diodes; its output drives C1's (C4's)
/// lower end.
fn peak(p: &mut Parts, n: &[&str; 3], diodes: [&str; 6], ic: &str, trim: f64) {
    let [r_feedback, r_ground, vr] = *n;
    p.oa(
        &format!("{ic}.a"),
        dv::OA4558,
        "peak_wiper",
        "peak_minus",
        "peak_out",
        "@vp",
        "@vn",
        "3,2,1,8,4",
    );
    p.r(r_feedback, 10000.0, "peak_out", "peak_minus");
    // The first string (D1 at the output's end) conducts from the inverting input to the output, the
    // second (D4 at the output's end) the other way.
    let [a, b, c, d, e, f] = diodes;
    p.d(c, dv::D1S1555, "peak_minus", "dn1");
    p.d(b, dv::D1S1555, "dn1", "dn2");
    p.d(a, dv::D1S1555, "dn2", "peak_out");
    p.d(d, dv::D1S1555, "peak_out", "dp1");
    p.d(e, dv::D1S1555, "dp1", "dp2");
    p.d(f, dv::D1S1555, "dp2", "peak_minus");
    p.note("Diode type not printed; the boards' 1S1555 assumed.");
    p.r(r_ground, 2200.0, "peak_minus", "trim_top");
    p.add(
        vr,
        Kind::Rheostat {
            r: 2200.0,
            taper: Taper::B,
            pos: trim,
        },
        &["trim_top", "0"],
        "",
        "2.2K semi-fixed, drawn as a two-terminal variable resistor; its factory setting is not in hand (klm307.md).",
    );
}

/// FILTER TYPE REV 2's high-pass: IC-1's two LM13600 sections as the Sallen-Key's two resistors,
/// the input through C2, C1 to the PEAK amplifier.
pub fn hp_parts(panel: &Panel, trims: &Trims, sum: super::Klm307CutoffSum) -> Vec<Part> {
    hp_parts_tapered(panel, trims, sum, super::Tapers::Drawing)
}
/// As `hp_parts`, with CUTOFF's and PEAK's measured tapers as `tapers` gives them. The depth pots
/// keep their printed letters: round 2 measured the depth laws on REV 1 only.
pub fn hp_parts_tapered(
    panel: &Panel,
    trims: &Trims,
    sum: super::Klm307CutoffSum,
    tapers: super::Tapers,
) -> Vec<Part> {
    let s = Section::HighPass;
    let mut result = super::hp::rail_parts();
    result.extend(control(
        s,
        &panel.high_pass,
        trims.klm307_hp_cutoff,
        sum,
        tapers,
    ));
    let mut p = Parts::new(s);
    p.block("KLM-307 high-pass exponential converter");
    exponential(
        &mut p,
        &["R13", "R14", "R16", "R15", "D7", "C3", "Q1"],
        "IC2",
    );
    p.r("R17", 8200.0, "out_collector", "abc");
    p.r("R18", 10000000.0, "abc", "0");
    p.block("KLM-307 high-pass core");
    p.r("R1", 220.0, "s1_plus", "0");
    p.r("R2", 220.0, "s1_minus", "0");
    p.r("R3", 10000.0, "x_buffer", "s1_minus");
    p.r("R4", 4700.0, "x_buffer", "@vn");
    p.c("C1", 2.2e-9, "x", "peak_out");
    p.r("R5", 10000.0, "x_buffer", "s2_plus");
    p.r("R6", 220.0, "s2_plus", "0");
    p.r("R7", 220.0, "s2_minus", "0");
    p.r("R8", 10000.0, "y_buffer", "s2_minus");
    p.r("R9", 47000.0, "y_buffer", "@vn");
    p.note("47K as printed, where the other three buffers' pull-downs are 4.7K and 10K.");
    p.c("C2", 2.2e-9, "@mixed", "y");
    p.note("VCF SIG IN (node 1) taken as the mixer's output with nothing between (klm307.md, assumption 2).");
    p.ce("C11", 33e-6, "@hp_out", "y_buffer");
    p.note("33 uF / 16 V, positive at node 2 as drawn.");
    p.block("KLM-307 high-pass PEAK");
    p.r("R10", 8200.0, "@hp_out", "peak_top");
    peak(
        &mut p,
        &["R11", "R12", "VR1"],
        ["D1", "D2", "D3", "D4", "D5", "D6"],
        "IC2",
        trims.klm307_hp_peak,
    );
    p.block("node 2 to the low-pass");
    p.link("NODE2", "@hp_out", "@lp_input");
    p.note("The KLM-307's node 2 feeds R19 directly; lp_input names it for the low-pass's isolated bench.");
    result.extend(on(Board::Klm307, p.finish()));
    let mut panel_side = Parts::new(s);
    panel_side.block("HPF PEAK, the later KLM-127");
    panel_side.r("RPEAK_TOP", 2200.0, "peak_top", "peak_wiper");
    panel_side.note("2.2K across the pot's upper half, undesignated on the KLM-307 drawing.");
    panel_side.pot(
        "VR19",
        10000.0,
        tapers.pick(Taper::B, MeasuredLaw::Klm307HpPeak),
        panel.high_pass.peak,
        "peak_top",
        "peak_wiper",
        "0",
    );
    result.extend(on(Board::Klm127New, panel_side.finish()));
    let ota = |minus, plus, abc, out, buffer_in, buffer_out| Ota {
        abc,
        minus,
        plus,
        out,
        buffer_in,
        buffer_out,
    };
    // The drawing's IC-1 pins 13, 14, 16, 12, 10, 9 (its B section) and 4, 3, 1, 5, 7, 8 (A).
    result.extend(lm13600(
        s,
        "ic1b",
        &ota(
            "@hp_s1_minus",
            "@hp_s1_plus",
            "@hp_abc",
            "@hp_x",
            "@hp_x",
            "@hp_x_buffer",
        ),
    ));
    result.extend(lm13600(
        s,
        "ic1a",
        &ota(
            "@hp_s2_minus",
            "@hp_s2_plus",
            "@hp_abc",
            "@hp_y",
            "@hp_y",
            "@hp_y_buffer",
        ),
    ));
    result
}

/// FILTER TYPE REV 2's low-pass: IC-3's sections, the input through R19 at the first section's
/// inverting input, C4 to the PEAK amplifier and C5 to ground.
pub fn lp_parts(panel: &Panel, trims: &Trims, sum: super::Klm307CutoffSum) -> Vec<Part> {
    lp_parts_tapered(panel, trims, sum, super::Tapers::Drawing)
}
/// As `lp_parts`, with CUTOFF's and PEAK's measured tapers as `tapers` gives them (the depth pots
/// keep their letters, as on the high-pass).
pub fn lp_parts_tapered(
    panel: &Panel,
    trims: &Trims,
    sum: super::Klm307CutoffSum,
    tapers: super::Tapers,
) -> Vec<Part> {
    let s = Section::LowPass;
    let mut result = control(s, &panel.low_pass, trims.klm307_lp_cutoff, sum, tapers);
    let mut p = Parts::new(s);
    p.block("KLM-307 low-pass exponential converter");
    exponential(
        &mut p,
        &["R32", "R33", "R35", "R34", "D14", "C6", "Q2"],
        "IC4",
    );
    p.r("R36", 3200.0, "out_collector", "abc");
    p.note("Printed 3.2K, not a standard value; the high-pass's R17 is 8.2K and the study reads 8.2k (klm307.md, reading 2). In series with a current; the bias barely depends on it.");
    p.r("R37", 10000000.0, "abc", "0");
    p.block("KLM-307 low-pass core");
    p.r("R19", 10000.0, "@lp_input", "s1_minus");
    p.r("R21", 220.0, "s1_minus", "0");
    p.r("R22", 10000.0, "x_buffer", "s1_minus");
    p.r("R20", 220.0, "s1_plus", "0");
    p.r("R23", 10000.0, "x_buffer", "@vn");
    p.c("C4", 2.2e-9, "x", "peak_out");
    p.r("R24", 10000.0, "x_buffer", "s2_plus");
    p.r("R25", 220.0, "s2_plus", "0");
    p.r("R26", 220.0, "s2_minus", "0");
    p.r("R27", 10000.0, "y_buffer", "s2_minus");
    p.c("C5", 2.2e-9, "y", "0");
    p.r("R28", 10000.0, "y_buffer", "@vn");
    p.ce("C7", 33e-6, "@lp_out", "y_buffer");
    p.note("33 uF / 16 V, positive toward R29 and R38 as drawn (node 6 is its buffer side). R38 and R39 to the KLM-307's VCA are not built (the voice keeps the early VCA).");
    p.block("KLM-307 low-pass PEAK");
    p.r("R29", 8200.0, "@lp_out", "peak_top");
    peak(
        &mut p,
        &["R30", "R31", "VR2"],
        ["D8", "D9", "D10", "D11", "D12", "D13"],
        "IC4",
        trims.klm307_lp_peak,
    );
    result.extend(on(Board::Klm307, p.finish()));
    let mut panel_side = Parts::new(s);
    panel_side.block("LPF PEAK, the later KLM-127");
    panel_side.r("RPEAK_TOP", 2200.0, "peak_top", "peak_wiper");
    panel_side.note("2.2K across the pot's upper half, undesignated on the KLM-307 drawing.");
    panel_side.pot(
        "VR22",
        10000.0,
        tapers.pick(Taper::B, MeasuredLaw::Klm307LpPeak),
        panel.low_pass.peak,
        "peak_top",
        "peak_wiper",
        "0",
    );
    result.extend(on(Board::Klm127New, panel_side.finish()));
    let ota = |minus, plus, abc, out, buffer_in, buffer_out| Ota {
        abc,
        minus,
        plus,
        out,
        buffer_in,
        buffer_out,
    };
    // The drawing's IC-3 pins 13, 14, 16, 12, 10, 9 (B) and 4, 3, 1, 5, 7, 8 (A).
    result.extend(lm13600(
        s,
        "ic3b",
        &ota(
            "@lp_s1_minus",
            "@lp_s1_plus",
            "@lp_abc",
            "@lp_x",
            "@lp_x",
            "@lp_x_buffer",
        ),
    ));
    result.extend(lm13600(
        s,
        "ic3a",
        &ota(
            "@lp_s2_minus",
            "@lp_s2_plus",
            "@lp_abc",
            "@lp_y",
            "@lp_y",
            "@lp_y_buffer",
        ),
    ));
    result
}

/// The KLM-307's VCA (D97, a switch beside FILTER TYPE): the low-pass's output through R38 over R39 to
/// Q3's collector; Q3 and Q4 (a selected 2SC945 pair) with their bases joined, Q4's collector at Q3's
/// emitter, which C8 couples into IC-5's virtual ground; IC-5's feedback R41 with C9 and R42 in series
/// across it; out through C10 and R43 to VOLUME (10KB). The bases from EG2 through R47, R48 to ground,
/// D15 from INITIAL GAIN, through R44 (the green and blue rank; R45 for orange and yellow).
pub fn vca_parts(panel: &Panel) -> Vec<Part> {
    let s = Section::VcaOutput;
    let mut p = Parts::new(s);
    p.block("KLM-307 VCA");
    p.r("R38", 3300.0, "@lp_out", "collector");
    p.r("R39", 220.0, "collector", "0");
    p.q("Q3", dv::Q2SC945, "collector", "base", "emitter");
    p.q("Q4", dv::Q2SC945, "emitter", "base", "0");
    p.note("2SC945 L, a selected pair; the boards' class P card (no rank card).");
    p.r("R40", 100000.0, "emitter", "0");
    p.ce("C8", 10e-6, "emitter", "sum");
    p.note("10 uF / 16 V, positive toward Q3's emitter as drawn.");
    p.oa(
        "IC5.b",
        dv::OA4558,
        "0",
        "sum",
        "output_drive",
        "@vp",
        "@vn",
        "5,6,7,8,4",
    );
    p.r("R41", 100000.0, "output_drive", "sum");
    p.c("C9", 4.7e-9, "output_drive", "c9_r42");
    p.r("R42.KLM307", 100000.0, "c9_r42", "sum");
    p.note(
        "The KLM-307's R42; suffixed because KLM-128's R42 loads SIGNAL OUT in the same section.",
    );
    p.ce("C10", 10e-6, "output_drive", "output_terminal");
    p.note("10 uF / 16 V, positive at IC-5's output as drawn.");
    p.r("R43", 1000.0, "output_terminal", "volume_top");
    p.r("R44", 330000.0, "control", "base");
    p.note("Fitted for the green and blue rank (R45 240K cut), as the early VCA defaults to its green and blue R124.");
    p.r("R47.KLM307", 47000.0, "@eg2_vca", "control");
    p.note(
        "Printed 47K under the symbol and R47 100K beside it (klm307.md, reading 7); 47K taken.",
    );
    p.r("R48", 1000000.0, "control", "0");
    p.d("D15", dv::D1S1555, "@initial", "control");
    p.note("Diode type not printed; the boards' 1S1555 assumed.");
    let mut result = on(Board::Klm307, p.finish());
    let mut panel_side = Parts::new(s);
    panel_side.block("POWER/VOLUME and SIGNAL OUT / TO PHONES, the later KLM-127");
    panel_side.pot(
        "VOLUME_UNNUMBERED",
        10000.0,
        Taper::B,
        panel.volume,
        "volume_top",
        "@signal_output",
        "0",
    );
    panel_side
        .note("10KB as the KLM-307 drawing prints it (the early drawing's inventory gives 10KA).");
    result.extend(on(Board::Klm127New, panel_side.finish()));
    result.extend(super::vca::klm128_load());
    result
}
