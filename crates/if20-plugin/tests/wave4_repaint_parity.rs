//! Wave 4 incremental repaint against a full repaint: 7 themes x 6 animated
//! frames, each compared pixel for pixel. The wave4 example test also covers
//! every frame of both new cabinets at both output widths during live patching.

use if20_plugin::{
    lfo::{LfoReading, LfoRouting, LFOS},
    output_panel::{ActiveDrawer, OutputUiState},
    panel::{wave4::THEMES, DrawerRenderInput, LedLevels, PanelRenderer},
    params::Ms20Params,
};
use std::f32::consts::TAU;

const CHECKPOINTS: [usize; 6] = [10, 40, 61, 70, 90, 115];

fn wave(t: f32) -> f32 {
    0.5 - 0.5 * (TAU * t).cos()
}

fn patch(p: &mut PanelRenderer, from: &str, to: &str) {
    let jack = |p: &PanelRenderer, name: &str| {
        p.manifest
            .jacks
            .iter()
            .position(|j| j.id == name)
            .expect("jack id")
    };
    let (a, b) = (jack(p, from), jack(p, to));
    p.pending_jack = None;
    assert!(p.toggle_or_connect_jack(a, b));
}

#[test]
fn incremental_repaint_matches_full_repaint_for_every_wave4_theme() {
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
    p.active_drawer = ActiveDrawer::Output;
    let mut checked = 0;
    for theme in THEMES {
        p.set_theme(theme.id);
        p.accent = Some(theme.accent);
        let fh = p.active_h();
        let w = 1920;
        let h = (w * fh + 1920) / 3840;
        let mut screen = vec![0u32; (w * h) as usize];
        p.cables.clear();
        p.next_color_idx = 0;
        p.pending_jack = None;
        p.motion = Default::default();
        p.motion.interval = Some(1. / 60.);
        p.invalidate_all();
        patch(&mut p, "mg_tri", "hp_cv");
        patch(&mut p, "eg2_out", "lp_cv");
        let count = 120;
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
            assert!(!damage.is_empty(), "{} frame {i}: no damage", theme.id);
            if !CHECKPOINTS.contains(&i) {
                continue;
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
            checked += 1;
            p.motion.interval = Some(1. / 60.);
        }
    }
    assert_eq!(checked, THEMES.len() * CHECKPOINTS.len());
    assert_eq!(checked, 42);
}
