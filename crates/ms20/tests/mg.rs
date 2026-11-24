//! The MG's HI model (`hi::mg`) against ngspice: the lab's MG bench (`ms20_lab::eg1_mg_hi`,
//! `reltol=1e-6`, the deck's own start) at FREQUENCY marks 0, 5 and 10 by WAVEFORM marks 0, 5
//! and 10 on both calibrations (grid points), and between grid points on 2026-11-23. The last
//! whole period of each: its period and each half period within 0.1 %, and the triangle, the
//! square and the pulse within 1 mV, each half period aligned at its own edge (one sample
//! either side of each edge left out). Also: no allocation, refused controls.

use ms20::calibration::Calibration;
use ms20::hi::mg::Mg;
use ms20_circuit::Panel;
use std::path::PathBuf;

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

const RATE: f64 = 48_000.0;

/// `v` is finite and within `bound` (NaN fails).
fn within(v: f64, bound: f64) -> bool {
    v.is_finite() && v.abs() <= bound
}
const NEW: Calibration = Calibration::REFERENCE_2026_11_23;
const OLD: Calibration = Calibration::REFERENCE_2026_11_06;

/// The electrical panel of FREQUENCY and WAVEFORM marks on `cal`.
fn panel(cal: Calibration, freq: f64, wave: f64) -> Panel {
    let mut m = Panel::default();
    (m.mg_rate, m.mg_shape) = (freq, wave);
    cal.panel(&m).expect("marks")
}

#[test]
fn controls_outside_the_dial_are_refused() {
    let mut m = Mg::new(&panel(NEW, 5.0, 5.0), &NEW, RATE).expect("MG");
    for v in [f64::NAN, -0.01, 1.01] {
        let mut p = panel(NEW, 5.0, 5.0);
        p.mg_rate = v;
        assert!(m.set_panel(&p).is_err());
        assert!(Mg::new(&p, &NEW, RATE).is_err());
        let mut p = panel(NEW, 5.0, 5.0);
        p.mg_shape = v;
        assert!(m.set_panel(&p).is_err());
    }
    assert!(Mg::new(&panel(NEW, 5.0, 5.0), &NEW, 10.0).is_err());
}

/// Steps and panel changes across the dial allocate nothing; outputs stay finite and in the
/// circuit's range.
#[test]
fn steps_and_panel_changes_allocate_nothing() {
    let mut m = Mg::new(&panel(NEW, 10.0, 0.0), &NEW, RATE).expect("MG");
    let panels: Vec<Panel> = [
        (10.0, 0.0),
        (10.0, 10.0),
        (0.0, 5.0),
        (7.3, 2.2),
        (10.0, 5.0),
    ]
    .iter()
    .map(|&(f, w)| panel(NEW, f, w))
    .collect();
    let before = audit::count();
    for k in 0..96_000 {
        let y = m.step();
        assert!(
            y.triangle.is_finite() && (-3.5..3.5).contains(&y.triangle),
            "{y:?}"
        );
        assert!(y.square.is_finite() && y.square.abs() < 15.0);
        assert!(y.pulse.is_finite() && (-0.1..5.5).contains(&y.pulse));
        if k % 4000 == 3999 {
            m.set_panel(&panels[(k / 4000) % panels.len()])
                .expect("panel");
        }
    }
    assert_eq!(audit::count() - before, 0);
    assert_eq!(m.counters.capped, 0);
    assert!(m.counters.events > 50);
}

fn work(cal: Calibration, name: &str) -> PathBuf {
    let dir = if cal == NEW { "ref23" } else { "ref06" };
    std::env::var_os("MS20_MG_WORK")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join(format!("mg-hi-{}", std::process::id())))
        .join(format!("{dir}-{name}"))
}

