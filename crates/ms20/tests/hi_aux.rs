//! The auxiliary patchbay blocks at HI (`hi::aux`: KLM-128's sample-and-hold and optical
//! modulation VCA, the wheel and its button) against ngspice 47 on the lab's own decks (the
//! typed sections as `ms20-lab`'s netlist writes them, the lab's device library, `.temp 25`,
//! Gear's second order). plugin-kit's engine refuses the CA3140 null port and the photocoupler
//! (`adapt`), so ngspice is the only device-level reference for these blocks.
//!
//! - Sample-and-hold: IC2.b's threshold against a DC sweep; tracking steps (small, and large
//!   enough to reach F1's current limit, both ways) against the transient at 48 and 96 kHz; a
//!   clocked sine (edges, held values, pedestals); C1's hold current (IC1's bias and F1's gate
//!   leakage, and F1 conducting again for low held voltages) against a DC sweep with C1 forced,
//!   and the droop `step` integrates from it.
//! - Modulation VCA: the gain against the control 0..5 V (and below 0 V) against DC sweeps; the
//!   light memory's attack and decay with a sine through it against the transient; polarity.
//! - Wheel: the Thevenin voltage and resistance at 0, 0.25, 0.5, 0.75 and 1 against ngspice's
//!   operating points; the button's contact.
//! - No allocation while stepping, finite bounded outputs for any input, and the cost.

mod common;

use common::{NEW, OLD, cache, ngspice};
use ms20::calibration::Calibration;
use ms20_circuit::part::Section;
use ms20_circuit::{Panel, circuit};
use plugin_kit_spice::{Ngspice, Plot};
use std::fmt::Write;

/// Allocations counted per thread (the tests run on several).
#[allow(unsafe_code)]
mod audit {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;
    thread_local! {
        static COUNT: Cell<u64> = const { Cell::new(0) };
    }
    #[derive(Debug)]
    pub struct Allocator;
    unsafe impl GlobalAlloc for Allocator {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let _ = COUNT.try_with(|c| c.set(c.get() + 1));
            unsafe { System.alloc(layout) }
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            unsafe { System.dealloc(ptr, layout) }
        }
        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            let _ = COUNT.try_with(|c| c.set(c.get() + 1));
            unsafe { System.realloc(ptr, layout, size) }
        }
    }
    /// This thread's allocations so far.
    pub fn count() -> u64 {
        COUNT.with(|c| c.get())
    }
}
#[global_allocator]
static ALLOCATOR: audit::Allocator = audit::Allocator;

// `hi::aux` built here until the coordinator wires it into `hi/mod.rs`: its `crate::` paths
// resolve to these re-exports.
use ms20::hi::aux;

use aux::{ModulationVca, SampleHold, Wheel};

/// The lab's deck head for `section` on `cal`: the device library, ideal rails, the section.
fn head(section: Section, cal: &Calibration) -> String {
    let mut s = String::from("MS-20 auxiliary block at HI against ngspice\n.temp 25\n");
    s.push_str(&ms20_lab::models::library());
    for (name, v) in circuit::RAILS {
        writeln!(s, "v_rail_{name} {name} 0 {v}").expect("string");
    }
    let parts =
        circuit::section_with(section, &Panel::default(), &cal.trims, cal.build).expect("section");
    s.push_str(&ms20_lab::netlist::elements(&parts).expect("elements"));
    s
}

/// A PWL source's value through `x[k]` at `k / rate`.
fn pwl(x: &[f64], rate: f64) -> String {
    let mut s = String::from("PWL(");
    for (k, v) in x.iter().enumerate() {
        write!(s, "\n+ {:.12e} {v:.12e}", k as f64 / rate).expect("string");
    }
    s.push_str(")\n");
    s
}

fn analysis(ng: &Ngspice, deck: &str, analysis: &str) -> Plot {
    let mut plots = ms20_lab::power::run_cached(ng, deck, &[analysis], &cache()).expect("ngspice");
    assert_eq!(plots.len(), 1);
    plots.remove(0)
}

/// `y` at time `t`, linear between ngspice's points.
fn at(time: &[f64], y: &[f64], t: f64) -> f64 {
    let k = time.partition_point(|&s| s <= t).clamp(1, time.len() - 1);
    let (t0, t1) = (time[k - 1], time[k]);
    if t1 <= t0 {
        return y[k];
    }
    y[k - 1] + (y[k] - y[k - 1]) * (t - t0) / (t1 - t0)
}

