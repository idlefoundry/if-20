#![allow(clippy::field_reassign_with_default, clippy::too_many_arguments)]
//! 1970s Korg MS-20 4K Cycles Preset/Tab Rail & Output/Voices/Stereo Expansion Panel.
//!
//! Coordinates live in 4K space (`3840 px` wide):
//! - Main MS-20 faceplate: `y = 0 .. 1245`
//! - Preset & Tab steel rail (`bar-3d.png`): `y = 1245 .. 1361` (`BAR_H = 116`)
//! - Output / Voices / Stereo panel (`output-face-3d.png`): `y = 1361 .. 1901` (`OUTPUT_H = 540`)

use std::collections::HashMap;

use plugin_kit_stereo::place::{pair_at, voice_at, Placement, ALONE};
use serde::Deserialize;
use tiny_skia::{
    BlendMode, Color, LineCap, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform,
};

use crate::panel::{
    draw_chevron, draw_text_5x7_centered, fill_rrect, slice_atlas, stroke_rrect, HitTarget,
    KnobSpec, SpriteMeta, SwitchSpec,
};

pub const OUTPUT_MANIFEST_JSON: &str = include_str!("../vst-pack/output-manifest.json");
pub const BAR_PNG: &[u8] = include_bytes!("../vst-pack/bar-3d.png");
pub const OUTPUT_FACE_PNG: &[u8] = include_bytes!("../vst-pack/output-face-3d.png");
pub const ILLUM_BTN_PNG: &[u8] = include_bytes!("../vst-pack/illum-btn-atlas.png");
pub const ILLUM_BTN_SM_PNG: &[u8] = include_bytes!("../vst-pack/illum-btn-sm-atlas.png");

#[derive(Debug, Deserialize)]
pub struct OutputFaceSpec {
    pub w: u32,
    pub h: u32,
    pub bar_h: u32,
}

#[derive(Debug, Deserialize)]
pub struct OutputButtonSpec {
    pub id: String,
    pub label: String,
    pub pos: [f32; 2],
    pub w: f32,
    pub h: f32,
    pub small: bool,
}

#[derive(Debug, Deserialize)]
pub struct OutputReadoutSpec {
    pub id: String,
    pub rect: [f32; 4],
    pub unit: String,
}

/// Which lower hardware expansion drawer is currently open (matches CA-72 / Olifant tabs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u32)]
pub enum ActiveDrawer {
    Panel = 0,
    #[default]
    Output = 1,
    Lfo = 2,
    Arp = 3,
}

impl ActiveDrawer {
    pub fn from_u32(v: u32) -> Self {
        match v {
            0 => Self::Panel,
            2 => Self::Lfo,
            3 => Self::Arp,
            _ => Self::Output,
        }
    }

    pub fn is_open(self) -> bool {
        self != Self::Panel
    }
}

#[derive(Debug, Deserialize)]
pub struct BarRects {
    pub prev: [f32; 4],
    pub next: [f32; 4],
    pub preset_box: [f32; 4],
    pub clear_btn: [f32; 4],
    pub tab_panel: [f32; 4],
    pub tab_output: [f32; 4],
    pub tab_lfo: [f32; 4],
    pub tab_arp: [f32; 4],
}

#[derive(Debug, Deserialize)]
pub struct OutputManifest {
    pub face: OutputFaceSpec,
    pub knobs: Vec<KnobSpec>,
    pub buttons: Vec<OutputButtonSpec>,
    pub switches: Vec<SwitchSpec>,
    pub readouts: Vec<OutputReadoutSpec>,
    pub stereo_scope: [f32; 4],
    pub bar: BarRects,
    pub sprites: HashMap<String, SpriteMeta>,
}

/// Real-time audio-to-UI telemetry for the Output / Voices / Stereo panel.
#[derive(Clone, Copy, Debug)]
pub struct OutputUiState {
    pub auto_gain_db: f32,
    /// Up to 20 active voice slots: `(pan in -1.0..=1.0, brightness in 0.0..=1.0)`.
    pub voice_dots: [(f32, f32); 20],
    pub rev2_active: bool,
}

