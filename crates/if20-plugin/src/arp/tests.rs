use super::*;

const SR: f32 = 48_000.0;
/// A sixteenth at 120 BPM, in frames.
const STEP: usize = 6000;

fn on_params() -> ArpParamsValues {
    ArpParamsValues {
        on: true,
        shape: Shape::Up as usize,
        auto_steps: true,
        octaves: 1,
        gate: 50.0,
        ..ArpParamsValues::default()
    }
}

fn key_on(offset: u32, note: u8) -> ArpInputEvent {
    ArpInputEvent {
        offset,
        kind: ArpInputKind::NoteOn {
            note,
            velocity: 0.8,
            channel: 0,
        },
    }
}

fn key_off(offset: u32, note: u8) -> ArpInputEvent {
    ArpInputEvent {
        offset,
        kind: ArpInputKind::NoteOff { note, channel: 0 },
    }
}

fn pedal(offset: u32, down: bool) -> ArpInputEvent {
    ArpInputEvent {
        offset,
        kind: ArpInputKind::Sustain(down),
    }
}

/// Runs `frames` frames in blocks of 512, giving `input` (absolute frames) to the blocks
/// they fall in; returns every note with its absolute frame.
fn run(
    stage: &mut ArpStage,
    params: &ArpParamsValues,
    start: usize,
    frames: usize,
    input: &[(usize, ArpInputKind)],
) -> Vec<(usize, ArpNoteEvent)> {
    let mut all = Vec::new();
    let mut out = Vec::with_capacity(1024);
    let mut at = start;
    while at < start + frames {
        let n = 512.min(start + frames - at);
        let block: Vec<ArpInputEvent> = input
            .iter()
            .filter(|(f, _)| *f >= at && *f < at + n)
            .map(|(f, k)| ArpInputEvent {
                offset: (f - at) as u32,
                kind: *k,
            })
            .collect();
        out.clear();
        stage.process_block(SR, ArpTransport::default(), n, params, &block, &mut out);
        all.extend(out.iter().map(|e| (at + e.offset as usize, *e)));
        at += n;
    }
    all
}

fn ons(events: &[(usize, ArpNoteEvent)]) -> Vec<u8> {
    events
        .iter()
        .filter(|(_, e)| e.on)
        .map(|(_, e)| e.note)
        .collect()
}

fn balanced(events: &[(usize, ArpNoteEvent)]) -> bool {
    let mut count = [0i32; 128];
    for (_, e) in events {
        count[usize::from(e.note)] += if e.on { 1 } else { -1 };
        if count[usize::from(e.note)] < 0 {
            return false;
        }
    }
    count.iter().all(|c| *c == 0)
}

fn chord(at: usize) -> Vec<(usize, ArpInputKind)> {
    [48u8, 52, 55]
        .iter()
        .map(|n| (at, key_on(0, *n).kind))
        .collect()
}

#[test]
fn up_down_and_up_down_shapes_play_the_chord_in_order() {
    for (shape, want) in [
        (0usize, vec![48u8, 52, 55, 48, 52, 55]),
        (1, vec![55, 52, 48, 55, 52, 48]),
        (2, vec![48, 52, 55, 52, 48, 52]),
    ] {
        let mut stage = ArpStage::new(SR);
        let params = ArpParamsValues {
            shape,
            ..on_params()
        };
        let ev = run(&mut stage, &params, 0, 6 * STEP - 100, &chord(0));
        assert_eq!(ons(&ev), want, "shape {}", SHAPE_NAMES[shape]);
        // Step 1 sounds at the first key's frame; the rest a sixteenth apart.
        let frames: Vec<usize> = ev.iter().filter(|(_, e)| e.on).map(|(f, _)| *f).collect();
        assert_eq!(frames[..3], [0, STEP, 2 * STEP]);
        // Each note ends at its gate (50 % of a step).
        let first_off = ev.iter().find(|(_, e)| !e.on).expect("an end").0;
        assert_eq!(first_off, STEP / 2);
    }
}