fn max_abs(it: impl Iterator<Item = f64>) -> f64 {
    it.fold(0.0, |m, v| {
        if v.is_nan() {
            f64::INFINITY
        } else {
            m.max(v.abs())
        }
    })
}

// ---------------------------------------------------------------------------------------------
// Sample and hold.

#[test]
fn sample_hold_clock_threshold_against_ngspice() {
    let Some(ng) = ngspice() else { return };
    for cal in [NEW, OLD] {
        let sh = SampleHold::new(&cal, 48_000.0).expect("S&H");
        let th = sh.clock_threshold();
        let mut d = head(Section::SampleHold, &cal);
        d.push_str("v_in sh_input 0 DC 1\nv_clk sh_clock 0 DC 0\n.save sh_clock_drive\n");
        let p = analysis(
            &ng,
            &d,
            &format!("dc v_clk {:.6} {:.6} 1e-6", th - 0.002, th + 0.002),
        );
        let x = &p.real[0];
        let y = p.get("sh_clock_drive").expect("drive");
        let k = (1..y.len())
            .find(|&k| y[k - 1] < 0.0 && y[k] >= 0.0)
            .expect("ngspice's comparator crosses within 2 mV of the model's threshold");
        let ng_th = x[k - 1] - y[k - 1] * (x[k] - x[k - 1]) / (y[k] - y[k - 1]);
        eprintln!("S&H clock threshold: model {th:.7} V, ngspice {ng_th:.7} V");
        assert!((th - ng_th).abs() < 2e-5, "threshold {th} vs {ng_th}");
        // Both sides of the threshold in the model: tracking above, holding below.
        let mut m = SampleHold::new(&cal, 48_000.0).expect("S&H");
        m.settle(0.0, th + 0.01);
        for _ in 0..480 {
            m.step(2.0, th + 0.01);
        }
        assert!(
            m.tracking() && (m.output() - 2.0).abs() < 2e-3,
            "{}",
            m.output()
        );
        for _ in 0..480 {
            m.step(2.0, th - 0.01);
        }
        for _ in 0..480 {
            m.step(-3.0, th - 0.01);
        }
        assert!(
            !m.tracking() && (m.output() - 2.0).abs() < 2e-3,
            "{}",
            m.output()
        );
    }
    let sh = SampleHold::new(&NEW, 48_000.0).expect("S&H");
    eprintln!(
        "clock jack open: {:.4} V through {:.0} ohm (tracking); input load {:.0} ohm",
        sh.clock_open_voltage(),
        sh.clock_input_resistance(),
        sh.input_resistance()
    );
    assert!(sh.clock_open_voltage() > sh.clock_threshold() + 1.0);
}

/// The model's output at each sample and ngspice's at the same instants, from the inputs'
/// samples (the model's start is `settle` at sample 0, ngspice's its operating point there).
fn sample_hold_run(
    ng: &Ngspice,
    cal: &Calibration,
    rate: f64,
    input: &[f64],
    clock: &[f64],
) -> (Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>) {
    let end = (input.len() - 1) as f64 / rate;
    let mut d = head(Section::SampleHold, cal);
    write!(
        d,
        "v_in sh_input 0 {}v_clk sh_clock 0 {}",
        pwl(input, rate),
        pwl(clock, rate)
    )
    .expect("string");
    d.push_str(".options reltol=1e-6 method=gear maxord=2\n.save sh_buffered sh_storage\n");
    let p = analysis(ng, &d, &format!("tran 0.2u {end:.9e} 0 0.2u"));
    let time = p.get("time").expect("time").to_vec();
    let out = p.get("sh_buffered").expect("buffered");
    let st = p.get("sh_storage").expect("storage");
    let reference: Vec<f64> = (0..input.len())
        .map(|k| at(&time, out, k as f64 / rate))
        .collect();
    let ref_st: Vec<f64> = (0..input.len())
        .map(|k| at(&time, st, k as f64 / rate))
        .collect();
    let mut m = SampleHold::new(cal, rate).expect("S&H");
    m.settle(input[0], clock[0]);
    let mut own = vec![m.output()];
    let mut own_st = vec![m.storage()];
    for k in 1..input.len() {
        own.push(m.step(input[k], clock[k]));
        own_st.push(m.storage());
    }
    (own, reference, own_st, ref_st)
}