impl Default for OutputUiState {
    fn default() -> Self {
        Self {
            auto_gain_db: 0.0,
            voice_dots: [(0.0, 0.0); 20],
            rev2_active: false,
        }
    }
}

pub struct OutputAssets {
    pub manifest: OutputManifest,
    pub illum_btn: Vec<Pixmap>,
    pub illum_btn_sm: Vec<Pixmap>,
    pub btn_anchor: [f32; 2],
    pub btn_sm_anchor: [f32; 2],
}

impl OutputAssets {
    /// Loads `output-manifest.json`, composites the 3-tier static chassis (`face` + `bar` + `output`),
    /// and returns the stacked `3840x1901` base plate plus button sprite atlases.
    pub fn load_and_stack(main_face: &Pixmap) -> (Self, Pixmap, u32, u32, u32) {
        let mut manifest: OutputManifest =
            serde_json::from_str(OUTPUT_MANIFEST_JSON).expect("output-manifest.json");
        let bar_pix = Pixmap::decode_png(BAR_PNG).expect("bar-3d.png");
        let out_pix = Pixmap::decode_png(OUTPUT_FACE_PNG).expect("output-face-3d.png");

        let fw = main_face.width();
        let main_h = main_face.height();
        let bar_h = bar_pix.height();
        let out_h = out_pix.height();
        let bar_y = main_h;
        let out_y = main_h + bar_h;
        let total_h = out_y + out_h;

        // Stack all three 4K Cycles plates vertically into one unified base Pixmap
        let mut stacked = Pixmap::new(fw, total_h).expect("stacked 4K plate");
        let over = PixmapPaint {
            blend_mode: BlendMode::SourceOver,
            ..PixmapPaint::default()
        };
        stacked.draw_pixmap(0, 0, main_face.as_ref(), &over, Transform::identity(), None);
        stacked.draw_pixmap(
            0,
            bar_y as i32,
            bar_pix.as_ref(),
            &over,
            Transform::identity(),
            None,
        );
        stacked.draw_pixmap(
            0,
            out_y as i32,
            out_pix.as_ref(),
            &over,
            Transform::identity(),
            None,
        );

        // Shift output-panel coordinates into unified stacked 4K space
        let oy = out_y as f32;
        for k in &mut manifest.knobs {
            k.pos[1] += oy;
        }
        for sw in &mut manifest.switches {
            sw.pos[1] += oy;
        }
        for b in &mut manifest.buttons {
            b.pos[1] += oy;
        }
        for ro in &mut manifest.readouts {
            ro.rect[1] += oy;
            ro.rect[3] += oy;
        }
        manifest.stereo_scope[1] += oy;
        manifest.stereo_scope[3] += oy;

        // Shift bar coordinates into unified stacked 4K space
        let by = bar_y as f32;
        for r in [
            &mut manifest.bar.prev,
            &mut manifest.bar.next,
            &mut manifest.bar.preset_box,
            &mut manifest.bar.clear_btn,
            &mut manifest.bar.tab_panel,
            &mut manifest.bar.tab_output,
            &mut manifest.bar.tab_lfo,
            &mut manifest.bar.tab_arp,
        ] {
            r[1] += by;
            r[3] += by;
        }

        let b_meta = &manifest.sprites["illum_btn"];
        let bs_meta = &manifest.sprites["illum_btn_sm"];
        let illum_btn = slice_atlas(
            &Pixmap::decode_png(ILLUM_BTN_PNG).expect("illum-btn-atlas.png"),
            b_meta.cell_w.unwrap(),
            b_meta.cell_h.unwrap(),
            b_meta.cols.unwrap(),
            b_meta.frames.unwrap(),
        );
        let illum_btn_sm = slice_atlas(
            &Pixmap::decode_png(ILLUM_BTN_SM_PNG).expect("illum-btn-sm-atlas.png"),
            bs_meta.cell_w.unwrap(),
            bs_meta.cell_h.unwrap(),
            bs_meta.cols.unwrap(),
            bs_meta.frames.unwrap(),
        );

        let assets = Self {
            btn_anchor: b_meta.anchor,
            btn_sm_anchor: bs_meta.anchor,
            manifest,
            illum_btn,
            illum_btn_sm,
        };
        (assets, stacked, bar_y, bar_h, out_h)
    }
}

