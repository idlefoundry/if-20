use ms20_circuit::{Panel, Trims, circuit, panel::WaveformOne, part::Section};
use ms20_lab::{
    patches::{self, Cable, JACKS, Jack},
    voice,
};

#[test]
fn jack_document_matches_inventory() {
    assert!(include_str!("../../../docs/circuit/panel.md").contains(&patches::jack_table()));
}

#[test]
fn all_35_jacks_and_exactly_nine_drawn_normals_match_typed_nets() {
    let panel = Panel::default();
    let parts = circuit::parts(&Section::ALL, &panel, &Trims::default()).expect("parts");
    let mut ids = std::collections::HashSet::new();
    assert_eq!(JACKS.iter().filter(|j| j.normal.is_some()).count(), 9);
    for jack in JACKS {
        assert!(ids.insert(jack.jack));
        let Some(section) = jack.section else {
            assert_eq!(jack.jack, Jack::J34);
            continue;
        };
        assert!(
            parts
                .iter()
                .any(|p| p.section == section && p.nodes.iter().any(|n| n == jack.net)),
            "{} {}",
            jack.name,
            jack.net
        );
        let contacts: Vec<_> = parts
            .iter()
            .filter(|p| p.section == section && p.refdes == format!("{:?}.normal", jack.jack))
            .collect();
        match jack.normal {
            Some(normal) => {
                assert_eq!(contacts.len(), 1);
                assert!(contacts[0].nodes.contains(&jack.net.to_owned()));
                assert!(contacts[0].nodes.contains(&normal.to_owned()));
            }
            None => assert!(contacts.is_empty()),
        }
    }
}

#[test]
fn inserting_either_cable_end_opens_exactly_its_drawn_normal() {
    let setup = voice::Setup::default();
    let plain = voice::deck(&setup).expect("plain");
    for info in JACKS.iter().filter(|j| j.normal.is_some()) {
        for ends in [[info.jack, Jack::J35], [Jack::J35, info.jack]] {
            let deck = voice::deck_with_cables(&setup, 0.025, &[Cable { ends }]).expect("patched");
            for other in JACKS.iter().filter(|j| j.normal.is_some()) {
                let marker = format!("$ {:?}.normal", other.jack);
                assert!(plain.contains(&marker));
                assert_eq!(
                    deck.contains(&marker),
                    other.jack != info.jack,
                    "{ends:?} {marker}"
                );
            }
            let nodes = ends.map(|j| j.info().net);
            assert!(deck.contains(&format!("{} {} 0.1 $ cable", nodes[0], nodes[1])));
        }
    }
}

#[test]
fn unswitched_jacks_keep_their_permanent_connections_and_no_normal_is_invented() {
    let setup = voice::Setup::default();
    for jack in [Jack::J9, Jack::J15, Jack::J22] {
        let deck = voice::deck_with_cables(&setup, 0.025, &[Cable::new(jack, Jack::J35)])
            .expect("patched");
        assert!(!deck.contains(&format!("{:?}.normal", jack)));
        for normal in JACKS.iter().filter(|j| j.normal.is_some()) {
            assert!(deck.contains(&format!("$ {:?}.normal", normal.jack)));
        }
        assert!(deck.contains("r_eg1_r20 eg1_negative eg1_mvca"));
    }
}

#[test]
fn cables_select_only_reachable_modules_and_noise_selector_is_a_signal_connection() {
    use Jack::*;
    let isolated = [Cable::new(J19, J2)];
    assert_eq!(
        voice::sections(&isolated).expect("sections"),
        voice::SECTIONS
    );
    let connected = [Cable::new(J19, J2), Cable::new(J7, J5), Cable::new(J8, J26)];
    let selected = voice::sections(&connected).expect("sections");
    assert_eq!(selected.len(), 15);
    assert!(selected.contains(&Section::Noise) && selected.contains(&Section::SampleHold));
    assert!(
        !selected.contains(&Section::Wheel)
            && !selected.contains(&Section::ExternalSignalProcessor)
    );
    let mut setup = voice::Setup::default();
    setup.panel.waveform_one = WaveformOne::Noise;
    let deck = voice::deck_with_cables(&setup, 0.025, &[]).expect("noise waveform");
    assert!(deck.contains("v_noise_series noise_junction 0 PWL("));
    assert!(deck.contains("r_noise_r31 "));
    assert!(!deck.contains("r_sh_r10 "));
    let isolated_deck =
        voice::deck_with_cables(&voice::Setup::default(), 0.025, &isolated).expect("disconnected");
    assert!(!isolated_deck.contains("r_patch_") && !isolated_deck.contains("v_noise_series"));
}