/// One case's figures: the period's and the worse half period's shares, and the aligned
/// largest differences (triangle, square, pulse).
fn check(
    ng: &plugin_kit_spice::Ngspice,
    cal: Calibration,
    freq: f64,
    wave: f64,
) -> ms20_lab::eg1_mg_hi::MgComparison {
    let p = panel(cal, freq, wave);
    let mut m = Mg::new(&p, &cal, RATE).expect("MG");
    // The period from the model's own first cycles.
    let mut probe = m.clone();
    probe.record_events();
    for _ in 0..(RATE * 40.0) as usize {
        probe.step();
        if probe.events.as_ref().is_some_and(|e| e.len() >= 3) {
            break;
        }
    }
    let ev = probe.events.expect("events");
    assert!(ev.len() >= 3, "no oscillation");
    let period = ev[2].0 - ev[0].0;
    let stop = 1e-3 + 3.0 * period;
    let n = (stop * RATE) as usize;
    let (mut times, mut cols) = (Vec::with_capacity(n + 1), [vec![], vec![], vec![]]);
    for k in 0..=n {
        let y = if k == 0 { m.output() } else { m.step() };
        times.push(k as f64 / RATE);
        cols[0].push(y.triangle);
        cols[1].push(y.square);
        cols[2].push(y.pulse);
    }
    assert_eq!(m.counters.capped, 0);
    let name = format!("f{freq}-w{wave}");
    let plot = ms20_lab::eg1_mg_hi::run_mg(
        ng,
        cal.build,
        &cal.trims,
        &p,
        stop + period,
        // A ten-thousandth of the period (2 to 100 us): at a two-thousandth ngspice put FREQ 5
        // WAVE 5's period 0.08 % long; at 10 us it agrees with finer runs.
        (period / 10_000.0).clamp(2e-6, 1e-4),
        "reltol=1e-6",
        &work(cal, &name),
    )
    .unwrap_or_else(|e| panic!("{name}: ngspice: {e}"));
    ms20_lab::eg1_mg_hi::compare_mg(&plot, &times, &cols, 1.0 / RATE)
        .unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The cases (FREQUENCY mark, WAVEFORM mark, the aligned ceiling: 1 mV or a recorded
/// shortfall's).
fn matrix(cal: Calibration, cases: &[(f64, f64, f64)]) {
    let Some(ng) = plugin_kit_spice::for_test("MG HI against ngspice") else {
        return;
    };
    let mut failed = Vec::new();
    for &(freq, wave, ceiling) in cases {
        let c = check(&ng, cal, freq, wave);
        let period = c.period[0] / c.period[1] - 1.0;
        eprintln!(
            "{} FREQ {freq} WAVE {wave}: period {:+.5} %, halves {:+.5} {:+.5} %, aligned mV {:.4} {:.4} {:.4} at {:?}, top {:+.3} bottom {:+.3} mV, {} points",
            if cal == NEW {
                "2026-11-23"
            } else {
                "2026-11-06"
            },
            100.0 * period,
            100.0 * c.halves[0],
            100.0 * c.halves[1],
            1e3 * c.aligned[0],
            1e3 * c.aligned[1],
            1e3 * c.aligned[2],
            c.aligned_at,
            1e3 * (c.top[0] - c.top[1]),
            1e3 * (c.bottom[0] - c.bottom[1]),
            c.points
        );
        if !within(period, 1e-3)
            || c.halves.iter().any(|h| !within(*h, 1e-3))
            || c.aligned.iter().any(|a| !within(*a, ceiling))
            || c.points < 100
        {
            failed.push((freq, wave));
        }
    }
    assert!(failed.is_empty(), "outside the figures: {failed:?}");
}

const MARKS: [(f64, f64, f64); 9] = [
    (0.0, 0.0, 1e-3),
    (0.0, 5.0, 1e-3),
    (0.0, 10.0, 1e-3),
    (5.0, 0.0, 1e-3),
    (5.0, 5.0, 1e-3),
    (5.0, 10.0, 1e-3),
    (10.0, 0.0, 1e-3),
    (10.0, 5.0, 1e-3),
    (10.0, 10.0, 1e-3),
];

#[test]
fn ref23_marks_against_ngspice() {
    matrix(NEW, &MARKS);
}

#[test]
fn ref06_marks_against_ngspice() {
    matrix(OLD, &MARKS);
}

/// Between grid points (bilinear): FREQUENCY marks 2.5 and 7.5 by WAVEFORM marks 2.5, 7.5,
/// 0.25 and 9.75.
#[test]
fn ref23_between_grid_points_against_ngspice() {
    matrix(
        NEW,
        &[
            (2.5, 2.5, 1e-3),
            (7.5, 7.5, 1e-3),
            (7.5, 0.25, 1e-3),
            (2.5, 9.75, 1e-3),
        ],
    );
}
