use super::*;
use crate::params::Ms20Params;
use tests::DrawerFixture;
use wave4::hardware::key_rect;

fn mean(p: &PanelRenderer, screen: &mut [u32], width: u32, rect: FaceRect) -> f64 {
    let scale = 3840 / width;
    let h = (p.active_h() + scale / 2) / scale;
    p.blit_dirty_to_u32(&[rect], screen, width, h);
    let [x, y, r, b] = rect.map(|c| c / scale);
    let mut sum = 0u64;
    for row in y..b {
        for &px in &screen[(width * row + x) as usize..(width * row + r) as usize] {
            let [_, red, green, blue] = px.to_be_bytes();
            sum += 2126 * u64::from(red) + 7152 * u64::from(green) + 722 * u64::from(blue);
        }
    }
    sum as f64 / (f64::from((r - x) * (b - y)) * 10000.)
}

#[test]
fn every_held_key_changes_mean_luma_at_half_and_full_size() {
    let params = Ms20Params::default();
    let fx = DrawerFixture::new(&params);
    let mut p = PanelRenderer::new();
    let get = |id: &str| params.normalized_by_id(id);
    let mut screen = Vec::new();
    for theme in wave4::THEMES {
        p.set_theme(theme.id);
        p.motion.interval = Some(0.);
        let [x, y, r, b] = wave4::keys_tab(&p.output.manifest.bar);
        assert_eq!(
            p.hit_test((x + r) / 2., (y + b) / 2.),
            Some(HitTarget::TabKeys)
        );
        p.active_drawer = ActiveDrawer::Keys;
        for (i, [x, y, r, b]) in wave4::key_wheels(p.output_y as f32).into_iter().enumerate() {
            assert_eq!(
                p.hit_test((x + r) / 2., (y + b) / 2.),
                Some(HitTarget::KeyWheel(i))
            );
        }
        screen.resize((3840 * p.active_h()) as usize, 0);
        let mut input = fx.input();
        p.render(get, false, Default::default(), &input);
        let read = |p: &PanelRenderer, buf: &mut [u32], note| {
            [1920, 3840].map(|width| mean(p, buf, width, key_rect(note, p.output_y).0))
        };
        let idle: Vec<_> = (36..=84).map(|n| read(&p, &mut screen, n)).collect();
        let mut minimum = [[255f64; 2]; 2];
        for (note, rest) in (36..=84u8).zip(idle) {
            let (rect, sharp) = key_rect(note, p.output_y);
            let mut held = arp_contour::KeySet::default();
            held.0[usize::from(note / 64)] = 1 << (note % 64);
            input.arp_sequence.down = held;
            input.arp_sequence.keys = held;
            let damage = p.render_dirty(get, false, Default::default(), &input);
            assert!(damage.iter().any(|&d| rects_intersect(d, rect)));
            let pressed = read(&p, &mut screen, note);
            for i in 0..2 {
                let delta = if sharp {
                    pressed[i] - rest[i]
                } else {
                    rest[i] - pressed[i]
                };
                assert!(
                    delta.is_finite() && delta >= if sharp { 25. } else { 45. },
                    "{} note {note} at {} changed by {delta}",
                    theme.id,
                    1920 << i
                );
                let low = &mut minimum[usize::from(sharp)][i];
                *low = low.min(delta);
            }
        }
        println!("{} white {:?} black {:?}", theme.id, minimum[0], minimum[1]);
        let before = read(&p, &mut screen, 84);
        input.arp_sequence.down = Default::default();
        p.render_dirty(get, false, Default::default(), &input);
        let sustain = read(&p, &mut screen, 84);
        assert_ne!(before, sustain);
        input.arp_sequence.keys = Default::default();
        p.render_dirty(get, false, Default::default(), &input);
        assert_ne!(sustain, read(&p, &mut screen, 84));
        p.set_theme("default");
        assert_eq!(p.active_drawer, ActiveDrawer::Output);
    }
}