#[test]
fn cables_reject_two_plugs_in_a_jack_self_connections_and_excluded_phones() {
    use Jack::*;
    for cables in [
        vec![Cable::new(J3, J4), Cable::new(J3, J6)],
        vec![Cable::new(J4, J4)],
        vec![Cable::new(J34, J13)],
    ] {
        assert!(patches::validate_cables(&cables).is_err());
        assert!(voice::sections(&cables).is_err());
        assert!(voice::deck_with_cables(&voice::Setup::default(), 0.025, &cables).is_err());
    }
}

#[test]
fn manual_patch_data_preserve_drawn_numbers_ranges_cables_and_generic_audio_law() {
    use Jack::*;
    use patches::{AudioLaw, Control::*, DrawnPosition};
    let patches = patches::manual().expect("manual patches");
    assert_eq!(patches.len(), 14);
    assert_eq!(
        patches
            .iter()
            .filter(|p| (30..=39).contains(&p.manual_page))
            .count(),
        10
    );
    for p in &patches {
        p.validate().expect("complete settings");
        assert_eq!(p.knobs.len(), 33);
        let roundtrip: patches::ManualPatch =
            serde_json::from_str(&serde_json::to_string(p).expect("JSON"))
                .expect("settings restored");
        assert_eq!(*p, roundtrip);
    }
    let normal = &patches[0];
    assert_eq!(normal.manual_page, 9);
    assert_eq!(normal.patch.panel.range_one, 2);
    assert_eq!(normal.patch.panel.range_two, 4);
    assert_eq!(normal.patch.panel.master_tune, 0.5);
    assert_eq!(normal.patch.panel.eg2.sustain, 1.0);
    let organ = patches.iter().find(|p| p.id == "organ").expect("organ");
    assert!(organ.reading.contains("figure says +3"));
    assert_eq!(organ.patch.cables, [Cable::new(J33, J26)]);
    let sh = patches.iter().find(|p| p.id == "sample-hold").expect("S/H");
    assert_eq!(
        sh.patch.cables,
        [Cable::new(J19, J2), Cable::new(J7, J5), Cable::new(J8, J26)]
    );
    let ufo = patches.iter().find(|p| p.id == "ufo").expect("UFO");
    assert!(ufo.knobs.iter().any(|k| k.control == MgRate
        && k.drawn
            == DrawnPosition::Range {
                from: 0.,
                to: 5.,
                chosen: 0.
            }));
    assert!(
        patches
            .iter()
            .find(|p| p.id == "horn")
            .expect("horn")
            .knobs
            .iter()
            .any(|k| k.control == LpCutoff
                && k.drawn
                    == DrawnPosition::Range {
                        from: 3.,
                        to: 4.,
                        chosen: 3.5
                    })
    );
    let delayed = patches
        .iter()
        .find(|p| p.id == "delayed-vibrato")
        .expect("MVCA");
    assert_eq!(
        delayed.patch.cables,
        [Cable::new(J3, J10), Cable::new(J16, J4)]
    );
    assert!(
        delayed.knobs.iter().any(
            |k| k.control == Eg1Delay && k.drawn == DrawnPosition::ExampleChoice { chosen: 3. }
        )
    );
    assert_eq!(
        AudioLaw::GenericTwoDecades.fraction(0.).expect("minimum"),
        0.
    );
    assert_eq!(
        AudioLaw::GenericTwoDecades.fraction(10.).expect("maximum"),
        1.
    );
    assert!((AudioLaw::GenericTwoDecades.fraction(5.).expect("middle") - 1. / 11.).abs() < 1e-15);
    assert_eq!(
        LpCutoff
            .electrical(5., AudioLaw::GenericTwoDecades)
            .expect("B pot"),
        0.5
    );
    for bad in [f64::NAN, f64::INFINITY, -0.1, 10.1] {
        assert!(AudioLaw::GenericTwoDecades.fraction(bad).is_err());
        assert!(
            LpCutoff
                .electrical(bad, AudioLaw::GenericTwoDecades)
                .is_err()
        );
    }
    for mutation in 0..5 {
        let mut p = normal.clone();
        match mutation {
            0 => p.patch.panel.eg2.attack = f64::NAN,
            1 => {
                p.knobs.pop();
            }
            2 => p.knobs[0].drawn = DrawnPosition::Number(f64::NAN),
            3 => p.knobs[1] = p.knobs[0].clone(),
            _ => p.patch.panel.range_two = 3,
        }
        assert!(p.validate().is_err());
        assert!(patches::gate_deck(&p).is_err());
    }
}

