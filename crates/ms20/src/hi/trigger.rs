//! The keyboard's trigger in real time: IC13.a compares the bus with R88 and R87's 0.441 V, its
//! output charges C17 through R85, and C17 drives IC13.b's Schmitt trigger (R84 in, R83 back),
//! whose output through D11, R82 and R81 is the trigger (high with no key, as an S-trigger).
//!
//! Between events everything here is linear: both op-amps sit at their saturated levels or slew at
//! their macromodel's rate, and C17 follows one first-order flow,
//! `C17 dv/dt = det / R85 + (drive + Iin R83) / (R84 + R83) - g v`
//! with `g = 1 / R85 + 1 / (R84 + R83)`, solved in closed form over
//! each piece where both outputs are lines in time. IC13.b switches where its input crosses zero,
//! `v = -R84 (drive / R83 + Iin)`, found within the sample. The levels and the trigger output's
//! dependence on IC13.b's output (D11, R82, R81, R80, the LED's load and the trigger's load) are
//! prepared from the offline DC solve of the keyboard's own parts. Left out: each op-amp's output
//! follows its internal node through its output resistance while it slews (the load's change moves
//! an edge by about 0.15 us), and the input stage's linear region (the bus is never within it).

use super::vco_prep::Net;
use crate::calibration::Calibration;
use ms20_circuit::{
    Panel, circuit, devices as md,
    part::{Kind, Part, Section},
};

/// Points of the trigger output's table over IC13.b's output.
const TABLE: usize = 256;

#[derive(Debug, Clone)]
pub struct Trigger {
    h: f64,
    /// IC13.a's output with no key and with a key, V; its slew, V/s.
    det_up: f64,
    det_down: f64,
    slew_a: f64,
    /// IC13.b's output high and low, V; its slew, V/s.
    drive_up: f64,
    drive_down: f64,
    slew_b: f64,
    /// C17's flow: `a = g / C17`, the inputs' weights over C17, and the threshold's.
    a: f64,
    k_det: f64,
    k_drive: f64,
    k0: f64,
    r84: f64,
    r83: f64,
    i_in: f64,
    /// The trigger output at IC13.b's output, from `drive_down` to `drive_up`.
    table: [f64; TABLE],
    /// State: C17, both outputs and where each is going.
    vc: f64,
    det: f64,
    det_to: f64,
    drive: f64,
    drive_to: f64,
    /// Precomputed `exp(-a * h)` for the constant-drive steady-state fast path.
    exp_ah: f64,
    inv_a: f64,
}

fn value(parts: &[Part], name: &str) -> Result<f64, String> {
    parts
        .iter()
        .find(|p| p.refdes == name)
        .and_then(|p| match p.kind {
            Kind::R(v) | Kind::C(v) | Kind::Ce(v) => Some(v),
            _ => None,
        })
        .ok_or_else(|| format!("missing {name}"))
}

fn subset(parts: &[Part], names: &[&str]) -> Vec<Part> {
    parts
        .iter()
        .filter(|p| names.contains(&p.refdes.as_str()))
        .cloned()
        .collect()
}

fn solve(net: &Net, name: &str) -> Result<f64, String> {
    let x = net.dc(&[])?;
    net.index(name)
        .map(|k| x[k])
        .ok_or_else(|| format!("missing {name}"))
}