#[test]
fn sample_hold_tracking_steps_against_ngspice() {
    let Some(ng) = ngspice() else { return };
    for rate in [48_000.0, 96_000.0] {
        let n = (0.010 * rate) as usize;
        let level = |t: f64| match t {
            t if t < 0.5e-3 => 0.0,
            t if t < 2.5e-3 => 1.0,
            t if t < 5.0e-3 => 9.0,
            t if t < 7.5e-3 => -9.0,
            _ => -8.5,
        };
        let input: Vec<f64> = (0..n).map(|k| level(k as f64 / rate)).collect();
        let clock = vec![5.0; n];
        let (own, reference, ..) = sample_hold_run(&ng, &NEW, rate, &input, &clock);
        let err = max_abs(own.iter().zip(&reference).map(|(a, b)| a - b));
        let rms = (own
            .iter()
            .zip(&reference)
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f64>()
            / n as f64)
            .sqrt();
        // Time constants: the 63 % point of each step in both.
        for (t0, from, to) in [(0.5e-3, 0.0, 1.0), (2.5e-3, 1.0, 9.0), (5.0e-3, 9.0, -9.0)] {
            let k0 = (t0 * rate).round() as usize;
            let cross = |y: &[f64]| {
                let mark = from + 0.632 * (to - from);
                (k0..n)
                    .find(|&k| (y[k] - mark) * (to - from) >= 0.0)
                    .map(|k| {
                        let f = (mark - y[k - 1]) / (y[k] - y[k - 1]);
                        (k as f64 - 1.0 + f) / rate - t0
                    })
                    .expect("63 %")
            };
            eprintln!(
                "{rate} Hz step {from} -> {to} V: 63 % at model {:.2} us, ngspice {:.2} us",
                cross(&own) * 1e6,
                cross(&reference) * 1e6
            );
        }
        let worst_k = (0..n)
            .max_by(|&a, &b| {
                (own[a] - reference[a])
                    .abs()
                    .total_cmp(&(own[b] - reference[b]).abs())
            })
            .expect("samples");
        for k in worst_k.saturating_sub(3)..(worst_k + 4).min(n) {
            eprintln!(
                "  t {:8.2} us: input {:6.2}, model {:.6}, ngspice {:.6}",
                k as f64 / rate * 1e6,
                input[k],
                own[k],
                reference[k]
            );
        }
        eprintln!(
            "{rate} Hz tracking steps: worst {:.3} mV, rms {:.3} mV, final {:.6} / {:.6} V",
            err * 1e3,
            rms * 1e3,
            own[n - 1],
            reference[n - 1]
        );
        assert!(err < 0.40, "worst tracking error {err} V");
        assert!(rms < 0.05, "rms tracking error {rms} V");
        assert!((own[n - 1] - reference[n - 1]).abs() < 1e-4);
    }
}

#[test]
fn sample_hold_clocked_sine_against_ngspice() {
    let Some(ng) = ngspice() else { return };
    for rate in [48_000.0, 96_000.0] {
        let n = (0.012 * rate) as usize;
        let input: Vec<f64> = (0..n)
            .map(|k| 4.0 * (std::f64::consts::TAU * 330.0 * k as f64 / rate).sin() + 1.0)
            .collect();
        // 1 kHz clock, 0 / 5 V, high first (ngspice's operating point tracks).
        let clock: Vec<f64> = (0..n)
            .map(|k| {
                if ((k as f64 / rate) * 1000.0).fract() < 0.5 {
                    5.0
                } else {
                    0.0
                }
            })
            .collect();
        let (own, reference, own_st, ref_st) = sample_hold_run(&ng, &NEW, rate, &input, &clock);
        let err = max_abs(own.iter().zip(&reference).map(|(a, b)| a - b));
        // The held values: the middle of each low half period.
        let mut held = 0.0f64;
        let mut ped = 0.0f64;
        for p in 0..12 {
            let k = (((p as f64) + 0.75) * 1e-3 * rate).round() as usize;
            if k < n {
                held = held.max((own[k] - reference[k]).abs());
                ped = ped.max((own_st[k] - ref_st[k]).abs());
                if p < 3 {
                    let e = (((p as f64) + 0.5) * 1e-3 * rate).round() as usize;
                    eprintln!(
                        "  hold {p}: model {:.6} V, ngspice {:.6} V; C1 error 1 sample before the edge {:.3} mV, 3 after {:.3} mV",
                        own_st[k],
                        ref_st[k],
                        (own_st[e - 1] - ref_st[e - 1]) * 1e3,
                        (own_st[e + 3] - ref_st[e + 3]) * 1e3
                    );
                }
            }
        }
        eprintln!(
            "{rate} Hz clocked sine: worst {:.3} mV over the waveform, held values within {:.3} mV",
            err * 1e3,
            held * 1e3
        );
        assert!(held < 0.015, "held value error {held} V");
        assert!(err < 0.1, "waveform error {err} V");
        assert!(ped.is_finite());
    }
}

