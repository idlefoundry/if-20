//! Reproducible stock reference stream for tools/compare_stock.py.
use if20_plugin::{
    lfo::{LfoAssign, LfoModTarget, LfoReading, LfoRouting, LFOS},
    midi_learn::learnable_index,
    output_panel::{ActiveDrawer, OutputUiState, SettingsRow},
    panel::{DrawerRenderInput, HitTarget, LedLevels, PanelRenderer, TypedPopover},
    params::Ms20Params,
};
use std::io::{self, Write};

fn main() -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    let params = Ms20Params::default();
    let mut p = PanelRenderer::new();
    let learn = learnable_index("lp_cut").expect("filter");
    let records = arp_contour::Records::default();
    let settings = params.lfo_settings();
    let mut routes = LfoRouting::default();
    routes.to[0][0] = Some(LfoAssign {
        target: LfoModTarget::LpCut,
        depth: 0.7,
    });
    let leds = LedLevels {
        on: 1.,
        mg: 0.93,
        eg: 0.78,
        peak: 1.,
        esptrig: 1.,
    };
    let jack = |id: &str| {
        p.manifest
            .jacks
            .iter()
            .position(|j| j.id == id)
            .expect("socket")
    };
    let pair = (jack("mg_tri"), jack("lp_cv"));
    for drawer in [
        ActiveDrawer::Panel,
        ActiveDrawer::Output,
        ActiveDrawer::Lfo,
        ActiveDrawer::Arp,
    ] {
        p.active_drawer = drawer;
        for state in 0..24 {
            p.wheels = match state {
                1 => [-1., 0.5],
                2 => [1., 1.],
                _ => [0.; 2],
            };
            p.preset_idx = usize::from(state == 3);
            p.preset_modified = state == 4;
            p.save_prompt = (state == 5).then(|| "PATCH".into());
            p.vfd_message = (state == 6).then(|| "CC IN USE".into());
            p.midi_armed = matches!(state, 7 | 8).then_some(learn);
            p.midi_cc[learn] =
                matches!(state, 8 | 9).then_some(plugin_kit_learn::Cc { channel: 0, cc: 74 });
            p.preset_menu_open = matches!(state, 10..=12);
            p.settings_open = state == 12;
            p.settings_rows = vec![SettingsRow {
                label: "BYPASS".into(),
                value: "ON".into(),
                action: true,
            }];
            p.preset_hover = match state {
                11 => Some(HitTarget::PresetItem(2)),
                12 => Some(HitTarget::SettingsRow(0)),
                13 => Some(HitTarget::PresetToggle),
                _ => None,
            };
            p.cables.clear();
            p.next_color_idx = 0;
            if state == 14 {
                assert!(p.toggle_or_connect_jack(pair.0, pair.1));
            }
            p.pending_jack = (state == 15).then_some((pair.0, p.manifest.jacks[pair.1].pos));
            p.lfo_popup = (state == 16).then_some(LfoModTarget::LpCut);
            p.typed_popover = (state == 17).then(|| TypedPopover {
                cx: 900.,
                cy: 500.,
                name: "RATE".into(),
                text: "7".into(),
            });
            let live = state == 18;
            let mut arp = params.arp_values();
            arp.on = live;
            let readings = [LfoReading {
                active: live,
                phase: 0.37,
                value: 0.75,
                fade: 1.,
            }; LFOS];
            let plain = LfoRouting::default();
            let mut input = DrawerRenderInput {
                output: OutputUiState {
                    rev2_active: state == 19,
                    ..Default::default()
                },
                lfo_settings: &settings,
                lfo_readings: &readings,
                lfo_routing: if live || state == 16 { &routes } else { &plain },
                lfo_patch_gen: 1,
                arp_params: &arp,
                arp_records: &records,
                arp_records_gen: 1,
                arp_sequence: Default::default(),
            };
            if live {
                input.output.voice_dots[1] = (0.35, 1.);
                input.output.auto_gain_db = -3.5;
                input.arp_sequence.keys = arp_contour::KeySet([3 << 60, 1]);
                input.arp_sequence.down = input.arp_sequence.keys;
                input.arp_sequence.running = true;
                input.arp_sequence.step = Some(2);
                input.arp_sequence.total = 8;
            }
            p.render(
                |id| match id {
                    "quality_hi" => f32::from(u8::from(state >= 20)),
                    "quality_ultra" => f32::from(u8::from(state == 21)),
                    "poly" | "doubled" | "auto_gain" | "sync" | "fm" | "retrigger"
                        if state == 22 =>
                    {
                        1.
                    }
                    "lp_cut" | "hp_peak" | "spread" if state == 23 => 0.87,
                    _ => params.normalized_by_id(id),
                },
                live,
                if live { leds } else { LedLevels::default() },
                &input,
            );
            for width in [1920, 3840] {
                let h = (p.active_h() * width + 1920) / 3840;
                writeln!(out, "{drawer:?} {state} {width} {h}")?;
                if width == 3840 {
                    out.write_all(&p.frame.data()[..(width * h * 4) as usize])?;
                } else {
                    let mut pixels = vec![0; (width * h) as usize];
                    p.blit_dirty_to_u32(&[[0, 0, 3840, p.active_h()]], &mut pixels, width, h);
                    for px in pixels {
                        out.write_all(&px.to_le_bytes())?;
                    }
                }
            }
        }
    }
    out.flush()
}
