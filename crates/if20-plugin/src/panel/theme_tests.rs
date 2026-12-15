use super::*;
use crate::params::{Ms20Params, WAVE3_IDS};
use crate::settings_card::{Effect, Page, RowAction, SettingsCard};
use nih_plug::prelude::{Param, Params};
use std::collections::BTreeSet;
use tests::DrawerFixture;

fn center([x, y, r, b]: [f32; 4]) -> [f32; 2] {
    [(x + r) * 0.5, (y + b) * 0.5]
}

#[test]
fn animated_browser_has_one_save_target_and_no_orphan_footer() {
    let mut p = PanelRenderer::new();
    p.set_user_presets(
        (0..crate::output_panel::MENU_ROWS)
            .map(|i| UserPresetSummary {
                name: format!("Preset {i}"),
                ..Default::default()
            })
            .collect(),
    );
    p.preset_menu_open = true;
    for theme in wave4::THEMES {
        p.set_theme(theme.id);
        for drawer in [
            ActiveDrawer::Panel,
            ActiveDrawer::Output,
            ActiveDrawer::Lfo,
            ActiveDrawer::Arp,
        ] {
            p.active_drawer = drawer;
            let layout = p.preset_menu_layout();
            let hit = |rect| {
                let [x, y] = center(rect);
                p.hit_test(x, y)
            };
            assert_eq!(hit(p.rail_rects().save), Some(HitTarget::PresetSave));
            assert_eq!(
                hit(layout.save_footer_rect()),
                Some(HitTarget::UserPresetItem(layout.rows - 1)),
                "{} {drawer:?}",
                theme.id
            );
            assert_eq!(layout.max_user_scroll(layout.rows), 0);
        }
    }
}

fn check_hit(p: &PanelRenderer, [x, y]: [f32; 2], target: HitTarget) {
    assert_eq!(
        p.hit_test(x, y),
        Some(target),
        "{:?} at {x}, {y}",
        p.active_drawer
    );
}

// A painted legend must have real hardware over the bare plate at its hit point.
// Compare a neighbourhood since the centre of a pointer may be transparent.
fn check_paint(p: &PanelRenderer, plate: &Pixmap, offset: u32, [x, y]: [f32; 2], label: &str) {
    let (x, y) = (x.round() as u32, y.round() as u32);
    assert!(
        !label.is_empty()
            && y >= offset + 12
            && y + 12 < p.active_h()
            && x >= 12
            && x + 12 < plate.width(),
        "{label} at {x}, {y}"
    );
    let painted = (y - 12..y + 12).any(|row| {
        let i = (row * plate.width() + x - 12) as usize;
        let j = i - (offset * plate.width()) as usize;
        p.frame.pixels()[i..i + 24] != plate.pixels()[j..j + 24]
    });
    assert!(painted, "orphan label {label} at {x}, {y}");
}

#[test]
fn animated_controls_have_no_orphan_labels_or_hidden_drawer_hits() {
    use ActiveDrawer::*;
    let params = Ms20Params::default();
    let fx = DrawerFixture::new(&params);
    let mut p = PanelRenderer::new();
    for t in wave4::THEMES {
        p.set_theme(t.id);
        let pack = p.wave.clone().unwrap();
        for drawer in [Output, Panel, Lfo, Arp] {
            p.active_drawer = drawer;
            p.invalidate_all();
            p.render_dirty(
                |id| params.normalized_by_id(id),
                false,
                LedLevels::default(),
                &fx.input(),
            );
            let control = |pos: [f32; 2], hit, id: &str| {
                if pos[1] < p.output_y as f32 || drawer == Output {
                    check_hit(&p, pos, hit);
                    // A sliding switch paints its moving thumb at one end of the slot.
                    let mut probe = pos;
                    if let HitTarget::Switch(i) = hit {
                        let sw = &p.manifest.switches[i];
                        if pack.native() && sw.hit_w > sw.hit_h {
                            let end = if params.normalized_by_id(&sw.id) >= 0.5 {
                                1.
                            } else {
                                -1.
                            };
                            probe[0] += end * sw.hit_w * 0.25;
                        }
                    }
                    check_paint(&p, &pack.plate, 0, probe, id);
                } else {
                    assert_ne!(p.hit_test(pos[0], pos[1]), Some(hit), "{id}");
                }
            };
            for (i, k) in p.manifest.knobs.iter().enumerate() {
                control(k.pos, HitTarget::Knob(i), &k.name);
            }
            for (i, s) in p.manifest.switches.iter().enumerate() {
                control(s.pos, HitTarget::Switch(i), &s.name);
            }
            check_hit(&p, p.manifest.trig_sw.pos, HitTarget::Trig);
            assert_eq!(p.manifest.jacks.len(), 37);
            for (i, j) in p.manifest.jacks.iter().enumerate() {
                check_hit(&p, j.pos, HitTarget::Jack(i));
            }
            if drawer == Lfo {
                let plate = pack.lfo_plate(&p.lfo);
                for bay in &p.lfo.manifest.lfos {
                    for k in &bay.knobs {
                        check_paint(&p, plate, p.output_y, k.pos, &k.name);
                    }
                    for b in &bay.buttons {
                        check_paint(&p, plate, p.output_y, b.pos, &b.label);
                    }
                }
            }
            if drawer == Arp {
                let plate = pack.arp_plate(&p.arp.face);
                for b in &p.arp.manifest.buttons {
                    check_paint(
                        &p,
                        plate,
                        p.output_y,
                        [b.pos[0], b.pos[1] + p.arp_ui.origin[1]],
                        &b.label,
                    );
                }
            }
        }
    }
}

