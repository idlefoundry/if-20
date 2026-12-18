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

use crate::panel::wave4::{paint, Finish};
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

/// Which lower hardware expansion drawer is currently open (matches the CA-72's tabs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u32)]
pub enum ActiveDrawer {
    Panel = 0,
    #[default]
    Output = 1,
    Lfo = 2,
    Arp = 3,
    Keys = 4,
}

impl ActiveDrawer {
    pub fn from_u32(v: u32) -> Self {
        match v {
            0 => Self::Panel,
            2 => Self::Lfo,
            3 => Self::Arp,
            4 => Self::Keys,
            _ => Self::Output,
        }
    }

    pub fn is_open(self) -> bool {
        self != Self::Panel
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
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

impl OutputManifest {
    pub(crate) fn place(&mut self, bar_y: u32, out_y: u32) {
        // Shift output-panel coordinates into unified stacked 4K space
        let oy = out_y as f32;
        for k in &mut self.knobs {
            k.pos[1] += oy;
        }
        for sw in &mut self.switches {
            sw.pos[1] += oy;
        }
        for b in &mut self.buttons {
            b.pos[1] += oy;
        }
        for ro in &mut self.readouts {
            ro.rect[1] += oy;
            ro.rect[3] += oy;
        }
        self.stereo_scope[1] += oy;
        self.stereo_scope[3] += oy;

        // Shift bar coordinates into unified stacked 4K space
        let by = bar_y as f32;
        for r in [
            &mut self.bar.prev,
            &mut self.bar.next,
            &mut self.bar.preset_box,
            &mut self.bar.clear_btn,
            &mut self.bar.tab_panel,
            &mut self.bar.tab_output,
            &mut self.bar.tab_lfo,
            &mut self.bar.tab_arp,
        ] {
            r[1] += by;
            r[3] += by;
        }
    }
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

        manifest.place(bar_y, out_y);
        let b_meta = &manifest.sprites["illum_btn"];
        let bs_meta = &manifest.sprites["illum_btn_sm"];
        let illum_btn = slice_atlas(
            &crate::panel::atlas::button(),
            b_meta.cell_w.unwrap(),
            b_meta.cell_h.unwrap(),
            b_meta.cols.unwrap(),
            b_meta.frames.unwrap(),
        );
        let illum_btn_sm = slice_atlas(
            &crate::panel::atlas::short(),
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
    let mut out = Vec::with_capacity(buttons.len());
    eval_output_buttons_into(buttons, get_norm, &mut out);
    out
}

pub(crate) fn eval_output_buttons_into(
    buttons: &[OutputButtonSpec],
    get_norm: &impl Fn(&str) -> f32,
    out: &mut Vec<bool>,
) {
    let poly_on = get_norm("poly") >= 0.5;
    let unison_on = get_norm("unison") >= 0.5;
    let prio = (get_norm("note_priority") * 2.0).round() as i32;
    let doubled = get_norm("doubled") >= 0.5;
    let placement = get_norm("placement") >= 0.5;
    let auto_gain = get_norm("auto_gain") >= 0.5;
    out.clear();
    out.extend(buttons.iter().map(|b| match b.id.as_str() {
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
    }));
}

/// Computes the 8 LED numeric readout strings `(text, active_lit)`.
pub fn eval_output_readouts(
    readouts: &[OutputReadoutSpec],
    get_norm: &impl Fn(&str) -> f32,
    auto_gain_db: f32,
) -> Vec<(String, bool)> {
    let mut out = Vec::with_capacity(readouts.len());
    eval_output_readouts_into(readouts, get_norm, auto_gain_db, &mut out);
    out
}

pub(crate) fn eval_output_readouts_into(
    readouts: &[OutputReadoutSpec],
    get_norm: &impl Fn(&str) -> f32,
    auto_gain_db: f32,
    out: &mut Vec<(String, bool)>,
) {
    use std::fmt::Write as _;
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

    while out.len() < readouts.len() {
        out.push((String::with_capacity(16), false));
    }
    out.truncate(readouts.len());
    for (ro, (buf, lit)) in readouts.iter().zip(out.iter_mut()) {
        buf.clear();
        *lit = match ro.id.as_str() {
            "voices" => {
                if is_mono {
                    buf.push_str("OFF");
                    false
                } else {
                    let _ = write!(buf, "{voices}");
                    true
                }
            }
            "entropy" => {
                let _ = write!(buf, "{entropy}");
                true
            }
            "spread" => {
                if is_mono && !doubled {
                    buf.push_str("OFF");
                    false
                } else {
                    let _ = write!(buf, "{spread_pct}");
                    true
                }
            }
            "inner" => {
                if spread < 0.005 || (is_mono && !doubled) {
                    buf.push_str("OFF");
                    false
                } else {
                    let _ = write!(buf, "{inner_pct}");
                    true
                }
            }
            "double" => {
                if !doubled {
                    buf.push_str("OFF");
                    false
                } else {
                    let _ = write!(buf, "{detune_ct}");
                    true
                }
            }
            "auto_gain" => {
                if !auto_gain {
                    buf.push_str("OFF");
                    false
                } else if auto_gain_db.abs() < 0.05 {
                    buf.push_str("0.0");
                    true
                } else {
                    let _ = write!(buf, "{auto_gain_db:+.1}");
                    true
                }
            }
            "drive" => {
                let _ = write!(buf, "{drive_db:.1}");
                true
            }
            "level" => {
                if level_db.abs() < 0.05 {
                    buf.push_str("0.0");
                    true
                } else {
                    let _ = write!(buf, "{level_db:+.1}");
                    true
                }
            }
            _ => {
                buf.push('0');
                true
            }
        };
    }
}

/// The PITCH and MOD wheels' slots (face space): two slim vertical slots inside the preset
/// display's glass, at its right end, left of the menu's caret (nothing of the bar's artwork
/// moves).
pub fn wheel_rects(bar: &BarRects) -> [[f32; 4]; 2] {
    let pb = bar.preset_box;
    let (y0, y1) = (pb[1] + 10.0, pb[3] - 10.0);
    let w = 26.0;
    let x1 = pb[2] - 60.0;
    [
        [x1 - 2.0 * w - 22.0, y0, x1 - w - 22.0, y1],
        [x1 - w, y0, x1, y1],
    ]
}

/// The wheel at `(fx, fy)`, if any (0: PITCH, 1: MOD).
pub fn wheel_hit(bar: &BarRects, fx: f32, fy: f32) -> Option<usize> {
    wheel_rects(bar)
        .iter()
        .position(|r| fx >= r[0] - 6.0 && fx <= r[2] + 6.0 && fy >= r[1] && fy <= r[3])
}

/// A wheel's value for a pointer at `fy` in its slot `rect`: PITCH -1 (bottom) .. 1 (top),
/// MOD 0 (bottom) .. 1 (top).
pub fn wheel_value(which: usize, rect: [f32; 4], fy: f32) -> f32 {
    let t = ((rect[3] - fy) / (rect[3] - rect[1]).max(1.0)).clamp(0.0, 1.0);
    if which == 0 {
        t * 2.0 - 1.0
    } else {
        t
    }
}

/// Draws the two wheels as VFD slots with a lit thumb (PITCH from its centre, MOD from the
/// bottom), and their letters.
pub(crate) fn draw_wheels(
    pixmap: &mut Pixmap,
    bar: &BarRects,
    wheels: [f32; 2],
    hover: Option<HitTarget>,
    accent: Option<[u8; 3]>,
    sk: f32,
    finish: Option<Finish>,
) {
    let ink = accent.map_or([255, 186, 82], |c| c);
    for (i, r) in wheel_rects(bar).into_iter().enumerate() {
        let hovered = hover == Some(HitTarget::Wheel(i));
        let (x, y, w, h) = (r[0], r[1], r[2] - r[0], r[3] - r[1]);
        fill_rrect(
            pixmap,
            x,
            y,
            w,
            h,
            4.0 * sk,
            Color::from_rgba8(6, 6, 8, 235),
        );
        stroke_rrect(
            pixmap,
            x,
            y,
            w,
            h,
            4.0 * sk,
            1.2 * sk,
            if hovered {
                Color::from_rgba8(ink[0], ink[1], ink[2], 230)
            } else {
                finish.map_or(Color::from_rgba8(90, 80, 66, 200), |f| paint(f.trim))
            },
        );
        let v = if wheels[i].is_finite() {
            wheels[i]
        } else {
            0.0
        };
        let (lo, hi) = if i == 0 {
            let c = y + h * 0.5;
            let t = c - v.clamp(-1.0, 1.0) * (h * 0.5 - 4.0);
            (c.min(t), c.max(t))
        } else {
            (y + h - 3.0 - v.clamp(0.0, 1.0) * (h - 6.0), y + h - 3.0)
        };
        if hi - lo > 0.5 {
            fill_rrect(
                pixmap,
                x + 5.0,
                lo,
                w - 10.0,
                hi - lo,
                2.0 * sk,
                Color::from_rgba8(ink[0], ink[1], ink[2], 120),
            );
        }
        // The thumb.
        let ty = if i == 0 {
            y + h * 0.5 - v.clamp(-1.0, 1.0) * (h * 0.5 - 4.0)
        } else {
            y + h - 3.0 - v.clamp(0.0, 1.0) * (h - 6.0)
        };
        fill_rrect(
            pixmap,
            x + 3.0,
            ty - 3.0,
            w - 6.0,
            6.0,
            2.0 * sk,
            Color::from_rgba8(ink[0], ink[1], ink[2], 250),
        );
        draw_text_5x7_centered(
            pixmap,
            if i == 0 { "P" } else { "M" },
            x - 11.0,
            y + h * 0.5,
            1.5 * sk,
            finish.map_or(Color::from_rgba8(150, 130, 100, 210), |f| paint(f.text)),
        );
    }
}

/// Steel-rail `LO | HI` quality toggle and `SAVE` button rects (face space), placed in the open
/// gap between `CLEAR CABLES` and the `PANEL` tab, on the same vertical band as `clear_btn`.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct RailRects {
    pub quality_lo: [f32; 4],
    pub quality_hi: [f32; 4],
    pub save: [f32; 4],
}

impl RailRects {
    /// The rail controls for `bar` (already shifted into stacked face space).
    pub fn new(bar: &BarRects) -> Self {
        let (y0, y1) = (bar.clear_btn[1], bar.clear_btn[3]);
        let gap_x0 = bar.clear_btn[2];
        let gap_x1 = bar.tab_panel[0];
        // Nominal 4K layout: toggle 2344..2528 (LO | HI halves), SAVE 2542..2670; clamped so the
        // controls always stay inside the gap even if the rail art moves.
        let tog_x0 = (gap_x0 + 24.0).min(gap_x1);
        let tog_x1 = (tog_x0 + 184.0).min(gap_x1);
        let mid = (tog_x0 + tog_x1) * 0.5;
        let save_x0 = (tog_x1 + 14.0).min(gap_x1);
        let save_x1 = (save_x0 + 128.0).min(gap_x1 - 20.0).max(save_x0);
        Self {
            quality_lo: [tog_x0, y0, mid, y1],
            quality_hi: [mid, y0, tog_x1, y1],
            save: [save_x0, y0, save_x1, y1],
        }
    }

    /// Which rail control `(fx, fy)` is on.
    pub fn hit(&self, fx: f32, fy: f32) -> Option<HitTarget> {
        let in_rect = |r: [f32; 4]| fx >= r[0] && fx <= r[2] && fy >= r[1] && fy <= r[3];
        if in_rect(self.quality_lo) {
            Some(HitTarget::QualityLo)
        } else if in_rect(self.quality_hi) {
            Some(HitTarget::QualityHi)
        } else if in_rect(self.save) {
            Some(HitTarget::PresetSave)
        } else {
            None
        }
    }
}

/// Everything the preset & tab rail shows this frame.
#[derive(Clone, Copy, Debug)]
pub struct BarView<'a> {
    pub preset_idx: usize,
    /// Name of the loaded user preset (shown as `USR <name>` instead of the factory slot).
    pub user_preset: Option<&'a str>,
    pub modified: bool,
    pub menu_open: bool,
    pub hover: Option<HitTarget>,
    pub cable_count: usize,
    pub drawer: ActiveDrawer,
    pub rev2_active: bool,
    pub quality_hi: bool,
    /// QUALITY: ULTRA (the HI half reads ULTRA, lit hotter).
    pub ultra: bool,
    /// The PITCH (-1..1) and MOD (0..1) wheels drawn at the display's right end.
    pub wheels: [f32; 2],
    /// Inline Save-As name being typed (VFD glows amber).
    pub save_prompt: Option<&'a str>,
    /// MIDI Learn armed: `(control label, its current CC if bound)` (VFD glows cyan).
    pub midi_learn: Option<(&'a str, Option<u8>)>,
    /// Short-lived status line (e.g. `SAVED: <name>`).
    pub message: Option<&'a str>,
    /// The skin's ink for the preset display (`None`: the built-in amber).
    pub accent: Option<[u8; 3]>,
    /// The arpeggiator is playing. Behind another drawer its tab keeps a soft glow, never
    /// the lit state that marks the open drawer.
    pub arp_running: bool,
}

impl Default for BarView<'_> {
    fn default() -> Self {
        Self {
            preset_idx: 0,
            user_preset: None,
            modified: false,
            menu_open: false,
            hover: None,
            cable_count: 0,
            drawer: ActiveDrawer::Output,
            rev2_active: false,
            quality_hi: false,
            ultra: false,
            wheels: [0.0; 2],
            save_prompt: None,
            midi_learn: None,
            message: None,
            accent: None,
            arp_running: false,
        }
    }
}

/// Maximum characters typed into the inline Save-As prompt.
pub const SAVE_NAME_MAX: usize = 40;

/// Draws the 3D Preset & Tab steel bar interactive labels, hover states, and active tab indicator.
pub fn draw_bottom_bar(pixmap: &mut Pixmap, bar: &BarRects, v: &BarView<'_>, sk: f32) {
    let hover = v.hover;
    let drawer = v.drawer;
    let arp_running = v.arp_running;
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

    draw_well_hover(
        pixmap,
        bar.prev,
        false,
        hover == Some(HitTarget::PresetPrev),
    );
    draw_well_hover(
        pixmap,
        bar.next,
        false,
        hover == Some(HitTarget::PresetNext),
    );
    let vfd_special = v.save_prompt.is_some() || v.midi_learn.is_some();
    if !vfd_special {
        draw_well_hover(
            pixmap,
            bar.preset_box,
            v.menu_open,
            hover == Some(HitTarget::PresetToggle),
        );
    }
    draw_well_hover(
        pixmap,
        bar.clear_btn,
        false,
        hover == Some(HitTarget::PresetClearCables),
    );
    for (rect, kind, target) in [
        (bar.tab_panel, ActiveDrawer::Panel, HitTarget::TabPanel),
        (bar.tab_output, ActiveDrawer::Output, HitTarget::TabOutput),
        (bar.tab_lfo, ActiveDrawer::Lfo, HitTarget::TabLfo),
        (bar.tab_arp, ActiveDrawer::Arp, HitTarget::TabArp),
    ] {
        draw_well_hover(pixmap, rect, drawer == kind, hover == Some(target));
    }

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

    // Preset VFD readout (normal / inline Save-As / MIDI Learn / status message)
    let p_cy = (bar.preset_box[1] + bar.preset_box[3]) * 0.5;
    let pb = bar.preset_box;
    let (bx, by, bw, bh) = (
        pb[0] + 3.0,
        pb[1] + 3.0,
        pb[2] - pb[0] - 6.0,
        pb[3] - pb[1] - 6.0,
    );
    if let Some(name) = v.save_prompt {
        // Amber backlit glass: the whole VFD becomes a text field
        fill_rrect(
            pixmap,
            bx,
            by,
            bw,
            bh,
            4.0 * sk,
            Color::from_rgba8(58, 36, 10, 225),
        );
        stroke_rrect(
            pixmap,
            bx - 1.5 * sk,
            by - 1.5 * sk,
            bw + 3.0 * sk,
            bh + 3.0 * sk,
            5.0 * sk,
            3.2 * sk,
            Color::from_rgba8(255, 170, 60, 70),
        );
        stroke_rrect(
            pixmap,
            bx,
            by,
            bw,
            bh,
            4.0 * sk,
            1.8 * sk,
            Color::from_rgba8(255, 186, 82, 240),
        );
        let label = format!("SAVE: {name}_   [ENTER / ESC]");
        draw_text_5x7_centered(
            pixmap,
            &label,
            (pb[0] + pb[2]) * 0.5,
            p_cy,
            2.35 * sk,
            Color::from_rgba8(255, 214, 140, 255),
        );
    } else if let Some((label, cc)) = v.midi_learn {
        // Cyan learn badge over the VFD
        fill_rrect(
            pixmap,
            bx,
            by,
            bw,
            bh,
            4.0 * sk,
            Color::from_rgba8(6, 34, 42, 232),
        );
        stroke_rrect(
            pixmap,
            bx - 1.5 * sk,
            by - 1.5 * sk,
            bw + 3.0 * sk,
            bh + 3.0 * sk,
            5.0 * sk,
            3.2 * sk,
            Color::from_rgba8(70, 220, 255, 70),
        );
        stroke_rrect(
            pixmap,
            bx,
            by,
            bw,
            bh,
            4.0 * sk,
            1.8 * sk,
            Color::from_rgba8(96, 226, 255, 240),
        );
        let bound = cc.map(|c| format!(" [CC{c}]")).unwrap_or_default();
        let text = format!("MIDI LEARN: {label}{bound}  - MOVE CC  (ESC CANCEL, DEL CLEAR)");
        draw_text_5x7_centered(
            pixmap,
            &text,
            (pb[0] + pb[2]) * 0.5,
            p_cy,
            2.05 * sk,
            Color::from_rgba8(176, 242, 255, 255),
        );
    } else {
        let rev_tag = if v.rev2_active { "REV 2" } else { "REV 1" };
        let label = if let Some(msg) = v.message {
            msg.to_string()
        } else if let Some(user) = v.user_preset {
            format!(
                "USR  {}{}   [{}]",
                user,
                if v.modified { "*" } else { "" },
                rev_tag
            )
        } else {
            let presets = &*crate::presets::FACTORY_PRESETS;
            let idx = v.preset_idx.min(presets.len().saturating_sub(1));
            format!(
                "{:02}  {}{}   [{}]",
                idx + 1,
                presets[idx].name,
                if v.modified { "*" } else { "" },
                rev_tag
            )
        };
        let p_cx = (pb[0] + pb[2]) * 0.5 - 12.0 * sk;
        draw_text_5x7_centered(
            pixmap,
            &label,
            p_cx,
            p_cy,
            2.5 * sk,
            v.accent
                .map_or(Color::from_rgba8(255, 186, 82, 250), |[r, g, b]| {
                    Color::from_rgba8(r, g, b, 250)
                }),
        );
        // Upward/downward caret on right side of VFD
        draw_chevron(
            pixmap,
            pb[2] - 24.0 * sk,
            p_cy,
            6.5 * sk,
            0,
            if v.menu_open {
                arrow_hi
            } else {
                Color::from_rgba8(185, 178, 162, 210)
            },
            2.0 * sk,
        );
        draw_wheels(pixmap, bar, v.wheels, hover, v.accent, sk, None);
    }

    // CLEAR CABLES button
    let clear_lbl = if v.cable_count > 0 {
        format!("CLEAR ({})", v.cable_count)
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
        } else if v.cable_count > 0 {
            Color::from_rgba8(240, 216, 176, 240)
        } else {
            Color::from_rgba8(196, 192, 182, 210)
        },
    );