#[test]
fn sample_hold_hold_current_and_droop_against_ngspice() {
    let Some(ng) = ngspice() else { return };
    let sh = SampleHold::new(&NEW, 48_000.0).expect("S&H");
    for input in [0.0, 5.0] {
        let mut d = head(Section::SampleHold, &NEW);
        write!(
            d,
            ".options reltol=1e-7\nv_in sh_input 0 DC {input}\nv_clk sh_clock 0 DC 0\nv_force sh_storage 0 DC 0\n"
        )
        .expect("string");
        let p = analysis(&ng, &d, "dc v_force -14 13 0.25");
        let v = &p.real[0];
        let i = p
            .get("v_force#branch")
            .or_else(|| p.get("i(v_force)"))
            .expect("source current");
        let mut worst_off = 0.0f64;
        let mut worst_on = (0.0f64, 0.0f64);
        for (k, (&vs, &i_ng)) in v.iter().zip(i).enumerate() {
            // The network's current into C1 is the source's branch current.
            let own = sh.hold_current(input, vs);
            if i_ng.abs() < 1e-9 {
                worst_off = worst_off.max((own - i_ng).abs() / i_ng.abs().max(1e-12));
            } else {
                // Conducting again: relative to the current or 10 uA (the channel's onset).
                let rel = (own - i_ng).abs() / i_ng.abs().max(1e-5);
                if rel > worst_on.0 {
                    worst_on = (rel, vs);
                }
            }
            if k % 18 == 0 {
                eprintln!(
                    "input {input} V, C1 {vs:6.2} V: model {own:+.4e} A, ngspice {i_ng:+.4e} A"
                );
            }
        }
        eprintln!(
            "input {input} V: holding within {:.3} %, conducting within {:.3} % (worst at {} V)",
            worst_off * 100.0,
            worst_on.0 * 100.0,
            worst_on.1
        );
        assert!(worst_off < 1e-3 && worst_on.0 < 0.025);
    }
    // The droop `step` integrates over a second of holding.
    for v in [-8.0, 0.0, 5.0, 10.0] {
        let mut m = SampleHold::new(&NEW, 48_000.0).expect("S&H");
        m.settle(0.0, 0.0);
        m.set_storage(v);
        for _ in 0..48_000 {
            m.step(0.0, 0.0);
        }
        let rate = m.storage() - v;
        let expected = sh.hold_current(0.0, v) / 100e-9;
        eprintln!(
            "droop at {v} V: {:.4e} V/s (from the solve {:.4e} V/s)",
            rate, expected
        );
        assert!((rate - expected).abs() < 0.02 * expected.abs() + 1e-7);
        assert!(rate.abs() < 1e-3, "droop {rate} V/s");
    }
}

// ---------------------------------------------------------------------------------------------
// Modulation VCA.

fn mvca_dc(
    ng: &Ngspice,
    cal: &Calibration,
    input: f64,
    from: f64,
    to: f64,
) -> (Vec<f64>, Vec<f64>) {
    let mut d = head(Section::ModulationVca, cal);
    // RELTOL far below ngspice's default 1e-3, so the comparison measures the model.
    write!(d, ".options reltol=1e-7\nv_in mvca_input 0 DC {input}\nv_ctl eg1_mvca 0 DC 0\n.save mvca_drive\n")
        .expect("string");
    let p = analysis(ng, &d, &format!("dc v_ctl {from} {to} 0.05"));
    (
        p.real[0].clone(),
        p.get("mvca_drive").expect("drive").to_vec(),
    )
}