/// Evaluates whether each of the 11 Output Panel backlit push-buttons is currently lit.
pub fn eval_output_buttons(
    buttons: &[OutputButtonSpec],
    get_norm: &impl Fn(&str) -> f32,
) -> Vec<bool> {
    let poly_on = get_norm("poly") >= 0.5;
    let unison_on = get_norm("unison") >= 0.5;
    let prio = (get_norm("note_priority") * 2.0).round() as i32;
    let doubled = get_norm("doubled") >= 0.5;
    let placement = get_norm("placement") >= 0.5;
    let auto_gain = get_norm("auto_gain") >= 0.5;

    buttons
        .iter()
        .map(|b| match b.id.as_str() {
            "mode_mono" => !poly_on && !unison_on,
            "mode_poly" => poly_on && !unison_on,
            "mode_unison" => unison_on,
            "prio_low" => prio == 0,
            "prio_last" => prio == 1,
            "prio_high" => prio == 2,
            "st_scatter" => !doubled,
            "st_double" => doubled,
            "pl_even" => !placement,
            "pl_center" => placement,
            "auto_gain" => auto_gain,
            _ => false,
        })
        .collect()
}

/// Computes the 8 LED numeric readout strings `(text, active_lit)`.
pub fn eval_output_readouts(
    readouts: &[OutputReadoutSpec],
    get_norm: &impl Fn(&str) -> f32,
    auto_gain_db: f32,
) -> Vec<(String, bool)> {
    let poly_on = get_norm("poly") >= 0.5;
    let unison_on = get_norm("unison") >= 0.5;
    let is_mono = !poly_on && !unison_on;
    let voices = (2.0 + get_norm("voices") * 8.0).round() as i32;
    let entropy = (get_norm("entropy") * 100.0).round() as i32;
    let spread = get_norm("spread");
    let spread_pct = (spread * 100.0).round() as i32;
    let inner_pct = (get_norm("inner") * 100.0).round() as i32;
    let doubled = get_norm("doubled") >= 0.5;
    let detune_ct = (get_norm("double") * 100.0).round() as i32;
    let drive_db = get_norm("drive") * 24.0;
    let auto_gain = get_norm("auto_gain") >= 0.5;
    let level_db = -30.0 + get_norm("level") * 42.0;

    readouts
        .iter()
        .map(|ro| match ro.id.as_str() {
            "voices" => {
                if is_mono {
                    ("OFF".to_string(), false)
                } else {
                    (format!("{voices}"), true)
                }
            }
            "entropy" => (format!("{entropy}"), true),
            "spread" => {
                if is_mono && !doubled {
                    ("OFF".to_string(), false)
                } else {
                    (format!("{spread_pct}"), true)
                }
            }
            "inner" => {
                if spread < 0.005 || (is_mono && !doubled) {
                    ("OFF".to_string(), false)
                } else {
                    (format!("{inner_pct}"), true)
                }
            }
            "double" => {
                if !doubled {
                    ("OFF".to_string(), false)
                } else {
                    (format!("{detune_ct}"), true)
                }
            }
            "auto_gain" => {
                if !auto_gain {
                    ("OFF".to_string(), false)
                } else if auto_gain_db.abs() < 0.05 {
                    ("0.0".to_string(), true)
                } else {
                    (format!("{auto_gain_db:+.1}"), true)
                }
            }
            "drive" => (format!("{drive_db:.1}"), true),
            "level" => {
                if level_db.abs() < 0.05 {
                    ("0.0".to_string(), true)
                } else {
                    (format!("{level_db:+.1}"), true)
                }
            }
            _ => ("0".to_string(), true),
        })
        .collect()
}