fn synthetic_patch_plot() -> plugin_kit_spice::Plot {
    let n = 12_501;
    let mut names = vec!["time".into()];
    let mut real = vec![(0..n).map(|i| i as f64 * 2e-6).collect()];
    let normal = patches::manual().expect("patches").remove(0);
    let selected = voice::sections_for_panel(&normal.patch.panel, &[]).expect("sections");
    let mut nets: std::collections::BTreeSet<_> = JACKS
        .iter()
        .filter(|j| j.section.is_some_and(|s| selected.contains(&s)))
        .map(|j| j.net)
        .collect();
    nets.extend(voice::SAVED.iter().copied());
    for net in nets {
        names.push(format!("v({net})"));
        real.push(vec![
            match net {
                "vp" => 15.,
                "vn" => -15.,
                "raw" => 18.,
                _ => 0.,
            };
            n
        ]);
    }
    plugin_kit_spice::Plot {
        name: "synthetic patch transient".into(),
        names,
        real,
        complex: vec![],
    }
}

#[test]
fn patch_gate_rejects_nan_short_missing_auxiliary_and_missing_tools() {
    let normal = patches::manual().expect("patches").remove(0);
    let clean = synthetic_patch_plot();
    patches::validate_gate(&clean, &normal).expect("finite complete vectors");
    for mutation in 0..4 {
        let mut plot = clean.clone();
        let i = plot
            .names
            .iter()
            .position(|n| n == "v(mvca_output)")
            .expect("MVCA vector");
        match mutation {
            0 => plot.real[i][500] = f64::NAN,
            1 => {
                for vector in &mut plot.real {
                    vector.pop();
                }
            }
            2 => plot.names[i] = "missing".into(),
            _ => {
                plot.real[i].pop();
            }
        }
        assert!(
            patches::validate_gate(&plot, &normal).is_err(),
            "mutation {mutation}"
        );
    }
    let root = tempfile::tempdir().expect("run root");
    let ng = plugin_kit_spice::Ngspice {
        path: root.path().join("missing-ngspice"),
        version: plugin_kit_spice::REFERENCE.into(),
    };
    assert!(patches::run_gate(&ng, &normal, &root.path().join("run")).is_err());
}

// Runs ngspice through the Unix child CPU-limit wrapper.
#[cfg(unix)]
#[test]
fn every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start() {
    let Some(ng) = plugin_kit_spice::for_test("all fourteen manual patch gates") else {
        return;
    };
    let root = patch_cache();
    for patch in patches::manual().expect("patches") {
        let deck = patches::gate_deck(&patch).expect("joined deck");
        assert!(deck.contains("PWL(0 5 20m 5 20.01m 0"));
        assert!(deck.contains(voice::OPTIONS));
        assert!(
            !deck.contains("reltol")
                && !deck.contains("trtol")
                && !deck.contains(".ic")
                && !deck.contains("uic")
        );
        let info = patches::run_gate_cached(&ng, &patch, &root)
            .unwrap_or_else(|error| panic!("{}: {error}", patch.id));
        if info["status"] != "complete" {
            panic!(
                "{}: {}; retained at {}",
                patch.id,
                info["error"],
                root.display()
            );
        }
        assert_eq!(info["time_steps"]["reached_seconds"].as_f64(), Some(0.025));
        assert!(
            info["hold_capacitor_volts_at_20_ms"]
                .as_f64()
                .is_some_and(f64::is_finite)
        );
    }
}

/// A deck without its noise source's knots (`aux_blocks::noise_voltage`'s PWL block), or `None`
/// when it has no noise source.
fn without_noise_knots(deck: &str) -> Option<String> {
    let start = deck.find("v_noise_series noise_junction 0 PWL(\n")?;
    let end = start + deck[start..].find("+ )\n")? + "+ )\n".len();
    Some(format!("{}{}", &deck[..start], &deck[end..]))
}

