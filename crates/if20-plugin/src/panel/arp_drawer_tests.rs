//! The ARP drawer in the seven animated cabinets: one drawer at a time, the same pixels
//! whichever state it was opened from, the cabinet's own live hardware, every control hit
//! where it is drawn, and a frame well inside 60 FPS.
use super::*;
use crate::arp::{ArpButton, ArpHit, ArpLayer, ArpWell};
use crate::params::Ms20Params;
use tests::DrawerFixture;

fn frozen(p: &mut PanelRenderer) {
    p.motion = Default::default();
    p.motion.interval = Some(0.);
}

#[test]
fn opening_arp_gives_the_same_bytes_from_every_drawer_and_overlay() {
    let params = Ms20Params::default();
    let fx = DrawerFixture::new(&params);
    let get = |id: &str| params.normalized_by_id(id);
    let mut p = PanelRenderer::new();
    type Setup = fn(&mut PanelRenderer);
    let starts: [(&str, Setup); 6] = [
        ("KEYS", |p| p.active_drawer = ActiveDrawer::Keys),
        ("compact", |p| p.active_drawer = ActiveDrawer::Panel),
        ("OUTPUT", |p| p.active_drawer = ActiveDrawer::Output),
        ("LFO with a popup", |p| {
            p.active_drawer = ActiveDrawer::Lfo;
            p.lfo_popup = Some(crate::lfo::LfoModTarget::LpCut);
        }),
        ("preset browser", |p| {
            p.active_drawer = ActiveDrawer::Keys;
            p.preset_menu_open = true;
        }),
        ("settings card", |p| {
            p.active_drawer = ActiveDrawer::Output;
            p.preset_menu_open = true;
            p.settings_open = true;
        }),
    ];
    for theme in wave4::THEMES {
        p.set_theme(theme.id);
        let mut reference: Option<Vec<u8>> = None;
        for (from, setup) in starts {
            frozen(&mut p);
            setup(&mut p);
            p.render(get, false, LedLevels::default(), &fx.input());
            p.open_drawer(ActiveDrawer::Arp);
            assert!(!p.preset_menu_open && !p.settings_open && p.lfo_popup.is_none());
            let _ = p.render_dirty(get, false, LedLevels::default(), &fx.input());
            let len = (p.frame.width() * p.active_h() * 4) as usize;
            let frame = p.frame.data()[..len].to_vec();
            match &reference {
                None => reference = Some(frame),
                Some(r) => {
                    let differing = r.iter().zip(&frame).filter(|(a, b)| a != b).count();
                    assert_eq!(differing, 0, "{}: ARP opened from {from}", theme.id);
                }
            }
        }
        // Nothing of the keybed is left under the ARP drawer, and its tab alone is lit.
        let arp = reference.expect("frame");
        frozen(&mut p);
        p.open_drawer(ActiveDrawer::Keys);
        p.render(get, false, LedLevels::default(), &fx.input());
        let keys = p.frame.data().to_vec();
        let row = (p.frame.width() * 4) as usize;
        let drawer = row * p.output_y as usize..row * (p.output_y as usize + 900);
        let same = arp[drawer.clone()]
            .chunks_exact(4)
            .zip(keys[drawer].chunks_exact(4))
            .filter(|(a, b)| a == b)
            .count();
        assert!(
            same < 3840 * 900 / 3,
            "{}: {same} drawer pixels shared with KEYS",
            theme.id
        );
        let bar = &p.output.manifest.bar;
        let rail = row * bar.tab_panel[1] as usize..row * bar.tab_panel[3] as usize;
        assert!(
            arp[rail.clone()] != keys[rail],
            "{}: rail unchanged",
            theme.id
        );
    }
}