impl Trigger {
    /// The trigger at `panel` in `cal`, at `rate`, at rest (no key, settled), with `load`
    /// ohms from the trigger output and the normal trigger to ground (the decks' fixtures are
    /// 1 Mohm).
    pub fn new(panel: &Panel, cal: &Calibration, rate: f64, load: f64) -> Result<Self, String> {
        let parts = circuit::section_with(Section::Keyboard, panel, &cal.trims, cal.build)?;
        let (r85, r84, r83, c17) = (
            value(&parts, "R85")?,
            value(&parts, "R84")?,
            value(&parts, "R83")?,
            value(&parts, "C17")?,
        );
        let card = md::OA4558;
        // The macromodel's internal node slews at imax / cx = sr (1 + rout / sr_load).
        let slew = card.sr * (1.0 + card.rout / card.sr_load);
        // IC13.a with its loads: Q13's base through R86 and the hold diode (R85's current is
        // C17's, a few microamps at most).
        let detect = subset(
            &parts,
            &[
                "R141",
                "R88",
                "R87",
                "IC13.a",
                "R86",
                "D_HOLD_UNNUMBERED",
                "Q13",
                "R133",
                "R134",
                "R132",
                "R31",
            ],
        );
        let mut levels = [0.0; 2];
        for (k, bus) in [0.0, 1.0].into_iter().enumerate() {
            let mut net = Net::of_parts(Section::Keyboard, &detect)?;
            net.fix("keyboard_keyboard_bus", bus)
                .or_else(|_| net.fix("keyboard_bus", bus))?;
            net.fix("keyboard_portamento_feed", 0.0)?;
            levels[k] = solve(&net, "keyboard_key_detect")?;
        }
        let [det_up, det_down] = levels;
        // IC13.b's output, each way, with its loads.
        let out = ["D11", "R82", "R81", "R80", "LED2", "R89"];
        let mut schmitt: Vec<&str> = vec!["IC13.b", "R83", "R84"];
        schmitt.extend(out);
        let mut drives = [0.0; 2];
        for (k, v) in [5.0, -5.0].into_iter().enumerate() {
            let mut net = Net::of_parts(Section::Keyboard, &subset(&parts, &schmitt))?;
            net.fix("keyboard_key_trigger_delay", v)?;
            for node in ["keyboard_trigger", "keyboard_normal_trigger"] {
                net.add_r(node, "0", load)?;
            }
            drives[k] = solve(&net, "keyboard_key_trigger_drive")?;
        }
        let [drive_up, drive_down] = drives;
        let mut table = [0.0; TABLE];
        for (k, t) in table.iter_mut().enumerate() {
            let v = drive_down + (drive_up - drive_down) * k as f64 / (TABLE - 1) as f64;
            let mut net = Net::of_parts(Section::Keyboard, &subset(&parts, &out))?;
            net.fix("keyboard_key_trigger_drive", v)?;
            for node in ["keyboard_trigger", "keyboard_normal_trigger"] {
                net.add_r(node, "0", load)?;
            }
            *t = solve(&net, "keyboard_trigger")?;
        }
        let g = 1.0 / r85 + 1.0 / (r84 + r83);
        // The input's bias current enters the node (the card's sign: negative is outward).
        let i_in = -card.ib;
        let mut s = Self {
            h: 1.0 / rate,
            det_up,
            det_down,
            slew_a: slew,
            drive_up,
            drive_down,
            slew_b: slew,
            a: g / c17,
            k_det: 1.0 / (r85 * c17),
            k_drive: 1.0 / ((r84 + r83) * c17),
            k0: i_in * r83 / ((r84 + r83) * c17),
            r84,
            r83,
            i_in,
            table,
            vc: 0.0,
            det: det_up,
            det_to: det_up,
            drive: drive_up,
            drive_to: drive_up,
            exp_ah: (-g / c17 / rate).exp(),
            inv_a: c17 / g,
        };
        s.vc = s.steady();
        Ok(s)
    }

    /// C17's voltage at rest with both outputs where they are.
    fn steady(&self) -> f64 {
        (self.k_det * self.det + self.k_drive * self.drive + self.k0) / self.a
    }

    /// IC13.b's switching point on C17 at its output `drive`.
    fn threshold(&self, drive: f64) -> f64 {
        -self.r84 * (drive / self.r83 + self.i_in)
    }

    /// The settled trigger output voltages `(up, down)` (no key, key held), V.
    pub fn levels(&self) -> (f64, f64) {
        let (a, b) = (self.table[0], self.table[TABLE - 1]);
        (a.max(b), a.min(b))
    }

    /// The trigger output now, V.
    pub fn output(&self) -> f64 {
        let f = ((self.drive - self.drive_down) / (self.drive_up - self.drive_down))
            .clamp(0.0, 1.0)
            * (TABLE - 1) as f64;
        let k = (f as usize).min(TABLE - 2);
        self.table[k] + (f - k as f64) * (self.table[k + 1] - self.table[k])
    }