// Measure the element in question. A moving instrument elsewhere in the
// cabinet must never count as evidence for a missing lamp or label.
fn region(p: &PanelRenderer, [x, y, r, b]: FaceRect) -> Vec<u8> {
    assert!(x < r && y < b && b <= p.active_h() && r <= 3840);
    let mut out = Vec::with_capacity(((r - x) * (b - y) * 4) as usize);
    for row in y..b {
        out.extend_from_slice(
            &p.frame.data()[((row * 3840 + x) * 4) as usize..((row * 3840 + r) * 4) as usize],
        );
    }
    out
}

#[test]
fn cabinet_states_change_their_own_pixels() {
    use crate::lfo::LfoAssign;
    use HitTarget as H;
    let params = Ms20Params::default();
    let fx = DrawerFixture::new(&params);
    let mut p = PanelRenderer::new();
    for theme in wave4::THEMES {
        p.set_theme(theme.id);
        p.motion.interval = Some(0.);
        p.accent = Some(theme.accent);
        p.active_drawer = ActiveDrawer::Output;
        let mut input = fx.input();
        let mut levels = LedLevels::default();
        let mut trigger = false;
        let mut quality = 0;
        let mut poly = false;
        let mut doubled = false;
        let mut sync = false;
        let mut cutoff = 0.35;
        let bar = p.output.manifest.bar;
        let rail = p.rail_rects();
        let rect = |r| pixel_bounds(r, 3840, 6000);
        let learn = learnable_index("lp_cut").expect("filter");
        let spot = p
            .midi_spots()
            .into_iter()
            .find(|s| s.learn == learn)
            .expect("MIDI target");
        let ring = p.midi_decor_rect(&spot);
        let badge = rect(p.midi_badge_bounds(&spot));
        macro_rules! render {
            () => {{
                p.render_dirty(
                    |id| match id {
                        "quality_hi" => f32::from(u8::from(quality > 0)),
                        "quality_ultra" => f32::from(u8::from(quality == 2)),
                        "poly" => f32::from(u8::from(poly)),
                        "unison" => 0.,
                        "sync" => f32::from(u8::from(sync)),
                        "doubled" => f32::from(u8::from(doubled)),
                        "lp_cut" => cutoff,
                        "spread" => 0.84,
                        _ => params.normalized_by_id(id),
                    },
                    trigger,
                    levels,
                    &input,
                )
            }};
        }
        macro_rules! check {
            ($area:expr,$change:expr) => {{
                let area = $area;
                let was = region(&p, area);
                $change;
                let dirty = render!();
                assert!(
                    dirty.iter().any(|&r| rects_intersect(r, area)),
                    "{} missed damage for {}",
                    theme.id,
                    stringify!($change)
                );
                let now = region(&p, area);
                let diff = was
                    .chunks_exact(4)
                    .zip(now.chunks_exact(4))
                    .filter(|(a, b)| a != b)
                    .count();
                assert!(
                    diff >= 8,
                    "{} {} changed only {diff} pixels in {area:?}",
                    theme.id,
                    stringify!($change)
                );
            }};
        }
        render!();
        for (i, slot) in crate::output_panel::wheel_rects(&bar)
            .into_iter()
            .enumerate()
        {
            check!(rect(slot), p.wheels[i] = 1.);
            check!(rect(slot), p.wheels[i] = 0.);
        }
        check!(rect(rail.quality_hi), quality = 1);
        check!(rect(rail.quality_hi), quality = 2);
        check!(rect(rail.quality_lo), quality = 0);
        check!(rect(bar.preset_box), input.output.rev2_active = true);
        check!(rect(bar.preset_box), p.preset_modified = true);
        check!(rect(bar.preset_box), p.preset_idx = 1);
        check!(
            rect(bar.preset_box),
            p.vfd_message = Some("CC IN USE".into())
        );
        check!(rect(bar.preset_box), p.vfd_message = None);
        check!(rect(rail.save), p.save_prompt = Some("VOICE".into()));
        check!(rect(bar.preset_box), p.save_prompt = None);
        check!(ring, p.midi_armed = Some(learn));
        check!(badge, p.midi_cc[learn] = Some(Cc { channel: 0, cc: 74 }));
        check!(rect(bar.preset_box), p.midi_armed = None);
        check!(badge, p.midi_cc[learn] = None);
        check!(ring, cutoff = 0.75);
        check!(p.trig_rect(), trigger = true);
        check!(p.trig_rect(), trigger = false);
        check!(p.led_rect(0), levels.on = 0.);
        check!(p.led_rect(1), levels.mg = 1.);
        check!(p.led_rect(2), levels.eg = 1.);
        check!(p.led_rect(3), levels.peak = 1.);
        check!(p.led_rect(4), levels.esptrig = 1.);
        let sw = p
            .manifest
            .switches
            .iter()
            .position(|s| s.id == "sync")
            .expect("sync");
        check!(p.switch_rect(sw), sync = true);
        let index = |id: &str| {
            p.output
                .manifest
                .buttons
                .iter()
                .position(|b| b.id == id)
                .expect("button")
        };
        let mode = p.output_button_rect(index("mode_poly"));
        let pair = p.output_button_rect(index("st_double"));
        let voices = p.output_readout_rect(
            p.output
                .manifest
                .readouts
                .iter()
                .position(|r| r.id == "voices")
                .expect("voices"),
        );
        check!(mode, poly = true);
        check!(voices, poly = false);
        check!(pair, doubled = true);
        check!(p.stereo_scope_rect(), doubled = false);
        check!(
            p.stereo_scope_rect(),
            input.output.voice_dots[0] = (0.3, 1.)
        );
        let jack = |id: &str| {
            p.manifest
                .jacks
                .iter()
                .position(|j| j.id == id)
                .expect("jack")
        };
        let (from, to) = (jack("mg_tri"), jack("lp_cv"));
        let target = p.manifest.jacks[to].pos;
        check!(
            wave4::bounds(target, 36.),
            p.pending_jack = Some((from, target))
        );
        p.pending_jack = None;
        check!(
            rect(bar.clear_btn),
            assert!(p.toggle_or_connect_jack(from, to))
        );
        check!(rect(bar.clear_btn), assert!(p.unplug_jack(from)));
        let mut routing = LfoRouting::default();
        routing.to[0][0] = Some(LfoAssign {
            target: LfoModTarget::LpCut,
            depth: 0.7,
        });
        check!(ring, input.lfo_routing = &routing);
        let readings = [LfoReading {
            phase: 0.6,
            value: 0.82,
            active: true,
            fade: 1.,
        }; LFOS];
        check!(ring, input.lfo_readings = &readings);
        for (r, t) in [
            (bar.prev, H::PresetPrev),
            (bar.next, H::PresetNext),
            (bar.preset_box, H::PresetToggle),
            (bar.clear_btn, H::PresetClearCables),
            (rail.save, H::PresetSave),
            (rail.quality_lo, H::QualityLo),
            (rail.quality_hi, H::QualityHi),
            (bar.tab_panel, H::TabPanel),
            (bar.tab_output, H::TabOutput),
            (bar.tab_arp, H::TabArp),
            (bar.tab_lfo, H::TabLfo),
            (wave4::keys_tab(&bar), H::TabKeys),
        ] {
            check!(rect(r), p.preset_hover = Some(t));
            check!(rect(r), p.preset_hover = None);
        }
        check!(rect(bar.tab_lfo), p.active_drawer = ActiveDrawer::Lfo);
        let bay = &p.lfo.manifest.lfos[0];
        let screen = rect(bay.screen);
        let socket = wave4::bounds(bay.jack.pos, 38.);
        let morph = wave4::bounds(bay.knobs[0].pos, 50.);
        let plain = LfoRouting::default();
        check!(socket, input.lfo_routing = &plain);
        let mut settings = params.lfo_settings();
        settings[0].on = !settings[0].on;
        check!(screen, input.lfo_settings = &settings);
        let mut continuous = settings;
        continuous[0].cont = true;
        continuous[0].shape_cont = 2.3;
        check!(morph, input.lfo_settings = &continuous);
        check!(rect(bar.tab_arp), p.active_drawer = ActiveDrawer::Arp);
        let mut arp = params.arp_values();
        arp.shape = if arp.shape == 7 { 0 } else { 7 };
        let control = p
            .arp
            .manifest
            .buttons
            .iter()
            .find(|b| b.label == "AUTO")
            .expect("auto");
        let pos = [control.pos[0], control.pos[1] + p.output_y as f32];
        check!(wave4::bounds(pos, 23.), input.arp_params = &arp);
        let menu = p.preset_menu_rect();
        check!(menu, p.preset_menu_open = true);
        check!(menu, p.preset_search = "BASS".into());
        p.settings_rows = vec![SettingsRow {
            label: "BYPASS".into(),
            value: "OFF".into(),
            action: true,
        }];
        check!(menu, p.settings_open = true);
        let row = rect(crate::output_panel::settings_row_rect(
            &p.preset_menu_layout(),
            0,
        ));
        check!(row, p.settings_rows[0].value = "ON".into());
        check!(row, p.preset_hover = Some(H::SettingsRow(0)));
        p.settings_open = false;
        p.preset_menu_open = false;
        p.preset_hover = None;
        p.preset_search.clear();
        p.preset_idx = 0;
        p.preset_modified = false;
    }
}