#[test]
fn a_hover_left_for_keys_is_not_lit_when_arp_opens_again() {
    let params = Ms20Params::default();
    let fx = DrawerFixture::new(&params);
    let get = |id: &str| params.normalized_by_id(id);
    let mut p = PanelRenderer::new();
    // ARP opened from KEYS, the pointer last on the rail: the frame every reopening matches.
    let open_arp_from_keys = |p: &mut PanelRenderer| {
        frozen(p);
        p.open_drawer(ActiveDrawer::Keys);
        p.render(get, false, LedLevels::default(), &fx.input());
        p.open_drawer(ActiveDrawer::Arp);
        let _ = p.render_dirty(get, false, LedLevels::default(), &fx.input());
        let len = (p.frame.width() * p.active_h() * 4) as usize;
        p.frame.data()[..len].to_vec()
    };
    for theme in wave4::THEMES {
        p.set_theme(theme.id);
        let clean = open_arp_from_keys(&mut p);
        let oy = p.output_y as f32;
        let m = &p.arp.manifest;
        let rate = p
            .arp
            .wells
            .iter()
            .find(|(w, _)| *w == ArpWell::Rate)
            .map(|(_, i)| m.wells[*i].rect)
            .expect("RATE");
        let step = [
            m.plot[0] + (m.plot[2] - m.plot[0]) * 0.6,
            (m.steps[1] + m.steps[3]) * 0.5,
        ];
        let spots = [
            (
                "RATE",
                [(rate[0] + rate[2]) * 0.5, (rate[1] + rate[3]) * 0.5],
            ),
            ("a step", step),
        ];
        for (what, [x, y]) in spots {
            let input = fx.input();
            let model = ArpModel {
                params: input.arp_params,
                records: input.arp_records,
                sequence: input.arp_sequence,
            };
            let moved = crate::arp::on_arp_pointer_move(
                &mut p.arp_ui,
                &p.arp,
                &model,
                x,
                y + oy,
                Default::default(),
            );
            assert!(moved.is_some(), "{} {what}: no hover", theme.id);
            assert!(
                p.arp_ui.visual_hover().is_some() || p.arp_ui.hovered_step.is_some(),
                "{} {what}: nothing lit",
                theme.id
            );
            p.invalidate_all();
            p.render(get, false, LedLevels::default(), &fx.input());
            let len = clean.len();
            assert!(
                p.frame.data()[..len] != clean[..],
                "{} {what}: the hover is not drawn",
                theme.id
            );
            let reopened = open_arp_from_keys(&mut p);
            assert!(p.arp_ui.hover.is_none() && p.arp_ui.hovered_step.is_none());
            let differing = clean.iter().zip(&reopened).filter(|(a, b)| a != b).count();
            assert_eq!(
                differing, 0,
                "{} {what}: hover, KEYS, ARP left a highlight",
                theme.id
            );
        }
    }
}

