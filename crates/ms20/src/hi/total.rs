//! MASTER TUNE and the total pitch modulation onto the shared `exp_control` bus (IC4.b's sum,
//! R40 and R38) plus IC6.b's `@to_vcf` modulation buffer (R71, R72).
//!
//! The section is purely linear (resistors, pots VR11/VR15/VR16, and OA4558 op-amps IC6.b and
//! IC4.b with finite open-loop gain and input bias current), so `@to_vcf` and `@exp_control`
//! open-circuit voltages are exact affine functions of `(mg_triangle, eg1_vco)` computed in
//! closed form with zero allocation on `set_panel`. Both converters' first transistors draw
//! their base currents from `exp_control` (`Bus::bases`, `Bus::bases_mod`).

use super::vco_prep::Net;
use crate::calibration::Calibration;
use ms20_circuit::{
    Panel, circuit, devices as md,
    part::{Kind, POT_MIN, Part, Section},
};

/// The `exp_control` bus and `@to_vcf` buffer at a panel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bus {
    /// Open-circuit `exp_control` voltage with zero MG/EG1 inputs, V, and source resistance, ohm.
    pub open: f64,
    pub r: f64,
    /// Linear gains into open-circuit `exp_control` from `mg_triangle` and `eg1_vco` (V/V).
    pub g_mg: f64,
    pub g_eg1: f64,
    /// `@to_vcf` offset (V, from IC6.b bias current) and gain from `mg_triangle` (V/V).
    pub to_vcf_0: f64,
    pub k_to_vcf: f64,
    /// The converters' first transistors' forward beta (one card for both, 2SC1583 G).
    beta: f64,
    // Fixed section parameters for allocation-free `set_panel`.
    vp: f64,
    vn: f64,
    r71: f64,
    r72: f64,
    j4: f64,
    j6: f64,
    vr15: f64,
    r43: f64,
    vr16: f64,
    r44: f64,
    vr11: f64,
    r36: f64,
    r37: f64,
    r39: f64,
    r40: f64,
    r38: f64,
    mg_source_r: f64,
    eg1_source_r: f64,
    aol: f64,
    ib: f64,
    rout: f64,
}

fn find_r(parts: &[Part], name: &str) -> Result<f64, String> {
    parts
        .iter()
        .find_map(|p| match p.kind {
            Kind::R(v) | Kind::Link(v) | Kind::Pot { r: v, .. } if p.refdes == name => Some(v),
            _ => None,
        })
        .ok_or_else(|| format!("TotalModulation missing {name}"))
}

fn parallel(a: f64, b: f64) -> f64 {
    a * b / (a + b)
}

impl Bus {
    /// Open-circuit `exp_control` bus with ideal (0 ohm) MG and EG1 sources.
    pub fn new(panel: &Panel, cal: &Calibration) -> Result<Self, String> {
        let mut bus = Self::with_sources(panel, cal, 0.0, 0.0)?;
        let parts = circuit::section_with(Section::TotalModulation, panel, &cal.trims, cal.build)?;
        let mut net = Net::of_parts(Section::TotalModulation, &parts)?;
        for input in ["mg_triangle", "eg1_vco"] {
            if net.index(input).is_some() {
                net.fix(input, 0.0)?;
            }
        }
        let x = net.dc(&[])?;
        bus.open = net
            .index("exp_control")
            .map(|k| x[k])
            .ok_or("missing exp_control")?;
        Ok(bus)
    }

    /// Full `TotalModulation` bus with the MG (`mg_source_r`, e.g. R144 1 kohm) and EG1
    /// (`eg1_source_r`, e.g. `eg1.output_nodes().vco.r`) source resistances.
    pub fn with_sources(
        panel: &Panel,
        cal: &Calibration,
        mg_source_r: f64,
        eg1_source_r: f64,
    ) -> Result<Self, String> {
        if !mg_source_r.is_finite()
            || mg_source_r < 0.0
            || !eg1_source_r.is_finite()
            || eg1_source_r < 0.0
        {
            return Err("invalid TotalModulation source resistance".into());
        }
        let parts = circuit::section_with(Section::TotalModulation, panel, &cal.trims, cal.build)?;
        let vp = circuit::RAILS
            .iter()
            .find(|(n, _)| *n == "vp")
            .ok_or("missing vp")?
            .1;
        let vn = circuit::RAILS
            .iter()
            .find(|(n, _)| *n == "vn")
            .ok_or("missing vn")?
            .1;
        let card = md::OA4558;
        let r40 = find_r(&parts, "R40")?;
        let r38 = find_r(&parts, "R38")?;
        let mut bus = Self {
            open: 0.0,
            r: parallel(r40, r38),
            g_mg: 0.0,
            g_eg1: 0.0,
            to_vcf_0: 0.0,
            k_to_vcf: 0.0,
            beta: md::Q2SC1583.bf,
            vp,
            vn,
            r71: find_r(&parts, "R71")?,
            r72: find_r(&parts, "R72")?,
            j4: find_r(&parts, "J4.normal")?,
            j6: find_r(&parts, "J6.normal")?,
            vr15: find_r(&parts, "VR15")?,
            r43: find_r(&parts, "R43")?,
            vr16: find_r(&parts, "VR16")?,
            r44: find_r(&parts, "R44")?,
            vr11: find_r(&parts, "VR11")?,
            r36: find_r(&parts, "R36")?,
            r37: find_r(&parts, "R37")?,
            r39: find_r(&parts, "R39")?,
            r40,
            r38,
            mg_source_r,
            eg1_source_r,
            aol: card.a0,
            ib: card.ib,
            rout: card.rout,
        };
        bus.set_panel(panel)?;
        Ok(bus)
    }

