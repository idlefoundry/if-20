//! One LM13600 section's DC transfer on plugin-kit's engine, as its transistors and as the kit's
//! transconductance device on `adapt::LM13600_OTA` (`ms20::lm13600`'s bench, D107).
//!
//!     cargo run -p ms20 --example lm13600_fit
//!
//! Prints the REV 2 filters' bias current in each section across the cutoff dial (from the
//! device's bias diode); the input pair's current gain (the bias current over the inputs'
//! currents at zero input) for both; and for each bias current and output voltage the largest
//! difference over an input sweep of +-200 mV as a fraction of the bias current, and each
//! model's gain (the swing at +-200 mV per tanh), offset, transconductance per bias current at
//! zero input and bias pin's voltage. `adapt::LM13600_OTA`'s gain, knee and input current gain
//! are read from these (D107).

use ms20::adapt::{self, Lm13600};
use ms20::lm13600::{Bench, worst};
use ms20_circuit::circuit::{self, Build};
use ms20_circuit::part::Section;
use ms20_circuit::{Panel, Trims};
use plugin_kit_circuit::dc::{Init, operating_point_with};
use plugin_kit_circuit::net::Net;

/// Each section's bias current in the REV 2 filters at the panel's cutoff, A, from the device's
/// bias diode (its current is the kit's `OTA_BIAS_I` at `vbias` above V-, an exponential below).
fn filter_bias(cutoff: f64) -> Result<(f64, f64), String> {
    let sections = [Section::HighPass, Section::LowPass];
    let mut panel = Panel::default();
    panel.high_pass.cutoff = cutoff;
    panel.low_pass.cutoff = cutoff;
    let build = Build::REFERENCE_2026_11_06_REV2;
    let trims = Trims::REFERENCE_2026_11_06;
    let deck = ms20_lab::filters::deck_with(&sections, false, &panel, &trims, build)?;
    let typed = circuit::parts_with(&sections, &panel, &trims, build)?;
    let mut parts = adapt::parts_with(&typed, Lm13600::Ota)?;
    let mut inputs = Vec::new();
    let mut held = vec![1.0];
    for line in deck.lines().filter(|l| l.starts_with("v_fixture_")) {
        let w: Vec<&str> = line.splitn(4, ' ').collect();
        // A source's value at time 0 (a sine's offset), as the operating point takes it.
        let v = w[3].trim();
        let v = v
            .strip_prefix("SIN(")
            .map_or(v, |a| a.split_whitespace().next().unwrap_or(""));
        held.push(
            v.parse()
                .map_err(|_| format!("a fixture's value: {line}"))?,
        );
        inputs.push(adapt::drive(&mut parts, w[1]));
    }
    let names: Vec<&str> = inputs.iter().map(String::as_str).collect();
    let net = Net::build(&parts, &adapt::opts(&names), &adapt::circuit());
    let op = operating_point_with(&net, &held, Init::Junctions)?;
    let i = |n: &str| {
        let v = op.x[net.node(n).expect(n)] + 15.0 - adapt::LM13600_OTA.vbias;
        plugin_kit_circuit::sim::OTA_BIAS_I * (v / plugin_kit_circuit::devices::VT).exp()
    };
    Ok((i("hp_abc"), i("lp_abc")))
}

fn main() -> Result<(), String> {
    println!("cutoff | bias current of each high-pass, low-pass section, A");
    for cutoff in [0.0, 0.25, 0.5, 0.75, 1.0] {
        let (hp, lp) = filter_bias(cutoff)?;
        println!("{cutoff:.2} | {hp:.3e} {lp:.3e}");
    }
    println!("Iabc | beta_in: transistors, device");
    let full_in = Bench::new(Lm13600::Transistors, Some(100.0))?;
    let ota_in = Bench::new(Lm13600::Ota, Some(100.0))?;
    for ib in [1e-6, 10e-6, 100e-6, 830e-6] {
        println!(
            "{ib:7.1e} | {:.2} {:.2}",
            full_in.beta_in(ib)?,
            ota_in.beta_in(ib)?
        );
    }
    let full = Bench::new(Lm13600::Transistors, None)?;
    let ota = Bench::new(Lm13600::Ota, None)?;
    println!(
        "Iabc     vout | worst |diff|/Iabc | transistors: gain offset gm/Iabc v(abc) | device: gain offset gm/Iabc v(abc)"
    );
    for ib in [
        0.3e-6, 1e-6, 3e-6, 10e-6, 30e-6, 100e-6, 200e-6, 400e-6, 600e-6, 830e-6,
    ] {
        for vout in [-10.0, 0.0, 10.0] {
            let w = worst(&full, &ota, ib, vout)?;
            let (f, o) = (full.shape(ib, vout)?, ota.shape(ib, vout)?);
            println!(
                "{ib:7.1e} {vout:5.1} | {w:10.3e} | {:.5} {:+.5} {:.4} {:.4} | {:.5} {:+.5} {:.4} {:.4}",
                f.gain, f.offset, f.gm, f.abc, o.gain, o.offset, o.gm, o.abc
            );
        }
    }
    Ok(())
}