#[test]
fn every_cabinet_control_hits_where_it_is_drawn_and_none_overlap() {
    let params = Ms20Params::default();
    let fx = DrawerFixture::new(&params);
    let mut p = PanelRenderer::new();
    for theme in wave4::THEMES {
        p.set_theme(theme.id);
        p.open_drawer(ActiveDrawer::Arp);
        assert!(p.arp.cabinet(), "{}", theme.id);
        let input = fx.input();
        let model = ArpModel {
            params: input.arp_params,
            records: input.arp_records,
            sequence: input.arp_sequence,
        };
        let m = &p.arp.manifest;
        let oy = p.output_y as f32;
        let mut rects: Vec<(String, [f32; 4])> = Vec::new();
        for (b, i) in &p.arp.buttons {
            let s = &m.buttons[*i];
            let (x, y) = (s.pos[0], s.pos[1] + oy);
            assert_eq!(
                crate::arp::hit_test_arp(&p.arp_ui, &p.arp, &model, x, y),
                Some(ArpHit::Button(*b)),
                "{} {}",
                theme.id,
                s.id
            );
            rects.push((
                s.id.clone(),
                [x - s.w * 0.5, y - s.h * 0.5, x + s.w * 0.5, y + s.h * 0.5],
            ));
        }
        for (w, i) in &p.arp.wells {
            let s = &m.wells[*i];
            let r = [s.rect[0], s.rect[1] + oy, s.rect[2], s.rect[3] + oy];
            if *w != ArpWell::Loop {
                let hit = crate::arp::hit_test_arp(
                    &p.arp_ui,
                    &p.arp,
                    &model,
                    (r[0] + r[2]) * 0.5 + 4.,
                    (r[1] + r[3]) * 0.5,
                );
                assert_eq!(
                    hit,
                    Some(ArpHit::Well {
                        well: *w,
                        right: true
                    }),
                    "{} {}",
                    theme.id,
                    s.id
                );
            }
            rects.push((s.id.clone(), r));
        }
        let d = m.display;
        rects.push(("display".into(), [d[0], d[1] + oy, d[2], d[3] + oy]));
        let s = m.steps;
        rects.push(("steps".into(), [s[0], s[1] + oy, s[2], s[3] + oy]));
        for (i, (a, ra)) in rects.iter().enumerate() {
            assert!(
                ra[0] >= 91. && ra[2] <= 3749. && ra[1] >= oy + 119. && ra[3] <= oy + 868.,
                "{} {a} leaves the drawer",
                theme.id
            );
            for (b, rb) in &rects[i + 1..] {
                let overlap = ra[0] < rb[2] && rb[0] < ra[2] && ra[1] < rb[3] && rb[1] < ra[3];
                assert!(!overlap, "{} {a} overlaps {b}", theme.id);
            }
        }
        // The lane under the plot takes the other layer up for editing.
        let lane = m.lane.expect("lane");
        let at = ((lane[0] + lane[2]) * 0.5, (lane[1] + lane[3]) * 0.5 + oy);
        assert_eq!(
            crate::arp::hit_test_arp(&p.arp_ui, &p.arp, &model, at.0, at.1),
            Some(ArpHit::Button(ArpButton::LayerVelocity))
        );
        p.arp_ui.layer = ArpLayer::Velocity;
        assert_eq!(
            crate::arp::hit_test_arp(&p.arp_ui, &p.arp, &model, at.0, at.1),
            Some(ArpHit::Button(ArpButton::LayerPitch))
        );
        p.arp_ui.layer = ArpLayer::Pitch;
    }
    // The stock face keeps its own layout.
    p.set_theme("default");
    assert!(!p.arp.cabinet());
    assert!(p.arp.button_spec(ArpButton::Retrigger).is_none());
}

#[test]
fn every_cabinet_knob_turns_and_lights_its_readout() {
    let params = Ms20Params::default();
    let fx = DrawerFixture::new(&params);
    let mut p = PanelRenderer::new();
    let get = |id: &str| params.normalized_by_id(id);
    for theme in wave4::THEMES {
        p.set_theme(theme.id);
        p.open_drawer(ActiveDrawer::Arp);
        frozen(&mut p);
        let mut arp = *fx.input().arp_params;
        let wells: Vec<_> = p
            .arp
            .wells
            .iter()
            .filter_map(|(w, i)| p.arp.manifest.wells[*i].knob.map(|k| (*w, k)))
            .collect();
        assert_eq!(wells.len(), 5, "{}", theme.id);
        for (well, k) in wells {
            let param = well.param().expect("knob parameter");
            let (lo, hi, _) = param.range();
            let mut frames = Vec::new();
            for v in [lo, hi] {
                arp.set(param, v);
                let mut input = fx.input();
                input.arp_params = &arp;
                p.invalidate_all();
                p.render(get, false, LedLevels::default(), &input);
                let oy = p.output_y as f32;
                let [x, y] = k.pos;
                let r = k.radius;
                let crop = |rect: [f32; 4]| {
                    p.frame
                        .clone_rect(
                            tiny_skia::IntRect::from_ltrb(
                                rect[0] as i32,
                                (rect[1] + oy) as i32,
                                rect[2] as i32,
                                (rect[3] + oy) as i32,
                            )
                            .expect("crop"),
                        )
                        .expect("inside")
                };
                frames.push((crop([x - r, y - r, x + r, y + r]), crop(k.readout)));
            }
            let differ = |a: &Pixmap, b: &Pixmap| {
                a.pixels()
                    .iter()
                    .zip(b.pixels())
                    .filter(|(x, y)| x != y)
                    .count()
            };
            assert!(
                differ(&frames[0].0, &frames[1].0) > 200,
                "{} {well:?} knob did not turn",
                theme.id
            );
            assert!(
                differ(&frames[0].1, &frames[1].1) > 40,
                "{} {well:?} readout did not change",
                theme.id
            );
            arp = *fx.input().arp_params;
        }
    }
}