    /// Updates MASTER TUNE, FM MG depth, and FM EG1 depth in closed form without allocation.
    pub fn set_panel(&mut self, panel: &Panel) -> Result<(), String> {
        for v in [
            panel.master_tune,
            panel.pitch_mg_depth,
            panel.pitch_eg_depth,
        ] {
            if !v.is_finite() || !(0.0..=1.0).contains(&v) {
                return Err("invalid TotalModulation control".into());
            }
        }
        // 1. IC6.b unity buffer: mg_triangle -> (mg_source_r + j4) -> total_modulation (R72 to 0)
        //    -> R71 -> mod_plus (draws ib into + input; - input connected directly to to_vcf,
        //    drawing ib from to_vcf). Output drives VR15 (resistance r_vr15_load to ground/sum).
        let r_mg_in = self.mg_source_r + self.j4;
        let k_div = self.r72 / (self.r72 + r_mg_in);
        let r_th_mod = parallel(self.r72, r_mg_in);
        // OA4558 macromodel: v_out = aol * (v_plus - v_minus) - rout * i_out, with bias current
        // `ib` entering both inputs (matches plugin-kit-circuit OpAmp sign convention).
        let v_mod_plus_0 = -self.ib * (self.r71 + r_th_mod);
        let v_mod_plus_mg = k_div;

        // Pot split: nodes[0] (top) -> r*(1-pos) -> wiper -> r*pos -> nodes[2] (bot).
        let pot_legs = |r: f64, pos: f64| ((r * (1.0 - pos)).max(POT_MIN), (r * pos).max(POT_MIN));

        // VR15 (MG depth) between to_vcf and 0, wiper through R43 to exp_sum (virtual ground).
        let (mg_top, mg_bot) = pot_legs(self.vr15, panel.pitch_mg_depth);
        // VR16 (EG1 depth) between external_pitch and 0, wiper through R44 to exp_sum.
        let (eg_top, eg_bot) = pot_legs(self.vr16, panel.pitch_eg_depth);
        // VR11 (master tune) between vp and vn, wiper through R36 to exp_sum.
        let (mt_top, mt_bot) = pot_legs(self.vr11, panel.master_tune);

        // Input conductance seen at to_vcf (into VR15 -> (mg_bot || R43) to ground, approx).
        let r_vr15_to_gnd = mg_top + parallel(mg_bot, self.r43);
        // IC6.b: v_out = aol*(v_plus - v_out) - rout*(ib + v_out / r_vr15_to_gnd)
        let d_ic6 = 1.0 + self.aol + self.rout / r_vr15_to_gnd;
        self.to_vcf_0 = (self.aol * v_mod_plus_0 - self.rout * self.ib) / d_ic6;
        self.k_to_vcf = (self.aol * v_mod_plus_mg) / d_ic6;

        // 2. Thevenin equivalents feeding exp_sum (inverting input of IC4.b):
        //    Each branch i has open-circuit voltage v_i and series resistance r_i to exp_sum.
        //    Branch 1 (VR15 + R43) driven by to_vcf:
        let k_mg_w = mg_bot / (mg_top + mg_bot);
        let r_mg_br = parallel(mg_top, mg_bot) + self.r43;
        //    Branch 2 (VR16 + R44) driven by eg1_vco through (eg1_source_r + j6):
        let eg_top_src = eg_top + self.eg1_source_r + self.j6;
        let k_eg_w = eg_bot / (eg_top_src + eg_bot);
        let r_eg_br = parallel(eg_top_src, eg_bot) + self.r44;
        //    Branch 3 (VR11 + R36) between vp and vn:
        let v_mt_w = (self.vp * mt_bot + self.vn * mt_top) / (mt_top + mt_bot);
        let r_mt_br = parallel(mt_top, mt_bot) + self.r36;

        // IC4.b:
        //   v_plus = -ib * R37
        //   KCL at exp_sum (voltage vs):
        //     (vs - v_mg)/r_mg_br + (vs - v_eg)/r_eg_br + (vs - v_mt)/r_mt_br
        //     + (vs - v_out)/r39 + ib = 0
        //   Output stage loaded by R39 (to vs) and (R40 + R38) to 0:
        //     v_out = aol*(v_plus - vs) - rout*((v_out - vs)/r39 + v_out/(r40 + r38))
        let g_mg_br = 1.0 / r_mg_br;
        let g_eg_br = 1.0 / r_eg_br;
        let g_mt_br = 1.0 / r_mt_br;
        let g_f = 1.0 / self.r39;
        let g_load = 1.0 / (self.r40 + self.r38);
        let g_sum = g_mg_br + g_eg_br + g_mt_br + g_f;

        // Solve 2x2 linear system for (vs, v_out):
        //   g_sum * vs - g_f * v_out = rhs_s
        //   (aol - rout*g_f) * vs + (1 + rout*(g_f + g_load)) * v_out = aol * v_plus
        let a11 = g_sum;
        let a12 = -g_f;
        let a21 = self.aol - self.rout * g_f;
        let a22 = 1.0 + self.rout * (g_f + g_load);
        let det = a11 * a22 - a12 * a21;
        let v_plus = -self.ib * self.r37;
        let div_out = self.r38 / (self.r40 + self.r38);

        // Solve for (rhs_s, rhs_o) -> exp_control = div_out * v_out:
        let solve_exp = |rhs_s: f64, rhs_o: f64| -> f64 {
            let v_out = (a11 * rhs_o - a21 * rhs_s) / det;
            div_out * v_out
        };

        let rhs_s_0 = g_mg_br * (k_mg_w * self.to_vcf_0) + g_mt_br * v_mt_w - self.ib;
        self.open = solve_exp(rhs_s_0, self.aol * v_plus);
        self.g_mg = solve_exp(g_mg_br * (k_mg_w * self.k_to_vcf), 0.0);
        self.g_eg1 = solve_exp(g_eg_br * k_eg_w, 0.0);
        Ok(())
    }