#[derive(Default)]
struct Homes(BTreeSet<String>);
impl Homes {
    fn add(&mut self, id: &str) {
        assert!(self.0.insert(id.into()), "duplicate control for {id}");
    }

    fn cabinet(&mut self, p: &PanelRenderer) {
        for k in &p.manifest.knobs {
            self.add(&k.id);
        }
        for s in &p.manifest.switches {
            self.add(&s.id);
        }
        let rail = p.rail_rects();
        check_hit(p, center(rail.quality_lo), HitTarget::QualityLo);
        check_hit(p, center(rail.quality_hi), HitTarget::QualityHi);
        self.add("quality_hi");
        self.add("quality_ultra");
        // Multiple stops of a selector share a home. A repeated stop is a duplicate.
        let mut stops = BTreeSet::new();
        for (i, b) in p.output.manifest.buttons.iter().enumerate() {
            check_hit(p, b.pos, HitTarget::OutputButton(i));
            assert!(stops.insert(&b.id));
            let id = output_button_param_id(&b.id).unwrap();
            if !matches!(
                b.id.as_str(),
                "mode_poly" | "prio_last" | "prio_high" | "st_double" | "pl_center"
            ) {
                self.add(id);
            }
        }
        assert_eq!(stops.len(), 11);
    }

    fn lfos(&mut self, p: &PanelRenderer) {
        for bay in &p.lfo.manifest.lfos {
            let lfo = bay.index;
            let mut add = |id: &str| self.add(&format!("lfo{}__{id}", lfo + 1));
            check_hit(p, bay.jack.pos, HitTarget::Lfo(LfoHit::Jack(lfo)));
            for k in &bay.knobs {
                check_hit(
                    p,
                    k.pos,
                    HitTarget::Lfo(LfoHit::Knob {
                        lfo,
                        kind: k.knob_kind(),
                    }),
                );
                add(&k.kind);
                // Wave and Rate switch their parameter in continuous and synced modes.
                match k.kind.as_str() {
                    "wave" => add("shape_cont"),
                    "rate" => add("division"),
                    _ => {}
                }
            }
            let mut modes = BTreeSet::new();
            for b in &bay.buttons {
                check_hit(
                    p,
                    b.pos,
                    HitTarget::Lfo(LfoHit::Button {
                        lfo,
                        kind: b.button_kind(),
                    }),
                );
                match b.kind.as_str() {
                    "sync" => add("timed"),
                    "mode" => {
                        assert!(modes.insert(b.label.as_str()));
                    }
                    other => add(other),
                }
            }
            assert_eq!(modes, BTreeSet::from(["FREE", "RETRIG", "ENV"]));
            add("mode");
        }
    }