#[test]
fn arp_tab_glows_behind_another_drawer_while_it_plays() {
    let params = Ms20Params::default();
    let fx = DrawerFixture::new(&params);
    let get = |id: &str| params.normalized_by_id(id);
    let mut p = PanelRenderer::new();
    let mut on = *fx.input().arp_params;
    on.on = true;
    for theme in wave4::THEMES {
        p.set_theme(theme.id);
        frozen(&mut p);
        p.open_drawer(ActiveDrawer::Keys);
        let [x, y, r, b] = p.output.manifest.bar.tab_arp;
        let tab =
            tiny_skia::IntRect::from_ltrb(x as i32, y as i32, r as i32, b as i32 + 4).expect("tab");
        p.render(get, false, LedLevels::default(), &fx.input());
        let idle = p.frame.clone_rect(tab).expect("tab");
        let mut input = fx.input();
        input.arp_params = &on;
        input.arp_sequence.running = true;
        input.arp_sequence.total = 8;
        input.arp_sequence.step = Some(2);
        let damage = p.render_dirty(get, false, LedLevels::default(), &input);
        assert!(!damage.is_empty(), "{}: no damage", theme.id);
        let glowing = p.frame.clone_rect(tab).expect("tab");
        assert!(idle.data() != glowing.data(), "{}: no glow", theme.id);
        // Open, the tab is lit as the drawer's own, not glowing.
        p.open_drawer(ActiveDrawer::Arp);
        p.render(get, false, LedLevels::default(), &input);
        let lit = p.frame.clone_rect(tab).expect("tab");
        assert!(lit.data() != glowing.data(), "{}", theme.id);
    }
}

/// The 1920 px editor's frame with the arpeggiator running: playhead, steps and readouts
/// redrawn every frame. Timed in optimised builds, where it must leave 60 FPS standing.
#[test]
fn a_running_arp_frame_at_1920_px_fits_in_a_60_fps_frame() {
    let params = Ms20Params::default();
    let fx = DrawerFixture::new(&params);
    let get = |id: &str| params.normalized_by_id(id);
    let mut p = PanelRenderer::new();
    let mut on = *fx.input().arp_params;
    on.on = true;
    let mut keys = arp_contour::KeySet::default();
    for n in [48u8, 55, 60, 63, 67] {
        keys.0[usize::from(n / 64)] |= 1 << (n % 64);
    }
    let mut worst = 0f64;
    for theme in wave4::THEMES {
        p.set_theme(theme.id);
        frozen(&mut p);
        p.open_drawer(ActiveDrawer::Arp);
        let width = 1920;
        let h = (p.active_h() * width + 1920) / 3840;
        let mut display = vec![0u32; (width * h) as usize];
        let (mut dirty, mut damage) = (Vec::new(), Vec::new());
        let mut times = Vec::new();
        for tick in 0..49u32 {
            let mut input = fx.input();
            input.arp_params = &on;
            input.arp_sequence.keys = keys;
            input.arp_sequence.down = keys;
            input.arp_sequence.running = true;
            input.arp_sequence.total = 8;
            input.arp_sequence.step = Some(tick % 8);
            let start = std::time::Instant::now();
            p.render_dirty_into(get, false, LedLevels::default(), &input, &mut dirty);
            p.blit_dirty_into(&dirty, &mut display, width, h, &mut damage);
            if tick > 0 {
                assert!(!damage.is_empty());
                times.push(start.elapsed().as_secs_f64() * 1000.);
            }
        }
        times.sort_by(f64::total_cmp);
        let p95 = times[times.len() * 95 / 100];
        eprintln!(
            "{} ARP 1920px p50 {:.2} ms p95 {p95:.2} ms",
            theme.id,
            times[times.len() / 2]
        );
        worst = worst.max(p95);
    }
    if !cfg!(debug_assertions) {
        assert!(worst < 1000. / 60., "p95 {worst:.2} ms");
    }
}