#[test]
fn a_chord_across_two_octaves_climbs_both() {
    let mut stage = ArpStage::new(SR);
    let params = ArpParamsValues {
        octaves: 2,
        ..on_params()
    };
    let ev = run(&mut stage, &params, 0, 6 * STEP - 100, &chord(0));
    assert_eq!(ons(&ev), [48, 52, 55, 60, 64, 67]);
    let seq = stage.watch().read();
    assert!(seq.running);
    assert_eq!(seq.total, 6);
    assert_eq!(seq.step, Some(5));
    assert!(seq.keys.contains(48) && seq.keys.contains(55) && !seq.keys.contains(60));
}

#[test]
fn hold_latches_the_chord_until_a_new_one() {
    let mut stage = ArpStage::new(SR);
    let params = ArpParamsValues {
        hold: true,
        ..on_params()
    };
    let mut input = chord(0);
    for n in [48u8, 52, 55] {
        input.push((STEP / 3, key_off(0, n).kind));
    }
    // A new key after all were let go replaces the latched chord.
    input.push((6 * STEP + 10, key_on(0, 60).kind));
    let ev = run(&mut stage, &params, 0, 8 * STEP, &input);
    let before: Vec<u8> = ev
        .iter()
        .filter(|(f, e)| e.on && *f < 6 * STEP)
        .map(|(_, e)| e.note)
        .collect();
    assert_eq!(before, [48, 52, 55, 48, 52, 55], "latched after release");
    let after: Vec<u8> = ev
        .iter()
        .filter(|(f, e)| e.on && *f > 6 * STEP)
        .map(|(_, e)| e.note)
        .collect();
    assert_eq!(after, [60, 60], "the new key alone");
    // Without HOLD the same release stops it.
    let mut stage = ArpStage::new(SR);
    let ev = run(&mut stage, &on_params(), 0, 6 * STEP, &input[..6]);
    assert_eq!(ons(&ev), [48]);
    assert!(balanced(&ev));
}

#[test]
fn the_sustain_pedal_holds_released_keys_until_it_lifts() {
    let mut stage = ArpStage::new(SR);
    let mut input = vec![(0, pedal(0, true).kind)];
    input.extend(chord(0));
    for n in [48u8, 52, 55] {
        input.push((STEP / 3, key_off(0, n).kind));
    }
    input.push((4 * STEP + 100, pedal(0, false).kind));
    let ev = run(&mut stage, &on_params(), 0, 7 * STEP, &input);
    assert_eq!(
        ons(&ev),
        [48, 52, 55, 48, 52],
        "held by the pedal, then stopped"
    );
    assert!(balanced(&ev));
    assert!(!stage.watch().read().running);
    assert!(!stage.any_sounding());
}

#[test]
fn turning_the_arpeggiator_off_ends_every_note_it_was_sounding() {
    let mut stage = ArpStage::new(SR);
    // Gate 150 %: a note always sounds (overlapping the next).
    let params = ArpParamsValues {
        gate: 150.0,
        ..on_params()
    };
    let mut ev = run(&mut stage, &params, 0, 2 * STEP + 3000, &chord(0));
    assert!(stage.any_sounding());
    let off = ArpParamsValues {
        on: false,
        ..params
    };
    let mut out = Vec::with_capacity(1024);
    stage.process_block(SR, ArpTransport::default(), 512, &off, &[], &mut out);
    // The ends come first, at offset 0; then the keys still held sound as played.
    let ends: Vec<&ArpNoteEvent> = out.iter().filter(|e| !e.on).collect();
    assert!(!ends.is_empty() && ends.iter().all(|e| e.offset == 0));
    let first_on = out.iter().position(|e| e.on).expect("the held keys");
    assert!(out[..first_on].iter().all(|e| !e.on));
    assert_eq!(
        out[first_on..].iter().map(|e| e.note).collect::<Vec<_>>(),
        [48, 52, 55]
    );
    let base = 2 * STEP + 3000;
    ev.extend(out.iter().map(|e| (base, *e)));
    // Let go of the keys: the pass-through ends them too; nothing is left sounding.
    let release: Vec<(usize, ArpInputKind)> = [48u8, 52, 55]
        .iter()
        .map(|n| (base + 600, key_off(0, *n).kind))
        .collect();
    ev.extend(run(&mut stage, &off, base + 512, 2000, &release));
    assert!(balanced(&ev), "no stuck note");
    assert!(!stage.any_sounding());
    assert!(!stage.watch().read().running);
}