    /// Evaluates `(exp_control_open, to_vcf)` at `(mg_triangle, eg1_vco)`, V.
    #[inline]
    pub fn eval(&self, mg_triangle: f64, eg1_vco: f64) -> (f64, f64) {
        (
            self.open + self.g_mg * mg_triangle + self.g_eg1 * eg1_vco,
            self.to_vcf_0 + self.k_to_vcf * mg_triangle,
        )
    }

    /// The bus's voltage at the bases when the two converters' input currents are `i1`, `i2`, A.
    #[inline]
    pub fn bases(&self, i1: f64, i2: f64) -> f64 {
        self.open - self.r * (i1 + i2) / self.beta
    }

    /// The bus's voltage at the bases and `@to_vcf` with live `(mg_triangle, eg1_vco)`, V.
    #[inline]
    pub fn bases_mod(&self, i1: f64, i2: f64, mg_triangle: f64, eg1_vco: f64) -> (f64, f64) {
        let (open, to_vcf) = self.eval(mg_triangle, eg1_vco);
        (open - self.r * (i1 + i2) / self.beta, to_vcf)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hi::vco_prep::Net;
    use ms20_circuit::part::Parts;

    #[test]
    fn closed_form_bus_matches_dc_solve_across_panels_and_modulations() {
        for cal in [
            Calibration::REFERENCE_2026_11_23,
            Calibration::REFERENCE_2026_11_06,
        ] {
            let mut bus = Bus::with_sources(&Panel::default(), &cal, 1000.0, 667.0).expect("bus");
            for (mt, mg_d, eg_d, v_mg, v_eg) in [
                (0.5, 0.0, 0.0, 0.0, 0.0),
                (0.2, 0.7, 0.5, 4.5, 3.2),
                (0.85, 1.0, 1.0, -4.8, 4.9),
            ] {
                let p = Panel {
                    master_tune: mt,
                    pitch_mg_depth: mg_d,
                    pitch_eg_depth: eg_d,
                    ..Panel::default()
                };
                bus.set_panel(&p).expect("set_panel");
                let (got_exp, got_vcf) = bus.eval(v_mg, v_eg);

                let mut parts =
                    circuit::section_with(Section::TotalModulation, &p, &cal.trims, cal.build)
                        .expect("parts");
                let mut extra = Parts::new(Section::TotalModulation);
                extra.r("R_MG_SRC", 1000.0, "@mg_src_in", "@mg_triangle");
                extra.r("R_EG1_SRC", 667.0, "@eg1_src_in", "@eg1_vco");
                parts.extend(extra.finish());
                let mut net = Net::of_parts(Section::TotalModulation, &parts).expect("net");
                net.fix("mg_src_in", v_mg).expect("fix mg");
                net.fix("eg1_src_in", v_eg).expect("fix eg");
                let x = net.dc(&[]).expect("dc");
                let want_exp = x[net.index("exp_control").expect("exp_control")];
                let want_vcf = x[net.index("to_vcf").expect("to_vcf")];
                assert!(
                    (got_exp - want_exp).abs() < 1e-6,
                    "exp_control mismatch: got {got_exp} want {want_exp}"
                );
                assert!(
                    (got_vcf - want_vcf).abs() < 1e-6,
                    "to_vcf mismatch: got {got_vcf} want {want_vcf}"
                );
            }
        }
    }
}