/// The cabinets keep the ARP drawer's still layer and repaint a running playhead around it.
/// The frames that gives are the whole frames, byte for byte, in every cabinet, and so are
/// the windows they are blitted to at several widths: through steps, a stop and a restart,
/// a new chord and a hovered step, each of which paints the drawer whole again.
#[test]
fn a_running_arp_frame_over_the_kept_still_layer_is_the_whole_frame_byte_for_byte() {
    let params = Ms20Params::default();
    let fx = DrawerFixture::new(&params);
    let get = |id: &str| params.normalized_by_id(id);
    let mut on = *fx.input().arp_params;
    on.on = true;
    let chord = |notes: &[u8]| {
        let mut keys = arp_contour::KeySet::default();
        for &n in notes {
            keys.0[usize::from(n / 64)] |= 1 << (n % 64);
        }
        keys
    };
    let chords = [chord(&[48, 55, 60, 63, 67]), chord(&[50, 57, 62])];
    for theme in wave4::THEMES {
        let mut kept = PanelRenderer::new();
        let mut whole = PanelRenderer::new();
        for p in [&mut kept, &mut whole] {
            p.set_theme(theme.id);
            frozen(p);
            p.open_drawer(ActiveDrawer::Arp);
        }
        let (fw, fh) = (kept.frame.width(), kept.active_h());
        let drawer = u64::from(fw) * u64::from(fh - kept.output_y);
        let mut windows: Vec<(u32, u32, Vec<u32>)> = [1920u32, 1280, 3840]
            .iter()
            .map(|&w| {
                let h = (fh * w + 1920) / 3840;
                (w, h, vec![0u32; (w * h) as usize])
            })
            .collect();
        let (mut dirty, mut damage) = (Vec::new(), Vec::new());
        let (mut differing, mut narrow) = (0usize, 0usize);
        for tick in 0..40u32 {
            let keys = chords[usize::from(tick >= 24)];
            let mut input = fx.input();
            input.arp_params = &on;
            input.arp_sequence.keys = keys;
            input.arp_sequence.down = keys;
            input.arp_sequence.running = !(10..12).contains(&tick);
            input.arp_sequence.total = 8;
            input.arp_sequence.step = Some(tick % 8);
            for p in [&mut kept, &mut whole] {
                p.arp_ui.hovered_step = (32..34).contains(&tick).then_some(5);
            }
            kept.render_dirty_into(get, false, LedLevels::default(), &input, &mut dirty);
            for (w, h, window) in &mut windows {
                kept.blit_dirty_into(&dirty, window, *w, *h, &mut damage);
            }
            let area: u64 = dirty
                .iter()
                .map(|r| u64::from(r[2] - r[0]) * u64::from(r[3] - r[1]))
                .sum();
            if tick > 0 && area * 4 < drawer {
                narrow += 1;
            }
            whole.render(get, false, LedLevels::default(), &input);
            let at = |p: &PanelRenderer| p.frame.data()[..(fw * fh * 4) as usize].to_vec();
            let (a, b) = (at(&kept), at(&whole));
            differing += a.iter().zip(&b).filter(|(x, y)| x != y).count();
            for (w, h, window) in &windows {
                let mut full = vec![0u32; (*w * *h) as usize];
                whole.blit_dirty_into(&[[0, 0, fw, fh]], &mut full, *w, *h, &mut damage);
                let off = window.iter().zip(&full).filter(|(x, y)| x != y).count();
                assert_eq!(
                    off, 0,
                    "{} tick {tick}: {off} pixels differ at {w} px",
                    theme.id
                );
            }
        }
        eprintln!(
            "{}: {differing} differing RGBA bytes, {narrow}/39 frames repainted around the playhead",
            theme.id
        );
        assert_eq!(differing, 0, "{}", theme.id);
        // Steps alone move the playhead over the kept layer; the stop, the restart, the
        // chord and the hover paint the drawer whole.
        assert!(narrow >= 28, "{}: {narrow} narrow frames", theme.id);
    }
}