#[test]
fn turning_it_on_hands_the_held_keys_to_the_kernel() {
    let mut stage = ArpStage::new(SR);
    let off = ArpParamsValues {
        on: false,
        ..on_params()
    };
    let mut ev = run(&mut stage, &off, 0, 1024, &chord(0));
    assert_eq!(ons(&ev), [48, 52, 55], "a pass-through while off");
    ev.extend(run(&mut stage, &on_params(), 1024, 2 * STEP, &[]));
    let arp: Vec<u8> = ev[6..]
        .iter()
        .filter(|(_, e)| e.on)
        .map(|(_, e)| e.note)
        .collect();
    assert_eq!(arp, [48, 52]);
    // The pass-through notes ended at the switch.
    assert_eq!(ev[3..6].iter().filter(|(_, e)| !e.on).count(), 3);
}

#[test]
fn all_notes_off_ends_everything_mid_block_and_clears_the_latch() {
    let mut stage = ArpStage::new(SR);
    let params = ArpParamsValues {
        hold: true,
        gate: 150.0,
        ..on_params()
    };
    let mut input = chord(0);
    input.push((STEP + 777, ArpInputKind::AllNotesOff));
    let ev = run(&mut stage, &params, 0, 4 * STEP, &input);
    assert_eq!(ons(&ev), [48, 52]);
    assert!(balanced(&ev));
    let last = ev
        .iter()
        .filter(|(_, e)| !e.on)
        .map(|(f, _)| *f)
        .max()
        .unwrap_or(0);
    assert_eq!(last, STEP + 777);
    assert!(!stage.watch().read().running);
}

#[test]
fn the_convenience_calls_queue_for_the_next_block() {
    let mut stage = ArpStage::new(SR);
    stage.note_on(10, 60, 1.0, 0);
    stage.note_on(10, 64, 1.0, 0);
    let mut out = Vec::with_capacity(256);
    stage.process_block(
        SR,
        ArpTransport::default(),
        512,
        &on_params(),
        &[key_on(20, 67)],
        &mut out,
    );
    assert_eq!(
        out.iter()
            .filter(|e| e.on)
            .map(|e| (e.offset, e.note))
            .collect::<Vec<_>>(),
        [(10, 60)]
    );
    stage.all_notes_off(0);
    out.clear();
    stage.process_block(
        SR,
        ArpTransport::default(),
        512,
        &on_params(),
        &[],
        &mut out,
    );
    assert!(out.iter().all(|e| !e.on && e.offset == 0));
    assert!(!stage.any_sounding());
}

#[test]
fn persisted_records_round_trip_and_reach_the_audio_thread() {
    let persisted = PersistedArpRecords::default();
    let g0 = persisted.generation();
    let mut drawn = default_arp_records();
    drawn.set_pitch_preset("zigzag").expect("a preset");
    drawn.step_states[3] = StepKind::Rest;
    drawn.step_states[5] = StepKind::Tie;
    drawn.pitch_edits[2] = Some(0.75);
    let _ = edit_points(
        &mut drawn.velocity_points,
        PointEdit::Add { x: 0.5, y: 0.3 },
        VELOCITY_MIN_Y,
    );
    persisted.set_records(drawn.clone());
    assert!(persisted.generation() > g0);
    let g1 = persisted.generation();
    persisted.set_records(drawn.clone());
    assert_eq!(persisted.generation(), g1, "no change, no new generation");

    // CLAP state: the persistent field's value is the bytes, through serde.
    let bytes = PersistentField::map(&persisted, |b: &Vec<u8>| b.clone());
    assert_eq!(Records::from_bytes(&bytes).expect("bytes"), drawn);
    let json = serde_json::to_string(&bytes).expect("json");
    let back: Vec<u8> = serde_json::from_str(&json).expect("json back");
    let restored = PersistedArpRecords::default();
    PersistentField::set(&restored, back);
    assert_eq!(restored.snapshot(), drawn);
    // Bytes that are not records restore the defaults.
    PersistentField::set(&restored, vec![1, 2, 3]);
    assert_eq!(restored.snapshot(), default_arp_records());
    assert!(persisted.load_bytes(&[9, 9]).is_err());
    assert_eq!(persisted.snapshot(), drawn, "an error changes nothing");

    let mut stage = ArpStage::new(SR);
    assert!(stage.sync_records(&persisted));
    assert_eq!(*stage.records(), drawn);
    assert!(!stage.sync_records(&persisted), "nothing new");
    {
        let _held = persisted.records.lock().expect("lock");
        persisted.gen.fetch_add(1, Ordering::Release);
        assert!(
            !stage.sync_records(&persisted),
            "the editor holds it: try again later"
        );
    }
    assert!(stage.sync_records(&persisted));
}