/// Each noise patch's deck hash without the noise knots, and its full hash on glibc 2.35.
/// The seeded Gaussian samples use the C library's transcendentals and are written at full
/// precision. Jammy differs from the archived glibc decks at four knot voltages.
const NOISE_DECK_HASHES: [(&str, &str, &str); 3] = [
    (
        "steam",
        "922ed142523363444a3e1d480eb3f0b64d80f281f3128dc318103f8f61d1fbac",
        "3e6f961e3f7606e88f003650d45f8d1abb4c057bdab9e62a923d998c1ce5964c",
    ),
    (
        "sample-hold",
        "653e23816fa4aa9cca3d3d708d937cfde09ed60d7ec7daff31c7bde6c463a82a",
        "35fc50438e35120d1f9ddac6e962e3821b05baa0e16aa5ba8316974ca2fe1864",
    ),
    (
        "pink-audio",
        "a1983d87344e000b73c8bae56e22c4629db598dab022eddada458244cb83e502",
        "1433850239e649d5f8db287e96f4658aa18dbdd3a97859a121033ede2a6767d0",
    ),
];

#[test]
fn retained_manual_gates_match_current_decks_with_only_inactive_esp_metadata_changed() {
    let results: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../docs/work/patches-gates/results.json"
    ))
    .expect("gate evidence");
    let patches = patches::manual().expect("manual patches");
    assert_eq!(results.len(), patches.len());
    for (patch, result) in patches.iter().zip(results) {
        // These historical gates never connect the ESP. Retain the original
        // settings honestly while checking every other field and exact deck.
        let mut archived = result["patch"].clone();
        let current = serde_json::to_value(patch).expect("patch settings");
        assert!(
            !voice::sections_for_panel(&patch.patch.panel, &patch.patch.cables)
                .expect("sections")
                .contains(&Section::ExternalSignalProcessor)
        );
        for field in ["esp_low_cut", "esp_high_cut"] {
            assert_eq!(archived["patch"]["panel"][field], 0.5);
            assert_eq!(current["patch"]["panel"][field], 10. / 11.);
            archived["patch"]["panel"][field] = current["patch"]["panel"][field].clone();
        }
        assert_eq!(archived, current);
        let deck = patches::gate_deck(patch).expect("deck");
        let full = patches::deck_hash(&deck);
        match without_noise_knots(&deck) {
            None => assert_eq!(result["deck_sha256"], full, "{}", patch.id),
            Some(rest) => {
                let &(_, without_knots, jammy) = NOISE_DECK_HASHES
                    .iter()
                    .find(|(id, ..)| *id == patch.id)
                    .unwrap_or_else(|| {
                        panic!("{}: a noise patch without a retained hash", patch.id)
                    });
                assert_eq!(patches::deck_hash(&rest), without_knots, "{}", patch.id);
                if cfg!(all(target_os = "linux", target_env = "gnu")) {
                    assert!(
                        result["deck_sha256"] == full || full == jammy,
                        "{}: unexpected full deck hash {full}",
                        patch.id
                    );
                }
            }
        }
        assert_eq!(result["status"], "complete");
        assert_eq!(result["duration_seconds"], 0.025);
        assert_eq!(result["ngspice"], "ngspice-47");
        assert_eq!(result["time_steps"]["reached_seconds"], 0.025);
        assert!(
            result["statistics"]["Total analysis time (seconds)"]
                .as_f64()
                .is_some_and(|v| v.is_finite() && v > 0.)
        );
        assert!(
            result["time_steps"]["smallest_steps"][0]["step_seconds"]
                .as_f64()
                .is_some_and(|v| v.is_finite() && v > 0.)
        );
    }
}

