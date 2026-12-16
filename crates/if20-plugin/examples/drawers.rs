//! Run with "bench" or "gallery DIR" in release mode. Motion, readings and
//! note events come from a fixed clock. Timings include display conversion.
use if20_plugin::{
    arp::default_arp_records,
    lfo::{LfoAssign, LfoModTarget, LfoReading, LfoRouting, LFOS},
    midi_learn::learnable_index,
    output_panel::{ActiveDrawer as D, OutputUiState},
    panel::{wave4::THEMES, DrawerRenderInput, LedLevels, PanelRenderer},
    params::Ms20Params,
    settings_card::{Page, SettingsCard},
};
use std::{path::Path, time::Instant};
use tiny_skia::IntRect;

fn snapshot(dir: &Path, id: &str, p: &PanelRenderer, tag: &str) {
    let save = |label: &str, x, y, w, h| {
        let rect = IntRect::from_xywh(x, y, w, h).expect("region");
        p.frame
            .clone_rect(rect)
            .expect("crop")
            .save_png(dir.join(format!("{id}-{label}.png")))
            .expect("image");
    };
    save(tag, 0, 0, 3840, p.active_h());
    let oy = p.output_y as i32;
    match tag {
        "idle" | "held" => {
            save(&format!("chord-{tag}"), 1910, oy + 75, 1190, 722);
            save(&format!("wheels-{tag}"), 72, oy + 107, 399, 677);
        }
        "lfo" => {
            let [x, y] = p.lfo.manifest.lfos[0].jack.pos;
            save("socket", x as i32 - 640, y as i32 - 310, 764, 400);
        }
        "output" | "learn" | "assigned" => {
            let [x, y] = p
                .manifest
                .knobs
                .iter()
                .find(|k| k.id == "lp_cut")
                .expect("filter")
                .pos;
            save(
                &format!("filter-{tag}"),
                x as i32 - 166,
                y as i32 - 144,
                332,
                314,
            );
            save(&format!("rail-{tag}"), 0, p.bar_y as i32, 3840, p.bar_h);
            let sw = p
                .manifest
                .switches
                .iter()
                .find(|s| s.id == "sync")
                .expect("switch");
            save(
                &format!("switch-{tag}"),
                sw.pos[0] as i32 - 144,
                sw.pos[1] as i32 - 131,
                288,
                262,
            );
        }
        "arp" => save("caps", 140, oy + 15, 1220, 286),
        "drawn" => save("caps-drawn", 140, oy + 15, 1220, 286),
        "patched" => {
            let [x, y] = p
                .manifest
                .jacks
                .iter()
                .find(|j| j.id == "lp_cv")
                .expect("input")
                .pos;
            save(
                "patch",
                (x as i32 - 340).clamp(0, 3160),
                (y as i32 - 245).max(0),
                680,
                490,
            );
        }
        _ => {}
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let gallery = match args.next().as_deref() {
        Some("gallery") => Some(std::path::PathBuf::from(
            args.next().expect("output directory"),
        )),
        Some("bench") => None,
        _ => panic!("use bench or gallery DIR"),
    };
    if let Some(dir) = &gallery {
        std::fs::create_dir_all(dir).expect("gallery");
    }
    let params = Ms20Params::default();
    let mut p = PanelRenderer::new();
    let records = default_arp_records();
    let learn = learnable_index("lp_cut").expect("learnable filter");
    let tmp = tempfile::tempdir().expect("temporary settings");
    let mut card = SettingsCard::load_from(&tmp.path().join("settings.toml"), tmp.path()).0;
    let filter = std::env::var("IF20_THEME").ok();
    for (id, accent) in
        std::iter::once(("default", None)).chain(THEMES.iter().map(|t| (t.id, Some(t.accent))))
    {
        if filter.as_deref().is_some_and(|selected| selected != id) {
            continue;
        }
        p.set_theme(id);
        p.accent = accent;
        card.skin = card.discovery.resolve(id).0;
        for (tag, drawer) in [
            ("output", D::Output),
            ("lfo", D::Lfo),
            ("arp", D::Arp),
            ("held", D::Keys),
            ("idle", D::Keys),
            ("panel", D::Panel),
            ("learn", D::Output),
            ("assigned", D::Output),
            ("browser", D::Output),
            ("settings", D::Output),
            ("expression", D::Output),
            ("macros", D::Output),
            ("patched", D::Output),
            ("drawn", D::Arp),
        ] {
            if (id == "default" && (drawer == D::Keys || tag == "expression"))
                || (gallery.is_none() && !matches!(tag, "output" | "lfo" | "arp" | "held"))
            {
                continue;
            }
            p.active_drawer = drawer;
            p.midi_armed = (tag == "learn").then_some(learn);
            p.midi_cc[learn] =
                (tag == "assigned").then_some(plugin_kit_learn::Cc { channel: 0, cc: 74 });
            p.settings_open = matches!(tag, "settings" | "macros" | "expression");
            p.preset_menu_open = tag == "browser" || p.settings_open;
            card.page = match tag {
                "expression" => Page::Expression,
                "macros" => Page::Macros,
                _ => Page::Main,
            };
            card.macros.armed = Some(1);
            card.macros.values[0] = 0.64;
            card.macros.cc[0] = Some("CC 74 CH 1".into());
            card.macros.assigns[0] = vec![(LfoModTarget::LpCut, 0.75)];
            card.read_performance(&params);
            p.settings_rows = card.panel_rows();
            p.settings_title = card.page.title();
            p.cables.clear();
            p.next_color_idx = 0;
            if tag == "patched" {
                let jack = |id: &str| {
                    p.manifest
                        .jacks
                        .iter()
                        .position(|j| j.id == id)
                        .expect("jack")
                };
                assert!(p.toggle_or_connect_jack(jack("mg_tri"), jack("lp_cv")));
            }
            let mut settings = params.lfo_settings();
            settings[0].on = true;
            let mut arp = params.arp_values();
            arp.on = drawer == D::Arp;
            if tag == "drawn" {
                arp.shape = 7;
            }
            let mut routing = LfoRouting::default();
            if drawer == D::Lfo {
                routing.to[0][0] = Some(LfoAssign {
                    target: LfoModTarget::LpCut,
                    depth: 0.65,
                });
            }
            for width in [1920, 3840] {
                if gallery.is_some() && width == 1920 {
                    continue;
                }
                let h = (p.active_h() * width + 1920) / 3840;
                let mut display = vec![0; (width * h) as usize];
                let (mut dirty, mut damage) = (Vec::new(), Vec::new());
                p.invalidate_all();
                p.motion = Default::default();
                p.motion.interval = Some(1. / 60.);
                let mut times = Vec::new();
                for tick in 0..=if gallery.is_some() { 0 } else { 120 } {
                    let t = if gallery.is_some() {
                        0.68
                    } else {
                        tick as f32 / 120.
                    };
                    let level = (t * 16.).sin() * 0.4 + 0.57;
                    let leds = LedLevels {
                        on: 0.86,
                        mg: level,
                        eg: 1. - level,
                        peak: 0.55 * level,
                        esptrig: level,
                    };
                    let readings = [LfoReading {
                        phase: t,
                        value: level,
                        active: true,
                        fade: 1.,
                    }; LFOS];
                    let mut keys = arp_contour::KeySet::default();
                    if tag != "idle" {
                        let shift = (tick % 6) as u8;
                        for n in [60u8, 63, 67, 70].map(|v| v + shift) {
                            keys.0[(n / 64) as usize] |= 1 << (n % 64);
                        }
                    }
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
                    input.output.voice_dots =
                        std::array::from_fn(|i| ((t * 4. + i as f32).cos() * 0.88, level));
                    input.arp_sequence.keys = keys;
                    input.arp_sequence.down = keys;
                    input.arp_sequence.total = 8;
                    input.arp_sequence.step = Some(tick % 8);
                    input.arp_sequence.running = arp.on;
                    p.wheels = if tag == "idle" {
                        [0.; 2]
                    } else {
                        [2. * t - 1., t]
                    };
                    let get = |key: &str| match key {
                        "poly" | "quality_hi" => 1.,
                        "quality_ultra" | "sync" => f32::from(u8::from(tag == "assigned")),
                        "hp_cut" => 0.8 - 0.5 * t,
                        "lp_cut" => 0.2 + 0.7 * t,
                        _ => params.normalized_by_id(key),
                    };
                    let start = Instant::now();
                    p.motion.gate = true;
                    p.motion.eg1 = level;
                    p.motion.bands =
                        std::array::from_fn(|i| 0.54 + 0.36 * (t * 12. + i as f32).sin());
                    p.render_dirty_into(get, false, leds, &input, &mut dirty);
                    p.blit_dirty_into(&dirty, &mut display, width, h, &mut damage);
                    let ms = start.elapsed().as_secs_f64() * 1000.;
                    assert!(!damage.is_empty());
                    std::hint::black_box(&display);
                    if tick > 0 {
                        times.push(ms);
                    }
                }
                if let Some(dir) = &gallery {
                    snapshot(dir, id, &p, tag);
                } else {
                    times.sort_by(f64::total_cmp);
                    println!(
                        "{id} {drawer:?} {width} n={} p50={:.3} p95={:.3} max={:.3}",
                        times.len(),
                        times[59],
                        times[113],
                        times[119]
                    );
                }
            }
        }
    }
}