/// Draws the 3D Preset & Tab steel bar interactive labels, hover states, and active tab indicator.
pub fn draw_bottom_bar(
    pixmap: &mut Pixmap,
    bar: &BarRects,
    preset_idx: usize,
    modified: bool,
    menu_open: bool,
    hover: Option<HitTarget>,
    cable_count: usize,
    drawer: ActiveDrawer,
    rev2_active: bool,
    sk: f32,
) {
    let draw_well_hover = |pix: &mut Pixmap, r: [f32; 4], active: bool, hovered: bool| {
        let (x, y, w, h) = (r[0], r[1], r[2] - r[0], r[3] - r[1]);
        if active {
            fill_rrect(
                pix,
                x + 2.0,
                y + 2.0,
                w - 4.0,
                h - 4.0,
                3.0 * sk,
                Color::from_rgba8(44, 34, 22, 165),
            );
            stroke_rrect(
                pix,
                x + 2.0,
                y + 2.0,
                w - 4.0,
                h - 4.0,
                3.0 * sk,
                1.6 * sk,
                Color::from_rgba8(242, 174, 72, 220),
            );
        } else if hovered {
            fill_rrect(
                pix,
                x + 2.0,
                y + 2.0,
                w - 4.0,
                h - 4.0,
                3.0 * sk,
                Color::from_rgba8(48, 52, 58, 130),
            );
            stroke_rrect(
                pix,
                x + 2.0,
                y + 2.0,
                w - 4.0,
                h - 4.0,
                3.0 * sk,
                1.2 * sk,
                Color::from_rgba8(140, 144, 152, 155),
            );
        }
    };

    draw_well_hover(pixmap, bar.prev, false, hover == Some(HitTarget::PresetPrev));
    draw_well_hover(pixmap, bar.next, false, hover == Some(HitTarget::PresetNext));
    draw_well_hover(
        pixmap,
        bar.preset_box,
        menu_open,
        hover == Some(HitTarget::PresetToggle),
    );
    draw_well_hover(
        pixmap,
        bar.clear_btn,
        false,
        hover == Some(HitTarget::PresetClearCables),
    );
    draw_well_hover(
        pixmap,
        bar.tab_panel,
        drawer == ActiveDrawer::Panel,
        hover == Some(HitTarget::TabPanel),
    );
    draw_well_hover(
        pixmap,
        bar.tab_output,
        drawer == ActiveDrawer::Output,
        hover == Some(HitTarget::TabOutput),
    );
    draw_well_hover(
        pixmap,
        bar.tab_lfo,
        drawer == ActiveDrawer::Lfo,
        hover == Some(HitTarget::TabLfo),
    );
    draw_well_hover(
        pixmap,
        bar.tab_arp,
        drawer == ActiveDrawer::Arp,
        hover == Some(HitTarget::TabArp),
    );

    let arrow_col = Color::from_rgba8(224, 220, 208, 235);
    let arrow_hi = Color::from_rgba8(255, 198, 96, 255);

    // < and > chevrons
    draw_chevron(
        pixmap,
        (bar.prev[0] + bar.prev[2]) * 0.5,
        (bar.prev[1] + bar.prev[3]) * 0.5,
        9.0 * sk,
        -1,
        if hover == Some(HitTarget::PresetPrev) {
            arrow_hi
        } else {
            arrow_col
        },
        2.3 * sk,
    );
    draw_chevron(
        pixmap,
        (bar.next[0] + bar.next[2]) * 0.5,
        (bar.next[1] + bar.next[3]) * 0.5,
        9.0 * sk,
        1,
        if hover == Some(HitTarget::PresetNext) {
            arrow_hi
        } else {
            arrow_col
        },
        2.3 * sk,
    );

    // Preset VFD readout
    let presets = crate::presets::FACTORY_PRESETS;
    let idx = preset_idx.min(presets.len().saturating_sub(1));
    let rev_tag = if rev2_active { "REV 2" } else { "REV 1" };
    let label = format!(
        "{:02}  {}{}   [{}]",
        idx + 1,
        presets[idx].name,
        if modified { "*" } else { "" },
        rev_tag
    );
    let p_cx = (bar.preset_box[0] + bar.preset_box[2]) * 0.5 - 12.0 * sk;
    let p_cy = (bar.preset_box[1] + bar.preset_box[3]) * 0.5;
    draw_text_5x7_centered(
        pixmap,
        &label,
        p_cx,
        p_cy,
        2.5 * sk,
        Color::from_rgba8(255, 186, 82, 250),
    );
    // Upward/downward caret on right side of VFD
    draw_chevron(
        pixmap,
        bar.preset_box[2] - 24.0 * sk,
        p_cy,
        6.5 * sk,
        0,
        if menu_open {
            arrow_hi
        } else {
            Color::from_rgba8(185, 178, 162, 210)
        },
        2.0 * sk,
    );

    // CLEAR CABLES button
    let clear_lbl = if cable_count > 0 {
        format!("CLEAR ({cable_count})")
    } else {
        "CLEAR CABLES".to_string()
    };
    draw_text_5x7_centered(
        pixmap,
        &clear_lbl,
        (bar.clear_btn[0] + bar.clear_btn[2]) * 0.5,
        (bar.clear_btn[1] + bar.clear_btn[3]) * 0.5,
        2.1 * sk,
        if hover == Some(HitTarget::PresetClearCables) {
            Color::from_rgba8(255, 178, 138, 255)
        } else if cable_count > 0 {
            Color::from_rgba8(240, 216, 176, 240)
        } else {
            Color::from_rgba8(196, 192, 182, 210)
        },
    );

    // PANEL, OUTPUT, LFO & ARP tabs
    for (tab_kind, rect, label) in [
        (ActiveDrawer::Panel, bar.tab_panel, "PANEL"),
        (ActiveDrawer::Output, bar.tab_output, "OUTPUT"),
        (ActiveDrawer::Lfo, bar.tab_lfo, "LFO"),
        (ActiveDrawer::Arp, bar.tab_arp, "ARP"),
    ] {
        draw_text_5x7_centered(
            pixmap,
            label,
            (rect[0] + rect[2]) * 0.5,
            (rect[1] + rect[3]) * 0.5,
            2.2 * sk,
            if drawer == tab_kind {
                Color::from_rgba8(255, 192, 86, 255)
            } else {
                Color::from_rgba8(196, 192, 184, 215)
            },
        );
    }

    // Subtle warm amber indicator bar along bottom of active tab
    let active_tab = match drawer {
        ActiveDrawer::Panel => bar.tab_panel,
        ActiveDrawer::Output => bar.tab_output,
        ActiveDrawer::Lfo => bar.tab_lfo,
        ActiveDrawer::Arp => bar.tab_arp,
    };
    let mut tab_paint = Paint::default();
    tab_paint.set_color(Color::from_rgba8(255, 178, 66, 245));
    if let Some(rect) = tiny_skia::Rect::from_xywh(
        active_tab[0] + 18.0 * sk,
        active_tab[3] - 4.5 * sk,
        (active_tab[2] - active_tab[0]) - 36.0 * sk,
        3.2 * sk,
    ) {
        pixmap.fill_rect(rect, &tab_paint, Transform::identity(), None);
    }
}