    /// C17 now, V (diagnostic).
    pub fn c17(&self) -> f64 {
        self.vc
    }

    /// Resets the trigger immediately to its settled no-key rest state (zero allocations).
    pub fn reset(&mut self) {
        self.det = self.det_up;
        self.det_to = self.det_up;
        self.drive = self.drive_up;
        self.drive_to = self.drive_up;
        self.vc = self.steady();
    }

    /// One sample with a key held or not; returns the trigger output at its end.
    #[inline]
    pub fn tick(&mut self, held: bool) -> f64 {
        self.det_to = if held { self.det_down } else { self.det_up };
        // Steady-state fast path (>99.9% of samples): neither amplifier is slewing, so the
        // step factor `exp(-a * h)` is constant and precomputed.
        if self.det == self.det_to && self.drive == self.drive_to {
            let p0 = (self.k_det * self.det + self.k_drive * self.drive + self.k0) * self.inv_a;
            let next = p0 + (self.vc - p0) * self.exp_ah;
            let th = self.threshold(self.drive);
            let up = self.drive == self.drive_up;
            let crossed = if up { next <= th } else { next >= th };
            if !crossed {
                self.vc = next;
                return self.output();
            }
        }
        let mut left = self.h;
        // Each piece ends where an output stops slewing or IC13.b switches (at most a few).
        for _ in 0..8 {
            if left <= 0.0 {
                break;
            }
            let rate_det = slope(self.det, self.det_to, self.slew_a);
            let rate_drive = slope(self.drive, self.drive_to, self.slew_b);
            let mut t = left;
            if rate_det != 0.0 {
                t = t.min((self.det_to - self.det) / rate_det);
            }
            if rate_drive != 0.0 {
                t = t.min((self.drive_to - self.drive) / rate_drive);
            }
            // u(s) = u0 + u1 s over the piece.
            let u0 = self.k_det * self.det + self.k_drive * self.drive + self.k0;
            let u1 = self.k_det * rate_det + self.k_drive * rate_drive;
            let (a, vc) = (self.a, self.vc);
            let p0 = (u0 - u1 / a) / a;
            let flow = move |s: f64| p0 + u1 / a * s + (vc - p0) * libm::exp(-a * s);
            // IC13.b switches only while it rests: its input crossing zero within the piece.
            if rate_drive == 0.0 {
                let th = self.threshold(self.drive);
                let up = self.drive == self.drive_up;
                let crossed = |v: f64| if up { v <= th } else { v >= th };
                if crossed(flow(t)) {
                    let s = crossing(&flow, th, t);
                    self.vc = flow(s);
                    self.det = step_to(self.det, self.det_to, rate_det * s);
                    left -= s;
                    self.drive_to = if up { self.drive_down } else { self.drive_up };
                    continue;
                }
            }
            self.vc = flow(t);
            self.det = step_to(self.det, self.det_to, rate_det * t);
            self.drive = step_to(self.drive, self.drive_to, rate_drive * t);
            left -= t;
        }
        self.output()
    }
}

/// An output's rate towards `to` at `slew`, V/s (0 at rest).
fn slope(at: f64, to: f64, slew: f64) -> f64 {
    if at == to {
        0.0
    } else if to > at {
        slew
    } else {
        -slew
    }
}

/// `at` moved by `d` without passing `to`.
fn step_to(at: f64, to: f64, d: f64) -> f64 {
    let v = at + d;
    if (to - at) * (to - v) <= 0.0 { to } else { v }
}

/// Where `flow` reaches `th` in `[0, t]` (it does at `t`, not at 0): bisection to a nanosecond's
/// thousandth, at most 64 halvings.
fn crossing(flow: &impl Fn(f64) -> f64, th: f64, t: f64) -> f64 {
    let (mut lo, mut hi) = (0.0, t);
    let sign = (flow(t) - th).signum();
    for _ in 0..64 {
        let mid = 0.5 * (lo + hi);
        if (flow(mid) - th).signum() == sign {
            hi = mid;
        } else {
            lo = mid;
        }
        if hi - lo < 1e-12 {
            break;
        }
    }
    hi
}
