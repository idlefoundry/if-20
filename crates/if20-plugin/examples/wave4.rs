//! Run in release mode with "bench", "verify DIR" or "video". Video writes
//! 1920x1360 BGRA at 60 fps on stdout. Input is deterministic, including meters.
use if20_plugin::{
    lfo::{LfoReading, LfoRouting, LFOS},
    output_panel::{ActiveDrawer, OutputUiState},
    panel::{wave4::THEMES, DrawerRenderInput, HitTarget, LedLevels, PanelRenderer},
    params::Ms20Params,
};
use std::{
    f32::consts::TAU,
    io::{self, Write},
    path::Path,
    time::Instant,
};

fn wave(t: f32) -> f32 {
    0.5 - 0.5 * (TAU * t).cos()
}

fn endpoints(p: &PanelRenderer, from: &str, to: &str) -> (usize, usize) {
    let jack = |name| {
        p.manifest
            .jacks
            .iter()
            .position(|j| j.id == name)
            .expect("jack id")
    };
    (jack(from), jack(to))
}
fn patch(p: &mut PanelRenderer, from: &str, to: &str) {
    let (a, b) = endpoints(p, from, to);
    p.pending_jack = None;
    assert!(p.toggle_or_connect_jack(a, b));
}
fn check_positions(p: &PanelRenderer) {
    let m = &p.manifest;
    assert_eq!(m.jacks.len(), 37);
    for (i, j) in m.jacks.iter().enumerate() {
        assert_eq!(
            p.hit_test(j.pos[0], j.pos[1]),
            Some(HitTarget::Jack(i)),
            "{}",
            j.id
        );
    }
    for (i, k) in m.knobs.iter().enumerate() {
        assert_eq!(
            p.hit_test(k.pos[0], k.pos[1]),
            Some(HitTarget::Knob(i)),
            "{}",
            k.id
        );
    }
    for (i, k) in m.switches.iter().enumerate() {
        assert_eq!(
            p.hit_test(k.pos[0], k.pos[1]),
            Some(HitTarget::Switch(i)),
            "{}",
            k.id
        );
    }
    for (i, b) in p.output.manifest.buttons.iter().enumerate() {
        assert_eq!(
            p.hit_test(b.pos[0], b.pos[1]),
            Some(HitTarget::OutputButton(i)),
            "{}",
            b.id
        );
    }
    let [x, y] = m.trig_sw.pos;
    assert_eq!(p.hit_test(x, y), Some(HitTarget::Trig));
}
fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().collect();
    let mode = args.get(1).map_or("bench", String::as_str);
    assert!(matches!(mode, "bench" | "verify" | "video"));
    let mut stdout = io::stdout().lock();
    let params = Ms20Params::default();
    let settings = params.lfo_settings();
    let readings = [LfoReading::default(); LFOS];
    let routing = LfoRouting::default();
    let arp = params.arp_values();
    let records = arp_contour::Records::default();
    let din = DrawerRenderInput {
        output: OutputUiState::default(),
        lfo_settings: &settings,
        lfo_readings: &readings,
        lfo_routing: &routing,
        lfo_patch_gen: 1,
        arp_params: &arp,
        arp_records: &records,
        arp_records_gen: 1,
        arp_sequence: arp_contour::Sequence::default(),
    };
    let mut p = PanelRenderer::new();
    p.warm_themes();
    p.active_drawer = ActiveDrawer::Output;
    for theme in THEMES {
        p.set_theme(theme.id);
        p.accent = Some(theme.accent);
        check_positions(&p);
        let fh = p.active_h();
        for width in if mode == "bench" {
            &[3840, 1920][..]
        } else {
            &[1920][..]
        } {
            let w = if mode == "video" {
                1920.min(1360 * 3840 / fh)
            } else {
                *width
            };
            let h = (w * fh + 1920) / 3840;
            let mut screen = vec![0u32; (w * h) as usize];
            let mut video = vec![0u8; 1920 * 1360 * 4];
            let mut times = Vec::new();
            p.cables.clear();
            p.next_color_idx = 0;
            p.pending_jack = None;
            p.motion = Default::default();
            p.motion.interval = Some(1. / 60.);
            p.invalidate_all();
            patch(&mut p, "mg_tri", "hp_cv");
            patch(&mut p, "eg2_out", "lp_cv");
            let count = if mode == "video" { 300 } else { 120 };
            for i in 0..=count {
                let t = i as f32 / count as f32;
                let phase = (t * 4.).fract();
                let gate = phase < 0.68;
                let env = (phase * 9.).min(1.)
                    * (1. - 0.42 * ((phase - 0.11) * 6.).clamp(0., 1.))
                    * (1. - (phase - 0.68).max(0.) / 0.32);
                let leds = LedLevels {
                    on: 0.8,
                    mg: wave(t * 5.),
                    eg: env,
                    peak: env * (0.4 + 0.6 * wave(t * 8.)),
                    esptrig: if gate { 0.9 } else { 0. },
                };
                let get = |id: &str| match id {
                    "hp_cut" => wave(t),
                    "lp_cut" => wave(t + 0.33),
                    "hp_peak" => wave(t * 2. + 0.1),
                    "lp_peak" => wave(t * 2. + 0.45),
                    "mg_freq" => wave(t + 0.17),
                    "sync" => f32::from(u8::from(t > 0.5)),
                    _ => params.normalized_by_id(id),
                };
                let samples: [f32; 256] = std::array::from_fn(|k| {
                    let q = k as f32 * TAU / 256.;
                    env * (0.42 * (q * (1. + wave(t) * 20.)).sin()
                        + 0.22 * (q * (2. + wave(t + 0.22) * 62.)).sin())
                });
                let start = Instant::now();
                if mode == "video" {
                    for (end, from, to) in [(100, "white", "sh_in"), (150, "sh_out", "freq")] {
                        if (end - 42..end).contains(&i) {
                            let (a, b) = endpoints(&p, from, to);
                            let u = wave((i - end + 42) as f32 / 84.);
                            let [x, y] = p.manifest.jacks[a].pos;
                            let [r, d] = p.manifest.jacks[b].pos;
                            p.pending_jack =
                                Some((a, [x + (r - x) * u, y + (d - y) * u - 400. * u * (1. - u)]));
                        }
                    }
                }
                if i == count / 3 {
                    patch(&mut p, "white", "sh_in");
                }
                if i == count / 2 {
                    patch(&mut p, "sh_out", "freq");
                }
                if i == count * 3 / 4 {
                    let jack = p.cables[0].a;
                    assert!(p.unplug_jack(jack));
                }
                p.motion.gate = gate;
                p.motion.eg1 = env.sqrt();
                if theme.id == "if20-deep-space-freighter" {
                    p.motion.spectrum(&samples);
                }
                let dirty = p.render_dirty(get, false, leds, &din);
                let damage = p.blit_dirty_to_u32(&dirty, &mut screen, w, h);
                let ms = start.elapsed().as_secs_f64() * 1000.;
                assert!(!damage.is_empty());
                std::hint::black_box(&screen);
                if i == 0 {
                    continue;
                }
                times.push(ms);
                if mode == "video" {
                    for (y, line) in screen.chunks_exact(w as usize).enumerate() {
                        let offset =
                            ((y + (1360 - h as usize) / 2) * 1920 + (1920 - w as usize) / 2) * 4;
                        for (pixel, v) in video[offset..].chunks_exact_mut(4).zip(line) {
                            pixel.copy_from_slice(&v.to_le_bytes());
                        }
                    }
                    stdout.write_all(&video)?;
                }
                if mode == "verify" && matches!(i, 10 | 40 | 61 | 70 | 90 | 115) {
                    if i == 70 {
                        let dir = Path::new(&args[2]);
                        std::fs::create_dir_all(dir)?;
                        p.frame
                            .save_png(dir.join(format!("{}.png", theme.id)))
                            .expect("4K keyframe");
                    }
                    let incremental = p.frame.clone();
                    p.invalidate_all();
                    p.motion.interval = Some(0.);
                    p.render_dirty(get, false, leds, &din);
                    let different = p
                        .frame
                        .data()
                        .chunks_exact(4)
                        .zip(incremental.data().chunks_exact(4))
                        .position(|(a, b)| a != b);
                    if let Some(n) = different {
                        panic!(
                            "{} frame {i}: repaint mismatch at ({}, {})",
                            theme.id,
                            n % 3840,
                            n / 3840
                        );
                    }
                    eprintln!("{} frame {i}: identical to full repaint", theme.id);
                    p.motion.interval = Some(1. / 60.);
                }
            }
            if mode == "bench" {
                times.sort_by(f64::total_cmp);
                assert_eq!(times.len(), 120);
                eprintln!(
                    "{} {w}x{h} n=120 p50={:.3} p95={:.3} p99={:.3} ms",
                    theme.id, times[59], times[113], times[118]
                );
            }
        }
    }
    Ok(())
}