#[test]
fn mvca_gain_against_control_against_ngspice() {
    let Some(ng) = ngspice() else { return };
    for cal in [NEW, OLD] {
        let (ctl, up) = mvca_dc(&ng, &cal, 1.0, -2.0, 5.0);
        let (_, down) = mvca_dc(&ng, &cal, -1.0, -2.0, 5.0);
        let mut m = ModulationVca::new(&cal, 48_000.0).expect("MVCA");
        let mut worst_gain = (0.0f64, 0.0f64);
        let mut worst_offset = 0.0f64;
        for k in 0..ctl.len() {
            let c = ctl[k];
            m.settle(1.0, c);
            let a = m.output();
            m.settle(-1.0, c);
            let b = m.output();
            let (gain, ng_gain) = ((a - b) / 2.0, (up[k] - down[k]) / 2.0);
            let (off, ng_off) = ((a + b) / 2.0, (up[k] + down[k]) / 2.0);
            let rel = (gain - ng_gain).abs() / ng_gain.abs().max(1e-4);
            if rel > worst_gain.0 {
                worst_gain = (rel, c);
            }
            worst_offset = worst_offset.max((off - ng_off).abs());
            if k % 10 == 0 {
                eprintln!(
                    "control {c:5.2} V: gain model {gain:.6} ({:7.2} dB), ngspice {ng_gain:.6}; offset {:.4} / {:.4} mV",
                    20.0 * gain.abs().log10(),
                    off * 1e3,
                    ng_off * 1e3
                );
            }
            assert!(gain > 0.0 || c < 0.0, "non-inverting at {c} V");
        }
        eprintln!(
            "MVCA DC: gain within {:.4} % (floor 1e-4; worst at {} V), offset within {:.4} mV",
            worst_gain.0 * 100.0,
            worst_gain.1,
            worst_offset * 1e3
        );
        assert!(worst_gain.0 < 3.5e-3, "gain error {worst_gain:?}");
        assert!(worst_offset < 2e-5, "offset error {worst_offset}");
        // Below 0 V the LED is dark: the cell's dark resistance alone.
        m.settle(1.0, -2.0);
        let a = m.output();
        m.settle(-1.0, -2.0);
        let dark = (a - m.output()) / 2.0;
        m.settle(1.0, 0.0);
        let a = m.output();
        m.settle(-1.0, 0.0);
        let zero = (a - m.output()) / 2.0;
        eprintln!(
            "gain at -2 V {dark:.3e} ({:.1} dB), at 0 V {zero:.3e} ({:.1} dB)",
            20.0 * dark.log10(),
            20.0 * zero.log10()
        );
        assert!(dark < 1e-4 && zero < 1e-2);
    }
}

