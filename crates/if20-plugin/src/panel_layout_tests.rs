use super::*;
use crate::arp::{hit_test_arp, ArpButton, ArpHit, ArpWell};
use crate::editor::MIN_LOGICAL_W;
use crate::params::Ms20Params;

type Bounds = [f32; 4];

#[derive(Clone, Copy, Debug)]
enum Area {
    Rect(Bounds),
    Disc([f32; 2], f32),
}

impl Area {
    fn centered([x, y]: [f32; 2], w: f32, h: f32) -> Self {
        Self::Rect([x - w / 2.0, y - h / 2.0, x + w / 2.0, y + h / 2.0])
    }

    fn bounds(self) -> Bounds {
        match self {
            Self::Rect(rect) => rect,
            Self::Disc(center, r) => Self::centered(center, 2.0 * r, 2.0 * r).bounds(),
        }
    }

    fn overlaps(self, other: Self) -> bool {
        match (self, other) {
            (Self::Disc([x, y], r), Self::Disc([u, v], s)) => (x - u).hypot(y - v) < r + s,
            (Self::Disc([x, y], r), Self::Rect([l, t, right, b]))
            | (Self::Rect([l, t, right, b]), Self::Disc([x, y], r)) => {
                (x - x.clamp(l, right)).hypot(y - y.clamp(t, b)) < r
            }
            (Self::Rect([l, t, r, b]), Self::Rect([u, v, s, w])) => {
                l < s && u < r && t < w && v < b
            }
        }
    }

    fn samples(self) -> Vec<[f32; 2]> {
        let [l, t, r, b] = self.bounds();
        let (x, y) = ((l + r) / 2.0, (t + b) / 2.0);
        let (dx, dy) = ((r - l) / 2.0 - 1.0, (b - t) / 2.0 - 1.0);
        let mut points = vec![[x, y]];
        for [u, v] in [
            [-1.0_f32, 0.0_f32],
            [1.0, 0.0],
            [0.0, -1.0],
            [0.0, 1.0],
            [-1.0, -1.0],
            [1.0, -1.0],
            [-1.0, 1.0],
            [1.0, 1.0],
        ] {
            // One face pixel inside each edge, including the diagonals of round controls.
            let scale = if matches!(self, Self::Disc(..)) {
                u.hypot(v)
            } else {
                1.0
            };
            points.push([x + u * dx / scale, y + v * dy / scale]);
        }
        points
    }
}

fn assert_inventory<'a>(ids: impl Iterator<Item = &'a str>, expected: &str) {
    let mut actual: Vec<_> = ids.collect();
    let mut expected: Vec<_> = expected.split_whitespace().collect();
    actual.sort_unstable();
    expected.sort_unstable();
    assert_eq!(actual, expected);
}

fn assert_layout<H>(
    panel_width: f32,
    face: Bounds,
    regions: &[(&str, Area, Option<H>)],
    hit_at: impl Fn(f32, f32) -> Option<H>,
) where
    H: std::fmt::Debug + PartialEq,
{
    // Preserve at least 10 logical pixels per dimension at the minimum editor width.
    let min = 10.0 * panel_width / MIN_LOGICAL_W as f32;
    for &(name, area, ref hit) in regions {
        let [l, t, r, b] = area.bounds();
        assert!(
            face[0] <= l && l < r && r <= face[2],
            "{name} horizontal bounds: {area:?}"
        );
        assert!(
            face[1] <= t && t < b && b <= face[3],
            "{name} vertical bounds: {area:?}"
        );
        if hit.is_some() {
            assert!(
                r - l >= min && b - t >= min,
                "{name} is too small: {area:?}"
            );
        }
    }
    for (i, &(name, area, ref expected)) in regions.iter().enumerate() {
        for &(other_name, other, _) in &regions[i + 1..] {
            assert!(!area.overlaps(other), "{name} overlaps {other_name}");
        }
        for [x, y] in area.samples() {
            assert_eq!(
                hit_at(x, y).as_ref(),
                expected.as_ref(),
                "{name} at ({x}, {y})"
            );
        }
    }
}