#[test]
fn stock_drawer_caches_follow_live_controls_and_hover() {
    use crate::arp::{ArpButton, ArpHit, ArpLayer};
    let params = Ms20Params::default();
    let fx = DrawerFixture::new(&params);
    let mut p = PanelRenderer::new();
    let mut direct = p.frame.clone();
    let sk = p.scale_k();
    let mut arp = params.arp_values();
    let mut settings = params.lfo_settings();
    let mut routing = LfoRouting::default();
    for i in 0..8 {
        let u = i as f32 / 8.;
        p.arp_ui.hover = (i == 1).then_some(ArpHit::Button(ArpButton::On));
        p.arp_ui.layer = if i >= 4 {
            ArpLayer::Velocity
        } else {
            ArpLayer::Pitch
        };
        p.arp_ui.draw = i == 5;
        arp.on = i >= 2;
        arp.shape = if i > 5 { 7 } else { 0 };
        let mut input = fx.input();
        input.arp_sequence.running = arp.on;
        input.arp_sequence.total = 8;
        input.arp_sequence.step = Some(i);
        let model = ArpModel {
            params: &arp,
            records: input.arp_records,
            sequence: input.arp_sequence,
        };
        crate::arp::draw_arp_panel(&mut direct, &p.arp, &p.arp_ui, &model, sk);
        crate::arp::draw_drawer(
            Some(&mut p.stock_arp),
            None,
            &mut p.frame,
            &p.arp,
            &p.arp_ui,
            &model,
            sk,
            None,
        );
        assert!(p.frame.data() == direct.data(), "ARP state {i}");
        settings[0].on = i >= 2;
        routing.to[0][0] = (i >= 4).then_some(crate::lfo::LfoAssign {
            target: LfoModTarget::LpCut,
            depth: 0.72,
        });
        let view = LfoPanelView {
            settings: &settings,
            readings: &[LfoReading {
                active: true,
                phase: u,
                value: u,
                fade: 1.,
            }; LFOS],
            routing: &routing,
            dragging: (i == 5).then_some(1),
        };
        crate::lfo::draw_lfo_panel(&mut direct, &p.lfo, &view);
        crate::lfo::draw_drawer(&mut p.lfo_backing, &mut p.frame, &p.lfo, &view, None);
        assert!(p.frame.data() == direct.data(), "LFO state {i}");
    }
}

