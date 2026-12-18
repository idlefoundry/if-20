//! The ARP drawer in every animated cabinet, beside the same cabinet's KEYS drawer, with
//! a drawn pitch contour, a velocity contour, rests, ties and the playhead on a step.
//! Run in release mode with "gallery DIR" to write PNGs, or "bench" to time frames.
use arp_contour::{Point, StepKind};
use if20_plugin::{
    arp::default_arp_records,
    lfo::{LfoReading, LfoRouting, LFOS},
    output_panel::{ActiveDrawer as D, OutputUiState},
    panel::{wave4::THEMES, DrawerRenderInput, LedLevels, PanelRenderer},
    params::Ms20Params,
};
use std::time::Instant;

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = match args.next().as_deref() {
        Some("gallery") => Some(std::path::PathBuf::from(
            args.next().expect("output directory"),
        )),
        Some("bench") => None,
        _ => panic!("use bench or gallery DIR"),
    };
    if let Some(dir) = &dir {
        std::fs::create_dir_all(dir).expect("gallery");
    }
    let params = Ms20Params::default();
    let mut records = default_arp_records();
    records.set_pitch_preset("arch").expect("preset");
    records.velocity_points = vec![
        Point {
            id: 1,
            x: 0.0,
            y: 1.0,
        },
        Point {
            id: 2,
            x: 0.45,
            y: 0.38,
        },
        Point {
            id: 3,
            x: 1.0,
            y: 0.82,
        },
    ];
    records.step_states[3] = StepKind::Rest;
    records.step_states[6] = StepKind::Tie;
    records.step_states[11] = StepKind::Rest;
    records.step_states[13] = StepKind::Tie;
    let mut arp = params.arp_values();
    arp.on = true;
    arp.shape = 7;
    arp.auto_steps = false;
    arp.steps = 16;
    arp.octaves = 2;
    arp.gate = 72.0;
    arp.swing = 18.0;
    let settings = params.lfo_settings();
    let routing = LfoRouting::default();
    let readings = [LfoReading {
        phase: 0.3,
        value: 0.5,
        active: true,
        fade: 1.,
    }; LFOS];
    let mut keys = arp_contour::KeySet::default();
    for n in [48u8, 55, 60, 63, 67] {
        keys.0[usize::from(n / 64)] |= 1 << (n % 64);
    }
    let mut p = PanelRenderer::new();
    let filter = std::env::var("IF20_THEME").ok();
    for theme in THEMES {
        if filter.as_deref().is_some_and(|t| t != theme.id) {
            continue;
        }
        p.set_theme(theme.id);
        p.accent = Some(theme.accent);
        for (tag, drawer) in [("keys", D::Keys), ("arp", D::Arp)] {
            p.active_drawer = drawer;
            p.invalidate_all();
            p.motion = Default::default();
            p.motion.interval = Some(1. / 60.);
            let frames = if dir.is_some() { 1 } else { 121 };
            let mut times = Vec::new();
            let width = 1920;
            let h = (p.active_h() * width + 1920) / 3840;
            let mut display = vec![0; (width * h) as usize];
            let (mut dirty, mut damage) = (Vec::new(), Vec::new());
            for tick in 0..frames {
                let mut input = DrawerRenderInput {
                    output: OutputUiState::default(),
                    lfo_settings: &settings,
                    lfo_readings: &readings,
                    lfo_routing: &routing,
                    lfo_patch_gen: 1,
                    arp_params: &arp,
                    arp_records: &records,
                    arp_records_gen: 1,
                    arp_sequence: Default::default(),
                };
                input.arp_sequence.keys = keys;
                input.arp_sequence.down = keys;
                input.arp_sequence.total = 16;
                input.arp_sequence.step = Some(if dir.is_some() { 9 } else { tick % 16 });
                input.arp_sequence.running = true;
                let get = |key: &str| params.normalized_by_id(key);
                let start = Instant::now();
                p.render_dirty_into(get, false, LedLevels::default(), &input, &mut dirty);
                p.blit_dirty_into(&dirty, &mut display, width, h, &mut damage);
                if tick > 0 {
                    times.push(start.elapsed().as_secs_f64() * 1000.);
                }
                std::hint::black_box(&display);
            }
            match &dir {
                Some(dir) => p
                    .frame
                    .clone_rect(
                        tiny_skia::IntRect::from_xywh(0, 0, 3840, p.active_h()).expect("frame"),
                    )
                    .expect("crop")
                    .save_png(dir.join(format!(
                        "{}-{tag}.png",
                        theme.id.trim_start_matches("if20-")
                    )))
                    .expect("png"),
                None => {
                    times.sort_by(f64::total_cmp);
                    println!(
                        "{} {tag} {width}px n={} p50={:.3} ms p95={:.3} ms max={:.3} ms",
                        theme.id,
                        times.len(),
                        times[times.len() / 2],
                        times[times.len() * 95 / 100],
                        times[times.len() - 1]
                    );
                }
            }
        }
    }
}