#[test]
fn reference_plan_covers_controls_selectors_manual_patches_keyboard_and_button() {
    let text = include_str!("../../../docs/circuit/reference-plan.md");
    let rows: Vec<Vec<_>> = text
        .lines()
        .filter(|l| l.starts_with("| "))
        .map(|l| l.split('|').map(str::trim).collect::<Vec<_>>())
        .filter(|c| c.len() == 8 && c[5] == "L")
        .collect();
    assert_eq!(rows.len(), 88);
    let mut names = std::collections::HashSet::new();
    for row in &rows {
        assert!(names.insert(row[1]));
        assert!(row[4].parse::<usize>().expect("key") <= 36);
        assert_eq!(row[6], "r T_i");
    }
    assert!(
        rows.iter()
            .any(|r| r[1] == "normal" && r[2] == "Default" && r[3] == "normal" && r[4] == "24")
    );
    let manual = patches::manual().expect("manual patches");
    for knob in &manual[0].knobs {
        if matches!(
            knob.control,
            patches::Control::EspGain
                | patches::Control::EspLowCut
                | patches::Control::EspHighCut
                | patches::Control::EspCvAdjust
                | patches::Control::EspThreshold
        ) {
            continue;
        }
        let default = knob
            .control
            .electrical(knob.drawn.chosen(), manual[0].law)
            .expect("default fraction");
        for fraction in [0., 0.5, 1.] {
            if default == fraction {
                continue;
            }
            let change = format!("normal; {:?} = {fraction}", knob.control);
            assert!(
                rows.iter()
                    .any(|r| r[2] == "Control" && r[3] == change && r[4] == "24"),
                "missing {change}"
            );
        }
    }
    for (selector, positions) in [
        ("WaveformOne", vec!["Noise", "Pulse", "Triangle"]),
        ("WaveformTwo", vec!["Ring", "Pulse", "Square"]),
        ("RangeOne", vec!["1", "4", "8"]),
        ("RangeTwo", vec!["1", "2", "8"]),
    ] {
        for value in positions {
            let change = format!("normal; {selector} = {value}");
            assert!(rows.iter().any(|r| r[2] == "Selector" && r[3] == change));
        }
    }
    for patch in manual.iter().skip(1) {
        assert!(rows.iter().any(|r| r[2] == "Manual" && r[3] == patch.id));
    }
    for key in [0, 12, 36] {
        assert!(
            rows.iter()
                .any(|r| r[2] == "Keyboard" && r[3] == "normal" && r[4] == key.to_string())
        );
    }
    for state in [false, true] {
        let change = format!("normal; J31 to J27; button_pressed = {state}");
        assert!(rows.iter().any(|r| r[2] == "Button" && r[3] == change));
    }
}

#[cfg(unix)]
fn patch_cache() -> std::path::PathBuf {
    std::env::var_os("MS20_PATCH_CACHE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/patch-runs")
        })
}

