use super::*;
use crate::lfo::LfoModTarget;
use serde_json::{json, Value};

fn assert_range<P: Param>(param: &P, min: P::Plain, max: P::Plain, default: P::Plain)
where
    P::Plain: std::fmt::Debug + PartialEq,
{
    let name = param.name();
    assert_eq!(param.preview_plain(0.0), min, "{name} minimum");
    assert_eq!(param.preview_plain(1.0), max, "{name} maximum");
    assert_eq!(param.default_plain_value(), default, "{name} default");
    assert_eq!(
        param.unmodulated_plain_value(),
        default,
        "{name} initial value"
    );
}

fn assert_linear(param: &FloatParam, min: f32, max: f32, default: f32) {
    assert_range(param, min, max, default);
    assert_eq!(
        param.preview_plain(0.5),
        (min + max) * 0.5,
        "{} midpoint",
        param.name()
    );
    assert_eq!(param.step_count(), None, "{} is continuous", param.name());
}

fn assert_labels(param: &impl Param, labels: &[&str]) {
    let steps = labels.len() - 1;
    assert_eq!(param.step_count(), Some(steps), "{} steps", param.name());
    for (index, expected) in labels.iter().enumerate() {
        assert_eq!(
            param.normalized_value_to_string(index as f32 / steps as f32, true),
            *expected,
            "{} step {index}",
            param.name()
        );
    }
}

#[test]
fn main_panel_parameter_ranges_and_defaults() {
    let p = Ms20Params::default();
    for (param, default) in [
        (&p.pw, 5.0),
        (&p.porta, 0.0),
        (&p.pitch, 5.0),
        (&p.tune, 5.0),
        (&p.lvl1, 7.0),
        (&p.lvl2, 3.0),
        (&p.fm_mg, 0.0),
        (&p.fm_eg1, 0.0),
        (&p.hp_cut, 0.0),
        (&p.hp_peak, 2.0),
        (&p.hp_mg, 0.0),
        (&p.hp_eg2, 0.0),
        (&p.lp_cut, 6.8),
        (&p.lp_peak, 4.5),
        (&p.lp_mg, 0.0),
        (&p.lp_eg2, 4.0),
        (&p.mg_wave, 5.0),
        (&p.mg_freq, 4.5),
        (&p.eg1_delay, 0.0),
        (&p.eg1_attack, 0.0),
        (&p.eg1_release, 2.0),
        (&p.eg2_hold, 0.0),
        (&p.eg2_attack, 0.2),
        (&p.eg2_decay, 3.5),
        (&p.eg2_sustain, 6.5),
        (&p.eg2_release, 2.5),
        (&p.volume, 7.0),
        (&p.esp_level, 5.0),
        (&p.esp_low, 1.0),
        (&p.esp_high, 9.0),
        (&p.esp_cv, 5.0),
        (&p.esp_thr, 5.0),
    ] {
        assert_linear(param, 0.0, 10.0, default);
    }
    assert_range(&p.wave1, 0, 3, 1);
    assert_range(&p.wave2, 0, 3, 0);
    assert_range(&p.scale1, 0, 3, 2);
    assert_range(&p.scale2, 0, 3, 1);
    for param in [&p.sync, &p.fm, &p.ftype] {
        assert_range(param, false, true, false);
    }
}

#[test]
fn output_panel_parameter_ranges_and_defaults() {
    let p = Ms20Params::default();
    assert_range(&p.voices, 2, 10, 8);
    assert_range(&p.note_priority, 0, 2, 1);
    assert_range(&p.placement, 0, 1, 0);
    assert_linear(&p.entropy, 0.0, 1.0, 0.05);
    assert_linear(&p.spread, 0.0, 1.0, 0.60);
    assert_linear(&p.inner, 0.0, 1.0, 0.0);
    assert_linear(&p.double, 0.0, 100.0, 15.0);
    assert_linear(&p.drive, 0.0, 24.0, 0.0);
    assert_linear(&p.level, -30.0, 12.0, 0.0);
    for param in [&p.poly, &p.retrigger, &p.auto_gain] {
        assert_range(param, false, true, true);
    }
    for param in [&p.unison, &p.doubled, &p.quality_hi] {
        assert_range(param, false, true, false);
    }
}