/// Computes the face-space bounds `[x0, y0, x1, y1]` of the upward-opening preset dropdown menu.
pub fn preset_menu_bounds(bar: &BarRects, sk: f32) -> [f32; 4] {
    let rows = crate::presets::FACTORY_PRESETS.len();
    let row_h = 36.0 * sk;
    let pad = 8.0 * sk;
    let h = pad * 2.0 + rows as f32 * row_h;
    let x0 = bar.preset_box[0];
    let x1 = (bar.preset_box[0] + 540.0 * sk).min(bar.preset_box[2]);
    let y1 = bar.preset_box[1] - 6.0 * sk;
    let y0 = (y1 - h).max(16.0);
    [x0, y0, x1, y1]
}

/// Draws the upward-opening preset dropdown menu cleanly above the preset bar.
pub fn draw_preset_menu_upward(
    pixmap: &mut Pixmap,
    m: [f32; 4],
    active_idx: usize,
    hover: Option<HitTarget>,
    sk: f32,
) {
    let (x, y, w, h) = (m[0], m[1], m[2] - m[0], m[3] - m[1]);
    let r = 6.0 * sk;
    let pad = 8.0 * sk;
    let row_h = 36.0 * sk;

    // Deep studio drop shadow + dark anodized glass menu panel
    fill_rrect(
        pixmap,
        x + 4.0 * sk,
        y + 6.0 * sk,
        w,
        h,
        r,
        Color::from_rgba8(0, 0, 0, 200),
    );
    fill_rrect(pixmap, x, y, w, h, r, Color::from_rgba8(14, 15, 18, 248));
    stroke_rrect(
        pixmap,
        x + 0.8 * sk,
        y + 0.8 * sk,
        w - 1.6 * sk,
        h - 1.6 * sk,
        r,
        1.4 * sk,
        Color::from_rgba8(226, 174, 82, 205),
    );

    let presets = crate::presets::FACTORY_PRESETS;
    let cell = 2.05 * sk;
    for (i, preset) in presets.iter().enumerate() {
        let ry = y + pad + i as f32 * row_h;
        let is_active = i == active_idx;
        let is_hover = hover == Some(HitTarget::PresetItem(i));
        if is_hover {
            fill_rrect(
                pixmap,
                x + pad,
                ry + 2.0 * sk,
                w - pad * 2.0,
                row_h - 4.0 * sk,
                3.5 * sk,
                Color::from_rgba8(56, 46, 30, 235),
            );
        } else if is_active {
            fill_rrect(
                pixmap,
                x + pad,
                ry + 2.0 * sk,
                w - pad * 2.0,
                row_h - 4.0 * sk,
                3.5 * sk,
                Color::from_rgba8(32, 30, 26, 225),
            );
        }

        // Amber indicator dot for active preset
        if is_active {
            let dot_r = 4.2 * sk;
            let mut dot_paint = Paint::default();
            dot_paint.anti_alias = true;
            dot_paint.set_color(Color::from_rgba8(255, 182, 68, 255));
            if let Some(circle) =
                PathBuilder::from_circle(x + 22.0 * sk, ry + row_h * 0.5, dot_r)
            {
                pixmap.fill_path(
                    &circle,
                    &dot_paint,
                    tiny_skia::FillRule::Winding,
                    Transform::identity(),
                    None,
                );
            }
        }

        let txt = format!("{:02}  {}   [{}]", i + 1, preset.name, preset.category);
        let col = if is_hover {
            Color::from_rgba8(255, 236, 182, 255)
        } else if is_active {
            Color::from_rgba8(255, 188, 84, 255)
        } else {
            Color::from_rgba8(222, 218, 206, 235)
        };
        crate::panel::draw_text_5x7(
            pixmap,
            &txt,
            x + 36.0 * sk,
            ry + row_h * 0.5 - 3.5 * cell,
            cell,
            w - 50.0 * sk,
            col,
        );
    }
}