// Runs ngspice through the Unix child CPU-limit wrapper.
#[cfg(unix)]
#[test]
fn a_cache_entry_without_its_finished_record_is_run_again() {
    let Some(ng) = plugin_kit_spice::for_test("an incomplete patch cache entry") else {
        return;
    };
    let patch = patches::manual().expect("patches").remove(0);
    for record in [None, Some(r#"{"status":"running"}"#)] {
        let root = tempfile::tempdir().expect("cache root");
        let work = patches::cache_work(&ng, &patch, root.path()).expect("cache path");
        // As GitHub's Rust cache restored it (the directory, not its files), or as a run cut
        // off before it finished left it.
        std::fs::create_dir(&work).expect("directory");
        if let Some(record) = record {
            std::fs::write(work.join("settings.json"), record).expect("record");
        }
        let info = patches::run_gate_cached(&ng, &patch, root.path())
            .unwrap_or_else(|e| panic!("{record:?}: {e}"));
        assert_eq!(info["status"], "complete", "{record:?}");
    }
}

// Runs ngspice through the Unix child CPU-limit wrapper.
#[cfg(unix)]
#[test]
fn cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool() {
    let Some(ng) = plugin_kit_spice::for_test("cached patch guards") else {
        return;
    };
    let patch = patches::manual().expect("patches").remove(0);
    let cache = patch_cache();
    patches::run_gate_cached(&ng, &patch, &cache).expect("valid source gate");
    let source = patches::cache_work(&ng, &patch, &cache).expect("cache path");
    let temp = tempfile::tempdir().expect("mutation cache");
    let work = patches::cache_work(&ng, &patch, temp.path()).expect("isolated cache path");
    std::fs::create_dir(&work).expect("directory");
    for name in [
        "settings.json",
        "circuit.cir",
        "ngspice.log",
        "plot0.raw",
        "verified.json",
    ] {
        std::fs::copy(source.join(name), work.join(name))
            .expect("copy prior validated native gate");
    }
    patches::run_gate_cached(&ng, &patch, temp.path()).expect("copied cache revalidates");
    for mutation in 0..5 {
        let name = match mutation {
            0 => "circuit.cir",
            1 => "ngspice.log",
            2 | 3 => "plot0.raw",
            _ => "settings.json",
        };
        let path = work.join(name);
        let clean = std::fs::read(&path).expect("original");
        let mut bad = clean.clone();
        match mutation {
            0 => bad[0] = b'X',
            1 => bad.extend_from_slice(b"\nWarning: unknown cached diagnostic\n"),
            2 => {
                bad.truncate(bad.len() - 8);
            }
            3 => {
                let end = bad.len();
                bad[end - 8..].copy_from_slice(&f64::NAN.to_le_bytes());
            }
            _ => {
                let mut info: serde_json::Value = serde_json::from_slice(&bad).expect("settings");
                info["hold_capacitor_volts_at_20_ms"] = serde_json::json!(0.0);
                bad = serde_json::to_vec(&info).expect("mutated settings");
            }
        }
        std::fs::write(&path, bad).expect("mutation");
        assert!(
            patches::run_gate_cached(&ng, &patch, temp.path()).is_err(),
            "mutation {mutation}"
        );
        std::fs::write(path, clean).expect("restore");
    }
    let missing = plugin_kit_spice::Ngspice {
        path: temp.path().join("missing-ngspice"),
        version: ng.version,
    };
    assert!(patches::run_gate_cached(&missing, &patch, temp.path()).is_err());
}

#[test]
fn dial_laws_follow_each_builds_typed_tapers_and_preserve_esp_track_direction() {
    use ms20_circuit::{
        circuit::{Build, Filters, Vca},
        part::{Kind, Taper},
    };
    use patches::{AudioLaw, Control};
    let law = AudioLaw::GenericTwoDecades;
    for filters in [Filters::Korg35, Filters::Klm307] {
        for vca in [Vca::Early, Vca::Klm307] {
            let build = Build {
                filters,
                vca,
                ..Build::DRAWING
            };
            for control in Control::ALL {
                let middle = control
                    .electrical_with(5., law, build)
                    .expect("typed taper");
                let expected = match control.taper(build).expect("taper") {
                    Taper::A => 1. / 11.,
                    Taper::B => {
                        if matches!(control, Control::MasterTune | Control::Interval) {
                            1.
                        } else {
                            0.5
                        }
                    }
                    Taper::C => 10. / 11.,
                    Taper::Measured(_) => panic!("{control:?}: a drawn build prints letters"),
                };
                assert!((middle - expected).abs() < 1e-15, "{control:?} {build:?}");
                for bad in [f64::NAN, f64::INFINITY, 10.1] {
                    assert!(control.electrical_with(bad, law, build).is_err());
                }
            }
            assert_eq!(
                Control::HpMg.taper(build).expect("HP MG"),
                if filters == Filters::Korg35 {
                    Taper::A
                } else {
                    Taper::B
                }
            );
            assert_eq!(
                Control::Volume.taper(build).expect("volume"),
                if vca == Vca::Early {
                    Taper::A
                } else {
                    Taper::B
                }
            );
            let mut panel = Panel::default();
            for control in [Control::EspLowCut, Control::EspHighCut] {
                assert_eq!(control.taper(build).expect("C track"), Taper::C);
                control
                    .set_electrical(
                        &mut panel,
                        control.electrical_with(5., law, build).expect("C midpoint"),
                    )
                    .expect("set");
                assert_eq!(control.electrical_with(0., law, build).expect("min"), 0.);
                assert_eq!(control.electrical_with(10., law, build).expect("max"), 1.);
            }
            let esp = circuit::section_with(
                Section::ExternalSignalProcessor,
                &panel,
                &Trims::default(),
                build,
            )
            .expect("ESP");
            for part in esp
                .iter()
                .filter(|p| p.refdes.starts_with("VR5.") || p.refdes.starts_with("VR6.hp"))
            {
                let Kind::Rheostat { pos, taper, .. } = part.kind else {
                    panic!("track")
                };
                assert_eq!(taper, Taper::C);
                assert!((pos - 1. / 11.).abs() < 1e-15, "opposite track segment");
            }
            for patch in patches::manual().expect("manual patches") {
                let panel = patch.panel_for_build(build).expect("build-specific panel");
                for knob in patch
                    .knobs
                    .iter()
                    .filter(|k| matches!(k.control, Control::Volume | Control::HpMg))
                {
                    let expected = knob
                        .control
                        .electrical_with(knob.drawn.chosen(), law, build)
                        .expect("dial");
                    assert_eq!(
                        if knob.control == Control::Volume {
                            panel.volume
                        } else {
                            panel.high_pass.modulation_depth
                        },
                        expected
                    );
                }
            }
        }
    }
    for bad in [f64::NAN, f64::INFINITY, -0.1, 10.1] {
        assert!(law.reverse_fraction(bad).is_err());
    }
}