#[test]
fn records_shape_what_the_stage_plays() {
    let mut stage = ArpStage::new(SR);
    let mut r = Records::default();
    r.step_states[1] = StepKind::Rest;
    assert!(stage.set_records(&r));
    let params = ArpParamsValues {
        auto_steps: false,
        steps: 4,
        ..on_params()
    };
    let ev = run(&mut stage, &params, 0, 8 * STEP - 100, &chord(0));
    // Up over C E G with step 2 a rest (SKIP): C - G C | C - G C.
    assert_eq!(ons(&ev), [48, 55, 48, 48, 55, 48]);
}

#[test]
fn the_watch_reads_back_what_was_published() {
    let watch = ArpWatch::default();
    assert_eq!(watch.read(), Sequence::default());
    let s = Sequence {
        keys: KeySet([1 << 60 | 1 << 3, 1 << 63]),
        down: KeySet([1 << 60, 0]),
        running: true,
        step: Some(63),
        total: 64,
    };
    watch.publish(&s);
    assert_eq!(watch.read(), s);
}

#[test]
fn params_map_to_contour_settings() {
    let def = ArpParamsValues::default().to_contour_settings();
    assert_eq!((def.shape, def.octaves, def.steps), (Shape::Drawn, 1, 8));
    let mut p = ArpParamsValues::default();
    p.set(ArpParam::Shape, 7.0);
    p.set(ArpParam::Gate, 400.0);
    p.set(ArpParam::RestsTies, 1.0);
    let s = p.to_contour_settings();
    assert_eq!((s.shape, s.gate, s.wait), (Shape::Drawn, 150.0, true));
    assert_eq!(p.stepped(ArpParam::Shape, 1), 0.0, "wraps");
    assert_eq!(p.stepped(ArpParam::Octaves, -5), 1.0, "stops");
    assert!(p.apply(&ArpAction::ToggleParam(ArpParam::On)));
    assert!(p.on);
    let ids: std::collections::HashSet<&str> = ArpParam::ALL.iter().map(|p| p.id()).collect();
    assert_eq!(ids.len(), 14);
    for q in ArpParam::ALL {
        let (lo, hi, d) = q.range();
        assert!(lo <= d && d <= hi);
        assert_eq!(q.from_normalized(q.normalize(d)), d);
        let from = ArpParamsValues::from_plain(|x| x.range().2);
        assert_eq!(from.get(q), d);
    }
}

fn running_model(records: &Records, params: &ArpParamsValues) -> Sequence {
    let mut stage = ArpStage::new(SR);
    stage.set_records(records);
    let _ = run(&mut stage, params, 0, 2 * STEP + 100, &chord(0));
    stage.watch().read()
}