    // LO | HI quality toggle + SAVE button
    draw_rail_controls(
        pixmap,
        &RailRects::new(bar),
        v.quality_hi,
        v.ultra,
        v.save_prompt.is_some(),
        hover,
        sk,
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

    if arp_running && drawer != ActiveDrawer::Arp {
        let [x, _, r, b] = bar.tab_arp;
        let mut glow = Paint::default();
        glow.set_color(Color::from_rgba8(255, 178, 66, 110));
        if let Some(rect) =
            tiny_skia::Rect::from_xywh(x + 30.0 * sk, b - 4.0 * sk, r - x - 60.0 * sk, 2.0 * sk)
        {
            pixmap.fill_rect(rect, &glow, Transform::identity(), None);
        }
    }

    // Subtle warm amber indicator bar along bottom of active tab
    let active_tab = match drawer {
        ActiveDrawer::Panel => bar.tab_panel,
        ActiveDrawer::Output | ActiveDrawer::Keys => bar.tab_output,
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

/// Draws the `LO | HI` segmented quality toggle (amber backlit active half, smoked glass
/// inactive half) and the `SAVE` button.
pub fn draw_rail_controls(
    pixmap: &mut Pixmap,
    rail: &RailRects,
    quality_hi: bool,
    ultra: bool,
    save_active: bool,
    hover: Option<HitTarget>,
    sk: f32,
) {
    let inset = 5.0 * sk;
    let r = 3.5 * sk;
    let tog = [
        rail.quality_lo[0],
        rail.quality_lo[1],
        rail.quality_hi[2],
        rail.quality_hi[3],
    ];
    // Recessed bezel around the whole toggle
    fill_rrect(
        pixmap,
        tog[0] + inset - 1.5 * sk,
        tog[1] + inset - 1.5 * sk,
        tog[2] - tog[0] - 2.0 * inset + 3.0 * sk,
        tog[3] - tog[1] - 2.0 * inset + 3.0 * sk,
        r + 1.0 * sk,
        Color::from_rgba8(8, 8, 10, 220),
    );
    for (rect, active, target, label) in [
        (rail.quality_lo, !quality_hi, HitTarget::QualityLo, "LO"),
        (
            rail.quality_hi,
            quality_hi,
            HitTarget::QualityHi,
            if ultra { "ULTRA" } else { "HI" },
        ),
    ] {
        let (x, y) = (rect[0] + inset, rect[1] + inset);
        let (w, h) = (
            rect[2] - rect[0] - 2.0 * inset,
            rect[3] - rect[1] - 2.0 * inset,
        );
        let hovered = hover == Some(target);
        if active {
            // Amber backlit lens: warm halo, lit body, hot top highlight
            fill_rrect(pixmap, x, y, w, h, r, Color::from_rgba8(236, 142, 36, 245));
            fill_rrect(
                pixmap,
                x + 2.0 * sk,
                y + 1.5 * sk,
                w - 4.0 * sk,
                h * 0.42,
                r * 0.8,
                Color::from_rgba8(255, 214, 140, 120),
            );
            stroke_rrect(
                pixmap,
                x,
                y,
                w,
                h,
                r,
                1.2 * sk,
                if hovered {
                    Color::from_rgba8(255, 240, 200, 255)
                } else {
                    Color::from_rgba8(255, 196, 102, 235)
                },
            );
        } else {
            // Smoked dark glass
            fill_rrect(
                pixmap,
                x,
                y,
                w,
                h,
                r,
                if hovered {
                    Color::from_rgba8(46, 40, 34, 240)
                } else {
                    Color::from_rgba8(26, 24, 22, 238)
                },
            );
            stroke_rrect(
                pixmap,
                x,
                y,
                w,
                h,
                r,
                1.0 * sk,
                if hovered {
                    Color::from_rgba8(200, 160, 110, 220)
                } else {
                    Color::from_rgba8(84, 76, 66, 200)
                },
            );
        }
        draw_text_5x7_centered(
            pixmap,
            label,
            (rect[0] + rect[2]) * 0.5,
            (rect[1] + rect[3]) * 0.5,
            if label.len() > 2 { 1.35 * sk } else { 2.2 * sk },
            if active {
                Color::from_rgba8(30, 14, 4, 250)
            } else if hovered {
                Color::from_rgba8(255, 206, 138, 245)
            } else {
                Color::from_rgba8(150, 112, 74, 220)
            },
        );
    }

    // SAVE button
    let s = rail.save;
    let (x, y) = (s[0] + inset, s[1] + inset);
    let (w, h) = (s[2] - s[0] - 2.0 * inset, s[3] - s[1] - 2.0 * inset);
    let hovered = hover == Some(HitTarget::PresetSave);
    let (fill, edge, ink) = if save_active {
        (
            Color::from_rgba8(236, 142, 36, 245),
            Color::from_rgba8(255, 214, 140, 255),
            Color::from_rgba8(30, 14, 4, 250),
        )
    } else if hovered {
        (
            Color::from_rgba8(52, 46, 38, 240),
            Color::from_rgba8(232, 182, 112, 235),
            Color::from_rgba8(255, 214, 150, 255),
        )
    } else {
        (
            Color::from_rgba8(28, 26, 24, 235),
            Color::from_rgba8(110, 100, 88, 210),
            Color::from_rgba8(214, 198, 172, 230),
        )
    };
    fill_rrect(
        pixmap,
        x - 1.5 * sk,
        y - 1.5 * sk,
        w + 3.0 * sk,
        h + 3.0 * sk,
        r + 1.0 * sk,
        Color::from_rgba8(8, 8, 10, 220),
    );
    fill_rrect(pixmap, x, y, w, h, r, fill);
    stroke_rrect(pixmap, x, y, w, h, r, 1.2 * sk, edge);
    draw_text_5x7_centered(
        pixmap,
        "SAVE",
        (s[0] + s[2]) * 0.5,
        (s[1] + s[3]) * 0.5,
        2.2 * sk,
        ink,
    );
}

/// Rows in each of the preset menu's columns.
pub const MENU_ROWS: usize = 12;

/// The one geometry of the upward-opening preset menu, shared by drawing, dirty tracking and
/// hit-testing so the rows can never drift apart.
///
/// Three columns above the preset VFD (same width as `preset_box`): the factory presets the
/// browser's category and search show, in two columns ([`MENU_ROWS`] each, column-major,
/// scrollable), then a USER PRESETS column with `rows - 1` visible (scrollable) slots and a
/// `+ SAVE CURRENT...` footer in its last row. The header over the factory columns holds the
/// category filter (left) and the search field (right).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PresetMenuLayout {
    pub(crate) finish: Option<crate::panel::wave4::Finish>,
    pub bounds: [f32; 4],
    pub pad: f32,
    pub header_h: f32,
    pub row_h: f32,
    pub gutter: f32,
    /// Rows per column.
    pub rows: usize,
    /// `[x0, x1]` of factory column A, factory column B and the user column.
    pub cols: [[f32; 2]; 3],
    pub sk: f32,
}

impl PresetMenuLayout {
    pub fn new(bar: &BarRects, sk: f32) -> Self {
        let rows = MENU_ROWS;
        let pad = 8.0 * sk;
        let header_h = 30.0 * sk;
        let row_h = 34.0 * sk;
        let gutter = 8.0 * sk;
        let h = pad * 2.0 + header_h + rows as f32 * row_h;
        let x0 = bar.preset_box[0];
        let x1 = bar.preset_box[2].max(x0 + 1706.);
        let above = bar.preset_box[1] - 6.0 * sk;
        let y1 = if above < h {
            bar.preset_box[3] + 6.0 * sk + h
        } else {
            above
        };
        let y0 = (y1 - h).max(16.0);
        let inner = (x1 - x0) - pad * 2.0 - gutter * 2.0;
        let fw = inner * 0.37;
        let uw = inner - fw * 2.0;
        let a0 = x0 + pad;
        let b0 = a0 + fw + gutter;
        let u0 = b0 + fw + gutter;
        Self {
            finish: None,
            bounds: [x0, y0, x1, y1],
            pad,
            header_h,
            row_h,
            gutter,
            rows,
            cols: [[a0, a0 + fw], [b0, b0 + fw], [u0, u0 + uw]],
            sk,
        }
    }

    /// Top of the first row.
    #[inline]
    pub fn rows_y0(&self) -> f32 {
        self.bounds[1] + self.pad + self.header_h
    }

    fn cell(&self, col: usize, row: usize) -> [f32; 4] {
        // Both edges from the row index, so adjacent rows share an exact boundary.
        let y0 = self.rows_y0() + row as f32 * self.row_h;
        let y1 = self.rows_y0() + (row + 1) as f32 * self.row_h;
        [self.cols[col][0], y0, self.cols[col][1], y1]
    }

    /// Row rect of visible factory slot `i` (column-major: `0..rows` in A, then B).
    pub fn factory_rect(&self, i: usize) -> [f32; 4] {
        self.cell((i / self.rows).min(1), i % self.rows)
    }

    /// Visible factory slots (both columns).
    #[inline]
    pub fn factory_slots(&self) -> usize {
        self.rows * 2
    }

    /// Largest valid scroll offset for `n` shown factory presets (a column's row at a time).
    pub fn max_factory_scroll(&self, n: usize) -> usize {
        n.saturating_sub(self.factory_slots())
    }

    fn header_rect(&self, col: usize) -> [f32; 4] {
        let y0 = self.bounds[1] + self.pad + 2.0 * self.sk;
        [
            self.cols[col][0],
            y0,
            self.cols[col][1],
            y0 + self.header_h - 4.0 * self.sk,
        ]
    }

    /// The category filter in the header over factory column A (click: next; right click:
    /// previous).
    pub fn category_rect(&self) -> [f32; 4] {
        self.header_rect(0)
    }

    /// The search field in the header over factory column B (click: cleared).
    pub fn search_rect(&self) -> [f32; 4] {
        self.header_rect(1)
    }

    /// The SETTINGS chip at the right of the user column's header (opens the settings card).
    pub fn settings_rect(&self) -> [f32; 4] {
        let h = self.header_rect(2);
        let w = 124.0 * self.sk;
        [h[2] - w, h[1], h[2], h[3]]
    }

    /// The two factory columns (for wheel scrolling).
    pub fn factory_columns_rect(&self) -> [f32; 4] {
        [
            self.cols[0][0],
            self.rows_y0(),
            self.cols[1][1],
            self.bounds[3],
        ]
    }

    /// Only the stock browser reserves its last user row for the save footer.
    #[inline]
    pub fn user_slots(&self) -> usize {
        self.rows - usize::from(self.finish.is_none())
    }

    /// Largest valid scroll offset for `n_user` presets.
    pub fn max_user_scroll(&self, n_user: usize) -> usize {
        n_user.saturating_sub(self.user_slots())
    }

    /// Row rect of visible user slot `slot`.
    pub fn user_rect(&self, slot: usize) -> [f32; 4] {
        self.cell(2, slot)
    }

    /// The `×` delete button inside visible user slot `slot`.
    pub fn user_delete_rect(&self, slot: usize) -> [f32; 4] {
        let r = self.user_rect(slot);
        let s = self.row_h - 8.0 * self.sk;
        let cy = (r[1] + r[3]) * 0.5;
        [
            r[2] - 6.0 * self.sk - s,
            cy - s * 0.5,
            r[2] - 6.0 * self.sk,
            cy + s * 0.5,
        ]
    }

    /// The `+ SAVE CURRENT...` footer row.
    pub fn save_footer_rect(&self) -> [f32; 4] {
        self.cell(2, self.rows - 1)
    }

    /// The whole user column (for wheel scrolling).
    pub fn user_column_rect(&self) -> [f32; 4] {
        [
            self.cols[2][0],
            self.bounds[1],
            self.cols[2][1],
            self.bounds[3],
        ]
    }

    /// What `(fx, fy)` is on inside the open menu (`None` outside its bounds; the menu
    /// background is [`HitTarget::PresetToggle`]).
    ///
    /// `factory` is the factory presets' indices shown (the browser's filter), of which the
    /// first `factory_scroll` are scrolled away; a factory row answers its preset's index.
    pub fn hit(
        &self,
        fx: f32,
        fy: f32,
        n_user: usize,
        scroll: usize,
        factory: &[usize],
        factory_scroll: usize,
    ) -> Option<HitTarget> {
        let in_rect = |r: [f32; 4]| fx >= r[0] && fx < r[2] && fy >= r[1] && fy < r[3];
        let b = self.bounds;
        if !(fx >= b[0] && fx <= b[2] && fy >= b[1] && fy <= b[3]) {
            return None;
        }
        if in_rect(self.category_rect()) {
            return Some(HitTarget::PresetCategory);
        }
        if in_rect(self.search_rect()) {
            return Some(HitTarget::PresetSearch);
        }
        if in_rect(self.settings_rect()) {
            return Some(HitTarget::PresetSettings);
        }
        let fscroll = factory_scroll.min(self.max_factory_scroll(factory.len()));
        for slot in 0..self.factory_slots() {
            let Some(&i) = factory.get(fscroll + slot) else {
                break;
            };
            if in_rect(self.factory_rect(slot)) {
                return Some(HitTarget::PresetItem(i));
            }
        }
        let scroll = scroll.min(self.max_user_scroll(n_user));
        for slot in 0..self.user_slots() {
            let idx = scroll + slot;
            if idx >= n_user {
                break;
            }
            if in_rect(self.user_delete_rect(slot)) {
                return Some(HitTarget::UserPresetDelete(idx));
            }
            if in_rect(self.user_rect(slot)) {
                return Some(HitTarget::UserPresetItem(idx));
            }
        }
        if self.finish.is_none() && in_rect(self.save_footer_rect()) {
            return Some(HitTarget::PresetSave);
        }
        Some(HitTarget::PresetToggle)
    }
}

/// Computes the face-space bounds `[x0, y0, x1, y1]` of the upward-opening preset dropdown menu.
pub fn preset_menu_bounds(bar: &BarRects, sk: f32) -> [f32; 4] {
    PresetMenuLayout::new(bar, sk).bounds
}

/// What the open preset menu shows.
#[derive(Clone, Copy, Debug)]
pub struct PresetMenuView<'a> {
    /// Highlighted factory preset (`None` while a user preset is loaded).
    pub active_factory: Option<usize>,
    /// Path of the loaded user preset.
    pub active_user: Option<&'a std::path::Path>,
    pub user_presets: &'a [crate::user_presets::UserPresetSummary],
    /// How many user presets the folder holds (`user_presets` is those the filter shows).
    pub user_total: usize,
    pub user_scroll: usize,
    pub hover: Option<HitTarget>,
    /// The factory presets' indices the browser shows (its category and search).
    pub factory: &'a [usize],
    /// The first of them shown.
    pub factory_scroll: usize,
    /// The category shown (`None`: all).
    pub category: Option<&'a str>,
    /// The search typed.
    pub search: &'a str,
    /// The skin's ink for the menu's highlights (`None`: the built-in amber).
    pub accent: Option<[u8; 3]>,
}

/// Draws the upward-opening two-column factory + user preset menu above the preset bar.
pub fn draw_preset_menu_upward(
    pixmap: &mut Pixmap,
    lay: &PresetMenuLayout,
    v: &PresetMenuView<'_>,
) {
    let sk = lay.sk;
    let m = lay.bounds;
    let (x, y, w, h) = (m[0], m[1], m[2] - m[0], m[3] - m[1]);
    let r = lay.finish.map_or(6. * sk, |f| f.radius);
    let row_h = lay.row_h;
    let hover = v.hover;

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
    fill_rrect(
        pixmap,
        x,
        y,
        w,
        h,
        r,
        lay.finish
            .map_or(Color::from_rgba8(14, 15, 18, 248), |f| paint(f.glass)),
    );
    stroke_rrect(
        pixmap,
        x + 0.8 * sk,
        y + 0.8 * sk,
        w - 1.6 * sk,
        h - 1.6 * sk,
        r,
        1.4 * sk,
        lay.finish
            .map_or(Color::from_rgba8(226, 174, 82, 205), |f| paint(f.trim)),
    );

    // Column headers + hairline dividers
    let head_cell = 1.9 * sk;
    let head_cy = y + lay.pad + lay.header_h * 0.5;
    let head_col = lay
        .finish
        .map_or(Color::from_rgba8(176, 150, 108, 230), |f| paint(f.text));
    let n_user = v.user_presets.len();
    let scroll = v.user_scroll.min(lay.max_user_scroll(n_user));
    let user_head = if lay.finish.is_some() {
        // Leave room for the Settings key even at the narrowest cabinet width.
        if n_user > lay.user_slots() {
            format!("{}/{}", scroll + 1, n_user)
        } else {
            format!("USER  {n_user}")
        }
    } else if n_user > lay.user_slots() {
        format!(
            "USER PRESETS  {}-{}/{}",
            scroll + 1,
            (scroll + lay.user_slots()).min(n_user),
            n_user
        )
    } else {
        "USER PRESETS".to_string()
    };
    // The category filter and the search field: chips in the header over the factory columns.
    let n_shown = v.factory.len();
    let cat_text = format!(
        "< {} >  {}",
        v.category.unwrap_or("ALL PRESETS").to_uppercase(),
        n_shown
    );
    let search_text = if v.search.is_empty() {
        "SEARCH: TYPE A NAME OR TAG".to_string()
    } else {
        format!("SEARCH: {}_", v.search.to_uppercase())
    };
    for (rr, active, hovered) in [
        (
            lay.category_rect(),
            v.category.is_some(),
            hover == Some(HitTarget::PresetCategory),
        ),
        (
            lay.search_rect(),
            !v.search.is_empty(),
            hover == Some(HitTarget::PresetSearch),
        ),
    ] {
        fill_rrect(
            pixmap,
            rr[0],
            rr[1],
            rr[2] - rr[0],
            rr[3] - rr[1],
            3.5 * sk,
            if hovered {
                lay.finish
                    .map_or(Color::from_rgba8(56, 46, 30, 235), |f| f.row(true))
            } else {
                lay.finish
                    .map_or(Color::from_rgba8(26, 24, 21, 225), |f| f.row(false))
            },
        );
        stroke_rrect(
            pixmap,
            rr[0],
            rr[1],
            rr[2] - rr[0],
            rr[3] - rr[1],
            3.5 * sk,
            1.0 * sk,
            lay.finish.map_or(
                Color::from_rgba8(200, 150, 76, if active || hovered { 230 } else { 120 }),
                |f| paint(if active || hovered { f.lamp } else { f.trim }),
            ),
        );
    }
    // The SETTINGS chip at the right of the user column's header.
    let set_r = lay.settings_rect();
    let set_hover = hover == Some(HitTarget::PresetSettings);
    if let Some(finish) = lay.finish {
        finish.button(pixmap, set_r, "SETTINGS", false, set_hover, head_cell);
    } else {
        fill_rrect(
            pixmap,
            set_r[0],
            set_r[1],
            set_r[2] - set_r[0],
            set_r[3] - set_r[1],
            3.5 * sk,
            if set_hover {
                Color::from_rgba8(56, 46, 30, 235)
            } else {
                Color::from_rgba8(26, 24, 21, 225)
            },
        );
        stroke_rrect(
            pixmap,
            set_r[0],
            set_r[1],
            set_r[2] - set_r[0],
            set_r[3] - set_r[1],
            3.5 * sk,
            1.0 * sk,
            Color::from_rgba8(200, 150, 76, if set_hover { 230 } else { 120 }),
        );
        crate::panel::draw_text_5x7(
            pixmap,
            "SETTINGS",
            set_r[0] + 10.0 * sk,
            head_cy - 3.5 * head_cell,
            head_cell,
            set_r[2] - set_r[0] - 14.0 * sk,
            if set_hover {
                Color::from_rgba8(255, 236, 182, 255)
            } else {
                head_col
            },
        );
    }
    for (col, text) in [(0, cat_text), (1, search_text), (2, user_head)] {
        let right = if col == 2 {
            set_r[0] - 8.0 * sk
        } else {
            lay.cols[col][1] - 4.0 * sk
        };
        crate::panel::draw_text_5x7(
            pixmap,
            &text,
            lay.cols[col][0] + 12.0 * sk,
            head_cy - 3.5 * head_cell,
            head_cell,
            right - lay.cols[col][0] - 12.0 * sk,
            head_col,
        );
    }
    let mut rule = Paint::default();
    rule.set_color(
        lay.finish
            .map_or(Color::from_rgba8(96, 80, 56, 170), |f| paint(f.trim)),
    );
    if let Some(rr) = tiny_skia::Rect::from_xywh(
        x + lay.pad,
        lay.rows_y0() - 2.0 * sk,
        w - lay.pad * 2.0,
        1.0 * sk,
    ) {
        pixmap.fill_rect(rr, &rule, Transform::identity(), None);
    }
    for c in 1..3 {
        let dx = lay.cols[c][0] - lay.gutter * 0.5;
        if let Some(rr) = tiny_skia::Rect::from_xywh(
            dx,
            y + lay.pad + 4.0 * sk,
            1.0 * sk,
            h - lay.pad * 2.0 - 8.0 * sk,
        ) {
            pixmap.fill_rect(rr, &rule, Transform::identity(), None);
        }
    }

    let row_bg = |pix: &mut Pixmap, rr: [f32; 4], hovered: bool, active: bool| {
        if hovered || active {
            fill_rrect(
                pix,
                rr[0],
                rr[1] + 2.0 * sk,
                rr[2] - rr[0],
                row_h - 4.0 * sk,
                3.5 * sk,
                if hovered {
                    lay.finish
                        .map_or(Color::from_rgba8(56, 46, 30, 235), |f| f.row(true))
                } else {
                    lay.finish
                        .map_or(Color::from_rgba8(32, 30, 26, 225), |f| f.row(false))
                },
            );
        }
    };
    let active_dot = |pix: &mut Pixmap, cx: f32, cy: f32| {
        let mut dot_paint = Paint::default();
        dot_paint.anti_alias = true;
        dot_paint.set_color(
            lay.finish
                .map_or(Color::from_rgba8(255, 182, 68, 255), |f| paint(f.lamp)),
        );
        if let Some(circle) = PathBuilder::from_circle(cx, cy, 4.2 * sk) {
            pix.fill_path(
                &circle,
                &dot_paint,
                tiny_skia::FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    };
    let active_ink = lay
        .finish
        .map(|f| f.lamp)
        .or(v.accent)
        .map_or(Color::from_rgba8(255, 188, 84, 255), |[r, g, b]| {
            Color::from_rgba8(r, g, b, 255)
        });
    let text_col = |hovered: bool, active: bool| {
        if hovered {
            lay.finish
                .map_or(Color::from_rgba8(255, 236, 182, 255), |f| paint(f.lamp))
        } else if active {
            active_ink
        } else {
            lay.finish
                .map_or(Color::from_rgba8(222, 218, 206, 235), |f| paint(f.text))
        }
    };

    // Factory presets (two columns)
    let cell = 1.95 * sk;
    let tag_cell = 1.55 * sk;
    let fscroll = v.factory_scroll.min(lay.max_factory_scroll(n_shown));
    if n_shown == 0 {
        let rr = lay.factory_rect(0);
        crate::panel::draw_text_5x7(
            pixmap,
            "NO PRESET MATCHES",
            rr[0] + 24.0 * sk,
            (rr[1] + rr[3]) * 0.5 - 3.5 * tag_cell,
            tag_cell,
            rr[2] - rr[0] - 30.0 * sk,
            lay.finish
                .map_or(Color::from_rgba8(120, 110, 96, 200), |f| paint(f.muted())),
        );
    }
    for slot in 0..lay.factory_slots() {
        let Some(&i) = v.factory.get(fscroll + slot) else {
            break;
        };
        let preset = &crate::presets::FACTORY_PRESETS[i];
        let rr = lay.factory_rect(slot);
        let cy = (rr[1] + rr[3]) * 0.5;
        let is_active = v.active_factory == Some(i);
        let is_hover = hover == Some(HitTarget::PresetItem(i));
        row_bg(pixmap, rr, is_hover, is_active);
        if is_active {
            active_dot(pixmap, rr[0] + 12.0 * sk, cy);
        }
        // Category tag, right-aligned in dim amber
        let cat = preset.category.as_str();
        let tag_w = (cat.chars().count() as f32 - 1.0) * 6.2 * tag_cell + 5.0 * tag_cell;
        crate::panel::draw_text_5x7(
            pixmap,
            cat,
            rr[2] - 10.0 * sk - tag_w,
            cy - 3.5 * tag_cell,
            tag_cell,
            tag_w + tag_cell,
            lay.finish
                .map_or(Color::from_rgba8(150, 118, 76, 210), |f| paint(f.muted())),
        );
        let txt = format!("{:02}  {}", i + 1, preset.name);
        crate::panel::draw_text_5x7(
            pixmap,
            &txt,
            rr[0] + 24.0 * sk,
            cy - 3.5 * cell,
            cell,
            (rr[2] - rr[0]) - 24.0 * sk - tag_w - 18.0 * sk,
            text_col(is_hover, is_active),
        );
    }

    // User presets column (scroll window) + save footer
    if n_user == 0 {
        let rr = lay.user_rect(0);
        crate::panel::draw_text_5x7(
            pixmap,
            if v.user_total > 0 {
                "NO PRESET MATCHES"
            } else {
                "NO USER PRESETS YET"
            },
            rr[0] + 24.0 * sk,
            (rr[1] + rr[3]) * 0.5 - 3.5 * tag_cell,
            tag_cell,
            rr[2] - rr[0] - 30.0 * sk,
            lay.finish
                .map_or(Color::from_rgba8(120, 110, 96, 200), |f| paint(f.muted())),
        );
    }
    for slot in 0..lay.user_slots() {
        let idx = scroll + slot;
        let Some(up) = v.user_presets.get(idx) else {
            break;
        };
        let rr = lay.user_rect(slot);
        let cy = (rr[1] + rr[3]) * 0.5;
        let is_active = v.active_user == Some(up.path.as_path());
        let del_hover = hover == Some(HitTarget::UserPresetDelete(idx));
        let is_hover = hover == Some(HitTarget::UserPresetItem(idx)) || del_hover;
        row_bg(pixmap, rr, is_hover, is_active);
        if is_active {
            active_dot(pixmap, rr[0] + 12.0 * sk, cy);
        }
        let dr = lay.user_delete_rect(slot);
        crate::panel::draw_text_5x7(
            pixmap,
            &up.name,
            rr[0] + 24.0 * sk,
            cy - 3.5 * cell,
            cell,
            dr[0] - (rr[0] + 24.0 * sk) - 6.0 * sk,
            text_col(is_hover, is_active),
        );
        if is_hover {
            // Hover `×` delete button
            let (dw, dh) = (dr[2] - dr[0], dr[3] - dr[1]);
            fill_rrect(
                pixmap,
                dr[0],
                dr[1],
                dw,
                dh,
                3.0 * sk,
                if del_hover {
                    Color::from_rgba8(150, 40, 30, 240)
                } else {
                    lay.finish
                        .map_or(Color::from_rgba8(40, 30, 26, 230), |f| f.row(false))
                },
            );
            let mut pb = PathBuilder::new();
            let k = dw * 0.28;
            let (cx, ccy) = ((dr[0] + dr[2]) * 0.5, (dr[1] + dr[3]) * 0.5);
            pb.move_to(cx - k, ccy - k);
            pb.line_to(cx + k, ccy + k);
            pb.move_to(cx + k, ccy - k);
            pb.line_to(cx - k, ccy + k);
            if let Some(path) = pb.finish() {
                let mut paint = Paint::default();
                paint.anti_alias = true;
                paint.set_color(if del_hover {
                    Color::from_rgba8(255, 230, 220, 255)
                } else {
                    Color::from_rgba8(220, 150, 130, 235)
                });
                pixmap.stroke_path(
                    &path,
                    &paint,
                    &Stroke {
                        width: 1.8 * sk,
                        line_cap: LineCap::Round,
                        ..Stroke::default()
                    },
                    Transform::identity(),
                    None,
                );
            }
        }
    }
    if lay.finish.is_some() {
        return;
    }
    let fr = lay.save_footer_rect();
    let f_hover = hover == Some(HitTarget::PresetSave);
    fill_rrect(
        pixmap,
        fr[0],
        fr[1] + 3.0 * sk,
        fr[2] - fr[0],
        row_h - 6.0 * sk,
        3.5 * sk,
        if f_hover {
            Color::from_rgba8(84, 56, 22, 240)
        } else {
            Color::from_rgba8(34, 28, 20, 230)
        },
    );
    stroke_rrect(
        pixmap,
        fr[0],
        fr[1] + 3.0 * sk,
        fr[2] - fr[0],
        row_h - 6.0 * sk,
        3.5 * sk,
        1.0 * sk,
        Color::from_rgba8(200, 150, 76, if f_hover { 240 } else { 170 }),
    );
    draw_text_5x7_centered(
        pixmap,
        "+ SAVE CURRENT...",
        (fr[0] + fr[2]) * 0.5,
        (fr[1] + fr[3]) * 0.5,
        cell,
        if f_hover {
            Color::from_rgba8(255, 226, 168, 255)
        } else {
            Color::from_rgba8(232, 184, 108, 240)
        },
    );
}

/// A line of the settings card: a setting the player can change (click: the next choice, right
/// click: the previous) or a line of information.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsRow {
    pub label: String,
    pub value: String,
    /// Whether clicking it changes it.
    pub action: bool,
}

/// Row `i` of the settings card (the preset menu's footprint, its rows spanning the width).
pub fn settings_row_rect(lay: &PresetMenuLayout, i: usize) -> [f32; 4] {
    let y0 = lay.rows_y0() + i as f32 * lay.row_h;
    [lay.cols[0][0], y0, lay.cols[2][1], y0 + lay.row_h]
}

/// What `(fx, fy)` is on in the open settings card: a row that changes something, the card
/// (anything else inside it), or nothing (outside).
pub fn settings_hit(
    lay: &PresetMenuLayout,
    rows: &[SettingsRow],
    fx: f32,
    fy: f32,
) -> Option<HitTarget> {
    let b = lay.bounds;
    if !(fx >= b[0] && fx <= b[2] && fy >= b[1] && fy <= b[3]) {
        return None;
    }
    for (i, row) in rows.iter().enumerate().take(lay.rows) {
        let r = settings_row_rect(lay, i);
        if row.action && fx >= r[0] && fx < r[2] && fy >= r[1] && fy < r[3] {
            return Some(HitTarget::SettingsRow(i));
        }
    }
    Some(HitTarget::SettingsCard)
}

/// Draws the settings card's page (`title` its heading) in the preset menu's footprint and
/// style.
pub fn draw_settings_card(
    pixmap: &mut Pixmap,
    lay: &PresetMenuLayout,
    title: &str,
    rows: &[SettingsRow],
    hover: Option<HitTarget>,
    accent: Option<[u8; 3]>,
) {
    let sk = lay.sk;
    let m = lay.bounds;
    let (x, y, w, h) = (m[0], m[1], m[2] - m[0], m[3] - m[1]);
    let r = lay.finish.map_or(6. * sk, |f| f.radius);
    let ink = lay
        .finish
        .map(|f| f.lamp)
        .or(accent)
        .map_or(Color::from_rgba8(255, 188, 84, 255), |[r, g, b]| {
            Color::from_rgba8(r, g, b, 255)
        });
    fill_rrect(
        pixmap,
        x + 4.0 * sk,
        y + 6.0 * sk,
        w,
        h,
        r,
        Color::from_rgba8(0, 0, 0, 200),
    );
    fill_rrect(
        pixmap,
        x,
        y,
        w,
        h,
        r,
        lay.finish
            .map_or(Color::from_rgba8(14, 15, 18, 248), |f| paint(f.glass)),
    );
    stroke_rrect(
        pixmap,
        x + 0.8 * sk,
        y + 0.8 * sk,
        w - 1.6 * sk,
        h - 1.6 * sk,
        r,
        1.4 * sk,
        lay.finish
            .map_or(Color::from_rgba8(226, 174, 82, 205), |f| paint(f.trim)),
    );
    let head_cell = 1.9 * sk;
    let head_cy = y + lay.pad + lay.header_h * 0.5;
    crate::panel::draw_text_5x7(
        pixmap,
        title,
        lay.cols[0][0] + 12.0 * sk,
        head_cy - 3.5 * head_cell,
        head_cell,
        w - 24.0 * sk,
        lay.finish
            .map_or(Color::from_rgba8(176, 150, 108, 230), |f| paint(f.text)),
    );
    let cell = 1.95 * sk;
    let label_w = (lay.cols[0][1] - lay.cols[0][0]) * 0.8;
    for (i, row) in rows.iter().enumerate().take(lay.rows) {
        let rr = settings_row_rect(lay, i);
        let cy = (rr[1] + rr[3]) * 0.5;
        let hovered = hover == Some(HitTarget::SettingsRow(i));
        if row.action {
            fill_rrect(
                pixmap,
                rr[0],
                rr[1] + 2.0 * sk,
                rr[2] - rr[0],
                lay.row_h - 4.0 * sk,
                3.5 * sk,
                if hovered {
                    lay.finish
                        .map_or(Color::from_rgba8(56, 46, 30, 235), |f| f.row(true))
                } else {
                    lay.finish
                        .map_or(Color::from_rgba8(26, 24, 21, 225), |f| f.row(false))
                },
            );
        }
        crate::panel::draw_text_5x7(
            pixmap,
            &row.label,
            rr[0] + 16.0 * sk,
            cy - 3.5 * cell,
            cell,
            label_w,
            lay.finish
                .map_or(Color::from_rgba8(176, 150, 108, 230), |f| paint(f.text)),
        );
        if let Some(finish) = lay.finish.filter(|_| row.action) {
            let left = rr[0] + 16. * sk + label_w;
            let right = rr[2] - 16. * sk;
            match row.value.as_str() {
                "ON" | "OFF" | "OPEN" => {
                    finish.button(
                        pixmap,
                        [left, rr[1], left + 94. * sk, rr[3]],
                        &row.value,
                        row.value == "ON",
                        hovered,
                        cell,
                    );
                    continue;
                }
                _ => {
                    for (x, label) in [(left, "<"), (right - 37. * sk, ">")] {
                        finish.button(
                            pixmap,
                            [x, rr[1], x + 37. * sk, rr[3]],
                            label,
                            false,
                            hovered,
                            cell,
                        );
                    }
                    crate::panel::draw_text_5x7(
                        pixmap,
                        &row.value,
                        left + 43. * sk,
                        cy - 3.5 * cell,
                        cell,
                        right - left - 86. * sk,
                        if hovered { paint(finish.text) } else { ink },
                    );
                    continue;
                }
            }
        }
        let value = if row.action {
            format!("< {} >", row.value)
        } else {
            row.value.clone()
        };
        crate::panel::draw_text_5x7(
            pixmap,
            &value,
            rr[0] + 16.0 * sk + label_w,
            cy - 3.5 * cell,
            cell,
            rr[2] - rr[0] - label_w - 32.0 * sk,
            if hovered {
                lay.finish
                    .map_or(Color::from_rgba8(255, 236, 182, 255), |f| paint(f.lamp))
            } else if row.action {
                ink
            } else {
                lay.finish
                    .map_or(Color::from_rgba8(222, 218, 206, 235), |f| paint(f.text))
            },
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
    draw_readouts(pixmap, readouts, values, touches_dirty, sk, None);
}

pub(crate) fn draw_readouts(
    pixmap: &mut Pixmap,
    readouts: &[OutputReadoutSpec],
    values: &[(String, bool)],
    touches_dirty: &impl Fn([u32; 4]) -> bool,
    sk: f32,
    finish: Option<Finish>,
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
        if let Some(f) = finish {
            let cell = cell.min((ro.rect[2] - ro.rect[0] - 10.) / (6.2 * txt.len().max(1) as f32));
            draw_text_5x7_centered(
                pixmap,
                txt,
                cx,
                cy,
                cell,
                paint(if active { f.lamp } else { f.muted() }),
            );
            continue;
        }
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

/// Draws the static oscilloscope graticule, center tick, and resting voice preview dots.
pub(crate) fn draw_stereo_scope_bg(
    pixmap: &mut Pixmap,
    scope: [f32; 4],
    get_norm: &impl Fn(&str) -> f32,
    sk: f32,
    finish: Option<Finish>,
) {
    let [x0, y0, x1, y1] = scope;
    let cy = (y0 + y1) * 0.5;
    let cx = (x0 + x1) * 0.5;
    let pad = 26.0 * sk;
    let span = ((x1 - x0) - pad * 2.0).max(10.0);

    // Subtle vintage oscilloscope graticule line + center tick
    crate::panel::stroke_round_line_aa(
        pixmap,
        [x0 + 16.0 * sk, cy],
        [x1 - 16.0 * sk, cy],
        1.4 * sk,
        finish.map_or(Color::from_rgba8(92, 68, 42, 170), |f| f.glow(85)),
    );
    let (left, right) = (cx - 0.8 * sk, cx + 0.8 * sk);
    let (top, bottom) = (y0 + 8.0 * sk, y1 - 8.0 * sk);
    crate::panel::fill_poly_aa(
        pixmap,
        &[[left, top], [right, top], [right, bottom], [left, bottom]],
        finish.map_or(Color::from_rgba8(135, 98, 56, 200), |f| f.glow(118)),
    );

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

    let draw_ghost = |pix: &mut Pixmap, pan: f64| {
        let px = cx + (pan as f32).clamp(-1.0, 1.0) * (span * 0.5);
        crate::panel::fill_circle_aa(
            pix,
            px,
            cy,
            4.6 * sk,
            finish.map_or(Color::from_rgba8(215, 148, 62, 62), |f| f.glow(70)),
        );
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
}

/// Draws the live 60 FPS glowing incandescent voice dots on the stereo scope (zero heap allocations).
pub(crate) fn draw_stereo_scope_dots(
    pixmap: &mut Pixmap,
    scope: [f32; 4],
    voice_dots: &[(f32, f32); 20],
    sk: f32,
    finish: Option<Finish>,
) {
    let [x0, y0, x1, y1] = scope;
    let cy = (y0 + y1) * 0.5;
    let cx = (x0 + x1) * 0.5;
    let pad = 26.0 * sk;
    let span = ((x1 - x0) - pad * 2.0).max(10.0);

    for &(pan, bright) in voice_dots.iter() {
        let b = bright.clamp(0.0, 1.0);
        if b < 0.015 {
            continue;
        }
        let px = cx + pan.clamp(-1.0, 1.0) * (span * 0.5);
        crate::panel::fill_circle_aa(
            pixmap,
            px,
            cy,
            (10.0 + 5.0 * b) * sk,
            finish.map_or(Color::from_rgba(1.0, 0.56, 0.14, 0.28 * b).unwrap(), |f| {
                f.glow((255. * (0.28 * b)) as u8)
            }),
        );
        crate::panel::fill_circle_aa(
            pixmap,
            px,
            cy,
            (4.8 + 2.2 * b) * sk,
            finish.map_or(
                Color::from_rgba(1.0, 0.80, 0.36, 0.45 + 0.55 * b).unwrap(),
                |f| f.glow((255. * (0.45 + 0.55 * b)) as u8),
            ),
        );
        if b > 0.35 {
            crate::panel::fill_circle_aa(
                pixmap,
                px,
                cy,
                2.2 * sk,
                Color::from_rgba(1.0, 0.96, 0.82, 0.75 * b).unwrap(),
            );
        }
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
    draw_stereo_scope_bg(pixmap, scope, get_norm, sk, None);
    draw_stereo_scope_dots(pixmap, scope, voice_dots, sk, None);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest() -> OutputManifest {
        serde_json::from_str(OUTPUT_MANIFEST_JSON).expect("output panel manifest")
    }

    #[test]
    fn drawer_ids_round_trip_and_only_panel_is_collapsed() {
        for (id, drawer, open) in [
            (0, ActiveDrawer::Panel, false),
            (1, ActiveDrawer::Output, true),
            (2, ActiveDrawer::Lfo, true),
            (3, ActiveDrawer::Arp, true),
        ] {
            assert_eq!(drawer as u32, id);
            assert_eq!(ActiveDrawer::from_u32(id), drawer);
            assert_eq!(drawer.is_open(), open);
        }
        assert_eq!(ActiveDrawer::default(), ActiveDrawer::Output);
        assert_eq!(ActiveDrawer::from_u32(u32::MAX), ActiveDrawer::Output);
    }

    #[test]
    fn output_button_lights_follow_voice_priority_and_stereo_state() {
        let manifest = manifest();
        for ([poly, unison, priority, doubled, placement, auto_gain], expected) in [
            (
                [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                ["mode_mono", "prio_low", "st_scatter", "pl_even"].as_slice(),
            ),
            (
                [1.0, 0.0, 0.5, 1.0, 1.0, 1.0],
                [
                    "mode_poly",
                    "prio_last",
                    "st_double",
                    "pl_center",
                    "auto_gain",
                ]
                .as_slice(),
            ),
            (
                [0.0, 1.0, 1.0, 1.0, 0.0, 0.0],
                ["mode_unison", "prio_high", "st_double", "pl_even"].as_slice(),
            ),
            (
                [1.0, 1.0, 1.0, 0.0, 1.0, 0.0],
                ["mode_unison", "prio_high", "st_scatter", "pl_center"].as_slice(),
            ),
        ] {
            let lights = eval_output_buttons(&manifest.buttons, &|id| match id {
                "poly" => poly,
                "unison" => unison,
                "note_priority" => priority,
                "doubled" => doubled,
                "placement" => placement,
                "auto_gain" => auto_gain,
                _ => panic!("unexpected button parameter {id}"),
            });
            assert_eq!(lights.len(), manifest.buttons.len());
            let mut lit = manifest
                .buttons
                .iter()
                .zip(lights)
                .filter_map(|(button, lit)| lit.then_some(button.id.as_str()))
                .collect::<Vec<_>>();
            let mut expected = expected.to_vec();
            lit.sort_unstable();
            expected.sort_unstable();
            assert_eq!(lit, expected);
        }
    }

    #[test]
    fn output_readouts_follow_voice_stereo_and_gain_state() {
        let manifest = manifest();
        for ([poly, unison, doubled, spread, auto_gain], gain_db, expected) in [
            (
                [0.0, 0.0, 0.0, 0.60, 0.0],
                -2.4,
                ["OFF", "OFF", "OFF", "OFF", "OFF"],
            ),
            (
                [0.0, 0.0, 1.0, 0.60, 1.0],
                -2.4,
                ["OFF", "60", "25", "32", "-2.4"],
            ),
            (
                [1.0, 0.0, 0.0, 0.0, 1.0],
                -0.01,
                ["8", "0", "OFF", "OFF", "0.0"],
            ),
            (
                [0.0, 1.0, 1.0, 0.60, 1.0],
                1.2,
                ["8", "60", "25", "32", "+1.2"],
            ),
        ] {
            let values = eval_output_readouts(
                &manifest.readouts,
                &|id| match id {
                    "poly" => poly,
                    "unison" => unison,
                    "voices" => 0.75,
                    "entropy" => 0.13,
                    "spread" => spread,
                    "inner" => 0.25,
                    "doubled" => doubled,
                    "double" => 0.32,
                    "drive" => 0.25,
                    "auto_gain" => auto_gain,
                    "level" => 0.5,
                    _ => panic!("unexpected readout parameter {id}"),
                },
                gain_db,
            );
            assert_eq!(values.len(), manifest.readouts.len());
            let actual: HashMap<_, _> = manifest
                .readouts
                .iter()
                .zip(&values)
                .map(|(spec, (text, lit))| (spec.id.as_str(), (text.as_str(), *lit)))
                .collect();
            assert_eq!(
                actual.len(),
                manifest.readouts.len(),
                "duplicate readout ID"
            );
            let expected: HashMap<_, _> = ["voices", "spread", "inner", "double", "auto_gain"]
                .into_iter()
                .zip(expected)
                .chain([("entropy", "13"), ("drive", "6.0"), ("level", "-9.0")])
                .map(|(id, text)| (id, (text, text != "OFF")))
                .collect();
            assert_eq!(actual, expected);
        }
    }
}