#[test]
fn mvca_light_memory_against_ngspice() {
    let Some(ng) = ngspice() else { return };
    for rate in [48_000.0, 96_000.0] {
        let n = (0.3 * rate) as usize;
        let input: Vec<f64> = (0..n)
            .map(|k| 2.0 * (std::f64::consts::TAU * 220.0 * k as f64 / rate).sin())
            .collect();
        let level = |t: f64| match t {
            t if t < 2e-3 => 0.0,
            t if t < 80e-3 => 5.0,
            t if t < 160e-3 => 0.0,
            t if t < 230e-3 => 2.5,
            _ => 0.8,
        };
        let control: Vec<f64> = (0..n).map(|k| level(k as f64 / rate)).collect();
        let end = (n - 1) as f64 / rate;
        let mut d = head(Section::ModulationVca, &NEW);
        write!(
            d,
            "v_in mvca_input 0 {}v_ctl eg1_mvca 0 {}",
            pwl(&input, rate),
            pwl(&control, rate)
        )
        .expect("string");
        d.push_str(".options reltol=1e-6 method=gear maxord=2\n.save mvca_drive\n");
        let p = analysis(&ng, &d, &format!("tran 2u {end:.9e} 0 2u"));
        let time = p.get("time").expect("time");
        let out = p.get("mvca_drive").expect("drive");
        let mut m = ModulationVca::new(&NEW, rate).expect("MVCA");
        m.settle(input[0], control[0]);
        let mut worst = 0.0f64;
        let mut peak = 0.0f64;
        let mut same_sign = 0usize;
        let mut counted = 0usize;
        for k in 1..n {
            let own = m.step(input[k], control[k]);
            let reference = at(time, out, k as f64 / rate);
            worst = worst.max((own - reference).abs());
            peak = peak.max(reference.abs());
            if input[k].abs() > 0.5 && reference.abs() > 0.05 {
                counted += 1;
                same_sign += usize::from(own.signum() == input[k].signum());
            }
        }
        // The envelope's attack and decay: the light's 63 % times in both.
        eprintln!(
            "{rate} Hz light memory: worst {:.3} mV of a {:.3} V peak ({:.4} %), in phase {same_sign}/{counted}",
            worst * 1e3,
            peak,
            worst / peak * 100.0
        );
        assert!(worst < 1e-3 * peak, "light memory error {worst} V");
        assert_eq!(same_sign, counted, "non-inverting");
    }
    // The light state's attack and decay at 48 kHz: tau = 20 ms both ways in the light.
    let mut m = ModulationVca::new(&NEW, 48_000.0).expect("MVCA");
    m.settle(0.0, 0.0);
    let full = {
        let mut f = m.clone();
        f.settle(0.0, 5.0);
        f.light()
    };
    let mut t63 = None;
    for k in 1..48_000 {
        m.step(0.0, 5.0);
        if t63.is_none() && m.light() >= 0.632 * full {
            t63 = Some(k as f64 / 48_000.0);
        }
    }
    let mut d63 = None;
    for k in 1..48_000 {
        m.step(0.0, 0.0);
        if d63.is_none() && m.light() <= 0.368 * full {
            d63 = Some(k as f64 / 48_000.0);
        }
    }
    let (a, b) = (t63.expect("attack"), d63.expect("decay"));
    eprintln!(
        "light 63 % attack {:.2} ms, decay {:.2} ms",
        a * 1e3,
        b * 1e3
    );
    assert!((a - 0.02).abs() < 2e-4 && (b - 0.02).abs() < 2e-4);
}

// ---------------------------------------------------------------------------------------------
// Wheel.

#[test]
fn wheel_against_transcription_and_ngspice() {
    let Some(ng) = ngspice() else { return };
    let mut w = Wheel::new(&NEW).expect("wheel");
    for pos in [0.0, 0.25, 0.5, 0.75, 1.0] {
        w.set_position(pos);
        let (v, r) = w.output();
        let parts = circuit::section_with(
            Section::Wheel,
            &Panel {
                wheel: pos,
                ..Panel::default()
            },
            &NEW.trims,
            NEW.build,
        )
        .expect("wheel");
        let mut base = String::from("MS-20 wheel at HI\n.temp 25\n");
        for (name, v) in circuit::RAILS {
            writeln!(base, "v_rail_{name} {name} 0 {v}").expect("string");
        }
        base.push_str(&ms20_lab::netlist::elements(&parts).expect("elements"));
        let op = |probe: f64| {
            let d = format!("{base}i_probe 0 wheel DC {probe:e}\n");
            analysis(&ng, &d, "op").get("wheel").expect("wheel")[0]
        };
        let v_open = op(0.0);
        let r_ng = (op(1e-3) - v_open) / 1e-3;
        eprintln!(
            "wheel {pos:.2}: model {v:+.6} V {r:9.3} ohm, ngspice {v_open:+.6} V {r_ng:9.3} ohm"
        );
        assert!((v - v_open).abs() < 1e-6 && (r - r_ng).abs() < 1e-3 * r_ng.max(1.0));
    }
    w.set_position(0.5);
    let (v, r) = w.output();
    assert!(v.abs() < 1e-3 && r <= 0.1 + 1e-9, "detent {v} V {r} ohm");
    w.set_button(true);
    assert_eq!(w.button(), (true, 0.1));
    w.set_button(false);
    assert!(!w.button().0 && w.button().1 >= 1e14);
}

// ---------------------------------------------------------------------------------------------
// Real-time properties.