#[test]
fn the_panel_draws_the_live_contour_and_the_step_tiles() {
    let assets = ArpPanelAssets::load();
    assert_eq!((assets.width(), assets.height()), (3840, 900));
    assert!((assets.button_scale() - 1.15).abs() < 1e-6);
    assert_eq!(assets.buttons.len(), 10);
    assert_eq!(assets.wells.len(), 8);
    let mut r = Records::default();
    r.step_states[3] = StepKind::Rest;
    r.step_states[5] = StepKind::Tie;
    let params = ArpParamsValues {
        octaves: 2,
        ..on_params()
    };
    let seq = running_model(&r, &params);
    assert_eq!(seq.step, Some(2));
    let model = ArpModel {
        params: &params,
        records: &r,
        sequence: seq,
    };
    let ui = ArpUiState::default();
    let sk = 3840.0 / 2400.0;
    let mut pix = Pixmap::new(3840, 900).expect("pixmap");
    draw_arp_panel(&mut pix, &assets, &ui, &model, sk);

    let m = &assets.manifest;
    let amber = |pix: &Pixmap, r: [f32; 4]| {
        let mut n = 0usize;
        for y in r[1] as u32..r[3] as u32 {
            for x in r[0] as u32..r[2] as u32 {
                let c = pix.pixel(x, y).expect("pixel").demultiply();
                if c.red() > 180 && c.green() > 90 && c.blue() < 140 && c.red() > c.blue() + 80 {
                    n += 1;
                }
            }
        }
        n
    };
    let plot = amber(&pix, m.plot);
    let tiles = amber(&pix, m.steps);
    assert!(
        amber(&assets.face, m.plot) < 50,
        "the plate's glass is dark"
    );
    assert!(plot > 20_000, "contour, bars and playhead: {plot} amber px");
    assert!(tiles > 1_000, "step tiles: {tiles} amber px");
    // The playing step's tile is lit, and step 4 (a rest) shows no note name.
    let view = ArpView::of(&model);
    assert_eq!(view.sounding(3), None);
    assert_eq!(view.sounding(5), view.sounding(4));
    assert_eq!(view.sounding(2), Some(55));
    if let Ok(path) = std::env::var("ARP_PNG_OUT") {
        pix.save_png(&path).expect("png");
        // And the velocity layer in DRAW, with no keys (the preview chord), off.
        let mut r2 = r.clone();
        let _ = press_point(&mut r2, ArpLayer::Velocity, None, At { x: 0.5, y: 0.35 });
        let p2 = ArpParamsValues {
            on: false,
            shape: 7,
            ..params
        };
        let m2 = ArpModel {
            params: &p2,
            records: &r2,
            sequence: Sequence::default(),
        };
        let ui2 = ArpUiState {
            layer: ArpLayer::Velocity,
            draw: true,
            ..ArpUiState::default()
        };
        let mut pix2 = Pixmap::new(3840, 900).expect("pixmap");
        draw_arp_panel(&mut pix2, &assets, &ui2, &m2, sk);
        pix2.save_png(path.replace(".png", "-velocity.png"))
            .expect("png");
        let ui3 = ArpUiState::default();
        let mut pix3 = Pixmap::new(3840, 900).expect("pixmap");
        draw_arp_panel(&mut pix3, &assets, &ui3, &m2, sk);
        pix3.save_png(path.replace(".png", "-drawn.png"))
            .expect("png");
    }
}

