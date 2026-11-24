//! A checksum of the VCO HI models' renders (`hi::pitch::PitchPath` with and without both VCOs'
//! waveshapers, the trigger, portamento's time constant, the keyboard's offline steady state and
//! both cores' maps), the bits of every output sample. Run on two commits with the same
//! calibration, equal checksums show the renders bit-identical. `MS20_CALIBRATION` picks the
//! calibration (unset, the default). Release; a few seconds of preparation.
use ms20::hi::{
    keyboard,
    pitch::{PitchPath, portamento_tau},
    trigger::Trigger,
    vco_core::CoreMap,
    vco_prep::Boundary,
};
use ms20_circuit::{Panel, part::Section};

const RATE: f64 = 48_000.0;

struct Hash(u64);

impl Hash {
    fn add(&mut self, v: f64) {
        for b in v.to_bits().to_le_bytes() {
            self.0 ^= u64::from(b);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }
}

fn main() -> Result<(), String> {
    let cal = ms20::calibration::from_env()?;
    let mut all = Hash(0xcbf2_9ce4_8422_2325);
    let home = Panel::default();
    let mut moved = home;
    moved.pulse_width = 0.5;
    moved.range_one = 2;
    moved.range_two = 4;
    moved.interval = 0.8;
    moved.master_tune = 0.3;
    moved.portamento = 0.3;
    let mut top = home;
    (top.range_one, top.range_two) = (1, 1);
    for (name, panel, shapers, keys) in [
        ("home-shapers", home, true, &[24usize, 12, 30][..]),
        ("moved-shapers", moved, true, &[0, 7, 19, 36, 12][..]),
        ("top-core", top, false, &[36, 0][..]),
    ] {
        let mut h = Hash(0xcbf2_9ce4_8422_2325);
        let mut path = PitchPath::new(&panel, &cal, RATE)?;
        if shapers {
            path = path.with_shapers(&panel, &cal, RATE)?;
        }
        let n = (0.25 * RATE) as usize;
        for &key in keys {
            path.key(key);
            for _ in 0..n {
                for o in path.tick_outputs() {
                    for v in [o.buffer, o.saw, o.triangle, o.pulse] {
                        h.add(v);
                    }
                }
                for i in path.currents() {
                    h.add(i);
                }
            }
        }
        path.release();
        for _ in 0..n {
            for o in path.tick_outputs() {
                h.add(o.saw);
                h.add(o.pulse);
            }
        }
        println!("{name}: {:016x}", h.0);
        all.add(f64::from_bits(h.0));
    }
    let mut h = Hash(0xcbf2_9ce4_8422_2325);
    let mut trigger = Trigger::new(&home, &cal, RATE, 1e6)?;
    for k in 0..(0.06 * RATE) as usize {
        h.add(trigger.tick((480..1440).contains(&k) || k >= 1920));
    }
    for position in [0.0, 0.3, 1.0] {
        let p = Panel {
            portamento: position,
            ..home
        };
        h.add(portamento_tau(&p, &cal)?);
    }
    let (cv, i1, i2) = keyboard::steady(&home, &cal, 12, 0.0)?;
    for v in [cv, i1, i2] {
        h.add(v);
    }
    for (section, boundary) in [
        (Section::Vco1, Boundary::Core),
        (Section::Vco2, Boundary::Loaded),
    ] {
        let map = CoreMap::shared_at(section, &cal, boundary)?;
        for i in CoreMap::currents() {
            h.add(map.period(i * 1.37));
        }
    }
    println!("trigger, portamento, keyboard, maps: {:016x}", h.0);
    all.add(f64::from_bits(h.0));
    println!("all: {:016x}", all.0);
    Ok(())
}