    fn arp(&mut self, p: &mut PanelRenderer, fx: &DrawerFixture) {
        use crate::arp::{
            hit_test_arp, on_arp_pointer_down, ArpAction, ArpButton, ArpHit, ArpLayer, ArpModel,
            ArpWell,
        };
        let input = fx.input();
        let model = ArpModel {
            params: input.arp_params,
            records: input.arp_records,
            sequence: input.arp_sequence,
        };
        let dy = p.arp_ui.origin[1];
        let mut ids = BTreeSet::new();
        for &(button, i) in &p.arp.buttons {
            let b = &p.arp.manifest.buttons[i];
            assert!(ids.insert(&b.id));
            let [x, y] = [b.pos[0], b.pos[1] + dy];
            check_hit(p, [x, y], HitTarget::ArpArea);
            assert_eq!(
                hit_test_arp(&p.arp_ui, &p.arp, &model, x, y),
                Some(ArpHit::Button(button))
            );
            for layer in [ArpLayer::Pitch, ArpLayer::Velocity] {
                p.arp_ui.layer = layer;
                let action =
                    on_arp_pointer_down(&mut p.arp_ui, &p.arp, &model, x, y, Default::default())
                        .unwrap();
                // Only Invert and Reverse edit separate parameters on the two layers.
                if layer == ArpLayer::Velocity
                    && !matches!(button, ArpButton::Invert | ArpButton::Reverse)
                {
                    continue;
                }
                match action {
                    ArpAction::ToggleParam(param) => self.add(param.id()),
                    ArpAction::SetParam { param, .. } if button == ArpButton::Skip => {
                        self.add(param.id())
                    }
                    _ => {}
                }
            }
        }
        assert_eq!(ids.len(), p.arp.manifest.buttons.len());
        for &(well, i) in &p.arp.wells {
            let spec = &p.arp.manifest.wells[i];
            if well == ArpWell::Loop {
                continue;
            }
            let [x, y] = center(spec.rect);
            check_hit(p, [x, y + dy], HitTarget::ArpArea);
            assert!(
                matches!(hit_test_arp(&p.arp_ui,&p.arp,&model,x,y+dy),Some(ArpHit::Well{well:w,..}) if w==well)
            );
            if let Some(param) = well.param() {
                self.add(param.id());
            }
        }
    }

    fn settings(&mut self, p: &mut PanelRenderer, card: &mut SettingsCard, params: &Ms20Params) {
        p.preset_menu_open = true;
        p.settings_open = true;
        for page in [Page::Main, Page::Macros, Page::Expression] {
            card.page = page;
            card.read_performance(params);
            p.settings_rows = card.panel_rows();
            let rows = card.rows();
            assert_eq!(
                p.settings_rows.len(),
                rows.len(),
                "truncated controls on {page:?}"
            );
            if page == Page::Main {
                for subpage in [Page::Macros, Page::Expression] {
                    assert!(rows.iter().any(|r| r.1 == Some(RowAction::Open(subpage))));
                }
            }
            for (i, (row, action)) in rows.into_iter().enumerate() {
                if !row.action {
                    assert!(action.is_none());
                    continue;
                }
                assert!(!row.label.is_empty() && !row.value.is_empty());
                let rect = crate::output_panel::settings_row_rect(&p.preset_menu_layout(), i);
                check_hit(p, center(rect), HitTarget::SettingsRow(i));
                match action.unwrap() {
                    RowAction::Expression(j) => {
                        let id = WAVE3_IDS[j];
                        let (control, step) = params.expression_controls()[j];
                        assert!(params
                            .param_map()
                            .iter()
                            .any(|(name, ptr, _)| name == id && *ptr == control.as_ptr()));
                        assert_eq!(row.value, control.to_string().to_uppercase());
                        assert!(
                            control.preview_normalized(control.value() + step)
                                > control.preview_normalized(control.value() - step)
                        );
                        for direction in [-1, 1] {
                            assert_eq!(
                                card.activate(i, direction).effect,
                                Some(Effect::AdjustExpression(j, direction as f32))
                            );
                        }
                        self.add(id);
                    }
                    RowAction::Macro(j) => self.add(&format!("macro{}", j + 1)),
                    RowAction::Bypass => {
                        assert_eq!(card.activate(i, 1).effect, Some(Effect::ToggleBypass));
                        self.add("bypass");
                    }
                    _ => {}
                }
            }
        }
        p.settings_open = false;
        p.preset_menu_open = false;
    }
}

#[test]
fn animated_skins_have_one_interactive_home_per_registered_parameter() {
    let mut p = PanelRenderer::new();
    let params = Ms20Params::default();
    let registered: BTreeSet<_> = params
        .param_map()
        .into_iter()
        .map(|(id, _, _)| id)
        .collect();
    let fx = DrawerFixture::new(&params);
    let path = std::env::temp_dir().join(format!("if20-layout-{}", std::process::id()));
    let mut card = SettingsCard::load_from(&path.join("settings.toml"), &path.join("skins")).0;
    for t in wave4::THEMES {
        p.set_theme(t.id);
        card.skin = card.discovery.resolve(t.id).0;
        let mut homes = Homes::default();
        p.active_drawer = ActiveDrawer::Output;
        homes.cabinet(&p);
        p.active_drawer = ActiveDrawer::Lfo;
        homes.lfos(&p);
        p.active_drawer = ActiveDrawer::Arp;
        homes.arp(&mut p, &fx);
        homes.settings(&mut p, &mut card, &params);
        assert_eq!(homes.0, registered, "{}", t.id);
    }
}