#[test]
fn main_face_and_output_controls_have_unique_usable_targets() {
    let mut panel = PanelRenderer::new();
    let m = &panel.manifest;
    let o = &panel.output.manifest;
    assert_inventory(m.knobs.iter().map(|k| k.id.as_str()),
        "wave1 pw scale1 porta wave2 pitch scale2 tune lvl1 lvl2 fm_mg fm_eg1 hp_cut hp_peak hp_mg hp_eg2
         lp_cut lp_peak lp_mg lp_eg2 mg_wave mg_freq eg1_delay eg1_attack eg1_release eg2_hold eg2_attack
         eg2_decay eg2_sustain eg2_release volume esp_level esp_low esp_high esp_cv esp_thr
         voices entropy spread inner double drive level");
    assert_inventory(
        m.switches.iter().map(|s| s.id.as_str()),
        "sync fm ftype retrigger",
    );
    assert_inventory(m.jacks.iter().map(|j| j.id.as_str()),
        "total freq ext_in hp_cv lp_cv init_gain sig_out phones pwm_in mg_tri eg1_out eg2_out eg2_rev vtrig
         hzv_in kbd_cv sh_clock mg_sq eg1_rev vca_cv eg1_trig strig voct_in trig_out sh_in sh_out vca_in
         vca_out pink white trigsw_out esp_in esp_amp esp_bpf esp_cvout esp_env esp_trig");
    assert_inventory(o.buttons.iter().map(|b| b.id.as_str()),
        "mode_mono mode_poly mode_unison prio_low prio_last prio_high st_scatter st_double pl_even pl_center auto_gain");
    assert_inventory(
        o.readouts.iter().map(|r| r.id.as_str()),
        "voices entropy spread inner double auto_gain drive level",
    );

    let width = m.face.w as f32;
    let output_y = panel.output_y as f32;
    let mut main = vec![(
        "TRIG SW",
        Area::Disc(m.trig_sw.pos, m.trig_sw.hit_r),
        Some(HitTarget::Trig),
    )];
    let mut output = vec![("stereo scope", Area::Rect(o.stereo_scope), None)];
    for (i, k) in m.knobs.iter().enumerate() {
        let drawer = if matches!(
            k.id.as_str(),
            "voices" | "entropy" | "spread" | "inner" | "double" | "drive" | "level"
        ) {
            &mut output
        } else {
            &mut main
        };
        drawer.push((&k.id, Area::Disc(k.pos, k.hit_r), Some(HitTarget::Knob(i))));
    }
    for (i, s) in m.switches.iter().enumerate() {
        let drawer = if s.id == "retrigger" {
            &mut output
        } else {
            &mut main
        };
        drawer.push((
            &s.id,
            Area::centered(s.pos, s.hit_w, s.hit_h),
            Some(HitTarget::Switch(i)),
        ));
    }
    for (i, j) in m.jacks.iter().enumerate() {
        main.push((&j.id, Area::Disc(j.pos, j.hit_r), Some(HitTarget::Jack(i))));
    }
    for (i, b) in o.buttons.iter().enumerate() {
        output.push((
            &b.id,
            Area::centered(b.pos, b.w, b.h),
            Some(HitTarget::OutputButton(i)),
        ));
    }
    for readout in &o.readouts {
        output.push((&readout.id, Area::Rect(readout.rect), None));
    }
    // Fixed text on the shipped Output face. These bands reserve the positions specified
    // by art/blender/build_output_panel.py even if a manifest control moves later.
    for (name, x, y, w) in [
        ("PRIORITY", 280.0, 176.0, 144.0),
        ("MODE", 735.0, 176.0, 84.0),
        ("RETRIGGER", 280.0, 442.0, 160.0),
        ("VOICES PLAYED AS", 1555.0, 162.0, 262.0),
        ("PLACEMENT", 2285.0, 162.0, 160.0),
        ("WHERE THE VOICES SOUND", 1938.0, 668.0, 360.0),
        ("AUTO GAIN", 2965.0, 176.0, 146.0),
        ("REV 1/2 LEVEL MATCHED", 3510.0, 248.0, 284.0),
    ] {
        output.push((name, Area::centered([x, y + output_y], w, 28.0), None));
    }
    let main_bounds = [0.0, 0.0, width, panel.main_face_h as f32];
    assert_layout(width, main_bounds, &main, |x, y| panel.hit_test(x, y));
    assert_layout(
        width,
        [0.0, output_y, width, panel.active_h() as f32],
        &output,
        |x, y| panel.hit_test(x, y),
    );

    for drawer in [ActiveDrawer::Panel, ActiveDrawer::Lfo, ActiveDrawer::Arp] {
        panel.active_drawer = drawer;
        assert_layout(width, main_bounds, &main, |x, y| panel.hit_test(x, y));
        for &(_, area, expected) in &output {
            if let Some(expected) = expected {
                let [x, y] = area.samples()[0];
                assert_ne!(
                    panel.hit_test(x, y),
                    Some(expected),
                    "hidden Output control in {drawer:?}"
                );
            }
        }
    }
}

#[test]
fn rail_controls_remain_reachable_in_each_drawer() {
    let mut panel = PanelRenderer::new();
    let b = &panel.output.manifest.bar;
    let rail = panel.rail_rects();
    let regions = [
        ("previous preset", b.prev, HitTarget::PresetPrev),
        ("next preset", b.next, HitTarget::PresetNext),
        ("preset display", b.preset_box, HitTarget::PresetToggle),
        ("clear cables", b.clear_btn, HitTarget::PresetClearCables),
        ("LO", rail.quality_lo, HitTarget::QualityLo),
        ("HI", rail.quality_hi, HitTarget::QualityHi),
        ("SAVE", rail.save, HitTarget::PresetSave),
        ("PANEL", b.tab_panel, HitTarget::TabPanel),
        ("OUTPUT", b.tab_output, HitTarget::TabOutput),
        ("LFO", b.tab_lfo, HitTarget::TabLfo),
        ("ARP", b.tab_arp, HitTarget::TabArp),
    ]
    .map(|(name, rect, hit)| (name, Area::Rect(rect), Some(hit)));
    for drawer in [
        ActiveDrawer::Panel,
        ActiveDrawer::Output,
        ActiveDrawer::Lfo,
        ActiveDrawer::Arp,
    ] {
        panel.active_drawer = drawer;
        let (w, h) = (panel.manifest.face.w as f32, panel.active_h() as f32);
        assert_layout(w, panel.preset_bar_bounds(), &regions, |x, y| {
            panel.hit_test(x, y)
        });
        assert_eq!(
            panel.hit_test(w - 12.0, h - 12.0),
            Some(HitTarget::ResizeGrip)
        );
    }
}

#[test]
fn lfo_bays_keep_controls_and_display_targets_separate() {
    let mut panel = PanelRenderer::new();
    panel.active_drawer = ActiveDrawer::Lfo;
    assert_eq!(panel.lfo.manifest.lfos.len(), LFOS);
    let mut seen = Vec::new();
    for (i, bay) in panel.lfo.manifest.lfos.iter().enumerate() {
        assert_eq!(bay.index, i);
        let prefix = format!("lfo{}_", i + 1);
        let ids = bay
            .knobs
            .iter()
            .map(|k| k.id.as_str())
            .chain(bay.buttons.iter().map(|b| b.id.as_str()));
        assert_inventory(
            ids.map(|id| id.strip_prefix(&prefix).expect("LFO control ID prefix")),
            "wave rate phase fade mode_free mode_retrig mode_env mono uni rev cont on sync",
        );
        assert_eq!(bay.jack.id, format!("{prefix}out"));
        let mut regions = vec![
            (
                bay.jack.id.as_str(),
                Area::Disc(bay.jack.pos, bay.jack.hit_r),
                Some(LfoHit::Jack(i)),
            ),
            ("CRT", Area::Rect(bay.screen), Some(LfoHit::Screen(i))),
            (
                "MODULATES display",
                Area::Rect(bay.modulates),
                Some(LfoHit::Modulates(i)),
            ),
        ];
        for k in &bay.knobs {
            regions.push((
                &k.id,
                Area::Disc(k.pos, k.hit_r),
                Some(LfoHit::Knob {
                    lfo: i,
                    kind: k.knob_kind(),
                }),
            ));
        }
        for b in &bay.buttons {
            regions.push((
                &b.id,
                Area::centered(b.pos, b.w + 6.0, b.h + 6.0),
                Some(LfoHit::Button {
                    lfo: i,
                    kind: b.button_kind(),
                }),
            ));
        }
        for &(name, _, hit) in &regions {
            assert!(!seen.contains(&hit), "duplicate LFO action for {name}");
            seen.push(hit);
        }
        // The separate OUT and MODULATES silkscreen captions sit above their targets.
        let caption_y = panel.output_y as f32 + 629.0;
        let modulates_x = (bay.modulates[0] + bay.modulates[2]) / 2.0;
        regions.extend([
            (
                "OUT caption",
                Area::centered([bay.jack.pos[0], caption_y], 60.0, 26.0),
                None,
            ),
            (
                "MODULATES caption",
                Area::centered([modulates_x, caption_y], 152.0, 26.0),
                None,
            ),
        ]);
        assert_layout(
            panel.manifest.face.w as f32,
            bay.bay,
            &regions,
            |x, y| match panel.hit_test(x, y) {
                Some(HitTarget::Lfo(hit)) => Some(hit),
                None => None,
                other => panic!("unexpected panel target over LFO bay {i}: {other:?}"),
            },
        );
    }
}

#[test]
fn arp_controls_leave_the_caption_strip_and_displays_clear() {
    let mut panel = PanelRenderer::new();
    panel.active_drawer = ActiveDrawer::Arp;
    let m = &panel.arp.manifest;
    assert_inventory(
        m.buttons.iter().map(|b| b.id.as_str()),
        "on layer_pitch layer_velocity draw invert reverse auto skip wait hold",
    );
    assert_inventory(
        m.wells.iter().map(|w| w.id.as_str()),
        "shape octaves rate steps gate swing pattern loop",
    );
    let params = Ms20Params::default().arp_values();
    let records = arp_contour::Records::default();
    let model = ArpModel {
        params: &params,
        records: &records,
        sequence: Default::default(),
    };
    let hit = |x, y| {
        let y = y + panel.arp_ui.origin[1];
        assert_eq!(panel.hit_test(x, y), Some(HitTarget::ArpArea));
        hit_test_arp(&panel.arp_ui, &panel.arp, &model, x, y)
    };
    let mut regions: Vec<_> = m
        .buttons
        .iter()
        .map(|b| {
            (
                b.id.as_str(),
                Area::centered(b.pos, b.w, b.h),
                Some(ArpHit::Button(
                    ArpButton::from_id(&b.id).expect("known Arp button"),
                )),
            )
        })
        .collect();
    for w in &m.wells {
        let well = ArpWell::from_id(&w.id).expect("known Arp well");
        let [l, t, r, b] = w.rect;
        let mid = (l + r) / 2.0;
        if well == ArpWell::Loop {
            regions.push((&w.id, Area::Rect(w.rect), None));
        } else {
            regions.push((
                &w.id,
                Area::Rect([l, t, mid, b]),
                Some(ArpHit::Well { well, right: false }),
            ));
            regions.push((
                &w.id,
                Area::Rect([mid, t, r, b]),
                Some(ArpHit::Well { well, right: true }),
            ));
        }
    }
    // The well and group labels are baked into the top strip of the shipped plate.
    regions.push((
        "silkscreen caption strip",
        Area::Rect([240.0, 56.0, 3676.0, 94.0]),
        None,
    ));
    assert_layout(panel.manifest.face.w as f32, m.border, &regions, hit);
    for &(name, area, _) in &regions {
        for (display, rect) in [("contour display", m.display), ("step tiles", m.steps)] {
            assert!(
                !area.overlaps(Area::Rect(rect)),
                "{name} overlaps {display}"
            );
        }
    }
    let [l, t, r, b] = m.display;
    let [pl, pt, pr, pb] = m.plot;
    let legend_y = m.legend_y.expect("reserved Arp legend strip");
    assert!(l <= pl && pl < pr && pr <= r && t < pt && pt < pb && pb <= b);
    assert!(
        legend_y - 9.0 > t && legend_y + 9.0 < pt,
        "Arp legends clip the plot or display edge"
    );
    assert!(b < m.steps[1], "contour display overlaps step tiles");
    let x = (pl + pr) / 2.0;
    assert!(matches!(
        hit(x, (pt + pb) / 2.0),
        Some(ArpHit::Plot(_) | ArpHit::Point(_))
    ));
    assert!(matches!(
        hit(x, (m.steps[1] + m.steps[3]) / 2.0),
        Some(ArpHit::Step(_))
    ));
}

#[test]
fn pointer_outside_the_active_face_has_no_target() {
    let mut panel = PanelRenderer::new();
    for drawer in [
        ActiveDrawer::Panel,
        ActiveDrawer::Output,
        ActiveDrawer::Lfo,
        ActiveDrawer::Arp,
    ] {
        panel.active_drawer = drawer;
        let (w, h) = (panel.manifest.face.w as f32, panel.active_h() as f32);
        for [x, y] in [
            [w + 1.0, h - 12.0],
            [-1.0, h - 12.0],
            [w / 2.0, h + 1.0],
            [w / 2.0, -1.0],
        ] {
            assert_eq!(
                panel.hit_test(x, y),
                None,
                "{drawer:?} outside the face at ({x}, {y})"
            );
        }
    }
}