/// Draws the 11 backlit 1970s Cycles amber push-buttons on the Output Panel.
pub fn draw_output_buttons(
    pixmap: &mut Pixmap,
    assets: &OutputAssets,
    lit: &[bool],
    touches_dirty: &impl Fn([u32; 4]) -> bool,
    sk: f32,
) {
    let over = PixmapPaint {
        blend_mode: BlendMode::SourceOver,
        ..PixmapPaint::default()
    };
    let fw = pixmap.width();
    let fh = pixmap.height();

    for (i, b) in assets.manifest.buttons.iter().enumerate() {
        let is_on = lit.get(i).copied().unwrap_or(false);
        let (frames, anc) = if b.small {
            (&assets.illum_btn_sm, assets.btn_sm_anchor)
        } else {
            (&assets.illum_btn, assets.btn_anchor)
        };
        let frame = &frames[usize::from(is_on)];
        let dx = (b.pos[0] - anc[0]).round() as i32;
        let dy = (b.pos[1] - anc[1]).round() as i32;
        let rect = [
            dx.max(0) as u32,
            dy.max(0) as u32,
            (dx + frame.width() as i32).clamp(0, fw as i32) as u32,
            (dy + frame.height() as i32).clamp(0, fh as i32) as u32,
        ];
        if !touches_dirty(rect) {
            continue;
        }
        pixmap.draw_pixmap(dx, dy, frame.as_ref(), &over, Transform::identity(), None);

        // Crisp centered button legend: dark engraved ink on backlit amber ON, warm ivory on smoked OFF
        let cell = if b.small { 1.78 * sk } else { 2.02 * sk };
        let col = if is_on {
            Color::from_rgba8(24, 11, 4, 242)
        } else {
            Color::from_rgba8(216, 178, 138, 215)
        };
        draw_text_5x7_centered(pixmap, &b.label, b.pos[0], b.pos[1], cell, col);
    }
}