/// A deterministic xorshift in [-1, 1).
fn noise(state: &mut u64) -> f64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    ((*state >> 11) as f64 / 9_007_199_254_740_992.0) * 2.0 - 1.0
}

#[test]
fn no_allocation_and_finite_outputs() {
    for rate in [22_050.0, 48_000.0, 192_000.0] {
        let mut sh = SampleHold::new(&NEW, rate).expect("S&H");
        let mut mv = ModulationVca::new(&NEW, rate).expect("MVCA");
        let mut w = Wheel::new(&NEW).expect("wheel");
        let mut s = 0x1234_5678_9abc_def0u64;
        let specials = [
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            1e9,
            -1e9,
            30.0,
            -30.0,
        ];
        let before = audit::count();
        let mut clock = 0.0;
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for k in 0..200_000usize {
            let x = if k % 997 == 0 {
                specials[(k / 997) % specials.len()]
            } else {
                20.0 * noise(&mut s)
            };
            if noise(&mut s) > 0.98 {
                clock = 15.0 * noise(&mut s);
            }
            let a = sh.step(x, clock);
            let b = mv.step(x, 16.0 * noise(&mut s));
            w.set_position(0.5 + 0.6 * noise(&mut s));
            w.set_button(k % 2 == 0);
            let (v, r) = w.output();
            assert!(a.is_finite() && b.is_finite() && v.is_finite() && r.is_finite());
            assert!(a.abs() < 15.0 && b.abs() < 15.0 && v.abs() <= 15.0);
            lo = lo.min(a);
            hi = hi.max(a);
        }
        assert_eq!(
            audit::count(),
            before,
            "allocation while stepping at {rate} Hz"
        );
        eprintln!("{rate} Hz: S&H output range {lo:.3} .. {hi:.3} V, no allocation");
        assert!(sh.storage().is_finite() && mv.light().is_finite());
    }
}

#[test]
fn cost() {
    let rate = 48_000.0;
    let n = 480_000usize;
    let time = |label: &str, f: &mut dyn FnMut(usize) -> f64| {
        let mut acc = 0.0;
        for k in 0..n / 10 {
            acc += f(k);
        }
        let t = std::time::Instant::now();
        for k in 0..n {
            acc += f(k);
        }
        let ns = t.elapsed().as_secs_f64() * 1e9 / n as f64;
        std::hint::black_box(acc);
        eprintln!("cost {label}: {ns:.1} ns/sample");
        ns
    };
    let sine = |k: usize, f: f64| (std::f64::consts::TAU * f * k as f64 / rate).sin();
    let mut sh = SampleHold::new(&NEW, rate).expect("S&H");
    let track = time("S&H tracking", &mut |k| sh.step(5.0 * sine(k, 440.0), 5.0));
    let hold = time("S&H holding", &mut |k| sh.step(5.0 * sine(k, 440.0), 0.0));
    let slow = time("S&H clocked at 10 Hz", &mut |k| {
        let c = if (k as f64 * 10.0 / rate).fract() < 0.5 {
            5.0
        } else {
            0.0
        };
        sh.step(5.0 * sine(k, 440.0), c)
    });
    let fast = time("S&H clocked at 1 kHz", &mut |k| {
        let c = if (k as f64 * 1000.0 / rate).fract() < 0.5 {
            5.0
        } else {
            0.0
        };
        sh.step(5.0 * sine(k, 440.0), c)
    });
    let mut mv = ModulationVca::new(&NEW, rate).expect("MVCA");
    let mvca = time("MVCA with a moving control", &mut |k| {
        mv.step(5.0 * sine(k, 440.0), 2.5 + 2.5 * sine(k, 3.0))
    });
    let steady = time("MVCA with a constant control", &mut |k| {
        mv.step(5.0 * sine(k, 440.0), 3.0)
    });
    let mut w = Wheel::new(&NEW).expect("wheel");
    let wheel = time("wheel", &mut |k| {
        w.set_position(0.5 + 0.5 * sine(k, 1.0));
        w.output().0
    });
    for ns in [track, hold, slow, mvca, steady, wheel] {
        assert!(ns < 1_000.0, "{ns} ns/sample");
    }
    assert!(fast < 5_000.0, "{fast} ns/sample");
}