#[test]
fn pointer_gestures_become_actions() {
    let assets = ArpPanelAssets::load();
    let m = &assets.manifest;
    let params = on_params();
    let records = Records::default();
    let model = ArpModel {
        params: &params,
        records: &records,
        sequence: Sequence::default(),
    };
    let mut ui = ArpUiState {
        origin: [0.0, 1361.0],
        ..ArpUiState::default()
    };
    let oy = ui.origin[1];
    let none = ArpModifiers::default();
    let btn = |id: &str| m.buttons.iter().find(|b| b.id == id).expect("button").pos;
    let well = |id: &str| m.wells.iter().find(|w| w.id == id).expect("well").rect;

    let on = btn("on");
    assert_eq!(
        on_arp_pointer_down(&mut ui, &assets, &model, on[0], on[1] + oy, none),
        Some(ArpAction::ToggleParam(ArpParam::On))
    );
    let vel = btn("layer_velocity");
    assert_eq!(
        on_arp_pointer_down(&mut ui, &assets, &model, vel[0], vel[1] + oy, none),
        Some(ArpAction::Ui)
    );
    assert_eq!(ui.layer, ArpLayer::Velocity);
    let inv = btn("invert");
    assert_eq!(
        on_arp_pointer_down(&mut ui, &assets, &model, inv[0], inv[1] + oy, none),
        Some(ArpAction::ToggleParam(ArpParam::VelInvert))
    );
    let wait = btn("wait");
    assert_eq!(
        on_arp_pointer_down(&mut ui, &assets, &model, wait[0], wait[1] + oy, none),
        Some(ArpAction::SetParam {
            param: ArpParam::RestsTies,
            value: 1.0
        })
    );
    let shape = well("shape");
    assert_eq!(
        on_arp_pointer_down(
            &mut ui,
            &assets,
            &model,
            shape[2] - 10.0,
            shape[1] + oy + 20.0,
            none
        ),
        Some(ArpAction::StepParam {
            param: ArpParam::Shape,
            delta: 1
        })
    );
    assert_eq!(
        on_arp_pointer_down(
            &mut ui,
            &assets,
            &model,
            shape[0] + 10.0,
            shape[1] + oy + 20.0,
            none
        ),
        Some(ArpAction::StepParam {
            param: ArpParam::Shape,
            delta: -1
        })
    );
    // GATE: a vertical drag, between gestures.
    let gate = well("gate");
    let (gx, gy) = ((gate[0] + gate[2]) * 0.5, (gate[1] + gate[3]) * 0.5 + oy);
    assert_eq!(
        on_arp_pointer_down(&mut ui, &assets, &model, gx, gy, none),
        Some(ArpAction::BeginGesture(ArpParam::Gate))
    );
    match on_arp_pointer_move(&mut ui, &assets, &model, gx, gy - 80.0, none) {
        Some(ArpAction::DragParam {
            param: ArpParam::Gate,
            value,
        }) => {
            assert!(
                (value - (50.0 + 80.0 * 140.0 / 320.0)).abs() < 0.6,
                "{value}"
            )
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(
        on_arp_pointer_up(&mut ui),
        Some(ArpAction::EndGesture(ArpParam::Gate))
    );
    // PATTERN steps the drawn preset and switches SHAPE -> DRAWN when on an algorithmic shape.
    let pat = well("pattern");
    match on_arp_pointer_down(
        &mut ui,
        &assets,
        &model,
        pat[2] - 10.0,
        pat[1] + oy + 20.0,
        none,
    ) {
        Some(ArpAction::SetParamAndRecords {
            param: ArpParam::Shape,
            value,
            records: r,
        }) => {
            assert_eq!(value as usize, Shape::Drawn as usize);
            assert_eq!(r.pitch_preset, "rise");
        }
        other => panic!("{other:?}"),
    }
    // A step tile: a rest; with shift, a tie. (No keys: the preview chord, C3 E3 G3 over
    // one octave, three steps.)
    let s = m.steps;
    let p = m.plot;
    assert_eq!(ArpView::of(&model).total(), 3);
    let tile_x = p[0] + (p[2] - p[0]) * (1.5 / 3.0);
    match on_arp_pointer_down(
        &mut ui,
        &assets,
        &model,
        tile_x,
        (s[1] + s[3]) * 0.5 + oy,
        none,
    ) {
        Some(ArpAction::UpdateRecords(r)) => assert_eq!(r.step_states[1], StepKind::Rest),
        other => panic!("{other:?}"),
    }
    let shift = ArpModifiers {
        shift: true,
        ..none
    };
    match on_arp_pointer_down(
        &mut ui,
        &assets,
        &model,
        tile_x,
        (s[1] + s[3]) * 0.5 + oy,
        shift,
    ) {
        Some(ArpAction::UpdateRecords(r)) => assert_eq!(r.step_states[1], StepKind::Tie),
        other => panic!("{other:?}"),
    }
    // The velocity layer: a press on the plot adds a point (from a flat 100 % line), a
    // drag moves it.
    let (vx, vy) = (p[0] + (p[2] - p[0]) * 0.5, p[1] + (p[3] - p[1]) * 0.7 + oy);
    let r1 = match on_arp_pointer_down(&mut ui, &assets, &model, vx, vy, none) {
        Some(ArpAction::UpdateRecords(r)) => r,
        other => panic!("{other:?}"),
    };
    assert_eq!(r1.velocity_points.len(), 3);
    let model1 = ArpModel {
        records: &r1,
        ..model
    };
    match on_arp_pointer_move(&mut ui, &assets, &model1, vx + 40.0, vy - 60.0, none) {
        Some(ArpAction::UpdateRecords(r)) => {
            let q = r.velocity_points[1];
            assert!(q.y > r1.velocity_points[1].y && q.x > 0.5);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(on_arp_pointer_up(&mut ui), Some(ArpAction::Ui));
    // Pitch plot click from an algorithmic shape promotes seamlessly to Shape::Drawn and adds a freeform point.
    ui.layer = ArpLayer::Pitch;
    let (ax, ay) = (p[0] + (p[2] - p[0]) * 0.613, p[1] + oy + 20.0);
    let r2 = match on_arp_pointer_down(&mut ui, &assets, &model, ax, ay, none) {
        Some(ArpAction::SetParamAndRecords {
            param: ArpParam::Shape,
            value,
            records,
        }) => {
            assert_eq!(value as usize, Shape::Drawn as usize);
            records
        }
        other => panic!("{other:?}"),
    };
    assert!(r2.pitch_points.iter().any(|pt| (pt.x - 0.613).abs() < 0.01));
    on_arp_pointer_up(&mut ui);
    let alt = ArpModifiers { alt: true, ..none };
    // Drawn: a press near a point takes it; alt takes it away.
    let drawn = ArpParamsValues { shape: 7, ..params };
    let model3 = ArpModel {
        params: &drawn,
        ..model
    };
    let q = records.pitch_points[3];
    let (qx, qy) = (
        p[0] + q.x as f32 * (p[2] - p[0]),
        p[1] + (1.0 - q.y as f32) * (p[3] - p[1]) + oy,
    );
    assert_eq!(
        hit_test_arp(&ui, &assets, &model3, qx + 3.0, qy - 3.0),
        Some(ArpHit::Point(q.id))
    );
    match on_arp_pointer_down(&mut ui, &assets, &model3, qx, qy, alt) {
        Some(ArpAction::UpdateRecords(r)) => {
            assert_eq!(r.pitch_points.len(), records.pitch_points.len() - 1);
            assert!(r.pitch_edited);
        }
        other => panic!("{other:?}"),
    }
    // The wheel over RATE steps it.
    let rate = well("rate");
    assert_eq!(
        on_arp_scroll(
            &ui,
            &assets,
            &model,
            rate[0] + 30.0,
            rate[1] + oy + 20.0,
            -1.0
        ),
        Some(ArpAction::StepParam {
            param: ArpParam::Rate,
            delta: -1
        })
    );
    assert_eq!(hit_test_arp(&ui, &assets, &model, 5.0, 5.0 + oy), None);
}

#[test]
fn freeform_contour_places_unsnapped_points_and_realizes_over_any_held_chord() {
    let assets = ArpPanelAssets::load();
    let m = &assets.manifest;
    let params = ArpParamsValues {
        on: true,
        ..ArpParamsValues::default()
    };
    assert_eq!(params.shape, Shape::Drawn as usize);
    let records = default_arp_records();
    assert_eq!(records.pitch_preset, "rise");

    // 1. Default straight diagonal (0,0)->(1,1) realized over C-D-E-F-G ascends across all 5 notes
    let mut stage = ArpStage::new(SR);
    stage.set_records(&records);
    let cdefg = [60u8, 62, 64, 65, 67];
    let input: Vec<(usize, ArpInputKind)> = cdefg
        .iter()
        .map(|&n| {
            (
                0usize,
                ArpInputKind::NoteOn {
                    note: n,
                    velocity: 0.8,
                    channel: 0,
                },
            )
        })
        .collect();
    let ev = run(&mut stage, &params, 0, 8 * STEP, &input);
    let notes = ons(&ev);
    assert_eq!(notes.len(), 8);
    assert_eq!(notes[0], 60, "starts on lowest held note C4");
    assert_eq!(*notes.last().unwrap(), 67, "reaches highest held note G4");
    assert!(
        notes.windows(2).all(|w| w[0] <= w[1]),
        "monotonically ascending: {notes:?}"
    );
    for n in cdefg {
        assert!(notes.contains(&n), "must realize {n} in {notes:?}");
    }

    // 2. Clicking anywhere on the graph places a free, UNSNAPPED (x, y) point (not grid-snapped!)
    let model = ArpModel {
        params: &params,
        records: &records,
        sequence: stage.sequence(),
    };
    let mut ui = ArpUiState::default();
    let plot = m.plot;
    let click_x = plot[0] + (plot[2] - plot[0]) * 0.317;
    let click_y = plot[1] + (plot[3] - plot[1]) * (1.0 - 0.631);
    let act = on_arp_pointer_down(
        &mut ui,
        &assets,
        &model,
        click_x,
        click_y,
        ArpModifiers::default(),
    );
    let Some(ArpAction::UpdateRecords(next_r)) = act else {
        panic!("expected UpdateRecords on freeform point add, got {act:?}");
    };
    let added = next_r
        .pitch_points
        .iter()
        .find(|pt| (pt.x - 0.317).abs() < 0.005)
        .expect("point placed at exact unsnapped x");
    assert!(
        (added.y - 0.631).abs() < 0.005,
        "point placed at exact unsnapped y: {:?}",
        added
    );

    // 3. Even when ARP is OFF, held MIDI keys are published live to ArpWatch
    let mut off_stage = ArpStage::new(SR);
    let off_params = ArpParamsValues::default();
    let mut out = Vec::with_capacity(64);
    off_stage.process_block(
        SR,
        ArpTransport::default(),
        512,
        &off_params,
        &[key_on(0, 62), key_on(0, 69)],
        &mut out,
    );
    let seq = off_stage.sequence();
    assert!(!seq.running);
    assert!(seq.keys.contains(62) && seq.keys.contains(69));
}

#[test]
fn retrigger_and_all_notes_rewrite_the_loop_from_the_cabinet_caps() {
    let mut assets = ArpPanelAssets::load();
    assets.use_cabinet(true);
    let params = ArpParamsValues {
        on: true,
        shape: Shape::Up as usize,
        auto_steps: false,
        steps: 8,
        ..ArpParamsValues::default()
    };
    let mut records = default_arp_records();
    records.step_states[2] = StepKind::Rest;
    records.step_states[5] = StepKind::Tie;
    let model = ArpModel {
        params: &params,
        records: &records,
        sequence: Sequence::default(),
    };
    let press = |b: ArpButton| {
        let s = assets.button_spec(b).expect("cap");
        let mut ui = ArpUiState::default();
        on_arp_pointer_down(
            &mut ui,
            &assets,
            &model,
            s.pos[0],
            s.pos[1],
            ArpModifiers::default(),
        )
    };
    match press(ArpButton::AllNotes) {
        Some(ArpAction::UpdateRecords(r)) => {
            assert!(r.step_states[..8].iter().all(|k| *k == StepKind::Note));
        }
        other => panic!("ALL NOTES: {other:?}"),
    }
    match press(ArpButton::Retrigger) {
        Some(ArpAction::UpdateRecords(r)) => {
            assert_eq!(r.step_states[5], StepKind::Note, "the tie attacks again");
            assert_eq!(
                r.step_states[2],
                StepKind::Rest,
                "a rest that repeats nothing stays"
            );
        }
        other => panic!("RETRIG: {other:?}"),
    }
    // Nothing tied or muted: nothing to store.
    let plain = default_arp_records();
    let model = ArpModel {
        records: &plain,
        ..model
    };
    let s = assets.button_spec(ArpButton::Retrigger).expect("cap");
    let mut ui = ArpUiState::default();
    assert_eq!(
        on_arp_pointer_down(
            &mut ui,
            &assets,
            &model,
            s.pos[0],
            s.pos[1],
            ArpModifiers::default()
        ),
        Some(ArpAction::Ui)
    );
}