/// Gate and swing key the kept still layer by their exact values: a turn across a readout's
/// rounding boundary (`10.4999 %` to `10.5001 %`) while the playhead moves paints the
/// drawer whole again, so the frame and its window stay the whole frame byte for byte.
#[test]
fn gate_and_swing_across_a_rounding_boundary_repaint_the_kept_still_layer() {
    let params = Ms20Params::default();
    let fx = DrawerFixture::new(&params);
    let get = |id: &str| params.normalized_by_id(id);
    let mut keys = arp_contour::KeySet::default();
    for n in [48u8, 55, 60, 63, 67] {
        keys.0[usize::from(n / 64)] |= 1 << (n % 64);
    }
    let base = *fx.input().arp_params;
    let turns = [
        (10.4999f32, 65.4999f32),
        (10.5001, 65.4999),
        (10.5001, 65.5001),
        (10.4999, 65.5001),
        (10.4999, 65.4999),
    ];
    for theme in wave4::THEMES {
        let mut kept = PanelRenderer::new();
        let mut whole = PanelRenderer::new();
        for p in [&mut kept, &mut whole] {
            p.set_theme(theme.id);
            frozen(p);
            p.open_drawer(ActiveDrawer::Arp);
        }
        let (fw, fh) = (kept.frame.width(), kept.active_h());
        let w = 1920u32;
        let h = (fh * w + 1920) / 3840;
        let mut window = vec![0u32; (w * h) as usize];
        let (mut dirty, mut damage) = (Vec::new(), Vec::new());
        let mut differing = 0usize;
        for tick in 0..20u32 {
            let (swing, gate) = turns[(tick as usize / 2) % turns.len()];
            let mut on = base;
            on.on = true;
            on.swing = swing;
            on.gate = gate;
            let mut input = fx.input();
            input.arp_params = &on;
            input.arp_sequence.keys = keys;
            input.arp_sequence.down = keys;
            input.arp_sequence.running = true;
            input.arp_sequence.total = 8;
            input.arp_sequence.step = Some(tick % 8);
            kept.render_dirty_into(get, false, LedLevels::default(), &input, &mut dirty);
            kept.blit_dirty_into(&dirty, &mut window, w, h, &mut damage);
            whole.render(get, false, LedLevels::default(), &input);
            let at = |p: &PanelRenderer| p.frame.data()[..(fw * fh * 4) as usize].to_vec();
            let (a, b) = (at(&kept), at(&whole));
            differing += a.iter().zip(&b).filter(|(x, y)| x != y).count();
            let mut full = vec![0u32; (w * h) as usize];
            whole.blit_dirty_into(&[[0, 0, fw, fh]], &mut full, w, h, &mut damage);
            let off = window.iter().zip(&full).filter(|(x, y)| x != y).count();
            assert_eq!(
                off, 0,
                "{} tick {tick} swing {swing} gate {gate}: {off} pixels differ at {w} px",
                theme.id
            );
        }
        assert_eq!(
            differing, 0,
            "{}: {differing} differing RGBA bytes",
            theme.id
        );
    }
}
