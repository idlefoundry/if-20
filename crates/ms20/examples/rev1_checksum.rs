//! A checksum of the REV 1 HI path's renders on one calibration, the bits of every output: `Rev1`
//! at 192 kHz (60,000 steps at three panels, all three outputs, with a panel change and EG2's
//! controls moving), HI's `Path` (60,000 host samples at the same panels, reading SIGNAL OUT, a
//! panel at PEAK 10 high enough that HI changes rate) and the small-signal response at four
//! frequencies. Run on two commits with the same calibration, equal checksums show the renders
//! bit-identical. `MS20_CALIBRATION` picks the calibration (unset, the default). Release.
use ms20::hi::rev1::{Controls, Options, Path, Rate, Read, Rev1};
use ms20_circuit::Panel;

struct Hash(u64);

impl Hash {
    fn add(&mut self, v: f64) {
        for b in v.to_bits().to_le_bytes() {
            self.0 ^= u64::from(b);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }
}

fn panel(hp: (f64, f64), lp: (f64, f64), volume: f64) -> Panel {
    let mut p = Panel::default();
    (p.high_pass.cutoff, p.high_pass.peak) = hp;
    (p.low_pass.cutoff, p.low_pass.peak) = lp;
    p.volume = volume;
    p
}

/// A saw at the takes' pitch.
fn saw(t: f64, scale: f64) -> f64 {
    scale * 0.5 * (2.0 * (t * 259.8415).fract() - 1.0)
}

fn main() -> Result<(), String> {
    let cal = ms20::calibration::from_env()?;
    let panels = [
        ("default", panel((0.5, 0.0), (0.5, 0.0), 0.5), 1.0),
        ("lp7-peak7", panel((0.0, 0.0), (0.7, 0.7), 1.0), 1.0),
        ("both-peak10", panel((1.0, 1.0), (0.5, 1.0), 1.0), 2.0),
    ];
    let mut all = Hash(0xcbf2_9ce4_8422_2325);
    for (name, p, scale) in panels {
        let mut h = Hash(0xcbf2_9ce4_8422_2325);
        let mut m = Rev1::on(
            cal,
            192_000.0,
            None,
            &p,
            Controls::default(),
            true,
            0.0,
            Options::DEFAULT,
        )?;
        for n in 0..60_000 {
            let t = n as f64 / 192_000.0;
            if n == 30_000 {
                let mut q = p;
                q.low_pass.cutoff = (p.low_pass.cutoff + 0.1).min(1.0);
                m.set_panel(&q)?;
            }
            m.set_controls(Controls {
                eg2_vcf: 4.0 * (t * 7.0).sin().abs(),
                to_vcf: 0.0,
                eg2_vca: 5.0 - 3.0 * (t * 5.0).sin().abs(),
            })?;
            for v in m.step(saw(t, scale)) {
                h.add(v);
            }
        }
        for hz in [100.0, 1000.0, 5000.0, 15000.0] {
            for (re, im) in m.small_signal(hz) {
                h.add(re);
                h.add(im);
            }
        }
        let c = m.total();
        h.add(c.iterations as f64);
        let mut path = Path::on(
            cal,
            Read::SignalOut,
            48_000.0,
            Rate::Hi,
            &p,
            Controls::default(),
            Options::DEFAULT,
        )?;
        for n in 0..60_000 {
            h.add(path.process(saw(n as f64 / 48_000.0, scale)));
        }
        h.add(path.switches() as f64);
        println!(
            "{name}: {:016x} (Rev1 iterations {}, capped {}; HI switches {})",
            h.0,
            c.iterations,
            c.capped,
            path.switches()
        );
        all.add(f64::from_bits(h.0));
    }
    println!("all: {:016x}", all.0);
    Ok(())
}