/// Draws the 8 recessed dark-glass amber LED numeric readouts.
pub fn draw_output_readouts(
    pixmap: &mut Pixmap,
    readouts: &[OutputReadoutSpec],
    values: &[(String, bool)],
    touches_dirty: &impl Fn([u32; 4]) -> bool,
    sk: f32,
) {
    let fw = pixmap.width();
    let fh = pixmap.height();
    for (i, ro) in readouts.iter().enumerate() {
        let rect = [
            (ro.rect[0].floor() as i32 - 4).clamp(0, fw as i32) as u32,
            (ro.rect[1].floor() as i32 - 4).clamp(0, fh as i32) as u32,
            (ro.rect[2].ceil() as i32 + 4).clamp(0, fw as i32) as u32,
            (ro.rect[3].ceil() as i32 + 4).clamp(0, fh as i32) as u32,
        ];
        if !touches_dirty(rect) {
            continue;
        }
        let (txt, active) = values
            .get(i)
            .map(|(s, a)| (s.as_str(), *a))
            .unwrap_or(("0", true));
        let cx = (ro.rect[0] + ro.rect[2]) * 0.5;
        let cy = (ro.rect[1] + ro.rect[3]) * 0.5;
        let cell = 2.45 * sk;
        let col = if active {
            Color::from_rgba8(255, 182, 72, 255)
        } else {
            Color::from_rgba8(122, 82, 48, 175)
        };
        // Subtle warm phosphor bloom behind active LED digits
        if active {
            draw_text_5x7_centered(
                pixmap,
                txt,
                cx,
                cy,
                cell,
                Color::from_rgba8(255, 140, 32, 75),
            );
        }
        draw_text_5x7_centered(pixmap, txt, cx, cy, cell, col);
    }
}