#[test]
fn every_panel_dial_and_switch_changes_pixels() {
    let params = Ms20Params::default();
    let fx = DrawerFixture::new(&params);
    let mut p = PanelRenderer::new();
    p.active_drawer = ActiveDrawer::Output;
    for theme in wave4::THEMES {
        p.set_theme(theme.id);
        p.motion.interval = Some(0.);
        p.render(|_| 0., false, LedLevels::default(), &fx.input());
        let neutral = p.frame.clone();
        p.render(|_| 1., true, LedLevels::default(), &fx.input());
        let changed = |[x, y, r, b]: FaceRect, id: &str| {
            let crop =
                tiny_skia::IntRect::from_xywh(x as i32, y as i32, r - x, b - y).expect("control");
            let before = neutral.clone_rect(crop).expect("before");
            let after = p.frame.clone_rect(crop).expect("after");
            let different = before
                .pixels()
                .iter()
                .zip(after.pixels())
                .filter(|(a, b)| a != b)
                .count();
            assert!(different > 8, "{} {id} unchanged", theme.id);
        };
        for (i, control) in p.manifest.knobs.iter().enumerate() {
            changed(p.knob_rect(i), &control.id);
        }
        for (i, control) in p.manifest.switches.iter().enumerate() {
            changed(p.switch_rect(i), &control.id);
        }
    }
}