#[test]
fn arpeggiator_parameter_ranges_and_defaults() {
    let p = Ms20Params::default();
    assert_range(&p.arp_shape, 0, 7, 7);
    assert_range(&p.arp_rate, 0, 8, 5);
    assert_range(&p.arp_steps, 1, 32, 8);
    assert_range(&p.arp_octaves, 1, 4, 1);
    assert_linear(&p.arp_gate, 10.0, 150.0, 65.0);
    assert_linear(&p.arp_swing, 0.0, 60.0, 0.0);
    for param in [
        &p.arp_on,
        &p.arp_auto_steps,
        &p.arp_rests_ties,
        &p.arp_hold,
        &p.arp_pitch_invert,
        &p.arp_pitch_reverse,
        &p.arp_vel_invert,
        &p.arp_vel_reverse,
    ] {
        assert_range(param, false, true, false);
    }
}

#[test]
fn stepped_parameter_display_labels() {
    let p = Ms20Params::default();
    assert_labels(&p.wave1, &["Triangle", "Saw", "Pulse", "Noise"]);
    assert_labels(&p.wave2, &["Saw", "Square", "Pulse", "Ring"]);
    assert_labels(&p.scale1, &["32'", "16'", "8'", "4'"]);
    assert_labels(&p.scale2, &["16'", "8'", "4'", "2'"]);
    assert_labels(&p.note_priority, &["Low", "Last", "High"]);
    assert_labels(&p.placement, &["Even", "Center"]);
    assert_labels(&p.doubled, &["Scatter", "Double"]);
    assert_labels(&p.quality_hi, &["LO", "HI"]);
    assert_labels(&p.arp_rests_ties, &["Skip", "Wait"]);
    assert_labels(
        &p.arp_shape,
        &[
            "UP", "DOWN", "UP/DOWN", "CONVERGE", "DIVERGE", "LOW+UP", "RANDOM", "DRAWN",
        ],
    );
    assert_labels(
        &p.arp_rate,
        &[
            "1/4", "1/8.", "1/8", "1/8T", "1/16.", "1/16", "1/16T", "1/32", "1/32T",
        ],
    );
}

#[test]
fn note_priority_decoding_defaults_to_last() {
    assert_eq!(NotePriority::from_i32(0), NotePriority::Low);
    assert_eq!(NotePriority::from_i32(1), NotePriority::Last);
    assert_eq!(NotePriority::from_i32(2), NotePriority::High);
    assert_eq!(NotePriority::from_i32(-1), NotePriority::Last);
    assert_eq!(NotePriority::from_i32(3), NotePriority::Last);
}

#[test]
fn lfo_slot_ranges_defaults_and_labels() {
    let p = Ms20Params::default();
    for (index, slot) in [&p.lfo1, &p.lfo2, &p.lfo3, &p.lfo4].into_iter().enumerate() {
        assert!(std::ptr::eq(p.lfo_slot(index), slot), "LFO slot {index}");
        assert_range(&slot.on, false, true, true);
        assert_range(&slot.mono, false, true, true);
        for param in [&slot.timed, &slot.cont, &slot.uni, &slot.rev] {
            assert_range(param, false, true, false);
        }
        assert_linear(&slot.shape_cont, 0.0, 1.0, 0.0);
        assert_linear(&slot.phase, 0.0, 360.0, 0.0);
        assert_linear(&slot.fade, 0.0, 1.0, 0.5);
        assert_linear(&slot.rate, 0.0, 1.0, rate_to_travel(2.0));
        assert_range(&slot.wave, 0, 5, 0);
        assert_range(&slot.division, 0, 17, 8);
        assert_range(&slot.mode, 0, 2, 0);
        assert_labels(
            &slot.wave,
            &["TRI", "SHARK", "SAW", "SQUARE", "WIDE", "NARROW"],
        );
        assert_labels(&slot.mode, &["FREE", "RETRIG", "ENV"]);
        assert_labels(
            &slot.division,
            &[
                "4/1", "2/1", "1/1", "1/2D", "1/1T", "1/2", "1/4D", "1/2T", "1/4", "1/8D", "1/4T",
                "1/8", "1/16D", "1/8T", "1/16", "1/32D", "1/16T", "1/32",
            ],
        );
    }
    for mut settings in p.lfo_settings() {
        assert!((settings.rate_hz - 2.0).abs() < 1e-5, "{settings:?}");
        settings.rate_hz = 2.0;
        assert_eq!(settings, LfoSettings::default());
    }
}