/// Draws the live 60 FPS glowing `WHERE THE VOICES SOUND` stereo voice-placement scope.
pub fn draw_stereo_scope(
    pixmap: &mut Pixmap,
    scope: [f32; 4],
    get_norm: &impl Fn(&str) -> f32,
    voice_dots: &[(f32, f32); 20],
    sk: f32,
) {
    let [x0, y0, x1, y1] = scope;
    let cy = (y0 + y1) * 0.5;
    let cx = (x0 + x1) * 0.5;
    let pad = 26.0 * sk;
    let span = ((x1 - x0) - pad * 2.0).max(10.0);

    // Subtle vintage oscilloscope graticule line + center tick
    let mut rail_paint = Paint::default();
    rail_paint.anti_alias = true;
    rail_paint.set_color(Color::from_rgba8(92, 68, 42, 170));
    let mut pb = PathBuilder::new();
    pb.move_to(x0 + 16.0 * sk, cy);
    pb.line_to(x1 - 16.0 * sk, cy);
    if let Some(p) = pb.finish() {
        pixmap.stroke_path(
            &p,
            &rail_paint,
            &Stroke {
                width: 1.4 * sk,
                line_cap: LineCap::Round,
                ..Stroke::default()
            },
            Transform::identity(),
            None,
        );
    }
    let mut tick_paint = Paint::default();
    tick_paint.anti_alias = true;
    tick_paint.set_color(Color::from_rgba8(135, 98, 56, 200));
    let mut pb = PathBuilder::new();
    pb.move_to(cx, y0 + 8.0 * sk);
    pb.line_to(cx, y1 - 8.0 * sk);
    if let Some(p) = pb.finish() {
        pixmap.stroke_path(
            &p,
            &tick_paint,
            &Stroke {
                width: 1.6 * sk,
                ..Stroke::default()
            },
            Transform::identity(),
            None,
        );
    }

    // 1. Faint resting preview dots showing where voices WILL sit for current WIDTH/INNER/PLACEMENT/MODE
    let poly_on = get_norm("poly") >= 0.5;
    let unison_on = get_norm("unison") >= 0.5;
    let is_mono = !poly_on && !unison_on;
    let voices = ((2.0 + get_norm("voices") * 8.0).round() as usize).clamp(2, 10);
    let doubled = get_norm("doubled") >= 0.5;
    let placement = if get_norm("placement") >= 0.5 {
        Placement::Centre
    } else {
        Placement::Even
    };
    let spread = f64::from(get_norm("spread"));
    let inner = f64::from(get_norm("inner"));

    let mut ghost_paint = Paint::default();
    ghost_paint.anti_alias = true;
    ghost_paint.set_color(Color::from_rgba8(215, 148, 62, 62));

    let draw_ghost = |pix: &mut Pixmap, pan: f64| {
        let px = cx + (pan as f32).clamp(-1.0, 1.0) * (span * 0.5);
        if let Some(c) = PathBuilder::from_circle(px, cy, 4.6 * sk) {
            pix.fill_path(
                &c,
                &ghost_paint,
                tiny_skia::FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    };

    if is_mono {
        if doubled {
            let a = pair_at(spread, inner, ALONE);
            draw_ghost(pixmap, -a);
            draw_ghost(pixmap, a);
        } else {
            draw_ghost(pixmap, 0.0);
        }
    } else if doubled {
        for k in 0..voices {
            let a = pair_at(spread, inner, placement.pair(k, voices));
            draw_ghost(pixmap, -a);
            draw_ghost(pixmap, a);
        }
    } else {
        for k in 0..voices {
            let a = voice_at(spread, inner, placement, k, voices);
            draw_ghost(pixmap, a);
        }
    }

    // 2. Live glowing incandescent amber voice dots driven by real-time VCA envelope + pan glide
    for &(pan, bright) in voice_dots.iter() {
        let b = bright.clamp(0.0, 1.0);
        if b < 0.015 {
            continue;
        }
        let px = cx + pan.clamp(-1.0, 1.0) * (span * 0.5);

        // Outer soft amber LED halo
        let mut halo_paint = Paint::default();
        halo_paint.anti_alias = true;
        halo_paint.set_color(Color::from_rgba(1.0, 0.56, 0.14, 0.28 * b).unwrap());
        if let Some(c) = PathBuilder::from_circle(px, cy, (10.0 + 5.0 * b) * sk) {
            pixmap.fill_path(
                &c,
                &halo_paint,
                tiny_skia::FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
        // Bright warm amber-gold core
        let mut core_paint = Paint::default();
        core_paint.anti_alias = true;
        core_paint.set_color(Color::from_rgba(1.0, 0.80, 0.36, 0.45 + 0.55 * b).unwrap());
        if let Some(c) = PathBuilder::from_circle(px, cy, (4.8 + 2.2 * b) * sk) {
            pixmap.fill_path(
                &c,
                &core_paint,
                tiny_skia::FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
        // Hot incandescent center pinpoint
        if b > 0.35 {
            let mut hot_paint = Paint::default();
            hot_paint.anti_alias = true;
            hot_paint.set_color(Color::from_rgba(1.0, 0.96, 0.82, 0.75 * b).unwrap());
            if let Some(c) = PathBuilder::from_circle(px, cy, 2.2 * sk) {
                pixmap.fill_path(
                    &c,
                    &hot_paint,
                    tiny_skia::FillRule::Winding,
                    Transform::identity(),
                    None,
                );
            }
        }
    }
}