/// The rail's wheels and the KEYS drawer's wheels drive the same two parameters but are
/// separate targets: hovering one pair outlines only that pair's wheel, never the other's.
#[test]
fn rail_and_keys_wheels_outline_only_their_own_hover() {
    fn crop(frame: &Pixmap, [x, y, r, b]: [f32; 4]) -> Vec<u8> {
        let rect = tiny_skia::IntRect::from_ltrb(
            x.floor() as i32 - 2,
            y.floor() as i32 - 2,
            r.ceil() as i32 + 2,
            b.ceil() as i32 + 2,
        )
        .expect("wheel rect");
        frame
            .clone_rect(rect)
            .expect("inside the frame")
            .data()
            .to_vec()
    }
    let params = Ms20Params::default();
    let fx = DrawerFixture::new(&params);
    let get = |id: &str| params.normalized_by_id(id);
    let mut p = PanelRenderer::new();
    for theme in [&wave4::THEMES[0], &wave4::THEMES[6]] {
        p.set_theme(theme.id);
        p.motion.interval = Some(0.);
        p.active_drawer = ActiveDrawer::Keys;
        let rail = crate::output_panel::wheel_rects(&p.output.manifest.bar);
        let keys = wave4::key_wheels(p.output_y as f32);
        // Each wheel and the hover target that drives it.
        let (rail_ids, keys_ids) = (
            [0, 1].map(HitTarget::Wheel),
            [0, 1].map(HitTarget::KeyWheel),
        );
        for (i, (rail_t, keys_t)) in rail_ids.into_iter().zip(keys_ids).enumerate() {
            let a = p.hit_test(
                (rail[i][0] + rail[i][2]) / 2.,
                (rail[i][1] + rail[i][3]) / 2.,
            );
            let b = p.hit_test(
                (keys[i][0] + keys[i][2]) / 2.,
                (keys[i][1] + keys[i][3]) / 2.,
            );
            assert_eq!((a, b), (Some(rail_t), Some(keys_t)), "{}", theme.id);
        }
        let mut shot = |hover: Option<HitTarget>| {
            p.preset_hover = hover;
            p.render(get, false, Default::default(), &fx.input());
            [rail, keys].map(|slots| slots.map(|r| crop(&p.frame, r)))
        };
        let idle = shot(None);
        assert_eq!(shot(None), idle, "{}: a still frame repeats", theme.id);
        for i in 0..2 {
            let on_rail = shot(Some(HitTarget::Wheel(i)));
            assert_ne!(
                on_rail[0][i], idle[0][i],
                "{}: rail wheel {i} outlined",
                theme.id
            );
            assert_eq!(
                on_rail[0][1 - i],
                idle[0][1 - i],
                "{}: only that wheel",
                theme.id
            );
            assert_eq!(
                on_rail[1], idle[1],
                "{}: rail hover outlines a KEYS wheel",
                theme.id
            );
            let on_keys = shot(Some(HitTarget::KeyWheel(i)));
            assert_ne!(
                on_keys[1][i], idle[1][i],
                "{}: KEYS wheel {i} outlined",
                theme.id
            );
            assert_eq!(
                on_keys[1][1 - i],
                idle[1][1 - i],
                "{}: only that wheel",
                theme.id
            );
            assert_eq!(
                on_keys[0], idle[0],
                "{}: KEYS hover outlines a rail wheel",
                theme.id
            );
        }
    }
}