#[test]
fn cables_persist_in_order_and_only_changes_bump_generation() {
    let first = Ms20Params::default();
    let cables = &first.cables;
    let initial = cables.generation();
    assert!(cables.snapshot().is_empty());

    let expected = vec![
        SavedCable {
            from: "mg_tri".into(),
            to: "total".into(),
            color_idx: 3,
        },
        SavedCable {
            from: "mg_tri".into(),
            to: "lp_cv".into(),
            color_idx: 5,
        },
    ];
    cables.set_cables(expected.clone());
    assert_eq!(cables.generation(), initial + 1);
    assert_eq!(cables.snapshot(), expected);
    assert_eq!(
        cables.try_matrix(),
        Some((matrix_of(&expected), initial + 1))
    );
    cables.set_cables(expected.clone());
    assert_eq!(cables.generation(), initial + 1);

    let fields = first.serialize_fields();
    assert_eq!(
        serde_json::from_str::<Value>(&fields["cables"]).expect("cable JSON"),
        json!([
            {"from": "mg_tri", "to": "total", "color_idx": 3},
            {"from": "mg_tri", "to": "lp_cv", "color_idx": 5}
        ])
    );
    let restored = Ms20Params::default();
    let initial = restored.cables.generation();
    restored.deserialize_fields(&fields);
    assert_eq!(restored.cables.snapshot(), expected);
    assert_eq!(restored.cables.generation(), initial + 1);
    restored.deserialize_fields(&fields);
    assert_eq!(restored.cables.generation(), initial + 1);

    cables.set_cables(Vec::new());
    restored.deserialize_fields(&first.serialize_fields());
    assert!(restored.cables.snapshot().is_empty());
    assert_eq!(restored.cables.generation(), initial + 2);
}

#[test]
fn cable_try_matrix_returns_none_while_locked() {
    let cables = PersistedCables::default();
    std::thread::scope(|scope| {
        let guard = cables.matrix.lock().expect("matrix lock");
        let (send, receive) = std::sync::mpsc::channel();
        let cables = &cables;
        scope.spawn(move || send.send(cables.try_matrix()));
        let snapshot = receive.recv_timeout(std::time::Duration::from_secs(5));
        drop(guard);
        assert_eq!(snapshot.expect("snapshot must finish while locked"), None);
    });
    assert_eq!(
        cables.try_matrix(),
        Some((matrix_of(&[]), cables.generation()))
    );
}

#[test]
fn lfo_patch_persistence_restores_live_routes_and_clears_stale_slots() {
    use LfoModTarget::{HpCut, JackLpCv, LpCut};

    let first = Ms20Params::default();
    let patch = &first.lfo_patch.patch;
    patch.assign(0, LpCut, -0.5).expect("LFO 1 cutoff route");
    patch.assign(0, JackLpCv, 0.25).expect("LFO 1 jack route");
    patch.assign(3, LpCut, 0.75).expect("LFO 4 cutoff route");
    let fields = first.serialize_fields();
    let saved = json!({"lfos": [
        [{"target": "lp_cut", "depth": -0.5}, {"target": "jack_lp_cv", "depth": 0.25}],
        [],
        [],
        [{"target": "lp_cut", "depth": 0.75}]
    ]});
    assert_eq!(
        serde_json::from_str::<Value>(&fields["lfo_patch"]).expect("LFO JSON"),
        saved
    );

    let restored = Ms20Params::default();
    let live_patch = Arc::clone(&restored.lfo_patch.patch);
    live_patch.assign(1, HpCut, 1.0).expect("old LFO 2 route");
    restored.deserialize_fields(&fields);
    assert_eq!(
        live_patch.modulators_for_target(LpCut),
        [Some(-0.5), None, None, Some(0.75)]
    );
    assert_eq!(live_patch.depth(0, JackLpCv), Some(0.25));
    assert_eq!(live_patch.count(1), 0);
    assert_eq!(
        restored.serialize_fields()["lfo_patch"],
        fields["lfo_patch"]
    );

    let mut partial = fields;
    partial.insert(
        "lfo_patch".into(),
        r#"{"lfos":[[{"target":"hp_cut","depth":0.5}]]}"#.into(),
    );
    restored.deserialize_fields(&partial);
    assert_eq!(live_patch.count(0), 1);
    assert_eq!(live_patch.depth(0, HpCut), Some(0.5));
    assert_eq!(live_patch.count(3), 0);
}
