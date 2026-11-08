//! One LM13600 section's DC bench on plugin-kit's engine, as its transistors (TI's LM13700
//! equivalent circuit, D93) or with its amplifier as the kit's transconductance device on
//! [`crate::adapt::LM13600_OTA`] (D107): what that device is fitted to and checked against. The
//! section is the REV 2 high-pass's IC1a, its bias pin fed a current, its inputs and its output
//! held, its buffer loaded by 10 kohm to V- as R9's neighbours load it.

use crate::adapt::{self, Lm13600};
use ms20_circuit::circuit::{self, Build};
use ms20_circuit::part::{Board, Section};
use ms20_circuit::{Panel, Trims};
use plugin_kit_circuit::dc::{Init, operating_point_with};
use plugin_kit_circuit::net::Net;
use plugin_kit_circuit::part as kp;

/// The bias current's resistor, from its source to the bias pin: a gigaohm, so the current is
/// the source's whichever model's pin voltage.
const R_BIAS: f64 = 1e9;
/// The output's resistor, from the output to its held voltage (the current is read across it).
const R_OUT: f64 = 100.0;
/// The bias pin's voltage the source assumes, V (the current is read, not assumed).
const ABC_GUESS: f64 = -13.8;

/// The bench, built for one model.
#[derive(Debug)]
pub struct Bench {
    net: Net,
    r_in: Option<f64>,
}

/// One point of the bench: the output current into the held output, the bias current (A) and
/// the bias pin's voltage (V).
#[derive(Debug, Clone, Copy)]
pub struct Point {
    pub iout: f64,
    pub ibias: f64,
    pub abc: f64,
}

/// The transfer's shape at a bias current and an output voltage: its gain (the swing between
/// +-200 mV over the bias current, per tanh(0.2 / 2 VT)), its offset (the mean of the two over
/// the bias current), its transconductance per bias current at zero input (1/V) and the bias
/// pin's voltage (V).
#[derive(Debug, Clone, Copy)]
pub struct Shape {
    pub gain: f64,
    pub offset: f64,
    pub gm: f64,
    pub abc: f64,
}

impl Bench {
    /// The bench for `model`; with `r_in`, each input reached from its source through `r_in`
    /// ohm (the input currents are read across them), else the inputs are the sources.
    pub fn new(model: Lm13600, r_in: Option<f64>) -> Result<Bench, String> {
        let typed = circuit::parts_with(
            &[Section::HighPass],
            &Panel::default(),
            &Trims::REFERENCE_2026_11_06,
            Build::REFERENCE_2026_11_06_REV2,
        )?;
        let section: Vec<_> = typed
            .into_iter()
            .filter(|p| p.board == Board::Lm13600 && p.instance == "ic1a")
            .collect();
        let mut parts = adapt::parts_with(&section, model)?;
        let part = |refdes: &str, kind: kp::Kind, nodes: [&str; 2]| kp::Part {
            refdes: refdes.to_string(),
            kind,
            nodes: nodes.iter().map(|n| n.to_string()).collect(),
            section: "bench".to_string(),
            block: "",
            pins: "",
            note: "",
        };
        parts.push(part(
            "RBIAS",
            kp::Kind::R(R_BIAS),
            ["bias_source", "hp_abc"],
        ));
        parts.push(part("ROUT", kp::Kind::R(R_OUT), ["hp_y", "out_source"]));
        parts.push(part("RLOAD", kp::Kind::R(10e3), ["hp_y_buffer", "vn"]));
        let mut inputs = ["bias_source", "hp_s2_minus", "hp_s2_plus", "out_source"];
        if let Some(r) = r_in {
            parts.push(part(
                "RMINUS",
                kp::Kind::R(r),
                ["minus_source", "hp_s2_minus"],
            ));
            parts.push(part("RPLUS", kp::Kind::R(r), ["plus_source", "hp_s2_plus"]));
            inputs[1] = "minus_source";
            inputs[2] = "plus_source";
        }
        let net = Net::build(&parts, &adapt::opts(&inputs), &adapt::circuit());
        Ok(Bench { net, r_in })
    }

    fn solve(&self, ibias: f64, vd: f64, vout: f64) -> Result<(Vec<f64>, [f64; 5]), String> {
        let u = [1.0, ibias * R_BIAS + ABC_GUESS, 0.0, vd, vout];
        let op = operating_point_with(&self.net, &u, Init::Junctions)?;
        if op.x.iter().any(|x| !x.is_finite()) {
            return Err("a non-finite operating point".into());
        }
        Ok((op.x, u))
    }

    fn v(&self, x: &[f64], n: &str) -> f64 {
        x[self.net.node(n).expect(n)]
    }

    /// The point at bias current `ibias` (about), input difference `vd` and output `vout`.
    pub fn point(&self, ibias: f64, vd: f64, vout: f64) -> Result<Point, String> {
        let (x, u) = self.solve(ibias, vd, vout)?;
        Ok(Point {
            iout: (self.v(&x, "hp_y") - u[4]) / R_OUT,
            ibias: (u[1] - self.v(&x, "hp_abc")) / R_BIAS,
            abc: self.v(&x, "hp_abc"),
        })
    }

    /// The shape at bias current `ibias` and output `vout`.
    pub fn shape(&self, ibias: f64, vout: f64) -> Result<Shape, String> {
        let hi = self.point(ibias, 0.2, vout)?;
        let lo = self.point(ibias, -0.2, vout)?;
        let x = 0.2 / (2.0 * plugin_kit_circuit::devices::VT);
        let d = 1e-4;
        let i = hi.ibias;
        let gm =
            (self.point(ibias, d, vout)?.iout - self.point(ibias, -d, vout)?.iout) / (2.0 * d) / i;
        Ok(Shape {
            gain: (hi.iout - lo.iout) / 2.0 / i / x.tanh(),
            offset: (hi.iout + lo.iout) / 2.0 / i,
            gm,
            abc: hi.abc,
        })
    }

    /// The input pair's current gain at bias current `ibias`: the bias current over the two
    /// inputs' currents at zero input and output (a bench with `r_in`).
    pub fn beta_in(&self, ibias: f64) -> Result<f64, String> {
        let r = self.r_in.ok_or("a bench without input resistors")?;
        let (x, u) = self.solve(ibias, 0.0, 0.0)?;
        let i = (u[1] - self.v(&x, "hp_abc")) / R_BIAS;
        Ok(i / (-(self.v(&x, "hp_s2_minus") + self.v(&x, "hp_s2_plus")) / r))
    }
}

/// The largest difference of two benches' output currents over the input differences -200 to
/// +200 mV (5 mV apart) at bias current `ibias` and output `vout`, over the first's bias current.
pub fn worst(a: &Bench, b: &Bench, ibias: f64, vout: f64) -> Result<f64, String> {
    let mut worst: f64 = 0.0;
    for k in -40..=40 {
        let vd = k as f64 * 5e-3;
        let (p, q) = (a.point(ibias, vd, vout)?, b.point(ibias, vd, vout)?);
        worst = worst.max((p.iout - q.iout).abs() / p.ibias);
    }
    Ok(worst)
}
