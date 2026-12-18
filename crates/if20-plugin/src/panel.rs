#![allow(
    dead_code,
    clippy::too_many_arguments,
    clippy::field_reassign_with_default,
    clippy::needless_range_loop,
    clippy::unnecessary_cast,
    clippy::new_without_default
)]
pub(crate) mod atlas;
mod clip;
use clip::{Edges, CAPACITY};
pub(crate) mod star_card;
pub mod wave4;
use serde::Deserialize;
use std::collections::HashMap;
use tiny_skia::{
    BlendMode, Color, FilterQuality, LineCap, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke,
    Transform,
};

// Embed the 0-degree flat-orthographic Blender Cycles VST pack into the plugin binary.
const MANIFEST_JSON: &str = include_str!("../vst-pack/manifest.json");
const FACE_PNG: &[u8] = include_bytes!("../vst-pack/face-3d.png");
const KNOB_LARGE_PNG: &[u8] = include_bytes!("../vst-pack/knob-large-atlas.png");
const KNOB_DETENT_PNG: &[u8] = include_bytes!("../vst-pack/knob-large-detent-atlas.png");
const KNOB_SMALL_PNG: &[u8] = include_bytes!("../vst-pack/knob-small-atlas.png");
const SWITCH_PNG: &[u8] = include_bytes!("../vst-pack/slide-switch-atlas.png");
const TRIG_PNG: &[u8] = include_bytes!("../vst-pack/trig-button-atlas.png");
const PLUGS_PNG: &[u8] = include_bytes!("../vst-pack/patch-plugs-atlas.png");

#[derive(Debug, Deserialize)]
pub struct Manifest {
    pub face: FaceSpec,
    pub sprites: HashMap<String, SpriteMeta>,
    pub knobs: Vec<KnobSpec>,
    pub switches: Vec<SwitchSpec>,
    pub jacks: Vec<JackSpec>,
    pub leds: Vec<LedSpec>,
    pub trig_sw: TrigSpec,
}

#[derive(Debug, Deserialize)]
pub struct FaceSpec {
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Deserialize)]
pub struct SpriteMeta {
    pub cell_w: Option<u32>,
    pub cell_h: Option<u32>,
    pub w: Option<u32>,
    pub h: Option<u32>,
    pub anchor: [f32; 2],
    pub cols: Option<u32>,
    pub frames: Option<u32>,
    pub colors: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
pub struct KnobSpec {
    pub id: String,
    pub name: String,
    pub sprite: String,
    pub pos: [f32; 2],
    pub hit_r: f32,
    pub det: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
pub struct SwitchSpec {
    pub id: String,
    pub name: String,
    pub pos: [f32; 2],
    pub hit_w: f32,
    pub hit_h: f32,
}

#[derive(Debug, Deserialize)]
pub struct JackSpec {
    pub id: String,
    pub name: String,
    pub pos: [f32; 2],
    pub hit_r: f32,
    pub out: bool,
}

#[derive(Debug, Deserialize)]
pub struct LedSpec {
    pub id: String,
    pub pos: [f32; 2],
    pub sprite: String,
}

#[derive(Debug, Deserialize)]
pub struct TrigSpec {
    pub pos: [f32; 2],
    pub hit_r: f32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cable {
    pub a: usize,
    pub b: usize,
    pub color_idx: usize,
}

use crate::arp::{ArpHover, ArpModel, ArpPanelAssets, ArpParamsValues, ArpUiState};
use crate::lfo::{
    draw_knob_mod_rings, draw_lfo_drag_cord, draw_lfo_jack_cables, draw_lfo_target_highlights,
    knob_anchors_from_manifests, KnobAnchor, LfoHit, LfoModTarget, LfoPanelAssets, LfoPanelView,
    LfoReading, LfoRouting, LfoSettings, PopupHit, LFOS,
};
use crate::midi_learn::{learnable_index, LEARNABLE, LEARNABLE_COUNT};
use crate::output_panel::{
    draw_bottom_bar, draw_output_buttons, draw_preset_menu_upward, draw_settings_card,
    eval_output_buttons_into, eval_output_readouts_into, settings_hit, ActiveDrawer, BarView,
    OutputAssets, OutputUiState, PresetMenuLayout, PresetMenuView, RailRects, SettingsRow,
    OUTPUT_MANIFEST_JSON,
};
use crate::user_presets::UserPresetSummary;
use plugin_kit_learn::Cc;
use plugin_kit_pixels::{copy as copy_pixels, Damage, Rect as PixelRect};

/// Real-time telemetry & state needed to render whichever lower drawer is active (plus knob mod rings).
pub struct DrawerRenderInput<'a> {
    pub output: OutputUiState,
    pub lfo_settings: &'a [LfoSettings; LFOS],
    pub lfo_readings: &'a [LfoReading; LFOS],
    pub lfo_routing: &'a LfoRouting,
    pub lfo_patch_gen: u64,
    pub arp_params: &'a ArpParamsValues,
    pub arp_records: &'a arp_contour::Records,
    pub arp_records_gen: u64,
    pub arp_sequence: arp_contour::Sequence,
}

/// What the typed-value popover shows, and over which knob (face pixels).
#[derive(Clone, Debug, PartialEq)]
pub struct TypedPopover {
    pub cx: f32,
    pub cy: f32,
    pub name: String,
    pub text: String,
}

/// The typed-value popover's box: above the knob, inside the face.
pub fn typed_popover_rect(pop: &TypedPopover, fw: f32, fh: f32, sk: f32) -> [f32; 4] {
    let (w, h) = (390.0 * sk, 74.0 * sk);
    let x = (pop.cx - w * 0.5).clamp(4.0, (fw - w - 4.0).max(4.0));
    let y = (pop.cy - h - 46.0 * sk).clamp(4.0, (fh - h - 4.0).max(4.0));
    [x, y, x + w, y + h]
}

/// Draws the typed-value popover in the preset menu's style (dark glass, amber ink).
pub fn draw_typed_popover(pixmap: &mut Pixmap, pop: &TypedPopover, fw: f32, fh: f32, sk: f32) {
    draw_entry(pixmap, pop, fw, fh, sk, None)
}

fn draw_entry(
    pixmap: &mut Pixmap,
    pop: &TypedPopover,
    fw: f32,
    fh: f32,
    sk: f32,
    finish: Option<wave4::Finish>,
) {
    let [x0, y0, x1, y1] = typed_popover_rect(pop, fw, fh, sk);
    let (w, h, r) = (x1 - x0, y1 - y0, 6.0 * sk);
    fill_rrect(
        pixmap,
        x0 + 3.0 * sk,
        y0 + 5.0 * sk,
        w,
        h,
        r,
        Color::from_rgba8(0, 0, 0, 190),
    );
    fill_rrect(
        pixmap,
        x0,
        y0,
        w,
        h,
        r,
        finish.map_or(Color::from_rgba8(14, 15, 18, 248), |f| {
            wave4::paint(f.glass)
        }),
    );
    stroke_rrect(
        pixmap,
        x0 + 0.8 * sk,
        y0 + 0.8 * sk,
        w - 1.6 * sk,
        h - 1.6 * sk,
        r,
        1.4 * sk,
        finish.map_or(Color::from_rgba8(226, 174, 82, 205), |f| {
            wave4::paint(f.trim)
        }),
    );
    let cell = 1.9 * sk;
    draw_text_5x7(
        pixmap,
        &format!("{}  ENTER: SET  ESC: CANCEL", pop.name),
        x0 + 12.0 * sk,
        y0 + 12.0 * sk,
        cell * 0.8,
        w - 24.0 * sk,
        finish.map_or(Color::from_rgba8(176, 150, 108, 230), |f| {
            wave4::paint(f.text)
        }),
    );
    draw_text_5x7(
        pixmap,
        &pop.text,
        x0 + 12.0 * sk,
        y0 + 36.0 * sk,
        cell * 1.3,
        w - 24.0 * sk,
        finish.map_or(Color::from_rgba8(255, 188, 84, 255), |f| {
            wave4::paint(f.lamp)
        }),
    );
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HitTarget {
    Knob(usize),
    Switch(usize),
    Trig,
    Jack(usize),
    ResizeGrip,
    PresetPrev,
    PresetToggle,
    PresetNext,
    /// Factory preset `0..FACTORY_PRESETS.len()` in the open menu.
    PresetItem(usize),
    /// User preset (index into `PanelRenderer::user_presets`) in the open menu.
    UserPresetItem(usize),
    /// The hover `×` delete button of a user preset in the open menu.
    UserPresetDelete(usize),
    /// Steel-rail `SAVE` button, or the menu's `+ SAVE CURRENT...` footer.
    PresetSave,
    /// The open menu's category filter (click: next category; right click: previous).
    PresetCategory,
    /// The open menu's search field (click: cleared).
    PresetSearch,
    /// The open menu's SETTINGS chip (opens the settings card).
    PresetSettings,
    /// A row of the open settings card that changes something (click: next; right click:
    /// previous).
    SettingsRow(usize),
    /// Anything else inside the open settings card.
    SettingsCard,
    /// Steel-rail quality toggle, `LO` half.
    QualityLo,
    /// Steel-rail quality toggle, `HI` half.
    QualityHi,
    /// The PITCH (0) or MOD (1) wheel in the rail's preset display.
    Wheel(usize),
    /// The PITCH (0) or MOD (1) wheel in the KEYS drawer (themed cabinets): the same two
    /// parameters as [`HitTarget::Wheel`], told apart so each outlines only its own wheel.
    KeyWheel(usize),
    PresetClearCables,
    TabPanel,
    TabOutput,
    TabLfo,
    TabArp,
    TabKeys,
    OutputButton(usize),
    Lfo(LfoHit),
    ArpArea,
}

#[derive(Clone, Copy, Debug)]
pub enum LedColor {
    Red,
    Amber,
}

#[derive(Clone, Copy, Debug)]
pub struct LedLevels {
    pub on: f32,
    pub mg: f32,
    pub eg: f32,
    pub peak: f32,
    pub esptrig: f32,
}

impl Default for LedLevels {
    fn default() -> Self {
        Self {
            on: 0.72,
            mg: 0.0,
            eg: 0.0,
            peak: 0.0,
            esptrig: 0.0,
        }
    }
}

/// Face-space inclusive-exclusive bounding box `[x0, y0, x1, y1]`.
pub type FaceRect = [u32; 4];

/// Everything the cabinet ARP drawer's still layer is painted from: the arpeggiator's
/// signature without its step, the keys, the pointer, the placement and the cabinet.
#[derive(Clone, Copy, PartialEq)]
struct ArpStillKey {
    sig: u64,
    keys: arp_contour::KeySet,
    down: arp_contour::KeySet,
    hover: Option<ArpHover>,
    point: Option<i64>,
    step: Option<usize>,
    origin: [u32; 2],
    scale: u32,
    frame: [u32; 2],
    pack: usize,
}

pub struct PanelRenderer {
    pub manifest: Manifest,
    face: Pixmap,
    wave: Option<std::sync::Arc<wave4::Pack>>,
    pub motion: wave4::Motion,
    knob_large: Vec<Pixmap>,
    knob_detent: Vec<Pixmap>,
    knob_small: Vec<Pixmap>,
    /// Per-knob cached spatially-lit & angle-aligned interpolated Pixmap
    knob_cache: Vec<Option<(f32, Pixmap)>>,
    switches: Vec<Pixmap>,
    trig: Vec<Pixmap>,
    plugs: Vec<Pixmap>,
    /// The plug sheet, re-sliced (and re-tinted) on every theme change; the other stock sheets
    /// are dropped once this editor has its frames.
    plug_sheet: std::sync::Arc<Pixmap>,
    pub frame: Pixmap,
    pub cables: Vec<Cable>,
    /// Real-time point-to-point cable currently being drawn: (origin_jack_idx, live_cursor_face_px)
    pub pending_jack: Option<(usize, [f32; 2])>,
    pub next_color_idx: usize,

    // Dirty-tracking state so idle/drag frames only touch changed tiles (<1ms at any window size)
    full_dirty: bool,
    prev_knobs: Vec<f32>,
    prev_switches: Vec<bool>,
    prev_trig: bool,
    prev_leds: [f32; 5],
    prev_cables: Vec<Cable>,
    prev_pending: Option<PendingPatch>,
    prev_placed_bounds: Option<FaceRect>,
    cords: Vec<(Cable, wave4::CordLayer)>,
    bends: HashMap<(usize, usize), [f32; 2]>,
    prev_pending_bounds: Option<FaceRect>,
    prev_rings: Vec<RingState>,

    // 3-tier stacked layout (main MS-20 face + 3D preset/tab bar + switchable 3840x900 drawers)
    pub output: OutputAssets,
    pub lfo: LfoPanelAssets,
    pub arp: ArpPanelAssets,
    pub arp_ui: ArpUiState,
    pub knob_anchors: Vec<KnobAnchor>,
    pub lfo_drag: Option<(usize, [f32; 2])>,
    /// Target whose CA-72 modulation depth pop-up card is currently open.
    pub lfo_popup: Option<LfoModTarget>,
    /// The typed-value popover over a knob (`typed_entry.rs`).
    pub typed_popover: Option<TypedPopover>,
    /// The editor's PITCH (-1..1) and MOD (0..1) wheels.
    pub wheels: [f32; 2],
    pub lfo_popup_hover: Option<PopupHit>,
    pub lfo_depth_drag_lfo: Option<usize>,
    pub main_face_h: u32,
    pub bar_y: u32,
    pub bar_h: u32,
    pub output_y: u32,
    pub output_h: u32,
    pub active_drawer: ActiveDrawer,
    prev_drawer: ActiveDrawer,
    prev_out_buttons: Vec<bool>,
    prev_out_readouts: Vec<(String, bool)>,
    prev_scope_sig: u64,
    lfo_backing: Option<crate::lfo::Backing>,
    stock_arp: Option<crate::arp::StockPlate>,
    /// The cabinet ARP drawer's still layer (everything but the playing step's marks) and
    /// what it was painted for. While it holds, a running playhead repaints only the columns
    /// it leaves and enters, and the LOOP readout, over it.
    arp_still: Option<Pixmap>,
    arp_still_key: Option<ArpStillKey>,
    /// Where the live layer was painted: the playing step's column and the LOOP readout.
    prev_arp_live: [FaceRect; 2],
    prev_lfo_view: Option<LfoViewState>,
    prev_arp_sig: u64,
    prev_arp_keys: arp_contour::KeySet,
    prev_down: arp_contour::KeySet,
    prev_arp_hover: Option<ArpHover>,
    prev_arp_point: Option<i64>,
    /// The arpeggiator was playing at the last frame (its tab's glow behind other drawers).
    prev_arp_running: bool,
    prev_lfo_drag: Option<(usize, [i32; 2])>,
    prev_lfo_popup: Option<LfoModTarget>,
    prev_lfo_popup_hover: Option<PopupHit>,
    prev_lfo_depth_drag_lfo: Option<usize>,
    prev_lfo_patch_gen: u64,
    prev_rev2: bool,

    // Preset & tab bar state (sits in bar-3d.png below the main faceplate)
    pub preset_idx: usize,
    pub preset_modified: bool,
    pub preset_menu_open: bool,
    pub preset_hover: Option<HitTarget>,
    /// The user presets the menu shows: [`Self::all_user_presets`] through the category filter
    /// and the search ([`Self::filter_user_presets`]). `UserPresetItem` indexes this list.
    pub user_presets: Vec<UserPresetSummary>,
    /// Every user preset in the folder (refreshed by the editor when the menu opens and after
    /// save/delete, through [`Self::set_user_presets`]).
    pub all_user_presets: Vec<UserPresetSummary>,
    /// First visible user preset in the menu's user column.
    pub user_scroll: usize,
    /// The menu's category filter: an index into [`crate::presets::CATEGORIES`] (`None`: all).
    pub preset_category: Option<usize>,
    /// The menu's search, typed while it is open.
    pub preset_search: String,
    /// First visible factory preset among those the filter shows.
    pub factory_scroll: usize,
    /// The open menu shows the settings card instead of the presets.
    pub settings_open: bool,
    star_scene: plugin_kit_update::star::Scene,
    star_changed: bool,
    /// The settings card's lines (the editor fills them when it opens and after a change).
    pub settings_rows: Vec<SettingsRow>,
    /// The settings card's heading (its page's).
    pub settings_title: &'static str,
    /// The skin's ink for the preset display and menus (`None`: the built-in amber).
    pub accent: Option<[u8; 3]>,
    /// The loaded user preset (`None` = the factory slot `preset_idx` is shown).
    pub active_user: Option<UserPresetSummary>,
    /// Inline Save-As name being typed in the VFD (`None` = not saving).
    pub save_prompt: Option<String>,
    /// Short-lived VFD status line (set and expired by the editor).
    pub vfd_message: Option<String>,
    /// MIDI Learn: the [`LEARNABLE`] index armed for learning.
    pub midi_armed: Option<usize>,
    /// MIDI Learn: `(channel, cc)` bound to each [`LEARNABLE`] index.
    pub midi_cc: [Option<Cc>; LEARNABLE_COUNT],
    prev_midi_armed: Option<usize>,
    prev_midi_cc: [Option<Cc>; LEARNABLE_COUNT],
    prev_bar_state: Option<BarState>,
    // Pre-allocated per-frame scratch buffers and static caches (0 heap allocs in steady state)
    scratch_knobs: Vec<f32>,
    scratch_switches: Vec<bool>,
    scratch_out_buttons: Vec<bool>,
    scratch_out_readouts: Vec<(String, bool)>,
    scratch_rings: Vec<RingState>,
    scratch_damaged_anchors: Vec<KnobAnchor>,
    scratch_elements: Vec<FaceRect>,
    scratch_damage: Damage,
    cached_midi_spots: Vec<MidiSpot>,
    cached_midi_drawer: Option<ActiveDrawer>,
    prev_scope_params: [u32; 7],
}

/// Everything that changes the preset rail / open menu pixels (dirty tracking).
#[derive(Clone, Debug, PartialEq)]
struct BarState {
    preset_idx: usize,
    modified: bool,
    menu_open: bool,
    hover: Option<HitTarget>,
    cables: usize,
    rev2: bool,
    quality_hi: bool,
    ultra: bool,
    wheels: [i32; 2],
    user_count: usize,
    user_scroll: usize,
    preset_category: Option<usize>,
    preset_search: String,
    factory_scroll: usize,
    settings_open: bool,
    settings_rows: Vec<SettingsRow>,
    settings_title: &'static str,
    accent: Option<[u8; 3]>,
    active_user: Option<std::path::PathBuf>,
    active_user_name: Option<String>,
    save_prompt: Option<String>,
    message: Option<String>,
    midi_armed: Option<usize>,
    midi_armed_cc: Option<u8>,
}

impl BarState {
    fn wheels_q(w: [f32; 2]) -> [i32; 2] {
        w.map(|v| (v * 512.0).round() as i32)
    }

    fn armed_cc(panel: &PanelRenderer) -> Option<u8> {
        panel
            .midi_armed
            .and_then(|i| panel.midi_cc.get(i).copied().flatten())
            .map(|c| c.cc)
    }

    fn matches(&self, panel: &PanelRenderer, rev2: bool, quality_hi: bool, ultra: bool) -> bool {
        self.preset_idx == panel.preset_idx
            && self.modified == panel.preset_modified
            && self.menu_open == panel.preset_menu_open
            && self.hover == panel.preset_hover
            && self.cables == panel.cables.len()
            && self.rev2 == rev2
            && self.quality_hi == quality_hi
            && self.ultra == ultra
            && self.wheels == Self::wheels_q(panel.wheels)
            && self.user_count == panel.user_presets.len()
            && self.user_scroll == panel.user_scroll
            && self.preset_category == panel.preset_category
            && self.preset_search == panel.preset_search
            && self.factory_scroll == panel.factory_scroll
            && self.settings_open == panel.settings_open
            && self.settings_rows == panel.settings_rows
            && self.settings_title == panel.settings_title
            && self.accent == panel.accent
            && self.active_user.as_deref() == panel.active_user.as_ref().map(|u| u.path.as_path())
            && self.active_user_name.as_deref()
                == panel.active_user.as_ref().map(|u| u.name.as_str())
            && self.save_prompt == panel.save_prompt
            && self.message == panel.vfd_message
            && self.midi_armed == panel.midi_armed
            && self.midi_armed_cc == Self::armed_cc(panel)
    }

    fn from_panel(panel: &PanelRenderer, rev2: bool, quality_hi: bool, ultra: bool) -> Self {
        Self {
            preset_idx: panel.preset_idx,
            modified: panel.preset_modified,
            menu_open: panel.preset_menu_open,
            hover: panel.preset_hover,
            cables: panel.cables.len(),
            rev2,
            quality_hi,
            ultra,
            wheels: Self::wheels_q(panel.wheels),
            user_count: panel.user_presets.len(),
            user_scroll: panel.user_scroll,
            preset_category: panel.preset_category,
            preset_search: panel.preset_search.clone(),
            factory_scroll: panel.factory_scroll,
            settings_open: panel.settings_open,
            settings_rows: panel.settings_rows.clone(),
            settings_title: panel.settings_title,
            accent: panel.accent,
            active_user: panel.active_user.as_ref().map(|u| u.path.clone()),
            active_user_name: panel.active_user.as_ref().map(|u| u.name.clone()),
            save_prompt: panel.save_prompt.clone(),
            message: panel.vfd_message.clone(),
            midi_armed: panel.midi_armed,
            midi_armed_cc: Self::armed_cc(panel),
        }
    }
}

/// A visible learnable control with where its MIDI Learn ring and `CC` pill go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MidiSpot {
    /// [`LEARNABLE`] index.
    pub learn: usize,
    pub cx: f32,
    pub cy: f32,
    /// Ring half extents (`hw == hh` and `round` for knobs).
    pub hw: f32,
    pub hh: f32,
    pub round: bool,
    /// Whether this spot carries the `CC` pill (one per parameter for button groups).
    pub badge: bool,
    /// The control's own sprite rect (restored whole with its ring / pill).
    pub sprite: FaceRect,
}

/// The parameter an Output-panel push-button drives (for MIDI Learn).
pub fn output_button_param_id(button_id: &str) -> Option<&'static str> {
    Some(match button_id {
        "mode_mono" | "mode_poly" => "poly",
        "mode_unison" => "unison",
        "prio_low" | "prio_last" | "prio_high" => "note_priority",
        "st_scatter" | "st_double" => "doubled",
        "pl_even" | "pl_center" => "placement",
        "auto_gain" => "auto_gain",
        _ => return None,
    })
}

pub(crate) fn slice_atlas(
    sheet: &Pixmap,
    cell_w: u32,
    cell_h: u32,
    cols: u32,
    count: u32,
) -> Vec<Pixmap> {
    let mut out = Vec::with_capacity(count as usize);
    let sw = sheet.width() as usize;
    let cw = cell_w as usize;
    let ch = cell_h as usize;
    let src = sheet.data();
    for i in 0..count {
        let col = (i % cols) as usize;
        let row = (i / cols) as usize;
        let mut cell = Pixmap::new(cell_w, cell_h).expect("cell pixmap");
        let dst = cell.data_mut();
        for y in 0..ch {
            let s0 = ((row * ch + y) * sw + col * cw) * 4;
            let d0 = y * cw * 4;
            dst[d0..d0 + cw * 4].copy_from_slice(&src[s0..s0 + cw * 4]);
        }
        out.push(cell);
    }
    out
}

fn parse_hex_color(hx: &str) -> Color {
    let h = hx.trim_start_matches('#');
    let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(200);
    let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(80);
    let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(80);
    Color::from_rgba8(r, g, b, 255)
}

#[inline]
fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
fn linear_to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Studio light field multiplier matching `face-3d.png`'s top-left key softbox falloff
/// so right-side knobs (`VOLUME`, `ESP`) sit naturally in the same lighting as the steel plate.
#[inline]
fn studio_light_gain(pos: [f32; 2], face_w: f32, face_h: f32) -> f32 {
    let u = (pos[0] / face_w).clamp(0.0, 1.0);
    let v = (pos[1] / face_h).clamp(0.0, 1.0);
    1.03 - 0.14 * u - 0.02 * v
}

/// Catmull-Rom bicubic weight kernel for crisp, blur-free sub-degree knob rotation.
#[inline]
fn catmull_rom_weights(t: f32) -> [f32; 4] {
    let t2 = t * t;
    let t3 = t2 * t;
    [
        -0.5 * t + t2 - 0.5 * t3,
        1.0 - 2.5 * t2 + 1.5 * t3,
        0.5 * t + 2.0 * t2 - 1.5 * t3,
        -0.5 * t2 + 0.5 * t3,
    ]
}

#[inline]
fn sample_bicubic(src: &[u8], w: usize, h: usize, sx: f32, sy: f32) -> [f32; 4] {
    if sx < 1.0 || sy < 1.0 || sx >= (w - 2) as f32 || sy >= (h - 2) as f32 {
        return [0.0; 4];
    }
    let ix = sx.floor() as isize;
    let iy = sy.floor() as isize;
    let wx = catmull_rom_weights(sx - ix as f32);
    let wy = catmull_rom_weights(sy - iy as f32);

    let mut acc = [0.0_f32; 4];
    for j in 0..4 {
        let row = ((iy + j as isize - 1) as usize) * w;
        let ky = wy[j];
        // Prove the whole four-pixel footprint once per row. Preserve
        // tap order so the filtered bytes round exactly as before.
        let start = (row + ix as usize - 1) * 4;
        let samples = src[start..start + 16].as_chunks::<4>().0;
        let mut pixel = [0.0; 4];
        for (sample, weight) in samples.iter().zip(wx) {
            for c in 0..4 {
                pixel[c] += f32::from(sample[c]) * weight;
            }
        }
        for c in 0..4 {
            acc[c] += pixel[c] * ky;
        }
    }
    acc
}

/// Apply spatial studio lighting gain cleanly to a premultiplied RGBA knob sprite.
fn copy_lit_knob(src_pix: &Pixmap, light_gain: f32, dst: &mut Pixmap) {
    let s = src_pix.data();
    let d = dst.data_mut();
    if (light_gain - 1.0).abs() < 0.005 {
        d.copy_from_slice(s);
        return;
    }
    for (out, p) in d.chunks_exact_mut(4).zip(s.chunks_exact(4)) {
        let a = p[3];
        if a == 0 {
            out.copy_from_slice(&[0, 0, 0, 0]);
        } else {
            // Preserve premultiplied invariant (rgb <= a)
            let am = a as f32;
            out[0] = (p[0] as f32 * light_gain).clamp(0.0, am).round() as u8;
            out[1] = (p[1] as f32 * light_gain).clamp(0.0, am).round() as u8;
            out[2] = (p[2] as f32 * light_gain).clamp(0.0, am).round() as u8;
            out[3] = a;
        }
    }
}

/// Angle-aligned rotational frame interpolation with Catmull-Rom bicubic sharpness
/// and studio-matched spatial lighting.
pub fn blend_rotated_knob(
    f0: &Pixmap,
    f1: &Pixmap,
    t: f32,
    ax: f32,
    ay: f32,
    body_r: f32,
    dtheta_rad: f32,
    light_gain: f32,
    dst: &mut Pixmap,
) {
    let w = f0.width() as usize;
    let h = f0.height() as usize;
    let s0 = f0.data();
    let s1 = f1.data();
    let out = dst.data_mut();

    let a0 = t * dtheta_rad;
    let a1 = -(1.0 - t) * dtheta_rad;
    let (s_a0, c_a0) = a0.sin_cos();
    let (s_a1, c_a1) = a1.sin_cos();
    let w0 = 1.0 - t;
    let w1 = t;
    let r_rot_max = body_r + 2.2;
    let r_rot_max_sq = r_rot_max * r_rot_max;

    for y in 0..h {
        let dy = y as f32 - ay;
        let dy2 = dy * dy;
        let row = y * w * 4;
        for x in 0..w {
            let dx = x as f32 - ax;
            let r2 = dx * dx + dy2;
            let idx = row + x * 4;

            if r2 >= r_rot_max_sq {
                // Pure cast-shadow zone: unrotated in world space, smooth blend
                out[idx] = (s0[idx] as f32 * w0 + s1[idx] as f32 * w1).round() as u8;
                out[idx + 1] = (s0[idx + 1] as f32 * w0 + s1[idx + 1] as f32 * w1).round() as u8;
                out[idx + 2] = (s0[idx + 2] as f32 * w0 + s1[idx + 2] as f32 * w1).round() as u8;
                out[idx + 3] = (s0[idx + 3] as f32 * w0 + s1[idx + 3] as f32 * w1).round() as u8;
            } else {
                let sx0 = ax + dx * c_a0 + dy * s_a0;
                let sy0 = ay - dx * s_a0 + dy * c_a0;
                let sx1 = ax + dx * c_a1 + dy * s_a1;
                let sy1 = ay - dx * s_a1 + dy * c_a1;

                let p0 = sample_bicubic(s0, w, h, sx0, sy0);
                let p1 = sample_bicubic(s1, w, h, sx1, sy1);

                let r = r2.sqrt();
                let shadow_mix = smoothstep(body_r - 0.5, r_rot_max, r);
                let (rr, gg, bb, aa) = if shadow_mix <= 0.001 {
                    (
                        (p0[0] * w0 + p1[0] * w1) * light_gain,
                        (p0[1] * w0 + p1[1] * w1) * light_gain,
                        (p0[2] * w0 + p1[2] * w1) * light_gain,
                        p0[3] * w0 + p1[3] * w1,
                    )
                } else {
                    let bm = 1.0 - shadow_mix;
                    let rot_r = (p0[0] * w0 + p1[0] * w1) * light_gain;
                    let rot_g = (p0[1] * w0 + p1[1] * w1) * light_gain;
                    let rot_b = (p0[2] * w0 + p1[2] * w1) * light_gain;
                    let rot_a = p0[3] * w0 + p1[3] * w1;
                    let sh_r = s0[idx] as f32 * w0 + s1[idx] as f32 * w1;
                    let sh_g = s0[idx + 1] as f32 * w0 + s1[idx + 1] as f32 * w1;
                    let sh_b = s0[idx + 2] as f32 * w0 + s1[idx + 2] as f32 * w1;
                    let sh_a = s0[idx + 3] as f32 * w0 + s1[idx + 3] as f32 * w1;
                    (
                        rot_r * bm + sh_r * shadow_mix,
                        rot_g * bm + sh_g * shadow_mix,
                        rot_b * bm + sh_b * shadow_mix,
                        rot_a * bm + sh_a * shadow_mix,
                    )
                };
                let a_clamped = aa.clamp(0.0, 255.0);
                out[idx] = rr.clamp(0.0, a_clamped).round() as u8;
                out[idx + 1] = gg.clamp(0.0, a_clamped).round() as u8;
                out[idx + 2] = bb.clamp(0.0, a_clamped).round() as u8;
                out[idx + 3] = a_clamped.round() as u8;
            }
        }
    }
}

/// Physically-based multi-brightness 3mm epoxy-dome LED shader in linear light.
pub fn render_physical_led(
    pixmap: &mut Pixmap,
    cx: f32,
    cy: f32,
    color: LedColor,
    level: f32,
    scale: f32,
) {
    let b = level.clamp(0.0, 1.0);
    if b <= 0.004 {
        return;
    }

    let die_drive = b.powf(0.85);
    let dome_drive = b.powf(1.05);
    let spill_drive = b.powf(1.65);

    let (sat_rgb, mid_rgb, hot_rgb, spill_rgb) = match color {
        LedColor::Red => (
            [1.00_f32, 0.018, 0.004],
            [1.00_f32, 0.14, 0.018],
            [1.00_f32, 0.72, 0.42],
            [1.00_f32, 0.035, 0.008],
        ),
        LedColor::Amber => (
            [1.00_f32, 0.34, 0.008],
            [1.00_f32, 0.62, 0.06],
            [1.00_f32, 0.93, 0.64],
            [1.00_f32, 0.48, 0.03],
        ),
    };

    let w = pixmap.width() as i32;
    let h = pixmap.height() as i32;
    let max_r_base = 26.0 + 22.0 * b;
    let max_r = (max_r_base * scale).ceil() as i32;
    let x0 = ((cx.floor() as i32) - max_r).max(0);
    let x1 = ((cx.ceil() as i32) + max_r).min(w - 1);
    let y0 = ((cy.floor() as i32) - max_r).max(0);
    let y1 = ((cy.ceil() as i32) + max_r).min(h - 1);

    let data = pixmap.data_mut();
    let dome_r = 9.0_f32;
    let bezel_outer_r = 12.3_f32;
    let inv_scale = 1.0 / scale.max(0.25);

    for py in y0..=y1 {
        let dy = ((py as f32) + 0.5 - cy) * inv_scale;
        let row_off = (py as usize) * (w as usize) * 4;
        for px in x0..=x1 {
            let dx = ((px as f32) + 0.5 - cx) * inv_scale;
            let r = dx.hypot(dy);
            if r > max_r_base {
                continue;
            }

            let idx = row_off + (px as usize) * 4;
            let br = srgb_to_linear(data[idx] as f32 / 255.0);
            let bg = srgb_to_linear(data[idx + 1] as f32 / 255.0);
            let bb = srgb_to_linear(data[idx + 2] as f32 / 255.0);

            let mut er = 0.0_f32;
            let mut eg = 0.0_f32;
            let mut eb = 0.0_f32;

            let in_dome = 1.0 - smoothstep(dome_r - 1.1, dome_r + 0.5, r);
            if in_dome > 0.001 {
                let rn = (r / dome_r).min(1.0);
                let nz = (1.0 - rn * rn).max(0.0).sqrt();
                let die_r = (dx + 0.6).hypot(dy + 0.8);

                let body = (0.35 + 0.65 * nz.powf(0.55)) * dome_drive * 1.45;
                let rim_band = smoothstep(0.52, 0.84, rn) * (1.0 - smoothstep(0.86, 1.0, rn));
                let rim_dir =
                    0.55 + 0.45 * ((dx * 0.5 + dy * 0.866) / (r.max(0.5))).clamp(-0.4, 1.0);
                let rim = rim_band * rim_dir * dome_drive * 0.72;

                let die_core =
                    (-die_r * die_r / (2.0 * (2.35 + 1.25 * b).powi(2))).exp() * die_drive;
                let hot = smoothstep(0.32, 1.0, b)
                    * (-die_r * die_r / (2.0 * (1.55 + 0.75 * b).powi(2))).exp();

                er += in_dome
                    * (sat_rgb[0] * (body + rim)
                        + mid_rgb[0] * die_core * 1.35
                        + hot_rgb[0] * hot * 1.55);
                eg += in_dome
                    * (sat_rgb[1] * (body + rim)
                        + mid_rgb[1] * die_core * 1.35
                        + hot_rgb[1] * hot * 1.55);
                eb += in_dome
                    * (sat_rgb[2] * (body + rim)
                        + mid_rgb[2] * die_core * 1.35
                        + hot_rgb[2] * hot * 1.55);
            }

            let bezel_lip = smoothstep(dome_r - 0.4, dome_r + 0.6, r)
                * (1.0 - smoothstep(dome_r + 0.7, dome_r + 2.2, r));
            if bezel_lip > 0.001 {
                let lip_amt = bezel_lip * spill_drive * 0.24;
                er += sat_rgb[0] * lip_amt;
                eg += sat_rgb[1] * lip_amt;
                eb += sat_rgb[2] * lip_amt;
            }

            let outside_bezel = smoothstep(bezel_outer_r - 1.6, bezel_outer_r + 1.4, r);
            if outside_bezel > 0.001 && spill_drive > 0.005 {
                let d_panel = (r - dome_r).max(0.0);
                let sigma = 7.5 + 4.5 * b;
                let inv_sq = 1.0 / (1.0 + (d_panel / sigma).powf(2.25));
                let outer_cut = 1.0 - smoothstep(max_r_base * 0.62, max_r_base, r);
                let surf_luma = (0.2126 * br + 0.7152 * bg + 0.0722 * bb).clamp(0.02, 0.55);
                let tex_mod = 0.72 + 0.65 * surf_luma;
                let spill = outside_bezel * inv_sq * outer_cut * spill_drive * 0.42 * tex_mod;
                er += spill_rgb[0] * spill;
                eg += spill_rgb[1] * spill;
                eb += spill_rgb[2] * spill;
            }

            let high_bloom = smoothstep(0.58, 1.0, b);
            if high_bloom > 0.001 {
                let glare = (-r * r / (2.0 * (8.2 + 3.0 * b).powi(2))).exp() * high_bloom * 0.16;
                er += sat_rgb[0] * glare;
                eg += sat_rgb[1] * glare;
                eb += sat_rgb[2] * glare;
            }

            let mut lr = br + er;
            let mut lg = bg + eg;
            let mut lb = bb + eb;
            let peak = lr.max(lg).max(lb);
            if peak > 0.85 {
                let mapped = 0.85 + (peak - 0.85) / (1.0 + (peak - 0.85) * 1.4);
                let scale_p = mapped / peak;
                lr *= scale_p;
                lg *= scale_p;
                lb *= scale_p;
                let sat_lift = ((peak - 1.15) * 0.14).clamp(0.0, 0.35);
                lr = lr + (mapped - lr) * sat_lift;
                lg = lg + (mapped - lg) * sat_lift;
                lb = lb + (mapped - lb) * sat_lift;
            }

            data[idx] = (linear_to_srgb(lr) * 255.0).round().clamp(0.0, 255.0) as u8;
            data[idx + 1] = (linear_to_srgb(lg) * 255.0).round().clamp(0.0, 255.0) as u8;
            data[idx + 2] = (linear_to_srgb(lb) * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
}

#[inline]
fn rects_intersect(a: FaceRect, b: FaceRect) -> bool {
    a[0] < b[2] && a[2] > b[0] && a[1] < b[3] && a[3] > b[1]
}

fn clamp_rect(x0: i32, y0: i32, x1: i32, y1: i32, fw: u32, fh: u32) -> FaceRect {
    [
        x0.max(0).min(fw as i32) as u32,
        y0.max(0).min(fh as i32) as u32,
        x1.max(0).min(fw as i32) as u32,
        y1.max(0).min(fh as i32) as u32,
    ]
}

#[derive(Clone, Copy, PartialEq)]
struct PendingPatch {
    from: usize,
    snapped_to: Option<usize>,
    end: [f32; 2],
    color_idx: usize,
}

#[derive(PartialEq)]
struct LfoViewState {
    settings: [LfoSettings; LFOS],
    // The scope and jack halos use phase, value and activity. Fade is already in value.
    readings: [(f32, f32, bool); LFOS],
    routing: LfoRouting,
}

#[derive(PartialEq)]
struct RingState {
    anchor: KnobAnchor,
    sources: [Option<(f32, f32, bool)>; LFOS],
    bounds: FaceRect,
}

fn union_rect(a: FaceRect, b: FaceRect) -> FaceRect {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

fn pixel_bounds(bounds: [f32; 4], w: u32, h: u32) -> FaceRect {
    clamp_rect(
        bounds[0].floor() as i32,
        bounds[1].floor() as i32,
        bounds[2].ceil() as i32,
        bounds[3].ceil() as i32,
        w,
        h,
    )
}

#[inline]
fn to_pk_rect(r: FaceRect) -> PixelRect {
    PixelRect::new(r[0] as i32, r[1] as i32, r[2] as i32, r[3] as i32)
}

#[inline]
fn from_pk_rect(r: PixelRect) -> FaceRect {
    [r.left as u32, r.top as u32, r.right as u32, r.bottom as u32]
}

/// Restore all pixels of every element touched by damage without bounding-box inflation
/// across diagonal neighbors (0 heap allocations).
fn expand_damage_into(
    damage: &mut Damage,
    dirty: &[FaceRect],
    elements: &mut Vec<FaceRect>,
    bounds: PixelRect,
) {
    damage.clear();
    let add_unique = |damage: &mut Damage, r: FaceRect| {
        if let Some(c) = to_pk_rect(r).intersection(bounds) {
            if !damage.rects().iter().any(|&d| {
                d.left <= c.left && d.top <= c.top && d.right >= c.right && d.bottom >= c.bottom
            }) {
                damage.add(c);
            }
        }
    };
    for &r in dirty {
        add_unique(damage, r);
    }
    loop {
        let before = elements.len();
        let mut i = 0;
        while i < elements.len() {
            let r = elements[i];
            if damage
                .rects()
                .iter()
                .any(|&d| rects_intersect(r, from_pk_rect(d)))
            {
                add_unique(damage, r);
                elements.swap_remove(i);
            } else {
                i += 1;
            }
        }
        if elements.len() == before {
            break;
        }
    }
}

impl PanelRenderer {
    pub fn new() -> Self {
        let mut manifest: Manifest = serde_json::from_str(MANIFEST_JSON).expect("manifest.json");
        let face = Pixmap::decode_png(FACE_PNG).expect("face-3d.png");

        let kl_meta = &manifest.sprites["knob_large"];
        let kd_meta = &manifest.sprites["knob_large_detent"];
        let ks_meta = &manifest.sprites["knob_small"];
        let sw_meta = &manifest.sprites["slide_switch"];
        let tr_meta = &manifest.sprites["trig_button"];
        let pl_meta = &manifest.sprites["patch_plugs"];

        // Every stock sheet, held only while this editor slices its frames.
        let stock = atlas::Stock::hold();
        let knob_large = slice_atlas(
            &stock.large,
            kl_meta.cell_w.unwrap(),
            kl_meta.cell_h.unwrap(),
            kl_meta.cols.unwrap(),
            kl_meta.frames.unwrap(),
        );
        let knob_detent = slice_atlas(
            &stock.selector,
            kd_meta.cell_w.unwrap(),
            kd_meta.cell_h.unwrap(),
            kd_meta.cols.unwrap(),
            kd_meta.frames.unwrap(),
        );
        let knob_small = slice_atlas(
            &stock.small,
            ks_meta.cell_w.unwrap(),
            ks_meta.cell_h.unwrap(),
            ks_meta.cols.unwrap(),
            ks_meta.frames.unwrap(),
        );
        let switches = slice_atlas(
            &stock.switch,
            sw_meta.cell_w.unwrap(),
            sw_meta.cell_h.unwrap(),
            sw_meta.cols.unwrap(),
            sw_meta.frames.unwrap(),
        );
        let trig = slice_atlas(
            &stock.trigger,
            tr_meta.cell_w.unwrap(),
            tr_meta.cell_h.unwrap(),
            tr_meta.cols.unwrap(),
            tr_meta.frames.unwrap(),
        );
        let plugs = patch_plugs(&stock.plug, pl_meta);
        let main_face_h = manifest.face.h;
        let (mut output, stacked_face, bar_y, bar_h, output_h) =
            OutputAssets::load_and_stack(&face);
        let output_y = bar_y + bar_h;
        manifest.face.h = stacked_face.height();

        let lfo = LfoPanelAssets::new(output_y as f32);
        let arp = ArpPanelAssets::load();
        let plug_sheet = stock.plug.clone();
        drop(stock);
        let mut arp_ui = ArpUiState::default();
        arp_ui.origin = [0.0, output_y as f32];
        let knob_anchors =
            knob_anchors_from_manifests(MANIFEST_JSON, OUTPUT_MANIFEST_JSON, output_y as f32);

        // Append Output Panel knobs & switches into the unified 4K hardware control lists
        manifest.knobs.append(&mut output.manifest.knobs);
        manifest.switches.append(&mut output.manifest.switches);

        let frame = Pixmap::new(stacked_face.width(), stacked_face.height()).expect("frame pixmap");
        let knob_count = manifest.knobs.len();
        let sw_count = manifest.switches.len();
        let out_btn_count = output.manifest.buttons.len();
        let out_ro_count = output.manifest.readouts.len();

        Self {
            manifest,
            face: stacked_face,
            wave: None,
            motion: Default::default(),
            knob_large,
            knob_detent,
            knob_small,
            knob_cache: vec![None; knob_count],
            switches,
            trig,
            plugs,
            plug_sheet,
            frame,
            cables: Vec::new(),
            pending_jack: None,
            next_color_idx: 0,
            full_dirty: true,
            prev_knobs: vec![-1.0; knob_count],
            prev_switches: vec![false; sw_count],
            prev_trig: false,
            prev_leds: [-1.0; 5],
            prev_cables: Vec::new(),
            prev_pending: None,
            prev_placed_bounds: None,
            cords: Vec::new(),
            bends: HashMap::new(),
            prev_pending_bounds: None,
            prev_rings: Vec::with_capacity(32),
            output,
            lfo,
            arp,
            arp_ui,
            knob_anchors,
            lfo_drag: None,
            lfo_popup: None,
            typed_popover: None,
            wheels: [0.0; 2],
            lfo_popup_hover: None,
            lfo_depth_drag_lfo: None,
            main_face_h,
            bar_y,
            bar_h,
            output_y,
            output_h,
            active_drawer: ActiveDrawer::Output,
            prev_drawer: ActiveDrawer::Output,
            prev_out_buttons: vec![false; out_btn_count],
            prev_out_readouts: (0..out_ro_count)
                .map(|_| (String::with_capacity(16), false))
                .collect(),
            prev_scope_sig: 0,
            lfo_backing: None,
            stock_arp: None,
            arp_still: None,
            arp_still_key: None,
            prev_arp_live: [[0; 4]; 2],
            prev_lfo_view: None,
            prev_arp_sig: 0,
            prev_arp_keys: arp_contour::KeySet::default(),
            prev_down: arp_contour::KeySet::default(),
            prev_arp_hover: None,
            prev_arp_point: None,
            prev_arp_running: false,
            prev_lfo_drag: None,
            prev_lfo_popup: None,
            prev_lfo_popup_hover: None,
            prev_lfo_depth_drag_lfo: None,
            prev_lfo_patch_gen: u64::MAX,
            prev_rev2: false,
            preset_idx: 0,
            preset_modified: false,
            preset_menu_open: false,
            preset_hover: None,
            user_presets: Vec::new(),
            all_user_presets: Vec::new(),
            user_scroll: 0,
            preset_category: None,
            preset_search: String::new(),
            factory_scroll: 0,
            settings_open: false,
            star_scene: plugin_kit_update::star::Scene::Hidden,
            star_changed: false,
            settings_rows: Vec::new(),
            settings_title: crate::settings_card::Page::Main.title(),
            accent: None,
            active_user: None,
            save_prompt: None,
            vfd_message: None,
            midi_armed: None,
            midi_cc: [None; LEARNABLE_COUNT],
            prev_midi_armed: None,
            prev_midi_cc: [None; LEARNABLE_COUNT],
            prev_bar_state: None,
            scratch_knobs: vec![0.0; knob_count],
            scratch_switches: vec![false; sw_count],
            scratch_out_buttons: vec![false; out_btn_count],
            scratch_out_readouts: (0..out_ro_count)
                .map(|_| (String::with_capacity(16), false))
                .collect(),
            scratch_rings: Vec::with_capacity(32),
            scratch_damaged_anchors: Vec::with_capacity(32),
            scratch_elements: Vec::with_capacity(256),
            scratch_damage: {
                let mut d = Damage::new();
                for i in 0..128 {
                    d.add(plugin_kit_pixels::Rect::new(i * 4, 0, i * 4 + 1, 1));
                }
                d.clear();
                d
            },
            cached_midi_spots: Vec::new(),
            cached_midi_drawer: None,
            prev_scope_params: [0; 7],
        }
    }

    pub(crate) fn themed(&self) -> bool {
        self.wave.is_some()
    }

    #[inline]
    pub fn active_h(&self) -> u32 {
        if self.active_drawer == ActiveDrawer::Output {
            self.wave
                .as_ref()
                .and_then(|p| p.native_height())
                .unwrap_or(self.output_y + self.output_h)
        } else if self.active_drawer.is_open() {
            self.output_y + self.output_h
        } else {
            self.output_y
        }
    }

    /// Finds the modulatable knob or MS-20 patchbay INPUT jack under `(fx, fy)` (for LFO drag/hover).
    pub fn modulatable_target_at(&self, fx: f32, fy: f32) -> Option<LfoModTarget> {
        for a in &self.knob_anchors {
            if a.target.is_output_panel() && self.active_drawer != ActiveDrawer::Output {
                continue;
            }
            let extra = if a.target.is_patch_jack() { 10.0 } else { 14.0 };
            if (fx - a.cx).hypot(fy - a.cy) <= a.r + extra {
                return Some(a.target);
            }
        }
        None
    }

    /// Returns the currently visible anchor for `target` (if any).
    pub fn anchor_for_target(&self, target: LfoModTarget) -> Option<KnobAnchor> {
        if target.is_output_panel() && self.active_drawer != ActiveDrawer::Output {
            return None;
        }
        self.knob_anchors
            .iter()
            .find(|a| a.target == target)
            .copied()
    }

    /// Reserve the engraved legend below the dial for both popup painting and hit testing.
    pub(crate) fn popup_anchor(&self, target: LfoModTarget) -> Option<KnobAnchor> {
        let mut anchor = self.anchor_for_target(target)?;
        if self.wave.is_some() && !target.is_patch_jack() {
            anchor.r += 60.;
        }
        Some(anchor)
    }

    /// Opening a drawer from the rail: whatever floated over the old one (the preset
    /// browser, its settings card, an LFO popup, a hover) closes, so the new drawer is the
    /// only thing drawn and hit below the rail.
    pub fn open_drawer(&mut self, drawer: ActiveDrawer) {
        self.preset_menu_open = false;
        self.settings_open = false;
        self.preset_hover = None;
        self.lfo_popup = None;
        self.lfo_popup_hover = None;
        // The pointer left the old drawer for the rail: no ARP control or step stays lit
        // when ARP opens again (the next move hit-tests afresh).
        self.arp_ui.hover = None;
        self.arp_ui.hovered_step = None;
        self.active_drawer = drawer;
        self.invalidate_all();
    }

    pub fn invalidate_all(&mut self) {
        self.full_dirty = true;
    }

    #[inline]
    fn scale_k(&self) -> f32 {
        self.manifest.face.w as f32 / 2400.0
    }

    /// Face-space `[x0, y0, x1, y1]` of the 3D Preset & Tab bridge rail below the main panel.
    pub fn preset_bar_bounds(&self) -> [f32; 4] {
        [
            0.0,
            self.bar_y as f32,
            self.manifest.face.w as f32,
            (self.bar_y + self.bar_h) as f32,
        ]
    }

    /// The one shared geometry of the upward preset menu (drawing, dirty rects, hit-testing).
    /// The factory presets' indices the menu shows (its category filter and search).
    pub fn shown_factory(&self) -> Vec<usize> {
        crate::presets::filter_factory(self.preset_category_name(), &self.preset_search)
    }

    /// The menu's category filter by name (`None`: all).
    pub fn preset_category_name(&self) -> Option<&'static str> {
        self.preset_category
            .and_then(|i| crate::presets::CATEGORIES.get(i).copied())
    }

    /// Steps the category filter forward (`step` 1) or back (-1) through all, then each
    /// category; the factory list returns to its top.
    /// Sets the folder's user presets and filters them as the menu shows them.
    pub fn set_user_presets(&mut self, all: Vec<UserPresetSummary>) {
        self.all_user_presets = all;
        self.filter_user_presets();
    }

    /// Filters [`Self::all_user_presets`] by the menu's category and search into
    /// [`Self::user_presets`], as the factory columns are filtered.
    pub fn filter_user_presets(&mut self) {
        if self.all_user_presets.is_empty() && self.user_presets.is_empty() {
            return;
        }
        let category = self.preset_category_name();
        let shown: Vec<UserPresetSummary> = self
            .all_user_presets
            .iter()
            .filter(|s| crate::presets::summary_matches(s, category, &self.preset_search))
            .cloned()
            .collect();
        if shown != self.user_presets {
            self.user_presets = shown;
            let max = self
                .preset_menu_layout()
                .max_user_scroll(self.user_presets.len());
            self.user_scroll = self.user_scroll.min(max);
        }
    }

    pub fn step_preset_category(&mut self, step: isize) {
        let n = crate::presets::CATEGORIES.len() as isize + 1;
        let at = self.preset_category.map_or(0, |i| i as isize + 1);
        let next = (at + step).rem_euclid(n);
        self.preset_category = if next == 0 {
            None
        } else {
            Some(next as usize - 1)
        };
        self.factory_scroll = 0;
        self.filter_user_presets();
    }

    /// Scrolls the factory list so that factory preset `idx` is visible, if the filter shows it.
    pub fn reveal_factory(&mut self, idx: usize) {
        let shown = self.shown_factory();
        let lay = self.preset_menu_layout();
        if let Some(at) = shown.iter().position(|&i| i == idx) {
            let slots = lay.factory_slots();
            if at < self.factory_scroll {
                self.factory_scroll = at;
            } else if at >= self.factory_scroll + slots {
                self.factory_scroll = at + 1 - slots;
            }
        }
        self.factory_scroll = self.factory_scroll.min(lay.max_factory_scroll(shown.len()));
    }

    pub fn preset_menu_layout(&self) -> PresetMenuLayout {
        let mut layout = PresetMenuLayout::new(&self.output.manifest.bar, self.scale_k());
        layout.finish = self.wave.as_ref().map(|p| p.finish);
        layout
    }

    /// Face-space `[x0, y0, x1, y1]` of the upward-opening preset dropdown overlay.
    pub fn preset_menu_bounds(&self) -> [f32; 4] {
        self.preset_menu_layout().bounds
    }

    /// Steel-rail `LO | HI` toggle and `SAVE` button rects.
    pub fn rail_rects(&self) -> RailRects {
        self.wave
            .as_ref()
            .and_then(|p| p.rail())
            .unwrap_or_else(|| RailRects::new(&self.output.manifest.bar))
    }

    /// The [`LEARNABLE`] index of the control under `hit` (knobs, detents, switches, Output
    /// push-buttons), if MIDI Learn can bind it.
    pub fn learn_index_for_hit(&self, hit: HitTarget) -> Option<usize> {
        match hit {
            HitTarget::Knob(i) => learnable_index(&self.manifest.knobs.get(i)?.id),
            HitTarget::Switch(i) => learnable_index(&self.manifest.switches.get(i)?.id),
            HitTarget::OutputButton(i) => learnable_index(output_button_param_id(
                &self.output.manifest.buttons.get(i)?.id,
            )?),
            _ => None,
        }
    }

    /// Display label of [`LEARNABLE`] index `learn`.
    pub fn learn_label(learn: usize) -> &'static str {
        LEARNABLE.get(learn).map_or("?", |p| p.label)
    }

    /// Every currently visible learnable control and where its ring / pill go.
    pub fn midi_spots(&self) -> Vec<MidiSpot> {
        let sk = self.scale_k();
        let out_y = self.output_y as f32;
        let out_active = self.active_drawer == ActiveDrawer::Output;
        let mut spots = Vec::new();
        for (ki, k) in self.manifest.knobs.iter().enumerate() {
            if !out_active && k.pos[1] >= out_y {
                continue;
            }
            let Some(learn) = learnable_index(&k.id) else {
                continue;
            };
            let body = if k.sprite == "knob_small" { 37.2 } else { 48.1 } * sk;
            let r = if self.wave.is_some() {
                k.hit_r + 4.
            } else {
                body + 7.0 * sk
            };
            spots.push(MidiSpot {
                learn,
                cx: k.pos[0],
                cy: k.pos[1],
                hw: r,
                hh: r,
                round: true,
                badge: true,
                sprite: self.knob_rect(ki),
            });
        }
        for (si, sw) in self.manifest.switches.iter().enumerate() {
            if !out_active && sw.pos[1] >= out_y {
                continue;
            }
            let Some(learn) = learnable_index(&sw.id) else {
                continue;
            };
            spots.push(MidiSpot {
                learn,
                cx: sw.pos[0],
                cy: sw.pos[1],
                hw: sw.hit_w * 0.5 + 4.0 * sk,
                hh: sw.hit_h * 0.5 + 4.0 * sk,
                round: false,
                badge: true,
                sprite: self.switch_rect(si),
            });
        }
        if out_active {
            let mut seen = [false; LEARNABLE_COUNT];
            for (bi, b) in self.output.manifest.buttons.iter().enumerate() {
                let Some(learn) = output_button_param_id(&b.id).and_then(learnable_index) else {
                    continue;
                };
                let badge = !seen[learn];
                seen[learn] = true;
                spots.push(MidiSpot {
                    learn,
                    cx: b.pos[0],
                    cy: b.pos[1],
                    hw: b.w * 0.5 + 3.0 * sk,
                    hh: b.h * 0.5 + 3.0 * sk,
                    round: false,
                    badge,
                    sprite: self.output_button_rect(bi),
                });
            }
        }
        spots
    }

    /// The `CC` pill rect `[x0, y0, x1, y1]` of `spot` (fixed width, so it never depends on the
    /// number shown).
    pub fn midi_badge_bounds(&self, spot: &MidiSpot) -> [f32; 4] {
        let sk = self.scale_k();
        let cell = 1.5 * sk;
        let w = 4.0 * 6.2 * cell + 5.0 * cell + 12.0 * sk;
        let h = 7.0 * cell + 8.0 * sk;
        let y0 = if self.wave.is_some() {
            spot.cy + spot.hh - h
        } else {
            spot.cy + spot.hh - 2.0 * sk
        };
        [spot.cx - w * 0.5, y0, spot.cx + w * 0.5, y0 + h]
    }

    /// Face rect covering `spot`'s ring glow, pill and the control's own sprite.
    fn midi_decor_rect(&self, spot: &MidiSpot) -> FaceRect {
        let sk = self.scale_k();
        let g = 6.0 * sk + 2.0;
        let b = self.midi_badge_bounds(spot);
        let s = spot.sprite;
        clamp_rect(
            (((spot.cx - spot.hw - g).min(b[0]) - 1.0).floor() as i32).min(s[0] as i32),
            ((spot.cy - spot.hh - g).floor() as i32).min(s[1] as i32),
            (((spot.cx + spot.hw + g).max(b[2]) + 1.0).ceil() as i32).max(s[2] as i32),
            (((spot.cy + spot.hh + g).max(b[3]) + 2.0).ceil() as i32).max(s[3] as i32),
            self.manifest.face.w,
            self.manifest.face.h,
        )
    }

    fn preset_bar_rect(&self) -> FaceRect {
        [0, self.bar_y, self.manifest.face.w, self.bar_y + self.bar_h]
    }

    fn preset_menu_rect(&self) -> FaceRect {
        let b = self.preset_menu_bounds();
        let pad = (18.0 * self.scale_k()).ceil() as i32;
        clamp_rect(
            b[0].floor() as i32 - pad,
            b[1].floor() as i32 - 8,
            b[2].ceil() as i32 + pad,
            b[3].ceil() as i32 + pad,
            self.manifest.face.w,
            self.manifest.face.h,
        )
    }

    fn output_button_rect(&self, idx: usize) -> FaceRect {
        let b = &self.output.manifest.buttons[idx];
        if let Some(p) = &self.wave {
            return p.button_bounds(b);
        }
        let (frames, anc) = if b.small {
            (&self.output.illum_btn_sm, self.output.btn_sm_anchor)
        } else {
            (&self.output.illum_btn, self.output.btn_anchor)
        };
        let x0 = (b.pos[0] - anc[0]).round() as i32;
        let y0 = (b.pos[1] - anc[1]).round() as i32;
        clamp_rect(
            x0,
            y0,
            x0 + frames[0].width() as i32,
            y0 + frames[0].height() as i32,
            self.manifest.face.w,
            self.manifest.face.h,
        )
    }

    fn output_readout_rect(&self, idx: usize) -> FaceRect {
        let r = self.output.manifest.readouts[idx].rect;
        clamp_rect(
            r[0].floor() as i32 - 4,
            r[1].floor() as i32 - 4,
            r[2].ceil() as i32 + 4,
            r[3].ceil() as i32 + 4,
            self.manifest.face.w,
            self.manifest.face.h,
        )
    }

    fn stereo_scope_rect(&self) -> FaceRect {
        let r = self.output.manifest.stereo_scope;
        clamp_rect(
            r[0].floor() as i32 - 6,
            r[1].floor() as i32 - 6,
            r[2].ceil() as i32 + 6,
            r[3].ceil() as i32 + 6,
            self.manifest.face.w,
            self.manifest.face.h,
        )
    }

    pub fn hit_test(&self, fx: f32, fy: f32) -> Option<HitTarget> {
        let fw = self.manifest.face.w as f32;
        let ah = self.active_h() as f32;
        if !(0.0..=fw).contains(&fx) || !(0.0..=ah).contains(&fy) {
            return None;
        }
        let sk = self.scale_k();
        let in_rect = |r: [f32; 4]| fx >= r[0] && fx <= r[2] && fy >= r[1] && fy <= r[3];

        // 1. Open upward preset dropdown menu (topmost z-order)
        if self.preset_menu_open && self.settings_open {
            if let Some(t) = settings_hit(&self.preset_menu_layout(), &self.settings_rows, fx, fy) {
                return Some(t);
            }
        } else if self.preset_menu_open {
            let shown = self.shown_factory();
            if let Some(t) = self.preset_menu_layout().hit(
                fx,
                fy,
                self.user_presets.len(),
                self.user_scroll,
                &shown,
                self.factory_scroll,
            ) {
                return Some(t);
            }
        }

        // 2. Bottom-right resize grip of the currently active window height
        let grip_sz = 44.0 * sk;
        if fx >= fw - grip_sz && fy >= ah - grip_sz && fy <= ah {
            return Some(HitTarget::ResizeGrip);
        }

        // 3. 3D Preset & Tab bridge rail
        let bar = &self.output.manifest.bar;
        if in_rect(bar.prev) {
            return Some(HitTarget::PresetPrev);
        }
        if in_rect(bar.next) {
            return Some(HitTarget::PresetNext);
        }
        if let Some(w) = crate::output_panel::wheel_hit(bar, fx, fy) {
            return Some(HitTarget::Wheel(w));
        }
        if in_rect(bar.preset_box) {
            return Some(HitTarget::PresetToggle);
        }
        if in_rect(bar.clear_btn) {
            return Some(HitTarget::PresetClearCables);
        }
        if let Some(t) = self.rail_rects().hit(fx, fy) {
            return Some(t);
        }
        if self.wave.is_some() && in_rect(wave4::keys_tab(bar)) {
            return Some(HitTarget::TabKeys);
        }
        if in_rect(bar.tab_panel) {
            return Some(HitTarget::TabPanel);
        }
        if in_rect(bar.tab_output) {
            return Some(HitTarget::TabOutput);
        }
        if in_rect(bar.tab_lfo) {
            return Some(HitTarget::TabLfo);
        }
        if in_rect(bar.tab_arp) {
            return Some(HitTarget::TabArp);
        }

        // 4. Lower expansion drawer dispatch (`fy >= output_y`)
        if fy >= self.output_y as f32 {
            match self.active_drawer {
                ActiveDrawer::Panel => return None,
                ActiveDrawer::Keys => {
                    return wave4::key_wheels(self.output_y as f32)
                        .into_iter()
                        .position(in_rect)
                        .map(HitTarget::KeyWheel)
                }
                ActiveDrawer::Lfo => {
                    return self.lfo.hit_test(fx, fy).map(HitTarget::Lfo);
                }
                ActiveDrawer::Arp => {
                    return Some(HitTarget::ArpArea);
                }
                ActiveDrawer::Output => {
                    for (i, b) in self.output.manifest.buttons.iter().enumerate() {
                        if (fx - b.pos[0]).abs() <= b.w * 0.5 && (fy - b.pos[1]).abs() <= b.h * 0.5
                        {
                            return Some(HitTarget::OutputButton(i));
                        }
                    }
                }
            }
        }

        // 5. All knobs & switches (main MS-20 panel + Output panel when active)
        let out_active = self.active_drawer == ActiveDrawer::Output;
        for (i, k) in self.manifest.knobs.iter().enumerate() {
            if !out_active && k.pos[1] >= self.output_y as f32 {
                continue;
            }
            if (fx - k.pos[0]).hypot(fy - k.pos[1]) <= k.hit_r {
                return Some(HitTarget::Knob(i));
            }
        }
        for (i, sw) in self.manifest.switches.iter().enumerate() {
            if !out_active && sw.pos[1] >= self.output_y as f32 {
                continue;
            }
            if (fx - sw.pos[0]).abs() <= sw.hit_w * 0.5 && (fy - sw.pos[1]).abs() <= sw.hit_h * 0.5
            {
                return Some(HitTarget::Switch(i));
            }
        }

        // 7. Main MS-20 Trig button & patchbay jacks
        if (fx - self.manifest.trig_sw.pos[0]).hypot(fy - self.manifest.trig_sw.pos[1])
            <= self.manifest.trig_sw.hit_r
        {
            return Some(HitTarget::Trig);
        }
        for (i, j) in self.manifest.jacks.iter().enumerate() {
            if (fx - j.pos[0]).hypot(fy - j.pos[1]) <= j.hit_r {
                return Some(HitTarget::Jack(i));
            }
        }
        None
    }

    pub fn plug_color_count(&self) -> usize {
        self.plugs.len().max(1)
    }

    pub fn is_jack_occupied(&self, idx: usize) -> bool {
        self.cables.iter().any(|c| c.a == idx || c.b == idx)
    }

    pub fn can_connect(&self, from: usize, to: usize) -> bool {
        if from == to {
            return false;
        }
        let ja = &self.manifest.jacks[from];
        let jb = &self.manifest.jacks[to];
        if ja.id == "phones" || jb.id == "phones" || ja.out == jb.out {
            return false;
        }
        !self.is_jack_occupied(from) && !self.is_jack_occupied(to)
    }

    pub fn toggle_or_connect_jack(&mut self, from: usize, to: usize) -> bool {
        if !self.can_connect(from, to) {
            return false;
        }
        let color_idx = self.next_color_idx % self.plugs.len();
        self.next_color_idx = self.next_color_idx.wrapping_add(1);
        self.cables.push(Cable {
            a: from,
            b: to,
            color_idx,
        });
        true
    }

    pub fn unplug_jack(&mut self, idx: usize) -> bool {
        let before = self.cables.len();
        self.cables.retain(|c| c.a != idx && c.b != idx);
        self.cables.len() != before
    }

    fn plug_bounds(&self, jack: usize, color: usize) -> FaceRect {
        let [x, y] = self.manifest.jacks[jack].pos;
        let [ax, ay] = self.manifest.sprites["patch_plugs"].anchor;
        let x = (x - ax).round();
        let y = (y - ay).round();
        let plug = &self.plugs[color % self.plugs.len()];
        pixel_bounds(
            [x, y, x + plug.width() as f32, y + plug.height() as f32],
            self.manifest.face.w,
            self.active_h(),
        )
    }

    fn cord_bounds(&self, a: [f32; 2], b: [f32; 2], bend: Option<[f32; 2]>) -> FaceRect {
        let s = self.scale_k();
        // A quadratic's sag contributes at most half the control-point offset. Include
        // the displaced shadow, round stroke caps and the antialiasing fringe.
        let pad = 28.0 * s + 2.0;
        let [dx, dy] = bend.unwrap_or_else(|| [0., cable_sag(a, b, s)]);
        pixel_bounds(
            [
                a[0].min(b[0]) + dx.min(0.) * 0.5 - pad,
                a[1].min(b[1]) + dy.min(0.) * 0.5 - pad,
                a[0].max(b[0]) + dx.max(0.) * 0.5 + pad,
                a[1].max(b[1]) + dy.max(0.) * 0.5 + pad,
            ],
            self.manifest.face.w,
            self.active_h(),
        )
    }

    fn placed_cable_rect(&self, c: &Cable) -> FaceRect {
        let pa = self.manifest.jacks[c.a].pos;
        let pb = self.manifest.jacks[c.b].pos;
        union_rect(
            self.cord_bounds(pa, pb, self.bends.get(&(c.a, c.b)).copied()),
            union_rect(
                self.plug_bounds(c.a, c.color_idx),
                self.plug_bounds(c.b, c.color_idx),
            ),
        )
    }

    fn pending_patch(&self) -> Option<PendingPatch> {
        let (from, cursor) = self.pending_jack?;
        let snapped_to = match self.hit_test(cursor[0], cursor[1]) {
            Some(HitTarget::Jack(to)) if self.can_connect(from, to) => Some(to),
            _ => None,
        };
        Some(PendingPatch {
            from,
            snapped_to,
            end: snapped_to.map_or(cursor, |to| self.manifest.jacks[to].pos),
            color_idx: self.next_color_idx % self.plugs.len(),
        })
    }

    fn pending_patch_bounds(&self, patch: PendingPatch) -> FaceRect {
        let mut bounds = union_rect(
            self.plug_bounds(patch.from, patch.color_idx),
            self.cord_bounds(
                self.manifest.jacks[patch.from].pos,
                patch.end,
                patch
                    .snapped_to
                    .and_then(|to| self.bends.get(&(patch.from, to)).copied()),
            ),
        );
        if let Some(to) = patch.snapped_to {
            bounds = union_rect(bounds, self.plug_bounds(to, patch.color_idx));
        }
        bounds
    }

    fn knob_rect(&self, idx: usize) -> FaceRect {
        let k = &self.manifest.knobs[idx];
        let fw = self.manifest.face.w;
        let fh = self.manifest.face.h;
        if let Some(p) = &self.wave {
            return p.knob_bounds(k);
        }
        let meta = &self.manifest.sprites[&k.sprite];
        let x0 = (k.pos[0] - meta.anchor[0]).round() as i32;
        let y0 = (k.pos[1] - meta.anchor[1]).round() as i32;
        clamp_rect(
            x0,
            y0,
            x0 + meta.cell_w.unwrap() as i32,
            y0 + meta.cell_h.unwrap() as i32,
            fw,
            fh,
        )
    }

    fn switch_rect(&self, idx: usize) -> FaceRect {
        let sw = &self.manifest.switches[idx];
        if let Some(p) = &self.wave {
            return wave4::bounds(sw.pos, if p.native() { 75. } else { 52. });
        }
        let meta = &self.manifest.sprites["slide_switch"];
        let x0 = (sw.pos[0] - meta.anchor[0]).round() as i32;
        let y0 = (sw.pos[1] - meta.anchor[1]).round() as i32;
        clamp_rect(
            x0,
            y0,
            x0 + meta.cell_w.unwrap() as i32,
            y0 + meta.cell_h.unwrap() as i32,
            self.manifest.face.w,
            self.manifest.face.h,
        )
    }

    fn trig_rect(&self) -> FaceRect {
        if let Some(p) = &self.wave {
            return wave4::bounds(
                self.manifest.trig_sw.pos,
                if p.native() { 64. } else { 37. },
            );
        }
        let meta = &self.manifest.sprites["trig_button"];
        let x0 = (self.manifest.trig_sw.pos[0] - meta.anchor[0]).round() as i32;
        let y0 = (self.manifest.trig_sw.pos[1] - meta.anchor[1]).round() as i32;
        clamp_rect(
            x0,
            y0,
            x0 + meta.cell_w.unwrap() as i32,
            y0 + meta.cell_h.unwrap() as i32,
            self.manifest.face.w,
            self.manifest.face.h,
        )
    }

    fn led_rect(&self, idx: usize) -> FaceRect {
        let l = &self.manifest.leds[idx];
        if let Some(p) = &self.wave {
            return p.led_bounds(l);
        }
        let r = (50.0 * self.scale_k()).ceil() as i32;
        clamp_rect(
            l.pos[0].round() as i32 - r,
            l.pos[1].round() as i32 - r,
            l.pos[0].round() as i32 + r,
            l.pos[1].round() as i32 + r,
            self.manifest.face.w,
            self.manifest.face.h,
        )
    }

    /// Full frame render (convenience wrapper used by offline benchmarks/tests).
    pub fn render(
        &mut self,
        get_norm: impl Fn(&str) -> f32,
        trig_down: bool,
        leds: LedLevels,
        drawer_in: &DrawerRenderInput<'_>,
    ) {
        self.full_dirty = true;
        let _ = self.render_dirty(get_norm, trig_down, leds, drawer_in);
    }

    /// Restores and recomposites damaged regions of `self.frame`. Returns their
    /// face-space rectangles for the window blitter, or an empty list when idle.
    pub fn render_dirty(
        &mut self,
        get_norm: impl Fn(&str) -> f32,
        trig_down: bool,
        leds: LedLevels,
        drawer_in: &DrawerRenderInput<'_>,
    ) -> Vec<FaceRect> {
        let mut dirty = Vec::new();
        self.render_dirty_into(get_norm, trig_down, leds, drawer_in, &mut dirty);
        dirty
    }

    /// Zero-allocation version of [`Self::render_dirty`] writing non-overlapping face-space
    /// damage rectangles into `dirty`.
    pub fn render_dirty_into(
        &mut self,
        get_norm: impl Fn(&str) -> f32,
        trig_down: bool,
        leds: LedLevels,
        drawer_in: &DrawerRenderInput<'_>,
        dirty: &mut Vec<FaceRect>,
    ) {
        dirty.clear();
        // The search typed since the last frame filters the user column too.
        self.filter_user_presets();
        let out_ui = drawer_in.output;
        let finish = self.wave.as_ref().map(|p| p.finish);
        if self.active_drawer == ActiveDrawer::Keys && self.wave.is_none() {
            self.active_drawer = ActiveDrawer::Output;
        }
        let fw = self.manifest.face.w;
        let fh = self.active_h();
        let sk = self.scale_k();
        let out_active = self.active_drawer == ActiveDrawer::Output;
        let drawer_rect = [0, self.output_y, fw, fh];
        let g_pad = (48.0 * sk).ceil() as u32;
        let grip_rect = [fw.saturating_sub(g_pad), fh.saturating_sub(g_pad), fw, fh];
        if self.active_drawer != self.prev_drawer {
            self.full_dirty = true;
            self.prev_drawer = self.active_drawer;
            self.cords.clear();
        }
        if self.cached_midi_drawer != Some(self.active_drawer) {
            self.cached_midi_spots = self.midi_spots();
            self.cached_midi_drawer = Some(self.active_drawer);
        }

        self.scratch_knobs.clear();
        for k in &self.manifest.knobs {
            self.scratch_knobs.push(get_norm(&k.id).clamp(0.0, 1.0));
        }
        self.scratch_switches.clear();
        for sw in &self.manifest.switches {
            self.scratch_switches.push(get_norm(&sw.id) >= 0.5);
        }
        let cur_leds = [
            leds.on.clamp(0.0, 1.0),
            leds.mg.clamp(0.0, 1.0),
            leds.eg
                .max(if trig_down { 0.95 } else { 0.0 })
                .clamp(0.0, 1.0),
            leds.peak.clamp(0.0, 1.0),
            leds.esptrig.clamp(0.0, 1.0),
        ];
        let cur_pending = self.pending_patch();
        if let Some(pack) = &self.wave {
            let snapped = cur_pending.and_then(|q| q.snapped_to.map(|to| (q.from, to)));
            for (a, b) in self.cables.iter().map(|c| (c.a, c.b)).chain(snapped) {
                self.bends.entry((a, b)).or_insert_with(|| {
                    wave4::route(&self.manifest, self.main_face_h, a, b, sk, pack.native())
                });
            }
        }
        let placed_bounds = self
            .cables
            .iter()
            .map(|c| self.placed_cable_rect(c))
            .reduce(union_rect);
        let pending_bounds = cur_pending.map(|patch| self.pending_patch_bounds(patch));
        let jack_ring = |pos| wave4::bounds(pos, 27. * sk + 2.);

        self.scratch_rings.clear();
        if drawer_in.lfo_routing.any() {
            for &anchor in &self.knob_anchors {
                if anchor.target.is_output_panel() && !out_active {
                    continue;
                }
                let sources = std::array::from_fn(|k| {
                    drawer_in.lfo_routing.depth(k, anchor.target).map(|depth| {
                        let reading = drawer_in.lfo_readings[k];
                        (depth, reading.value, reading.active)
                    })
                });
                let count = sources.iter().flatten().count();
                if count == 0 {
                    continue;
                }
                let travel = if anchor.target.is_patch_jack() {
                    0.5
                } else {
                    get_norm(anchor.target.id()).clamp(0.0, 1.0)
                };
                let pad = anchor.r + 7.0 * count as f32 + 8.0;
                let (x, y) = (anchor.cx, anchor.cy);
                self.scratch_rings.push(RingState {
                    anchor: KnobAnchor { travel, ..anchor },
                    sources,
                    bounds: pixel_bounds([x - pad, y - pad, x + pad, y + pad], fw, fh),
                });
            }
        }

        eval_output_buttons_into(
            &self.output.manifest.buttons,
            &get_norm,
            &mut self.scratch_out_buttons,
        );
        eval_output_readouts_into(
            &self.output.manifest.readouts,
            &get_norm,
            out_ui.auto_gain_db,
            &mut self.scratch_out_readouts,
        );
        let mix_u32 = |h: &mut u64, v: u32| {
            *h ^= u64::from(v);
            *h = h.wrapping_mul(0x0000_0100_0000_01b3);
        };
        // The ghost positions use the full normalized values. Never cache composited
        // scope pixels: the layer underneath can include a moving patch cord.
        let scope_params = [
            "poly",
            "unison",
            "voices",
            "doubled",
            "placement",
            "spread",
            "inner",
        ]
        .map(|id| get_norm(id).to_bits());
        let mut scope_sig: u64 = 0xcbf2_9ce4_8422_2325;
        for &(pan, b) in &out_ui.voice_dots {
            let bq = (b.clamp(0.0, 1.0) * 127.0).round() as u32;
            let pq = if bq > 0 {
                ((pan.clamp(-1.0, 1.0) * 0.5 + 0.5) * 511.0).round() as u32
            } else {
                0
            };
            mix_u32(&mut scope_sig, (pq << 8) | bq);
        }
        if self.wave.as_ref().is_some_and(|p| p.native()) {
            for value in self.motion.bands {
                mix_u32(&mut scope_sig, value.to_bits());
            }
        }

        let lfo_view = LfoViewState {
            settings: *drawer_in.lfo_settings,
            readings: drawer_in.lfo_readings.map(|r| (r.phase, r.value, r.active)),
            routing: *drawer_in.lfo_routing,
        };
        let lfo_view_changed = self.prev_lfo_view.as_ref() != Some(&lfo_view);
        let lfo_cords_visible = self.active_drawer == ActiveDrawer::Lfo
            && (lfo_view.routing.has_patch_jacks()
                || self
                    .prev_lfo_view
                    .as_ref()
                    .is_some_and(|v| v.routing.has_patch_jacks()));

        let mut arp_sig: u64 = 0xcbf2_9ce4_8422_2325 ^ drawer_in.arp_records_gen;
        let ap = drawer_in.arp_params;
        mix_u32(
            &mut arp_sig,
            (ap.on as u32)
                | ((ap.auto_steps as u32) << 1)
                | ((ap.rests_ties as u32) << 2)
                | ((ap.hold as u32) << 3)
                | ((ap.pitch_invert as u32) << 4)
                | ((ap.pitch_reverse as u32) << 5)
                | ((ap.vel_invert as u32) << 6)
                | ((ap.vel_reverse as u32) << 7)
                | ((ap.shape as u32) << 8)
                | ((ap.rate as u32) << 12)
                | ((ap.steps as u32) << 16)
                | ((ap.octaves as u32) << 22),
        );
        // Exact bits (with -0.0 as 0.0): a quantized key misses a turn across a readout's
        // rounding boundary and keeps a stale still layer.
        mix_u32(&mut arp_sig, (ap.gate + 0.0).to_bits());
        mix_u32(&mut arp_sig, (ap.swing + 0.0).to_bits());
        let aseq = drawer_in.arp_sequence;
        mix_u32(&mut arp_sig, (aseq.running as u32) | (aseq.total << 1));
        mix_u32(
            &mut arp_sig,
            (self.arp_ui.draw as u32) | ((self.arp_ui.layer as u32) << 1),
        );
        mix_u32(&mut arp_sig, self.arp_ui.hovered_step.unwrap_or(999) as u32);
        let arp_hover = self.arp_ui.visual_hover();
        let arp_still_key = ArpStillKey {
            sig: arp_sig,
            keys: aseq.keys,
            down: aseq.down,
            hover: arp_hover,
            point: self.arp_ui.point,
            step: self.arp_ui.step,
            origin: self.arp_ui.origin.map(f32::to_bits),
            scale: sk.to_bits(),
            frame: [self.frame.width(), self.frame.height()],
            pack: self
                .wave
                .as_ref()
                .map_or(0, |p| std::sync::Arc::as_ptr(p) as usize),
        };
        mix_u32(&mut arp_sig, aseq.step.unwrap_or(u32::MAX));
        // The cabinets keep the drawer's still layer: while it holds, only the playing
        // step's marks move.
        let arp_model = ArpModel {
            params: drawer_in.arp_params,
            records: drawer_in.arp_records,
            sequence: drawer_in.arp_sequence,
        };
        let arp_cabinet = self.active_drawer == ActiveDrawer::Arp && self.wave.is_some();
        if !arp_cabinet {
            self.arp_still = None;
            self.arp_still_key = None;
        }
        let arp_live = if arp_cabinet {
            crate::arp::live_bounds(&self.arp, &self.arp_ui, &arp_model, sk)
                .map(|r| [r[0].min(fw), r[1].min(fh), r[2].min(fw), r[3].min(fh)])
        } else {
            [[0; 4]; 2]
        };
        let arp_fast =
            arp_cabinet && self.arp_still.is_some() && self.arp_still_key == Some(arp_still_key);

        let cur_lfo_drag = self
            .lfo_drag
            .map(|(k, p)| (k, [p[0].round() as i32, p[1].round() as i32]));
        let lfo_drag_changed = cur_lfo_drag != self.prev_lfo_drag
            || self.lfo_popup != self.prev_lfo_popup
            || self.lfo_popup_hover != self.prev_lfo_popup_hover
            || self.lfo_depth_drag_lfo != self.prev_lfo_depth_drag_lfo
            || drawer_in.lfo_patch_gen != self.prev_lfo_patch_gen
            || (self.lfo_popup.is_some() && lfo_view_changed);

        let placed_changed = self.cables != self.prev_cables;
        let quality_hi = get_norm("quality_hi") >= 0.5;
        let ultra = get_norm("quality_ultra") >= 0.5;
        let preset_changed = !self
            .prev_bar_state
            .as_ref()
            .is_some_and(|b| b.matches(self, out_ui.rev2_active, quality_hi, ultra));
        let menu_was_open = self.prev_bar_state.as_ref().is_some_and(|b| b.menu_open);
        let midi_changed =
            self.midi_armed != self.prev_midi_armed || self.midi_cc != self.prev_midi_cc;

        let (knob_step, led_step) = if self.wave.is_some() {
            (0., 0.)
        } else {
            (1e-4, 0.008)
        };
        if self.full_dirty || lfo_drag_changed {
            dirty.push([0, 0, fw, fh]);
        } else {
            for i in 0..self.scratch_knobs.len() {
                if !out_active && self.manifest.knobs[i].pos[1] >= self.output_y as f32 {
                    continue;
                }
                if (self.scratch_knobs[i] - self.prev_knobs[i]).abs() > knob_step {
                    let r = self.knob_rect(i);
                    if r[1] < fh {
                        dirty.push([r[0], r[1], r[2], r[3].min(fh)]);
                    }
                }
            }
            for i in 0..self.scratch_switches.len() {
                if !out_active && self.manifest.switches[i].pos[1] >= self.output_y as f32 {
                    continue;
                }
                if self.scratch_switches[i] != self.prev_switches[i] {
                    let r = self.switch_rect(i);
                    if r[1] < fh {
                        dirty.push([r[0], r[1], r[2], r[3].min(fh)]);
                    }
                }
            }
            if trig_down != self.prev_trig {
                dirty.push(self.trig_rect());
            }
            for i in 0..5.min(self.manifest.leds.len()) {
                if (cur_leds[i] - self.prev_leds[i]).abs() > led_step {
                    dirty.push(self.led_rect(i));
                }
            }
            if placed_changed {
                if self.wave.is_some() && self.cables.starts_with(&self.prev_cables) {
                    for c in &self.cables[self.prev_cables.len()..] {
                        dirty.push(self.placed_cable_rect(c));
                    }
                } else if self.wave.is_some()
                    && self
                        .cables
                        .iter()
                        .eq(self.prev_cables.iter().filter(|c| self.cables.contains(c)))
                {
                    for c in self.prev_cables.iter().filter(|c| !self.cables.contains(c)) {
                        dirty.push(self.placed_cable_rect(c));
                    }
                } else {
                    dirty.extend(self.prev_placed_bounds);
                    dirty.extend(placed_bounds);
                }
            }
            if placed_changed || cur_pending != self.prev_pending {
                if (cur_pending.is_some() || self.prev_pending.is_some())
                    && (placed_changed
                        || cur_pending.map(|p| (p.from, p.color_idx))
                            != self.prev_pending.map(|p| (p.from, p.color_idx)))
                {
                    for jack in &self.manifest.jacks {
                        dirty.push(jack_ring(jack.pos));
                    }
                }
                dirty.extend(self.prev_pending_bounds);
                dirty.extend(pending_bounds);
            }
            if preset_changed {
                dirty.push(self.preset_bar_rect());
                if self.preset_menu_open || menu_was_open {
                    dirty.push(self.preset_menu_rect());
                }
            }
            if midi_changed {
                for i in 0..self.cached_midi_spots.len() {
                    let sp = self.cached_midi_spots[i];
                    let was = (
                        self.prev_midi_armed == Some(sp.learn),
                        self.prev_midi_cc.get(sp.learn).copied().flatten(),
                    );
                    let now = (
                        self.midi_armed == Some(sp.learn),
                        self.midi_cc.get(sp.learn).copied().flatten(),
                    );
                    if was != now {
                        dirty.push(self.midi_decor_rect(&sp));
                    }
                }
            }
            for ring in &self.scratch_rings {
                if !self.prev_rings.contains(ring) && !dirty.contains(&ring.bounds) {
                    dirty.push(ring.bounds);
                }
            }
            for ring in &self.prev_rings {
                if !self.scratch_rings.contains(ring) && !dirty.contains(&ring.bounds) {
                    dirty.push(ring.bounds);
                }
            }
            match self.active_drawer {
                ActiveDrawer::Panel => {}
                ActiveDrawer::Output => {
                    for i in 0..self.scratch_out_buttons.len() {
                        if self.scratch_out_buttons[i] != self.prev_out_buttons[i] {
                            dirty.push(self.output_button_rect(i));
                        }
                    }
                    for i in 0..self.scratch_out_readouts.len() {
                        if self.scratch_out_readouts[i] != self.prev_out_readouts[i] {
                            dirty.push(self.output_readout_rect(i));
                        }
                    }
                    if scope_sig != self.prev_scope_sig || scope_params != self.prev_scope_params {
                        dirty.push(self.stereo_scope_rect());
                    }
                }
                ActiveDrawer::Keys => {
                    if aseq.down != self.prev_down
                        || aseq.keys != self.prev_arp_keys
                        || preset_changed
                    {
                        dirty.push(drawer_rect);
                    }
                }
                ActiveDrawer::Lfo => {
                    if lfo_view_changed {
                        dirty.push(drawer_rect);
                    }
                }
                ActiveDrawer::Arp if arp_fast => {
                    // Only the step moved: the column it leaves, the one it enters and the
                    // LOOP readout.
                    if arp_sig != self.prev_arp_sig {
                        for r in self.prev_arp_live.iter().chain(&arp_live) {
                            if r[0] < r[2] && r[1] < r[3] {
                                dirty.push(*r);
                            }
                        }
                    }
                }
                ActiveDrawer::Arp => {
                    if arp_sig != self.prev_arp_sig
                        || aseq.keys != self.prev_arp_keys
                        || arp_hover != self.prev_arp_hover
                        || self.arp_ui.point != self.prev_arp_point
                    {
                        dirty.push(drawer_rect);
                    }
                }
            }
        }

        let arp_running = aseq.running && drawer_in.arp_params.on;
        if arp_running != self.prev_arp_running && !self.full_dirty {
            dirty.push(self.preset_bar_rect());
        }
        if std::mem::take(&mut self.star_changed) && !self.full_dirty {
            dirty.push(star_card::DAMAGE);
        }
        if let Some(p) = &self.wave {
            let d = (!self.full_dirty).then_some(&mut *dirty);
            p.advance(
                &mut self.motion,
                &get_norm,
                cur_leds,
                &self.manifest.jacks,
                d,
            );
        }
        if dirty.is_empty() {
            return;
        }

        let full_rect = [0, 0, fw, fh];
        let full_pk = to_pk_rect(full_rect);
        if self.lfo_drag.is_some()
            || self.lfo_popup.is_some()
            || self.typed_popover.is_some()
            || lfo_cords_visible
        {
            self.scratch_damage.clear();
            self.scratch_damage.add(full_pk);
            dirty.clear();
            dirty.push(full_rect);
        } else if dirty.len() == 1 && dirty[0] == full_rect {
            self.scratch_damage.clear();
            self.scratch_damage.add(full_pk);
        } else {
            self.scratch_elements.clear();
            for i in 0..self.cached_midi_spots.len() {
                let sp = self.cached_midi_spots[i];
                if self.midi_armed == Some(sp.learn)
                    || self.midi_cc.get(sp.learn).copied().flatten().is_some()
                {
                    self.scratch_elements.push(self.midi_decor_rect(&sp));
                }
            }
            for i in 0..self.manifest.knobs.len() {
                if out_active || self.manifest.knobs[i].pos[1] < self.output_y as f32 {
                    self.scratch_elements.push(self.knob_rect(i));
                }
            }
            for i in 0..self.manifest.switches.len() {
                if out_active || self.manifest.switches[i].pos[1] < self.output_y as f32 {
                    self.scratch_elements.push(self.switch_rect(i));
                }
            }
            for i in 0..self.manifest.leds.len() {
                self.scratch_elements.push(self.led_rect(i));
            }
            self.scratch_elements.push(self.trig_rect());
            self.scratch_elements.push(self.preset_bar_rect());
            self.scratch_elements.push(grip_rect);
            if let Some(p) = &self.wave {
                p.elements(&self.motion, &mut self.scratch_elements);
            }
            if self.wave.is_none() {
                self.scratch_elements.extend(placed_bounds);
            }
            self.scratch_elements.extend(pending_bounds);
            if cur_pending.is_some() {
                for jack in &self.manifest.jacks {
                    self.scratch_elements.push(jack_ring(jack.pos));
                }
            }
            for ring in &self.scratch_rings {
                self.scratch_elements.push(ring.bounds);
            }
            if self.preset_menu_open {
                self.scratch_elements.push(self.preset_menu_rect());
            }
            if self.star_visible() {
                self.scratch_elements.push(star_card::DAMAGE);
            }
            match self.active_drawer {
                ActiveDrawer::Panel => {}
                ActiveDrawer::Output => {
                    for i in 0..self.scratch_out_buttons.len() {
                        self.scratch_elements.push(self.output_button_rect(i));
                    }
                    for i in 0..self.scratch_out_readouts.len() {
                        self.scratch_elements.push(self.output_readout_rect(i));
                    }
                    self.scratch_elements.push(self.stereo_scope_rect());
                }
                // Over a kept still layer the drawer repaints any rectangle in place; only
                // its live marks must be repainted whole.
                ActiveDrawer::Arp if arp_fast => {
                    self.scratch_elements.extend(arp_live);
                }
                ActiveDrawer::Lfo | ActiveDrawer::Arp | ActiveDrawer::Keys => {
                    self.scratch_elements.push(drawer_rect)
                }
            }
            for r in &mut self.scratch_elements {
                r[3] = r[3].min(fh);
            }
            self.scratch_elements.retain(|r| r[0] < r[2] && r[1] < r[3]);
            expand_damage_into(
                &mut self.scratch_damage,
                dirty,
                &mut self.scratch_elements,
                full_pk,
            );
            dirty.clear();
            for &r in self.scratch_damage.rects() {
                dirty.push(from_pk_rect(r));
            }
        }

        // Record latest state without per-frame heap allocations
        self.full_dirty = false;
        self.prev_knobs.copy_from_slice(&self.scratch_knobs);
        self.prev_switches.copy_from_slice(&self.scratch_switches);
        self.prev_trig = trig_down;
        self.prev_leds = cur_leds;
        if placed_changed {
            self.prev_cables.clone_from(&self.cables);
            self.cords.retain(|(c, _)| self.cables.contains(c));
        }
        self.prev_pending = cur_pending;
        self.prev_placed_bounds = placed_bounds;
        self.prev_pending_bounds = pending_bounds;
        std::mem::swap(&mut self.prev_rings, &mut self.scratch_rings);
        if preset_changed {
            self.prev_bar_state = Some(BarState::from_panel(
                self,
                out_ui.rev2_active,
                quality_hi,
                ultra,
            ));
        }
        self.prev_midi_armed = self.midi_armed;
        self.prev_midi_cc = self.midi_cc;
        self.prev_rev2 = out_ui.rev2_active;
        self.prev_out_buttons
            .copy_from_slice(&self.scratch_out_buttons);
        for (dst, src) in self
            .prev_out_readouts
            .iter_mut()
            .zip(&self.scratch_out_readouts)
        {
            if dst.0 != src.0 {
                dst.0.clear();
                dst.0.push_str(&src.0);
            }
            dst.1 = src.1;
        }
        self.prev_scope_sig = scope_sig;
        self.prev_scope_params = scope_params;
        self.prev_lfo_view = Some(lfo_view);
        self.prev_arp_sig = arp_sig;
        self.prev_arp_keys = aseq.keys;
        self.prev_down = aseq.down;
        self.prev_arp_hover = arp_hover;
        self.prev_arp_point = self.arp_ui.point;
        self.prev_arp_live = arp_live;
        self.prev_arp_running = arp_running;
        self.prev_lfo_drag = cur_lfo_drag;
        self.prev_lfo_popup = self.lfo_popup;
        self.prev_lfo_popup_hover = self.lfo_popup_hover;
        self.prev_lfo_depth_drag_lfo = self.lfo_depth_drag_lfo;
        self.prev_lfo_patch_gen = drawer_in.lfo_patch_gen;

        let is_full = dirty.len() == 1 && dirty[0] == full_rect;

        // 1. Restore static base plate ONLY inside merged non-overlapping damage rects via plugin-kit-pixels.
        let plate = self.wave.as_deref().map_or(&self.face, |p| &p.plate);
        // The two alternate drawers restore their own opaque plate. Avoid copying the
        // entire Output plate underneath them on every playhead tick.
        let restore_h = if matches!(
            self.active_drawer,
            ActiveDrawer::Lfo | ActiveDrawer::Arp | ActiveDrawer::Keys
        ) {
            self.output_y
        } else {
            fh
        };
        if is_full {
            let bytes = (fw as usize) * (restore_h as usize) * 4;
            self.frame.data_mut()[..bytes].copy_from_slice(&plate.data()[..bytes]);
        } else {
            for &r in self.scratch_damage.rects() {
                let mut bounds = from_pk_rect(r);
                bounds[3] = bounds[3].min(restore_h);
                if bounds[1] < bounds[3] {
                    copy_pixels(&mut self.frame, plate, (0, 0), to_pk_rect(bounds));
                }
            }
        }

        // Helper: check if an element rect overlaps any dirty rect
        let touches_dirty =
            |r: FaceRect| -> bool { is_full || dirty.iter().any(|&d| rects_intersect(r, d)) };

        let over = PixmapPaint {
            opacity: 1.0,
            blend_mode: BlendMode::SourceOver,
            quality: FilterQuality::Nearest,
        };

        if let Some(p) = &self.wave {
            p.animate(
                &mut self.frame,
                &self.motion,
                &self.manifest,
                &self.cables,
                cur_leds,
                &touches_dirty,
            );
        }
        // 2. Slide switches overlapping dirty rects
        let sw_anc = self.manifest.sprites["slide_switch"].anchor;
        let out_sw_active = self.active_drawer == ActiveDrawer::Output;
        for (i, sw) in self.manifest.switches.iter().enumerate() {
            if !out_sw_active && sw.pos[1] >= self.output_y as f32 {
                continue;
            }
            if !touches_dirty(self.switch_rect(i)) {
                continue;
            }
            if let Some(p) = &self.wave {
                p.switch(&mut self.frame, sw, self.prev_switches[i]);
                continue;
            }
            let idx = usize::from(self.prev_switches[i]);
            self.frame.draw_pixmap(
                (sw.pos[0] - sw_anc[0]).round() as i32,
                (sw.pos[1] - sw_anc[1]).round() as i32,
                self.switches[idx].as_ref(),
                &over,
                Transform::identity(),
                None,
            );
        }

        // 3. TRIG SW button
        if touches_dirty(self.trig_rect()) {
            if let Some(p) = &self.wave {
                p.trigger(&mut self.frame, self.manifest.trig_sw.pos, trig_down);
            } else {
                let tr_anc = self.manifest.sprites["trig_button"].anchor;
                self.frame.draw_pixmap(
                    (self.manifest.trig_sw.pos[0] - tr_anc[0]).round() as i32,
                    (self.manifest.trig_sw.pos[1] - tr_anc[1]).round() as i32,
                    self.trig[usize::from(trig_down)].as_ref(),
                    &over,
                    Transform::identity(),
                    None,
                );
            }
        }
        // 4. Knobs overlapping dirty rects (with cached bicubic angle-aligned interpolation + studio lighting)
        const CONTINUOUS_SWEEP_RAD: f32 = 300.0 * std::f32::consts::PI / 180.0;
        let large_anc = self.manifest.sprites["knob_large"].anchor;
        let detent_anc = self.manifest.sprites["knob_large_detent"].anchor;
        let small_anc = self.manifest.sprites["knob_small"].anchor;
        let fw_f = fw as f32;
        let main_fh_f = self.main_face_h as f32;
        let out_y_f = self.output_y as f32;
        let out_fh_f = self.output_h as f32;

        let out_active = self.active_drawer == ActiveDrawer::Output;
        for (ki, k) in self.manifest.knobs.iter().enumerate() {
            if !out_active && k.pos[1] >= out_y_f {
                continue;
            }
            if !touches_dirty(self.knob_rect(ki)) {
                continue;
            }
            let v = self.prev_knobs[ki];
            if let Some(p) = &self.wave {
                p.knob(&mut self.frame, k, v);
                continue;
            }
            let light_gain = if k.pos[1] >= out_y_f {
                studio_light_gain([k.pos[0], k.pos[1] - out_y_f], fw_f, out_fh_f)
            } else {
                studio_light_gain(k.pos, fw_f, main_fh_f)
            };

            if k.sprite == "knob_large_detent" {
                let n = self.knob_detent.len();
                let idx = ((v * (n - 1) as f32).round() as usize).min(n - 1);
                let key = idx as f32;
                let need_update = match &self.knob_cache[ki] {
                    Some((cv, _)) => (*cv - key).abs() > 0.1,
                    None => true,
                };
                if need_update {
                    let src_p = &self.knob_detent[idx];
                    let mut buf = self.knob_cache[ki]
                        .take()
                        .map(|(_, p)| p)
                        .unwrap_or_else(|| Pixmap::new(src_p.width(), src_p.height()).unwrap());
                    copy_lit_knob(src_p, light_gain, &mut buf);
                    self.knob_cache[ki] = Some((key, buf));
                }
                if let Some((_, ref pix)) = self.knob_cache[ki] {
                    self.frame.draw_pixmap(
                        (k.pos[0] - detent_anc[0]).round() as i32,
                        (k.pos[1] - detent_anc[1]).round() as i32,
                        pix.as_ref(),
                        &over,
                        Transform::identity(),
                        None,
                    );
                }
                continue;
            }

            let (frames, anc, body_r) = if k.sprite == "knob_large" {
                (&self.knob_large, large_anc, 48.1_f32 * sk)
            } else {
                (&self.knob_small, small_anc, 37.2_f32 * sk)
            };
            let n = frames.len();
            let fpos = v * (n - 1) as f32;
            let i0 = (fpos.floor() as usize).min(n - 1);
            let i1 = (i0 + 1).min(n - 1);
            let t = (fpos - i0 as f32).clamp(0.0, 1.0);

            let need_update = match &self.knob_cache[ki] {
                Some((cached_v, _)) => (cached_v - v).abs() > 1e-4,
                None => true,
            };
            if need_update {
                let cw = frames[0].width();
                let ch = frames[0].height();
                let mut buf = self.knob_cache[ki]
                    .take()
                    .map(|(_, p)| p)
                    .unwrap_or_else(|| Pixmap::new(cw, ch).expect("knob interp buf"));
                if i0 == i1 || t < 0.004 {
                    copy_lit_knob(&frames[i0], light_gain, &mut buf);
                } else if t > 0.996 {
                    copy_lit_knob(&frames[i1], light_gain, &mut buf);
                } else {
                    let dtheta = CONTINUOUS_SWEEP_RAD / (n - 1) as f32;
                    blend_rotated_knob(
                        &frames[i0],
                        &frames[i1],
                        t,
                        anc[0],
                        anc[1],
                        body_r,
                        dtheta,
                        light_gain,
                        &mut buf,
                    );
                }
                self.knob_cache[ki] = Some((v, buf));
            }
            if let Some((_, ref pix)) = self.knob_cache[ki] {
                self.frame.draw_pixmap(
                    (k.pos[0] - anc[0]).round() as i32,
                    (k.pos[1] - anc[1]).round() as i32,
                    pix.as_ref(),
                    &over,
                    Transform::identity(),
                    None,
                );
            }
        }

        // 5. Physically-based multi-brightness LEDs overlapping dirty rects
        for (i, l) in self.manifest.leds.iter().enumerate() {
            if !touches_dirty(self.led_rect(i)) {
                continue;
            }
            let (color, level) = match l.id.as_str() {
                "on" => (LedColor::Amber, cur_leds[0]),
                "mg" => (LedColor::Red, cur_leds[1]),
                "eg" => (LedColor::Red, cur_leds[2]),
                "peak" => (LedColor::Red, cur_leds[3]),
                "esptrig" => (LedColor::Red, cur_leds[4]),
                _ => (LedColor::Red, 0.0),
            };
            if let Some(p) = &self.wave {
                p.pilot(&mut self.frame, l, color, level);
            } else {
                render_physical_led(&mut self.frame, l.pos[0], l.pos[1], color, level, sk);
            }
        }

        // 6. Placed patch cables and the live drag, in that order.
        let paint_placed = placed_bounds.is_some_and(touches_dirty);
        let paint_pending = pending_bounds.is_some_and(touches_dirty);
        if paint_placed || cur_pending.is_some() {
            let pl_anc = self.manifest.sprites["patch_plugs"].anchor;
            let colors = self.manifest.sprites["patch_plugs"]
                .colors
                .as_deref()
                .unwrap_or(&[]);
            if paint_placed {
                if self.wave.is_some() {
                    for cable in &self.cables {
                        let layer = match self.cords.iter().position(|(c, _)| c == cable) {
                            Some(index) => &self.cords[index].1,
                            None => {
                                let rect = self.placed_cable_rect(cable);
                                let [x, y, r, b] = rect;
                                let mut image = Pixmap::new(r - x, b - y).expect("cable bounds");
                                paint_cords(
                                    &mut image,
                                    std::slice::from_ref(cable),
                                    &self.manifest,
                                    &self.plugs,
                                    [x as f32, y as f32],
                                    sk,
                                    self.bends.get(&(cable.a, cable.b)).copied(),
                                );
                                self.cords
                                    .push((cable.clone(), wave4::CordLayer::new(rect, image)));
                                &self.cords.last().expect("new cable").1
                            }
                        };
                        if touches_dirty(layer.rect) {
                            layer.over(&mut self.frame, dirty);
                        }
                    }
                } else {
                    paint_cords(
                        &mut self.frame,
                        &self.cables,
                        &self.manifest,
                        &self.plugs,
                        [0., 0.],
                        sk,
                        None,
                    );
                }
            }
            if let Some(PendingPatch {
                from,
                snapped_to,
                end,
                color_idx,
            }) = cur_pending
            {
                let pa = self.manifest.jacks[from].pos;
                let col = colors
                    .get(color_idx % colors.len().max(1))
                    .map(|s| parse_hex_color(s))
                    .unwrap_or_else(|| Color::from_rgba8(217, 56, 46, 255));

                for (i, j) in self.manifest.jacks.iter().enumerate() {
                    if touches_dirty(jack_ring(j.pos)) && self.can_connect(from, i) {
                        draw_jack_ring(
                            &mut self.frame,
                            j.pos,
                            snapped_to == Some(i),
                            col,
                            sk,
                            finish,
                        );
                    }
                }

                if paint_pending {
                    let plug = &self.plugs[color_idx];
                    self.frame.draw_pixmap(
                        (pa[0] - pl_anc[0]).round() as i32,
                        (pa[1] - pl_anc[1]).round() as i32,
                        plug.as_ref(),
                        &over,
                        Transform::identity(),
                        None,
                    );

                    if let Some(to) = snapped_to {
                        let pb = self.manifest.jacks[to].pos;
                        self.frame.draw_pixmap(
                            (pb[0] - pl_anc[0]).round() as i32,
                            (pb[1] - pl_anc[1]).round() as i32,
                            plug.as_ref(),
                            &over,
                            Transform::identity(),
                            None,
                        );
                    }

                    draw_cable(
                        &mut self.frame,
                        pa,
                        end,
                        col,
                        if snapped_to.is_some() { 0.96 } else { 0.86 },
                        sk,
                        snapped_to.and_then(|to| self.bends.get(&(from, to)).copied()),
                    );
                }
            }
        }
        // 7. Active lower 3840x900 expansion drawer (OUTPUT | LFO | ARP)
        match self.active_drawer {
            ActiveDrawer::Panel => {}
            ActiveDrawer::Keys => {
                if touches_dirty(drawer_rect) {
                    if let Some(pack) = &self.wave {
                        pack.draw_keys(
                            &mut self.frame,
                            self.output_y,
                            aseq.down,
                            aseq.keys,
                            self.wheels,
                            self.preset_hover,
                        );
                    }
                }
            }
            ActiveDrawer::Output => {
                if let Some(p) = self.wave.as_ref().filter(|p| p.native()) {
                    p.draw_selectors(
                        &mut self.frame,
                        &self.output.manifest.buttons,
                        &self.prev_out_buttons,
                        &touches_dirty,
                    );
                } else if let Some(p) = &self.wave {
                    for (i, b) in self.output.manifest.buttons.iter().enumerate() {
                        if touches_dirty(self.output_button_rect(i)) {
                            let [x, y] = b.pos;
                            let (w, h) = (b.w * 0.5, b.h * 0.5);
                            p.finish.button(
                                &mut self.frame,
                                [x - w, y - h, x + w, y + h],
                                &b.label,
                                self.prev_out_buttons[i],
                                false,
                                3.6,
                            );
                        }
                    }
                } else {
                    draw_output_buttons(
                        &mut self.frame,
                        &self.output,
                        &self.prev_out_buttons,
                        &touches_dirty,
                        sk,
                    );
                }
                crate::output_panel::draw_readouts(
                    &mut self.frame,
                    &self.output.manifest.readouts,
                    &self.prev_out_readouts,
                    &touches_dirty,
                    if self.wave.as_ref().is_some_and(|p| p.native()) {
                        1.
                    } else {
                        sk
                    },
                    finish,
                );
                let scope_rect = self.stereo_scope_rect();
                if touches_dirty(scope_rect) {
                    if let Some(p) = self.wave.as_ref().filter(|p| p.native()) {
                        let scope = self.output.manifest.stereo_scope;
                        crate::output_panel::draw_stereo_scope_bg(
                            &mut self.frame,
                            scope,
                            &get_norm,
                            1.,
                            finish,
                        );
                        p.scope(&mut self.frame, &self.motion, &out_ui.voice_dots);
                        crate::output_panel::draw_stereo_scope_dots(
                            &mut self.frame,
                            scope,
                            &out_ui.voice_dots,
                            1.,
                            finish,
                        );
                    } else {
                        let scope = self.output.manifest.stereo_scope;
                        crate::output_panel::draw_stereo_scope_bg(
                            &mut self.frame,
                            scope,
                            &get_norm,
                            sk,
                            finish,
                        );
                        crate::output_panel::draw_stereo_scope_dots(
                            &mut self.frame,
                            scope,
                            &out_ui.voice_dots,
                            sk,
                            finish,
                        );
                    }
                }
            }
            ActiveDrawer::Lfo => {
                if touches_dirty(drawer_rect) {
                    let view = LfoPanelView {
                        settings: drawer_in.lfo_settings,
                        readings: drawer_in.lfo_readings,
                        routing: drawer_in.lfo_routing,
                        dragging: self.lfo_drag.map(|(k, _)| k),
                    };
                    crate::lfo::draw_drawer(
                        &mut self.lfo_backing,
                        &mut self.frame,
                        &self.lfo,
                        &view,
                        self.wave.as_deref(),
                    );
                }
            }
            ActiveDrawer::Arp => {
                if touches_dirty(drawer_rect) {
                    match (self.wave.as_deref(), self.arp_still.as_ref()) {
                        (Some(pack), Some(still)) if arp_fast && !is_full => {
                            // The damage inside the drawer from the still layer, then the
                            // live marks it reaches (each damaged whole: see the elements).
                            let oy = self.arp_ui.origin[1].round() as i32;
                            for &d in dirty.iter() {
                                copy_pixels(&mut self.frame, still, (0, oy), to_pk_rect(d));
                            }
                            crate::arp::draw_live(
                                &mut self.frame,
                                &self.arp,
                                &self.arp_ui,
                                &arp_model,
                                sk,
                                pack,
                                touches_dirty(arp_live[0]),
                                touches_dirty(arp_live[1]),
                            );
                        }
                        _ => {
                            crate::arp::draw_drawer(
                                Some(&mut self.stock_arp),
                                arp_cabinet.then_some(&mut self.arp_still),
                                &mut self.frame,
                                &self.arp,
                                &self.arp_ui,
                                &arp_model,
                                sk,
                                self.wave.as_deref(),
                            );
                            self.arp_still_key = arp_cabinet.then_some(arp_still_key);
                        }
                    }
                }
            }
        }

        // 7b. CA-72 colored LFO modulation rings on visible knobs & MS-20 patchbay input jacks
        self.scratch_damaged_anchors.clear();
        for ring in &self.prev_rings {
            if touches_dirty(ring.bounds) {
                self.scratch_damaged_anchors.push(ring.anchor);
            }
        }
        if !self.scratch_damaged_anchors.is_empty() {
            draw_knob_mod_rings(
                &mut self.frame,
                drawer_in.lfo_routing,
                drawer_in.lfo_readings,
                &self.scratch_damaged_anchors,
            );
        }
        // 7c. On the LFO drawer there are full cords. Elsewhere the plug caps fit
        // inside their jack ring bounds and can use the same damaged anchors.
        if drawer_in.lfo_routing.has_patch_jacks() {
            draw_lfo_jack_cables(
                &mut self.frame,
                &self.lfo,
                drawer_in.lfo_routing,
                drawer_in.lfo_readings,
                &self.scratch_damaged_anchors,
                self.active_drawer == ActiveDrawer::Lfo,
            );
        }

        // 7d. MIDI Learn: glowing ring on the armed control, `CC##` pill on bound controls
        for i in 0..self.cached_midi_spots.len() {
            let sp = self.cached_midi_spots[i];
            let armed = self.midi_armed == Some(sp.learn);
            let cc = self.midi_cc.get(sp.learn).copied().flatten();
            if !armed && cc.is_none() {
                continue;
            }
            if !touches_dirty(self.midi_decor_rect(&sp)) {
                continue;
            }
            if armed {
                draw_midi_learn_ring(&mut self.frame, &sp, sk, finish);
            }
            if let (Some(controller), true) = (cc, sp.badge) {
                let b = self.midi_badge_bounds(&sp);
                draw_midi_cc_badge(&mut self.frame, b, controller.cc, armed, sk, finish);
            }
        }

        // 8. 3D Preset & Tab steel bar + upward-opening preset dropdown overlay
        let bar_rect = self.preset_bar_rect();
        if touches_dirty(bar_rect) {
            let midi_learn = self.midi_armed.map(|i| {
                (
                    Self::learn_label(i),
                    self.midi_cc
                        .get(i)
                        .copied()
                        .flatten()
                        .map(|controller| controller.cc),
                )
            });
            let view = BarView {
                preset_idx: self.preset_idx,
                user_preset: self.active_user.as_ref().map(|u| u.name.as_str()),
                modified: self.preset_modified,
                menu_open: self.preset_menu_open,
                hover: self.preset_hover,
                cable_count: self.cables.len(),
                drawer: self.active_drawer,
                rev2_active: out_ui.rev2_active,
                quality_hi: quality_hi || ultra,
                ultra,
                wheels: self.wheels,
                save_prompt: self.save_prompt.as_deref(),
                midi_learn,
                message: self.vfd_message.as_deref(),
                accent: self.accent,
                arp_running: aseq.running && drawer_in.arp_params.on,
            };
            if let Some(p) = &self.wave {
                p.draw_rail(&mut self.frame, &self.output.manifest.bar, &view, sk);
            } else {
                draw_bottom_bar(&mut self.frame, &self.output.manifest.bar, &view, sk);
            }
        }
        if self.preset_menu_open && self.settings_open && touches_dirty(self.preset_menu_rect()) {
            let lay = self.preset_menu_layout();
            draw_settings_card(
                &mut self.frame,
                &lay,
                self.settings_title,
                &self.settings_rows,
                self.preset_hover,
                self.accent,
            );
        } else if self.preset_menu_open && touches_dirty(self.preset_menu_rect()) {
            let lay = self.preset_menu_layout();
            let shown = self.shown_factory();
            let view = PresetMenuView {
                factory: &shown,
                factory_scroll: self.factory_scroll,
                category: self.preset_category_name(),
                search: &self.preset_search,
                active_factory: if self.active_user.is_some() {
                    None
                } else {
                    Some(self.preset_idx)
                },
                active_user: self.active_user.as_ref().map(|u| u.path.as_path()),
                user_presets: &self.user_presets,
                user_total: self.all_user_presets.len(),
                user_scroll: self.user_scroll,
                hover: self.preset_hover,
                accent: self.accent,
            };
            draw_preset_menu_upward(&mut self.frame, &lay, &view);
        }

        // 8b. Live LFO OUT drag target highlights + cord, OR CA-72 hover depth pop-up card
        if let Some((lfo_idx, cur)) = self.lfo_drag {
            let show_out = self.active_drawer == ActiveDrawer::Output;
            let visible_anchors: Vec<KnobAnchor> = self
                .knob_anchors
                .iter()
                .copied()
                .filter(|a| !a.target.is_output_panel() || show_out)
                .collect();
            let hovered = self.modulatable_target_at(cur[0], cur[1]);
            draw_lfo_target_highlights(&mut self.frame, lfo_idx, &visible_anchors, hovered);
            let from = self.lfo.jack_pos(lfo_idx);
            draw_lfo_drag_cord(
                &mut self.frame,
                lfo_idx,
                (from[0], from[1]),
                (cur[0], cur[1]),
                hovered.is_some(),
            );
        } else if !self.preset_menu_open {
            if let Some(target) = self.lfo_popup {
                if let Some(anc) = self.popup_anchor(target) {
                    let sources = drawer_in.lfo_routing.sources_on(target);
                    if !sources.is_empty() {
                        crate::lfo::draw_depth_card(
                            &mut self.frame,
                            anc,
                            &sources,
                            drawer_in.lfo_readings,
                            self.lfo_popup_hover,
                            self.lfo_depth_drag_lfo,
                            fw as f32,
                            fh as f32,
                            finish,
                        );
                    }
                }
            }
        }

        if let Some(pop) = &self.typed_popover {
            draw_entry(&mut self.frame, pop, fw as f32, fh as f32, sk, finish);
        }

        // 9. Bottom-right machined resize grip (pinned to currently active panel height)
        if touches_dirty(grip_rect) {
            draw_resize_grip(&mut self.frame, fh as f32, sk, finish);
        }
        if self.star_visible() && touches_dirty(star_card::DAMAGE) {
            star_card::draw(&mut self.frame, &self.star_scene, self.accent, finish);
        }
    }

    /// Blit ONLY the dirty face-space rects directly into the `softbuffer` destination `u32` buffer
    /// (with fast inline bilinear scaling when `dst_w != 3840`) and return the scaled pixel damage rects.
    pub fn blit_dirty_to_u32(
        &self,
        dirty: &[FaceRect],
        dst: &mut [u32],
        dst_w: u32,
        dst_h: u32,
    ) -> Vec<[u32; 4]> {
        let mut out_rects = Vec::with_capacity(dirty.len());
        self.blit_dirty_into(dirty, dst, dst_w, dst_h, &mut out_rects);
        out_rects
    }

    /// Zero-allocation version of [`Self::blit_dirty_to_u32`], reusing `out_rects`.
    pub fn blit_dirty_into(
        &self,
        dirty: &[FaceRect],
        dst: &mut [u32],
        dst_w: u32,
        dst_h: u32,
        out_rects: &mut Vec<[u32; 4]>,
    ) {
        self.blit_scaled::<true>(dirty, dst, dst_w, dst_h, out_rects);
    }

    fn blit_scaled<const HALF_WIDTH: bool>(
        &self,
        dirty: &[FaceRect],
        dst: &mut [u32],
        dst_w: u32,
        dst_h: u32,
        out_rects: &mut Vec<[u32; 4]>,
    ) {
        out_rects.clear();
        let sw = self.frame.width() as usize;
        let sh = self.active_h() as usize;
        let dw = dst_w as usize;
        let dh = dst_h as usize;
        if dw == 0 || dh == 0 || dst.len() < dw * dh {
            return;
        }
        let src = self.frame.data();

        if dw == sw && dh == sh {
            // Fast 1:1 SWAR conversion matching `plugin_kit_pixels::convert`.
            if sh == self.frame.height() as usize
                && dirty.len() == self.scratch_damage.rects().len()
                && dirty
                    .iter()
                    .zip(self.scratch_damage.rects())
                    .all(|(&d, &r)| d == from_pk_rect(r))
            {
                let _ = plugin_kit_pixels::convert(&self.frame, dst, &self.scratch_damage);
                for &r in dirty {
                    let x0 = r[0].min(dst_w);
                    let y0 = r[1].min(dst_h);
                    let x1 = r[2].min(dst_w);
                    let y1 = r[3].min(dst_h);
                    if x1 > x0 && y1 > y0 {
                        out_rects.push([x0, y0, x1 - x0, y1 - y0]);
                    }
                }
                return;
            }
            for &r in dirty {
                let x0 = (r[0] as usize).min(dw);
                let y0 = (r[1] as usize).min(dh);
                let x1 = (r[2] as usize).min(dw);
                let y1 = (r[3] as usize).min(dh);
                if x1 <= x0 || y1 <= y0 {
                    continue;
                }
                for y in y0..y1 {
                    let start = y * dw + x0;
                    let end = y * dw + x1;
                    for (d, s) in dst[start..end]
                        .iter_mut()
                        .zip(src[start * 4..end * 4].as_chunks::<4>().0)
                    {
                        *d = 0xff00_0000 | (u32::from_be_bytes(*s) >> 8);
                    }
                }
                out_rects.push([x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32]);
            }
            return;
        }

        // Fixed-point 16.16 bilinear scaler operating strictly on dirty tiles with stack LUTs!
        let sx_scale = sw as f64 / dw as f64;
        let sy_scale = sh as f64 / dh as f64;
        let inv_sx = dw as f64 / sw as f64;
        let inv_sy = dh as f64 / sh as f64;
        let max_sx = sw - 2;
        let max_sy = sh - 2;
        let mut x_idx_stack = [0usize; 5120];
        let mut x_frac_stack = [0u32; 5120];

        for &r in dirty {
            let dx0 = ((r[0] as f64 * inv_sx).floor() as usize).saturating_sub(1);
            let dy0 = ((r[1] as f64 * inv_sy).floor() as usize).saturating_sub(1);
            let dx1 = ((r[2] as f64 * inv_sx).ceil() as usize + 1).min(dw);
            let dy1 = ((r[3] as f64 * inv_sy).ceil() as usize + 1).min(dh);
            if dx1 <= dx0 || dy1 <= dy0 {
                continue;
            }
            // Half-width always has equal horizontal weights. Use the
            // original vertical weight for odd heights and round only once.
            if HALF_WIDTH && 2 * dw == sw {
                for y in dy0..dy1 {
                    let fy = ((y as f64 + 0.5) * sy_scale - 0.5).clamp(0., (sh - 1) as f64);
                    let iy = (fy.floor() as usize).min(max_sy);
                    let wy = ((fy - iy as f64) * 256.).round() as u32;
                    let start = (iy * sw + 2 * dx0) * 4;
                    let len = (dx1 - dx0) * 8;
                    let row = |i| src[i..i + len].as_chunks::<8>().0;
                    let pixels = &mut dst[y * dw + dx0..y * dw + dx1];
                    for ((pixel, a), b) in
                        pixels.iter_mut().zip(row(start)).zip(row(start + 4 * sw))
                    {
                        let avg = |c: usize| {
                            let top = u32::from(a[c]) + u32::from(a[c + 4]);
                            let lower = u32::from(b[c]) + u32::from(b[c + 4]);
                            (top * (256 - wy) + lower * wy + 256) >> 9
                        };
                        *pixel = 0xff00_0000 | (avg(0) << 16) | (avg(1) << 8) | avg(2);
                    }
                }
                out_rects.push([
                    dx0 as u32,
                    dy0 as u32,
                    (dx1 - dx0) as u32,
                    (dy1 - dy0) as u32,
                ]);
                continue;
            }
            let rw = dx1 - dx0;
            let mut x_idx_heap = Vec::new();
            let mut x_frac_heap = Vec::new();
            let (x_idx, x_frac): (&mut [usize], &mut [u32]) = if rw <= x_idx_stack.len() {
                (&mut x_idx_stack[..rw], &mut x_frac_stack[..rw])
            } else {
                x_idx_heap.resize(rw, 0);
                x_frac_heap.resize(rw, 0);
                (&mut x_idx_heap, &mut x_frac_heap)
            };
            for (k, dx) in (dx0..dx1).enumerate() {
                let fx = ((dx as f64 + 0.5) * sx_scale - 0.5).clamp(0.0, (sw - 1) as f64);
                let ix = (fx.floor() as usize).min(max_sx);
                x_idx[k] = ix;
                x_frac[k] = ((fx - ix as f64) * 256.0).round() as u32;
            }
            for dy in dy0..dy1 {
                let fy = ((dy as f64 + 0.5) * sy_scale - 0.5).clamp(0.0, (sh - 1) as f64);
                let iy = (fy.floor() as usize).min(max_sy);
                let wy = ((fy - iy as f64) * 256.0).round() as u32;
                let iwy = 256 - wy;
                let s_row0 = iy * sw;
                let s_row1 = (iy + 1) * sw;
                let d_row = dy * dw + dx0;
                for k in 0..rw {
                    let ix = x_idx[k];
                    let wx = x_frac[k];
                    let iwx = 256 - wx;
                    let p00 = (s_row0 + ix) * 4;
                    let p10 = p00 + 4;
                    let p01 = (s_row1 + ix) * 4;
                    let p11 = p01 + 4;
                    let (w00, w10, w01, w11) = (iwx * iwy, wx * iwy, iwx * wy, wx * wy);
                    let rr = (u32::from(src[p00]) * w00
                        + u32::from(src[p10]) * w10
                        + u32::from(src[p01]) * w01
                        + u32::from(src[p11]) * w11
                        + 32768)
                        >> 16;
                    let gg = (u32::from(src[p00 + 1]) * w00
                        + u32::from(src[p10 + 1]) * w10
                        + u32::from(src[p01 + 1]) * w01
                        + u32::from(src[p11 + 1]) * w11
                        + 32768)
                        >> 16;
                    let bb = (u32::from(src[p00 + 2]) * w00
                        + u32::from(src[p10 + 2]) * w10
                        + u32::from(src[p01 + 2]) * w01
                        + u32::from(src[p11 + 2]) * w11
                        + 32768)
                        >> 16;
                    dst[d_row + k] = 0xff00_0000 | (rr << 16) | (gg << 8) | bb;
                }
            }
            out_rects.push([
                dx0 as u32,
                dy0 as u32,
                (dx1 - dx0) as u32,
                (dy1 - dy0) as u32,
            ]);
        }
    }
}

/// Glowing cyan ring around the control armed for MIDI Learn.
fn draw_midi_learn_ring(
    pixmap: &mut Pixmap,
    sp: &MidiSpot,
    sk: f32,
    finish: Option<wave4::Finish>,
) {
    let glow = finish.map_or(Color::from_rgba8(60, 214, 255, 70), |f| f.glow(90));
    let core = finish.map_or(Color::from_rgba8(110, 232, 255, 245), |f| f.glow(255));
    if sp.round {
        for (r, w, col) in [(sp.hw + 1.5 * sk, 6.0 * sk, glow), (sp.hw, 2.2 * sk, core)] {
            if let Some(c) = PathBuilder::from_circle(sp.cx, sp.cy, r) {
                let mut paint = Paint::default();
                paint.anti_alias = true;
                paint.set_color(col);
                pixmap.stroke_path(
                    &c,
                    &paint,
                    &Stroke {
                        width: w,
                        ..Stroke::default()
                    },
                    Transform::identity(),
                    None,
                );
            }
        }
    } else {
        let (x, y, w, h) = (sp.cx - sp.hw, sp.cy - sp.hh, sp.hw * 2.0, sp.hh * 2.0);
        stroke_rrect(
            pixmap,
            x - 1.5 * sk,
            y - 1.5 * sk,
            w + 3.0 * sk,
            h + 3.0 * sk,
            5.0 * sk,
            6.0 * sk,
            glow,
        );
        stroke_rrect(pixmap, x, y, w, h, 4.0 * sk, 2.2 * sk, core);
    }
}

/// Tiny dark pill showing the CC a control is bound to.
fn draw_midi_cc_badge(
    pixmap: &mut Pixmap,
    b: [f32; 4],
    cc: u8,
    armed: bool,
    sk: f32,
    finish: Option<wave4::Finish>,
) {
    let (w, h) = (b[2] - b[0], b[3] - b[1]);
    fill_rrect(
        pixmap,
        b[0],
        b[1],
        w,
        h,
        h * 0.5,
        finish.map_or(Color::from_rgba8(10, 12, 16, 232), |f| {
            wave4::paint(f.glass)
        }),
    );
    stroke_rrect(
        pixmap,
        b[0],
        b[1],
        w,
        h,
        h * 0.5,
        1.0 * sk,
        if armed {
            finish.map_or(Color::from_rgba8(110, 232, 255, 240), |f| f.glow(255))
        } else {
            finish.map_or(Color::from_rgba8(80, 170, 200, 190), |f| {
                wave4::paint(f.trim)
            })
        },
    );
    draw_text_5x7_centered(
        pixmap,
        &format!("CC{cc}"),
        (b[0] + b[2]) * 0.5,
        (b[1] + b[3]) * 0.5,
        1.5 * sk,
        finish.map_or(Color::from_rgba8(180, 238, 255, 255), |f| {
            wave4::paint(f.text)
        }),
    );
}

fn draw_resize_grip(pixmap: &mut Pixmap, active_h: f32, s: f32, finish: Option<wave4::Finish>) {
    let w = pixmap.width() as f32;
    let h = active_h;
    let mut stroke = Stroke {
        width: 2.2 * s,
        line_cap: LineCap::Round,
        ..Stroke::default()
    };
    for &offset in &[10.0_f32, 18.0, 26.0] {
        let o = offset * s;
        let mut pb = PathBuilder::new();
        pb.move_to(w - o - 3.0 * s, h - 5.0 * s);
        pb.line_to(w - 5.0 * s, h - o - 3.0 * s);
        if let Some(path) = pb.finish() {
            let mut paint = Paint::default();
            paint.anti_alias = true;
            paint.set_color(Color::from_rgba(0.0, 0.0, 0.0, 0.55).unwrap());
            pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
        let mut pb = PathBuilder::new();
        pb.move_to(w - o - 4.2 * s, h - 6.2 * s);
        pb.line_to(w - 6.2 * s, h - o - 4.2 * s);
        if let Some(path) = pb.finish() {
            let mut paint = Paint::default();
            paint.anti_alias = true;
            paint.set_color(
                finish.map_or(Color::from_rgba(0.84, 0.86, 0.90, 0.42).unwrap(), |f| {
                    f.glow(185)
                }),
            );
            stroke.width = 1.6 * s;
            pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
            stroke.width = 2.2 * s;
        }
    }
}

fn draw_jack_ring(
    pixmap: &mut Pixmap,
    pos: [f32; 2],
    hovered: bool,
    col: Color,
    s: f32,
    finish: Option<wave4::Finish>,
) {
    let mut pb = PathBuilder::new();
    let r = (if hovered { 25.0 } else { 22.0 }) * s;
    pb.push_circle(pos[0], pos[1], r);
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        if hovered {
            paint.set_color(Color::from_rgba(col.red(), col.green(), col.blue(), 0.92).unwrap());
        } else {
            paint.set_color(
                finish.map_or(Color::from_rgba(1.0, 0.86, 0.56, 0.34).unwrap(), |f| {
                    f.glow(145)
                }),
            );
        }
        let stroke = Stroke {
            width: (if hovered { 3.5 } else { 2.0 }) * s,
            ..Stroke::default()
        };
        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}

fn patch_plugs(sheet: &Pixmap, pl_meta: &SpriteMeta) -> Vec<Pixmap> {
    slice_atlas(
        sheet,
        pl_meta.cell_w.unwrap(),
        pl_meta.cell_h.unwrap(),
        pl_meta.cols.unwrap(),
        pl_meta.cols.unwrap(),
    )
}

fn paint_cords(
    dst: &mut Pixmap,
    cables: &[Cable],
    manifest: &Manifest,
    plugs: &[Pixmap],
    origin: [f32; 2],
    sk: f32,
    bend: Option<[f32; 2]>,
) {
    let local = |[x, y]: [f32; 2]| [x - origin[0], y - origin[1]];
    let meta = &manifest.sprites["patch_plugs"];
    let pl_anc = meta.anchor;
    let colors = meta.colors.as_deref().unwrap_or(&[]);
    let over = PixmapPaint::default();
    for c in cables {
        let pa = local(manifest.jacks[c.a].pos);
        let pb = local(manifest.jacks[c.b].pos);
        let plug = &plugs[c.color_idx % plugs.len()];
        dst.draw_pixmap(
            (pa[0] - pl_anc[0]).round() as i32,
            (pa[1] - pl_anc[1]).round() as i32,
            plug.as_ref(),
            &over,
            Transform::identity(),
            None,
        );
        dst.draw_pixmap(
            (pb[0] - pl_anc[0]).round() as i32,
            (pb[1] - pl_anc[1]).round() as i32,
            plug.as_ref(),
            &over,
            Transform::identity(),
            None,
        );
        let col = colors
            .get(c.color_idx % colors.len().max(1))
            .map(|s| parse_hex_color(s))
            .unwrap_or_else(|| Color::from_rgba8(217, 56, 46, 255));
        draw_cable(dst, pa, pb, col, 1.0, sk, bend);
    }
}

fn cable_sag(a: [f32; 2], b: [f32; 2], s: f32) -> f32 {
    let dist = (b[0] - a[0]).hypot(b[1] - a[1]);
    (38.0 * s + dist * 0.32).min(205.0 * s)
}

fn draw_cable(
    pixmap: &mut Pixmap,
    a: [f32; 2],
    b: [f32; 2],
    col: Color,
    alpha: f32,
    s: f32,
    bend: Option<[f32; 2]>,
) {
    let [dx, sag] = bend.unwrap_or_else(|| [0., cable_sag(a, b, s)]);
    let mx = (a[0] + b[0]) * 0.5 + dx;
    let my = (a[1] + b[1]) * 0.5 + sag;

    let mut stroke = Stroke {
        width: 16.0 * s,
        line_cap: LineCap::Round,
        ..Stroke::default()
    };

    let mut pb = PathBuilder::new();
    pb.move_to(a[0] + 9.0 * s, a[1] + 13.0 * s);
    pb.quad_to(
        mx + 14.0 * s,
        my + 19.0 * s,
        b[0] + 9.0 * s,
        b[1] + 13.0 * s,
    );
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba(0.0, 0.0, 0.0, 0.28 * alpha).unwrap());
        paint.anti_alias = true;
        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }

    stroke.width = 13.0 * s;
    let mut pb = PathBuilder::new();
    pb.move_to(a[0], a[1]);
    pb.quad_to(mx, my, b[0], b[1]);
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(
            Color::from_rgba(
                col.red() * 0.52,
                col.green() * 0.52,
                col.blue() * 0.52,
                alpha,
            )
            .unwrap(),
        );
        paint.anti_alias = true;
        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }

    stroke.width = 10.6 * s;
    let mut pb = PathBuilder::new();
    pb.move_to(a[0], a[1]);
    pb.quad_to(mx, my, b[0], b[1]);
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba(col.red(), col.green(), col.blue(), alpha).unwrap());
        paint.anti_alias = true;
        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }

    stroke.width = 2.8 * s;
    let mut pb = PathBuilder::new();
    pb.move_to(a[0] - 1.4 * s, a[1] - 2.0 * s);
    pb.quad_to(mx - 1.4 * s, my - 2.0 * s, b[0] - 1.4 * s, b[1] - 2.0 * s);
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba(1.0, 1.0, 1.0, 0.30 * alpha).unwrap());
        paint.anti_alias = true;
        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}

fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = r.min(w * 0.5).min(h * 0.5);
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    pb.finish()
}

pub(crate) fn fill_rrect(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, col: Color) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let r = r.min(w * 0.5).min(h * 0.5);
    let (x1, y1) = (x + w, y + h);
    let mut edges = Edges::new(pixmap, [x, y, x1, y1]);
    for (a, b) in [
        ([x + r, y], [x1 - r, y]),
        ([x1, y + r], [x1, y1 - r]),
        ([x1 - r, y1], [x + r, y1]),
        ([x, y1 - r], [x, y + r]),
    ] {
        edges.line(a, b);
    }
    for (a, b, c) in [
        ([x1 - r, y], [x1, y], [x1, y + r]),
        ([x1, y1 - r], [x1, y1], [x1 - r, y1]),
        ([x + r, y1], [x, y1], [x, y1 - r]),
        ([x, y + r], [x, y], [x + r, y]),
    ] {
        edges.quad(a, b, c);
    }
    fill_edges_aa(
        pixmap,
        &mut edges.data[..edges.len],
        x.floor() as i32 - 1,
        x1.ceil() as i32 + 1,
        y.floor() as i32 - 1,
        y1.ceil() as i32 + 1,
        col,
    );
}

pub(crate) fn stroke_rrect(
    pixmap: &mut Pixmap,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    width: f32,
    col: Color,
) {
    if let Some(path) = rounded_rect_path(x, y, w, h, r) {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.set_color(col);
        let stroke = Stroke {
            width,
            ..Stroke::default()
        };
        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}

/// Crisp 5x7 uppercase dot-matrix / vector glyph bitmap for zero-dependency hardware OLED text.
fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        'A' => [0x0e, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11],
        'B' => [0x1e, 0x11, 0x11, 0x1e, 0x11, 0x11, 0x1e],
        'C' => [0x0e, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0e],
        'D' => [0x1c, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1c],
        'E' => [0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x1f],
        'F' => [0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x10],
        'G' => [0x0e, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0e],
        'H' => [0x11, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11],
        'I' => [0x0e, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0e],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0c],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1f],
        'M' => [0x11, 0x1b, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0e, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0e],
        'P' => [0x1e, 0x11, 0x11, 0x1e, 0x10, 0x10, 0x10],
        'Q' => [0x0e, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0d],
        'R' => [0x1e, 0x11, 0x11, 0x1e, 0x14, 0x12, 0x11],
        'S' => [0x0f, 0x10, 0x10, 0x0e, 0x01, 0x01, 0x1e],
        'T' => [0x1f, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0e],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0a, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1b, 0x11],
        'X' => [0x11, 0x11, 0x0a, 0x04, 0x0a, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0a, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1f, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1f],
        '0' => [0x0e, 0x13, 0x15, 0x15, 0x19, 0x11, 0x0e],
        '1' => [0x04, 0x0c, 0x04, 0x04, 0x04, 0x04, 0x0e],
        '2' => [0x0e, 0x11, 0x01, 0x06, 0x08, 0x10, 0x1f],
        '3' => [0x1e, 0x01, 0x01, 0x0e, 0x01, 0x01, 0x1e],
        '4' => [0x02, 0x06, 0x0a, 0x12, 0x1f, 0x02, 0x02],
        '5' => [0x1f, 0x10, 0x1e, 0x01, 0x01, 0x11, 0x0e],
        '6' => [0x0e, 0x10, 0x1e, 0x11, 0x11, 0x11, 0x0e],
        '7' => [0x1f, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0e, 0x11, 0x11, 0x0e, 0x11, 0x11, 0x0e],
        '9' => [0x0e, 0x11, 0x11, 0x0f, 0x01, 0x01, 0x0e],
        '-' => [0x00, 0x00, 0x00, 0x1f, 0x00, 0x00, 0x00],
        '&' => [0x0c, 0x12, 0x14, 0x08, 0x15, 0x12, 0x0d],
        '(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        ')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        '*' => [0x00, 0x15, 0x0e, 0x1f, 0x0e, 0x15, 0x00],
        '+' => [0x00, 0x04, 0x04, 0x1f, 0x04, 0x04, 0x00],
        '%' => [0x19, 0x1a, 0x02, 0x04, 0x08, 0x0b, 0x13],
        '[' => [0x0e, 0x08, 0x08, 0x08, 0x08, 0x08, 0x0e],
        ']' => [0x0e, 0x02, 0x02, 0x02, 0x02, 0x02, 0x0e],
        '>' => [0x10, 0x08, 0x04, 0x02, 0x04, 0x08, 0x10],
        '<' => [0x02, 0x04, 0x08, 0x10, 0x08, 0x04, 0x02],
        '/' => [0x01, 0x02, 0x02, 0x04, 0x08, 0x08, 0x10],
        ':' => [0x00, 0x04, 0x04, 0x00, 0x04, 0x04, 0x00],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0c, 0x0c],
        '_' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1f],
        ',' => [0x00, 0x00, 0x00, 0x00, 0x0c, 0x04, 0x08],
        '\'' => [0x0c, 0x04, 0x08, 0x00, 0x00, 0x00, 0x00],
        '"' => [0x0a, 0x0a, 0x0a, 0x00, 0x00, 0x00, 0x00],
        '!' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x00, 0x04],
        '?' => [0x0e, 0x11, 0x01, 0x02, 0x04, 0x00, 0x04],
        '#' => [0x0a, 0x0a, 0x1f, 0x0a, 0x1f, 0x0a, 0x0a],
        '=' => [0x00, 0x00, 0x1f, 0x00, 0x1f, 0x00, 0x00],
        '|' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        ';' => [0x00, 0x0c, 0x0c, 0x00, 0x0c, 0x04, 0x08],
        '@' => [0x0e, 0x11, 0x17, 0x15, 0x17, 0x10, 0x0e],
        '$' => [0x04, 0x0f, 0x14, 0x0e, 0x05, 0x1e, 0x04],
        '^' => [0x04, 0x0a, 0x11, 0x00, 0x00, 0x00, 0x00],
        '~' => [0x00, 0x00, 0x08, 0x15, 0x02, 0x00, 0x00],
        '`' => [0x08, 0x04, 0x02, 0x00, 0x00, 0x00, 0x00],
        '{' => [0x02, 0x04, 0x04, 0x08, 0x04, 0x04, 0x02],
        '}' => [0x08, 0x04, 0x04, 0x02, 0x04, 0x04, 0x08],
        '\\' => [0x10, 0x08, 0x08, 0x04, 0x02, 0x02, 0x01],
        _ => [0; 7],
    }
}

fn fill_glyph_dot(pixmap: &mut Pixmap, rect: tiny_skia::Rect, paint: &Paint) {
    // tiny-skia 0.11.4 rounds the clipped edges to 1/256 px. Its AA rectangle
    // fill asserts when a multirow rectangle has a full row but no full column,
    // and its edges fall in adjacent pixel columns.
    let subpixel = |edge: f32| (edge * 256.0).round() / 256.0;
    let left = subpixel(rect.left().max(0.0));
    let right = subpixel(rect.right().min(pixmap.width() as f32));
    let boundary = left.ceil();
    if left < boundary && boundary < right && right < boundary + 1.0 {
        let top = subpixel(rect.top().max(0.0));
        let bottom = subpixel(rect.bottom().min(pixmap.height() as f32));
        if bottom > top.floor() + 1.0 && top.ceil() < bottom.floor() {
            let path = PathBuilder::from_rect(rect);
            pixmap.fill_path(
                &path,
                paint,
                tiny_skia::FillRule::Winding,
                Transform::identity(),
                None,
            );
            return;
        }
    }
    pixmap.fill_rect(rect, paint, Transform::identity(), None);
}

pub(crate) fn draw_text_5x7(
    pixmap: &mut Pixmap,
    text: &str,
    x0: f32,
    y0: f32,
    cell: f32,
    max_w: f32,
    col: Color,
) {
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.set_color(col);
    let advance = 6.2 * cell;
    let dot = cell * 0.94;
    let mut cx = x0;
    for ch in text.chars() {
        if cx + 5.0 * cell > x0 + max_w {
            break;
        }
        let rows = glyph_5x7(ch);
        for (ry, &bits) in rows.iter().enumerate() {
            if bits == 0 {
                continue;
            }
            for rx in 0..5 {
                if (bits >> (4 - rx)) & 1 != 0 {
                    if let Some(rect) = tiny_skia::Rect::from_xywh(
                        cx + rx as f32 * cell,
                        y0 + ry as f32 * cell,
                        dot,
                        dot,
                    ) {
                        fill_glyph_dot(pixmap, rect, &paint);
                    }
                }
            }
        }
        cx += advance;
    }
}

pub(crate) fn draw_text_5x7_centered(
    pixmap: &mut Pixmap,
    text: &str,
    cx: f32,
    cy: f32,
    cell: f32,
    col: Color,
) {
    let n = text.chars().count();
    if n == 0 {
        return;
    }
    let advance = 6.2 * cell;
    let total_w = (n as f32 - 1.0) * advance + 5.0 * cell;
    let x0 = cx - total_w * 0.5;
    let y0 = cy - 3.5 * cell;
    draw_text_5x7(pixmap, text, x0, y0, cell, total_w + cell, col);
}

pub(crate) fn draw_chevron(
    pixmap: &mut Pixmap,
    cx: f32,
    cy: f32,
    sz: f32,
    dir: i8,
    col: Color,
    width: f32,
) {
    let mut pb = PathBuilder::new();
    match dir {
        -1 => {
            pb.move_to(cx + sz * 0.45, cy - sz * 0.72);
            pb.line_to(cx - sz * 0.45, cy);
            pb.line_to(cx + sz * 0.45, cy + sz * 0.72);
        }
        1 => {
            pb.move_to(cx - sz * 0.45, cy - sz * 0.72);
            pb.line_to(cx + sz * 0.45, cy);
            pb.line_to(cx - sz * 0.45, cy + sz * 0.72);
        }
        _ => {
            pb.move_to(cx - sz * 0.65, cy - sz * 0.35);
            pb.line_to(cx, cy + sz * 0.40);
            pb.line_to(cx + sz * 0.65, cy - sz * 0.35);
        }
    }
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.set_color(col);
        let stroke = Stroke {
            width,
            line_cap: LineCap::Round,
            ..Stroke::default()
        };
        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}

pub(crate) struct StackStr<const CAP: usize> {
    buf: [u8; CAP],
    len: usize,
}
impl<const CAP: usize> StackStr<CAP> {
    pub(crate) const fn new() -> Self {
        Self {
            buf: [0; CAP],
            len: 0,
        }
    }
    pub(crate) fn as_str(&self) -> &str {
        std::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}
impl<const CAP: usize> std::fmt::Write for StackStr<CAP> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        let n = s.floor_char_boundary((CAP - self.len).min(s.len()));
        self.buf[self.len..self.len + n].copy_from_slice(&s.as_bytes()[..n]);
        self.len += n;
        Ok(())
    }
}

/// Zero-allocation stack rasterizer matching `tiny-skia`'s fixed-point scanline math.
#[derive(Clone, Copy, Default)]
struct StackEdge {
    x: i32,
    dx: i32,
    first_y: i32,
    last_y: i32,
    winding: i8,
    curve_count: i8,
    curve_shift: u8,
    qx: i32,
    qy: i32,
    qdx: i32,
    qdy: i32,
    qddx: i32,
    qddy: i32,
    q_last_x: i32,
    q_last_y: i32,
}

impl StackEdge {
    #[inline]
    fn fdot6_div(a: i32, b: i32) -> i32 {
        if i16::try_from(a).is_ok() {
            (a << 16) / b
        } else {
            (((i64::from(a) << 16) / i64::from(b)).clamp(i32::MIN as i64, i32::MAX as i64)) as i32
        }
    }

    fn new_line(p0: [f32; 2], p1: [f32; 2], shift: i32) -> Option<Self> {
        let sc = (1 << (shift + 6)) as f32;
        let (mut x0, mut y0) = ((p0[0] * sc) as i32, (p0[1] * sc) as i32);
        let (mut x1, mut y1) = ((p1[0] * sc) as i32, (p1[1] * sc) as i32);
        let mut winding = 1i8;
        if y0 > y1 {
            (x0, x1, y0, y1, winding) = (x1, x0, y1, y0, -1);
        }
        let (top, bot) = ((y0 + 32) >> 6, (y1 + 32) >> 6);
        if top == bot {
            return None;
        }
        let dx = Self::fdot6_div(x1 - x0, y1 - y0);
        let dy = (top << 6) + 32 - y0;
        let x = (x0 + ((i64::from(dx) * i64::from(dy)) >> 16) as i32) << 10;
        Some(Self {
            x,
            dx,
            first_y: top,
            last_y: bot - 1,
            winding,
            ..Self::default()
        })
    }

    fn update_line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) -> bool {
        let (y0, y1) = (y0 >> 10, y1 >> 10);
        let (top, bot) = ((y0 + 32) >> 6, (y1 + 32) >> 6);
        if top == bot {
            return false;
        }
        let (x0, x1) = (x0 >> 10, x1 >> 10);
        let dx = Self::fdot6_div(x1 - x0, y1 - y0);
        let dy = (top << 6) + 32 - y0;
        self.x = (x0 + ((i64::from(dx) * i64::from(dy)) >> 16) as i32) << 10;
        (self.dx, self.first_y, self.last_y) = (dx, top, bot - 1);
        true
    }

    fn new_quad(p0: [f32; 2], p1: [f32; 2], p2: [f32; 2], shift_aa: i32) -> Option<Self> {
        let sc = (1 << (shift_aa + 6)) as f32;
        let (mut x0, mut y0) = ((p0[0] * sc) as i32, (p0[1] * sc) as i32);
        let (x1, y1) = ((p1[0] * sc) as i32, (p1[1] * sc) as i32);
        let (mut x2, mut y2) = ((p2[0] * sc) as i32, (p2[1] * sc) as i32);
        let mut winding = 1i8;
        if y0 > y2 {
            (x0, x2, y0, y2, winding) = (x2, x0, y2, y0, -1);
        }
        if ((y0 + 32) >> 6) == ((y2 + 32) >> 6) {
            return None;
        }
        let (ax, ay) = (
            (((x1 << 1) - x0 - x2) >> 2).abs(),
            (((y1 << 1) - y0 - y2) >> 2).abs(),
        );
        let dist = ((if ax > ay {
            ax + (ay >> 1)
        } else {
            ay + (ax >> 1)
        }) + 16)
            >> (3 + shift_aa);
        let sh = ((32 - dist.leading_zeros() as i32) >> 1).clamp(1, 6);
        let (ax_c, bx_c) = ((x0 - x1 - x1 + x2) << 9, (x1 - x0) << 10);
        let (ay_c, by_c) = ((y0 - y1 - y1 + y2) << 9, (y1 - y0) << 10);
        let mut edge = Self {
            winding,
            curve_count: 1 << sh,
            curve_shift: (sh - 1) as u8,
            qx: x0 << 10,
            qy: y0 << 10,
            qdx: bx_c + (ax_c >> sh),
            qdy: by_c + (ay_c >> sh),
            qddx: ax_c >> (sh - 1),
            qddy: ay_c >> (sh - 1),
            q_last_x: x2 << 10,
            q_last_y: y2 << 10,
            ..Self::default()
        };
        edge.step_quad().then_some(edge)
    }

    fn step_quad(&mut self) -> bool {
        let (mut count, mut ox, mut oy, mut dx, mut dy) =
            (self.curve_count, self.qx, self.qy, self.qdx, self.qdy);
        let mut ok;
        loop {
            count -= 1;
            let (nx, ny) = if count > 0 {
                let (nx, ny) = (ox + (dx >> self.curve_shift), oy + (dy >> self.curve_shift));
                (dx, dy) = (dx + self.qddx, dy + self.qddy);
                (nx, ny)
            } else {
                (self.q_last_x, self.q_last_y)
            };
            ok = self.update_line(ox, oy, nx, ny);
            (ox, oy) = (nx, ny);
            if count == 0 || ok {
                break;
            }
        }
        (self.qx, self.qy, self.qdx, self.qdy, self.curve_count) = (ox, oy, dx, dy, count);
        ok
    }
}

fn conic_quads(
    p0: [f32; 2],
    p1: [f32; 2],
    p2: [f32; 2],
    w: f32,
    edges: &mut impl FnMut([f32; 2], [f32; 2], [f32; 2]),
) {
    let k = (w - 1.0) / (4.0 * (1.0 + w));
    let dx = k * (p0[0] - 2. * p1[0] + p2[0]);
    let dy = k * (p0[1] - 2. * p1[1] + p2[1]);
    let mut err = (dx * dx + dy * dy).sqrt();
    let mut pow2 = 0u8;
    while pow2 < 4 && err > 0.25 {
        err *= 0.25;
        pow2 += 1;
    }
    fn sub(
        p0: [f32; 2],
        p1: [f32; 2],
        p2: [f32; 2],
        w: f32,
        lvl: u8,
        edges: &mut impl FnMut([f32; 2], [f32; 2], [f32; 2]),
    ) {
        if lvl == 0 {
            return edges(p0, p1, p2);
        }
        let sc = 1.0 / (1.0 + w);
        let wp = [w * p1[0], w * p1[1]];
        let mut q0 = [(p0[0] + wp[0]) * sc, (p0[1] + wp[1]) * sc];
        let mut q1 = [(wp[0] + p2[0]) * sc, (wp[1] + p2[1]) * sc];
        let mut mid = [
            (p0[0] + (wp[0] + wp[0]) + p2[0]) * sc * 0.5,
            (p0[1] + (wp[1] + wp[1]) + p2[1]) * sc * 0.5,
        ];
        let between = |a: f32, b: f32, c: f32| (a - b) * (c - b) <= 0.0;
        if between(p0[1], p1[1], p2[1]) {
            if !between(p0[1], mid[1], p2[1]) {
                mid[1] = if (mid[1] - p0[1]).abs() < (mid[1] - p2[1]).abs() {
                    p0[1]
                } else {
                    p2[1]
                };
            }
            if !between(p0[1], q0[1], mid[1]) {
                q0[1] = p0[1];
            }
            if !between(mid[1], q1[1], p2[1]) {
                q1[1] = p2[1];
            }
        }
        let wn = (0.5 + w * 0.5).sqrt();
        sub(p0, q0, mid, wn, lvl - 1, edges);
        sub(mid, q1, p2, wn, lvl - 1, edges);
    }
    sub(p0, p1, p2, w, pow2.max(1), edges);
}

#[inline(always)]
fn blend_tiny_skia(px: &mut [u8], p: [u16; 4], cov: u8, opaque: bool) {
    if opaque {
        if cov == 255 {
            px.copy_from_slice(&[p[0] as u8, p[1] as u8, p[2] as u8, 255]);
        } else {
            let (c, inv) = (u16::from(cov), 255 - u16::from(cov));
            for i in 0..4 {
                px[i] = ((u16::from(px[i]) * inv + p[i] * c + 255) >> 8) as u8;
            }
        }
        return;
    }
    let s = if cov == 255 {
        p
    } else {
        p.map(|v| (v * u16::from(cov) + 255) >> 8)
    };
    let inv = 255 - s[3];
    for i in 0..4 {
        px[i] = (s[i] + ((u16::from(px[i]) * inv + 255) >> 8)) as u8;
    }
}

fn fill_edges_aa(
    dst: &mut Pixmap,
    edges: &mut [StackEdge],
    x_min: i32,
    x_max: i32,
    y_min: i32,
    y_max: i32,
    color: Color,
) {
    let (pw, ph) = (dst.width() as i32, dst.height() as i32);
    let (x0, x1, y0, y1) = (x_min.max(0), x_max.min(pw), y_min.max(0), y_max.min(ph));
    if edges.is_empty() || x0 >= x1 || y0 >= y1 {
        return;
    }
    // Vertical clipping can start halfway through a line or after several
    // pieces of a quadratic. Skip whole pieces before advancing the live one.
    for edge in edges.iter_mut() {
        while edge.last_y < y0 * 4 && edge.curve_count > 0 {
            if !edge.step_quad() {
                break;
            }
        }
        if edge.first_y < y0 * 4 && edge.last_y >= y0 * 4 {
            edge.x = edge
                .x
                .wrapping_add(edge.dx.wrapping_mul(y0 * 4 - edge.first_y));
            edge.first_y = y0 * 4;
        }
    }
    if x1 - x0 <= STRIP {
        fill_strip(dst, edges, x0, x1, y0, y1, color);
    } else {
        // Every strip starts with identical edge state. Keep global coordinates
        // until after winding and rounding, including at strip boundaries.
        let mut work = [StackEdge::default(); CAPACITY];
        for x in (x0..x1).step_by(STRIP as usize) {
            work[..edges.len()].copy_from_slice(edges);
            fill_strip(
                dst,
                &mut work[..edges.len()],
                x,
                x1.min(x + STRIP),
                y0,
                y1,
                color,
            );
        }
    }
}

const STRIP: i32 = 640;
fn fill_strip(
    dst: &mut Pixmap,
    edges: &mut [StackEdge],
    x0: i32,
    x1: i32,
    y0: i32,
    y1: i32,
    color: Color,
) {
    let pw = dst.width();
    let span_w = (x1 - x0) as usize;
    let pm = color.premultiply().to_color_u8();
    let premul = [pm.red(), pm.green(), pm.blue(), pm.alpha()].map(u16::from);
    let (data, stride) = (dst.data_mut(), pw as usize * 4);
    let mut cov = [0u16; STRIP as usize];
    let mut crossings = [(0i32, 0i8); CAPACITY];
    for py in y0..y1 {
        let (mut rx0, mut rx1) = (span_w, 0usize);
        for sub in 0..4 {
            let sy = (py << 2) + sub;
            let mut n = 0;
            // Insert crossings while advancing each edge. In a convex contour
            // only two are live, so there is at most one comparison.
            for edge in edges.iter_mut() {
                if sy < edge.first_y || sy > edge.last_y {
                    continue;
                }
                let x = edge.x;
                let mut slot = n;
                while slot > 0 && crossings[slot - 1].0 > x {
                    crossings[slot] = crossings[slot - 1];
                    slot -= 1;
                }
                crossings[slot] = (x, edge.winding);
                n += 1;
                if sy < edge.last_y {
                    edge.x += edge.dx;
                } else if edge.curve_count > 0 {
                    edge.step_quad();
                }
            }
            let (mut wind, mut lx) = (0i32, 0i32);
            for &(fixed, delta) in &crossings[..n] {
                let x = (fixed + 32768) >> 16;
                if wind == 0 {
                    lx = x;
                }
                wind += i32::from(delta);
                if wind != 0 {
                    continue;
                }
                let (sl, sr) = (lx.max(x0 << 2) - (x0 << 2), x.min(x1 << 2) - (x0 << 2));
                if sr <= sl {
                    continue;
                }
                let (left, right) = ((sl >> 2) as usize, ((sr - 1) >> 2) as usize);
                rx0 = rx0.min(left);
                rx1 = rx1.max(right + 1);
                let max_val = if sub == 3 { 63 } else { 64 };
                let mut run = &mut cov[left..=right];
                if sl & 3 != 0 {
                    run[0] += ((sr - sl).min(4 - (sl & 3)) << 4) as u16;
                    run = &mut run[1..];
                }
                if sr & 3 != 0 && !run.is_empty() {
                    let (last, rest) = run.split_last_mut().unwrap();
                    *last += ((sr & 3) << 4) as u16;
                    run = rest;
                }
                for c in run {
                    *c += max_val;
                }
            }
        }
        if rx0 < rx1 {
            let base = py as usize * stride + (x0 as usize + rx0) * 4;
            let row = &mut data[base..base + (rx1 - rx0) * 4];
            for (c, px) in cov[rx0..rx1].iter_mut().zip(row.chunks_exact_mut(4)) {
                let cv = *c;
                *c = 0;
                if cv > 0 {
                    blend_tiny_skia(px, premul, (cv - (cv >> 8)) as u8, color.is_opaque());
                }
            }
        }
    }
}

pub(crate) fn fill_poly_aa(dst: &mut Pixmap, pts: &[[f32; 2]], color: Color) {
    if pts.len() > CAPACITY / 3 {
        let mut path = PathBuilder::new();
        path.move_to(pts[0][0], pts[0][1]);
        for &[x, y] in &pts[1..] {
            path.line_to(x, y);
        }
        path.close();
        if let Some(path) = path.finish() {
            let mut paint = Paint::default();
            paint.set_color(color);
            dst.fill_path(
                &path,
                &paint,
                tiny_skia::FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
        return;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    );
    for i in 0..pts.len() {
        (x0, y0, x1, y1) = (
            x0.min(pts[i][0]),
            y0.min(pts[i][1]),
            x1.max(pts[i][0]),
            y1.max(pts[i][1]),
        );
    }
    let mut edges = Edges::new(dst, [x0, y0, x1, y1]);
    for i in 0..pts.len() {
        edges.line(pts[i], pts[(i + 1) % pts.len()]);
    }
    fill_edges_aa(
        dst,
        &mut edges.data[..edges.len],
        x0.floor() as i32 - 1,
        x1.ceil() as i32 + 1,
        y0.floor() as i32 - 1,
        y1.ceil() as i32 + 1,
        color,
    );
}

pub(crate) fn stroke_round_line_aa(
    dst: &mut Pixmap,
    a: [f32; 2],
    b: [f32; 2],
    width: f32,
    color: Color,
) {
    if width < 0. || !width.is_finite() {
        return;
    }
    // Hairlines use a distinct coverage algorithm in tiny-skia. Animated
    // panel strokes are wider than a pixel and stay on the stack path.
    if width <= 1. {
        let mut path = PathBuilder::new();
        path.move_to(a[0], a[1]);
        path.line_to(b[0], b[1]);
        if let Some(path) = path.finish() {
            let mut paint = Paint::default();
            paint.set_color(color);
            dst.stroke_path(
                &path,
                &paint,
                &Stroke {
                    width,
                    line_cap: LineCap::Round,
                    ..Default::default()
                },
                Transform::identity(),
                None,
            );
        }
        return;
    }
    let r = width * 0.5;
    // The reference stroker normalizes in double precision and constructs
    // the outer contour first. Reversing a conic can change its last bit.
    let mut unit = tiny_skia::Point::from_xy(b[0] - a[0], b[1] - a[1]);
    if !unit.normalize() {
        unit = tiny_skia::Point::from_xy(0., 1.);
    }
    let (ux, uy) = (unit.x * r, unit.y * r);
    let (nx, ny) = (uy, -ux);
    let (ap, an, bp, bn) = (
        [a[0] + nx, a[1] + ny],
        [a[0] - nx, a[1] - ny],
        [b[0] + nx, b[1] + ny],
        [b[0] - nx, b[1] - ny],
    );
    let (at, bt, w) = (
        [a[0] - ux, a[1] - uy],
        [b[0] + ux, b[1] + uy],
        std::f32::consts::FRAC_1_SQRT_2,
    );
    let caps = [
        (bp, [bt[0] + nx, bt[1] + ny], bt),
        (bt, [bt[0] - nx, bt[1] - ny], bn),
        (an, [at[0] - nx, at[1] - ny], at),
        (at, [at[0] + nx, at[1] + ny], ap),
    ];
    // tiny-skia chooses its clipper from the quadratic control hull (which
    // can protrude past the nominal radius), even for a barely inset cap.
    let mut bounds = [
        a[0].min(b[0]) - r,
        a[1].min(b[1]) - r,
        a[0].max(b[0]) + r,
        a[1].max(b[1]) + r,
    ];
    if caps.iter().any(|(_, [x, y], _)| {
        *x < 0. || *y < 0. || *x > dst.width() as f32 || *y > dst.height() as f32
    }) {
        bounds = [
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ];
        for (p0, p1, p2) in caps {
            conic_quads(p0, p1, p2, w, &mut |a, b, c| {
                for [x, y] in [a, b, c] {
                    bounds = [
                        bounds[0].min(x),
                        bounds[1].min(y),
                        bounds[2].max(x),
                        bounds[3].max(y),
                    ];
                }
            });
        }
    }
    let mut edges = Edges::new(dst, bounds);
    edges.line(ap, bp);
    edges.line(bn, an);
    for (p0, p1, p2) in caps {
        conic_quads(p0, p1, p2, w, &mut |a, b, c| edges.quad(a, b, c));
    }
    fill_edges_aa(
        dst,
        &mut edges.data[..edges.len],
        (a[0].min(b[0]) - r).floor() as i32 - 1,
        (a[0].max(b[0]) + r).ceil() as i32 + 1,
        (a[1].min(b[1]) - r).floor() as i32 - 1,
        (a[1].max(b[1]) + r).ceil() as i32 + 1,
        color,
    );
}

pub(crate) fn fill_circle_aa(dst: &mut Pixmap, cx: f32, cy: f32, r: f32, color: Color) {
    if r <= 0.0 || !r.is_finite() {
        return;
    }
    let (l, t, ri, b) = (cx - r, cy - r, (cx - r) + (r + r), (cy - r) + (r + r));
    let (mx, my) = (l * 0.5 + ri * 0.5, t * 0.5 + b * 0.5);
    let oval = [[mx, b], [l, my], [mx, t], [ri, my]];
    let rect = [[ri, b], [l, b], [l, t], [ri, t]];
    let mut edges = Edges::new(dst, [l, t, ri, b]);
    let mut prev = oval[3];
    for (&rp, &op) in rect.iter().zip(oval.iter()) {
        conic_quads(
            prev,
            rp,
            op,
            std::f32::consts::FRAC_1_SQRT_2,
            &mut |a, b, c| edges.quad(a, b, c),
        );
        prev = op;
    }
    fill_edges_aa(
        dst,
        &mut edges.data[..edges.len],
        l.floor() as i32,
        ri.ceil() as i32,
        t.floor() as i32,
        b.ceil() as i32,
        color,
    );
}

#[cfg(test)]
#[path = "panel_layout_tests.rs"]
mod layout_tests;

#[cfg(test)]
mod raster_tests;

#[cfg(test)]
mod theme_tests;

#[cfg(test)]
mod drawer_tests;

#[cfg(test)]
mod arp_drawer_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::Ms20Params;

    #[test]
    fn fractional_glyph_dot_covers_both_pixel_columns() {
        let mut pixmap = Pixmap::new(748, 152).unwrap();
        // The F in the first LFO's FREE button has a dot spanning columns
        // 738 and 739 with neither column fully covered, even on row 142.
        draw_text_5x7(
            &mut pixmap,
            "F",
            738.03076,
            140.07692,
            44.0 / 26.0,
            10.0,
            Color::WHITE,
        );
        assert!(pixmap.pixel(738, 142).unwrap().alpha() > 0);
        assert!(pixmap.pixel(739, 142).unwrap().alpha() > 0);
    }

    #[test]
    fn render_3d_panel_smoke() {
        let params = Ms20Params::default();
        let mut r = PanelRenderer::new();
        let mut out_ui = OutputUiState::default();
        out_ui.auto_gain_db = -2.4;
        out_ui.voice_dots[0] = (-0.8, 0.95);
        out_ui.voice_dots[1] = (0.8, 0.95);
        let lfo_settings = params.lfo_settings();
        let lfo_readings = [LfoReading::default(); LFOS];
        let lfo_routing = LfoRouting::default();
        let arp_params = params.arp_values();
        let arp_records = arp_contour::Records::default();
        let arp_seq = arp_contour::Sequence::default();
        let din = DrawerRenderInput {
            output: out_ui,
            lfo_settings: &lfo_settings,
            lfo_readings: &lfo_readings,
            lfo_routing: &lfo_routing,
            lfo_patch_gen: 1,
            arp_params: &arp_params,
            arp_records: &arp_records,
            arp_records_gen: 1,
            arp_sequence: arp_seq,
        };
        let dirty = r.render_dirty(
            |id| params.normalized_by_id(id),
            false,
            LedLevels::default(),
            &din,
        );
        assert!(!dirty.is_empty());
        assert_eq!(r.frame.width(), 3840);
        assert_eq!(r.active_h(), 2261);
        if let Ok(out_path) = std::env::var("IF20_SAVE_PREVIEW") {
            let _ = r.frame.save_png(out_path);
        }
        let mut buf = vec![0u32; 1480 * 872];
        let rects = r.blit_dirty_to_u32(&dirty, &mut buf, 1480, 872);
        assert!(!rects.is_empty());
        assert!(buf.iter().any(|&px| (px & 0x00ff_ffff) != 0));

        // Switch across LFO, ARP, and collapsed PANEL drawers cleanly
        for (drawer, expect_h) in [
            (ActiveDrawer::Lfo, 2261),
            (ActiveDrawer::Arp, 2261),
            (ActiveDrawer::Panel, 1361),
        ] {
            r.active_drawer = drawer;
            let d = r.render_dirty(
                |id| params.normalized_by_id(id),
                false,
                LedLevels::default(),
                &din,
            );
            assert_eq!(r.active_h(), expect_h);
            assert!(!d.is_empty());
        }
    }

    pub(super) struct DrawerFixture {
        lfo_settings: [LfoSettings; LFOS],
        lfo_readings: [LfoReading; LFOS],
        lfo_routing: LfoRouting,
        arp_params: ArpParamsValues,
        arp_records: arp_contour::Records,
    }

    impl DrawerFixture {
        pub(super) fn new(params: &Ms20Params) -> Self {
            Self {
                lfo_settings: params.lfo_settings(),
                lfo_readings: [LfoReading::default(); LFOS],
                lfo_routing: LfoRouting::default(),
                arp_params: params.arp_values(),
                arp_records: arp_contour::Records::default(),
            }
        }

        pub(super) fn input(&self) -> DrawerRenderInput<'_> {
            DrawerRenderInput {
                output: OutputUiState::default(),
                lfo_settings: &self.lfo_settings,
                lfo_readings: &self.lfo_readings,
                lfo_routing: &self.lfo_routing,
                lfo_patch_gen: 1,
                arp_params: &self.arp_params,
                arp_records: &self.arp_records,
                arp_records_gen: 1,
                arp_sequence: arp_contour::Sequence::default(),
            }
        }
    }

    fn render(r: &mut PanelRenderer, params: &Ms20Params, fx: &DrawerFixture) -> Vec<FaceRect> {
        r.render_dirty(
            |id| params.normalized_by_id(id),
            false,
            LedLevels::default(),
            &fx.input(),
        )
    }

    #[test]
    fn star_card_hits_only_its_buttons_and_captures_the_background() {
        use plugin_kit_update::star::Scene;
        use star_card::Hit;

        let mut p = PanelRenderer::new();
        assert_eq!(p.star_hit([3000., 265.]), None);
        p.set_star_scene(star_question());
        for w in [960., 1480., 2400., 3840.] {
            let scale = w / 3840.;
            let hit = |x: f32, y: f32| {
                p.star_hit([(x * scale).round() / scale, (y * scale).round() / scale])
            };
            assert_eq!(hit(3000., 265.), Some(Hit::Star));
            assert_eq!(hit(3550., 265.), Some(Hit::Dismiss));
            assert_eq!(hit(3358., 265.), Some(Hit::Card));
            assert_eq!(hit(2800., 100.), Some(Hit::Card));
            assert_eq!(hit(2610., 280.), None);
        }
        p.set_star_scene(Scene::Starring {
            label: "Starring...",
        });
        assert_eq!(p.star_hit([3550., 100.]), Some(Hit::Card));
        assert_eq!(p.star_hit([3550., 265.]), None);
        p.set_star_scene(star_thanks());
        assert_eq!(p.star_hit([3000., 150.]), Some(Hit::Card));
        assert_eq!(p.star_hit([3000., 265.]), None);
    }

    fn star_question() -> plugin_kit_update::star::Scene {
        plugin_kit_update::star::Scene::Prompt {
            title: "Enjoying IF-20?".into(),
            body: "Give us a star on GitHub to let us know!",
            primary: "Star on GitHub",
            secondary: "Dismiss",
        }
    }

    fn star_thanks() -> plugin_kit_update::star::Scene {
        plugin_kit_update::star::Scene::Thanks {
            title: "Thanks for the star!",
            body: "It really helps IF-20 grow.".into(),
        }
    }

    #[test]
    fn star_card_repaints_and_restores_every_skin_at_multiple_sizes() {
        use plugin_kit_update::star::Scene;

        let params = Ms20Params::default();
        let fx = DrawerFixture::new(&params);
        let mut panel = PanelRenderer::new();
        panel.active_drawer = ActiveDrawer::Panel;
        let skins = wave4::THEMES.iter().map(|t| (t.id, Some(t.accent)));
        for (id, accent) in std::iter::once(("default", None)).chain(skins) {
            panel.set_theme(id);
            panel.accent = accent;
            panel.motion.interval = Some(0.);
            let full = [[0, 0, panel.frame.width(), panel.active_h()]];
            render(&mut panel, &params, &fx);
            let original = panel.frame.clone();
            let mut screens = [960, 1480, 2400].map(|w| {
                let h = (panel.active_h() * w + 1920) / 3840;
                let mut pixels = vec![0; (w * h) as usize];
                panel.blit_dirty_to_u32(&full, &mut pixels, w, h);
                (w, h, pixels)
            });

            for scene in [
                star_question(),
                Scene::Starring {
                    label: "Starring...",
                },
                star_thanks(),
                Scene::Hidden,
            ] {
                panel.set_star_scene(scene);
                let dirty = render(&mut panel, &params, &fx);
                assert!(!dirty.is_empty(), "{id}");
                let mut expected = original.clone();
                star_card::draw(
                    &mut expected,
                    &panel.star_scene,
                    accent,
                    panel.wave.as_ref().map(|p| p.finish),
                );
                assert!(
                    expected.data() == panel.frame.data(),
                    "{id}: stale card pixels"
                );
                assert_eq!(
                    original.data() != expected.data(),
                    panel.star_visible(),
                    "{id}"
                );
                for (w, h, pixels) in &mut screens {
                    let before = pixels.clone();
                    panel.blit_dirty_to_u32(&dirty, pixels, *w, *h);
                    assert!(*pixels != before, "{id} {w}: scene did not change");
                    let mut full_frame = vec![0; pixels.len()];
                    panel.blit_dirty_to_u32(&full, &mut full_frame, *w, *h);
                    assert!(*pixels == full_frame, "{id} {w}: incomplete damage");
                }
            }
        }
    }

    // Check both the backing frame and the damage handed to the window blitter.
    fn check_partial_repaint(
        r: &mut PanelRenderer,
        before: &[u8],
        dirty: &[FaceRect],
        get_norm: impl Fn(&str) -> f32,
        leds: LedLevels,
        fx: &DrawerFixture,
    ) {
        let w = r.frame.width();
        let full = [0, 0, w, r.active_h()];
        let partial = region(r, full);
        r.render(get_norm, false, leds, &fx.input());
        for (i, ((old, actual), expected)) in before
            .chunks_exact(4)
            .zip(partial.chunks_exact(4))
            .zip(r.frame.data().chunks_exact(4))
            .enumerate()
        {
            if actual == expected && old == expected {
                continue;
            }
            let x = i as u32 % w;
            let y = i as u32 / w;
            assert_eq!(
                actual, expected,
                "incremental repaint differs at ({x}, {y})"
            );
            if old != expected {
                assert!(
                    dirty
                        .iter()
                        .any(|&d| rects_intersect(d, [x, y, x + 1, y + 1])),
                    "changed pixel omitted from damage at ({x}, {y})"
                );
            }
        }
        assert!(before != partial, "the fixture produced no visible change");
    }

    #[test]
    fn scope_tracks_fine_automation_and_the_current_drag_layer() {
        let params = Ms20Params::default();
        let fx = DrawerFixture::new(&params);
        let mut p = PanelRenderer::new();
        p.active_drawer = ActiveDrawer::Output;
        let inner = |i: usize| 0.5 - 0.5 * (std::f32::consts::TAU * (i as f32 / 120. * 0.21)).cos();
        for theme in ["default", "if20-brass-orrery"] {
            p.set_theme(theme);
            p.motion.interval = Some(0.);
            let rect = p.stereo_scope_rect();
            let snapshot = |p: &mut PanelRenderer, value: f32| {
                p.render_dirty(
                    |id| {
                        if id == "inner" {
                            value
                        } else {
                            params.normalized_by_id(id)
                        }
                    },
                    false,
                    LedLevels::default(),
                    &fx.input(),
                );
                region(p, rect)
            };
            for i in [281, 292, 294] {
                let (a, b) = (inner(i - 1), inner(i));
                assert_ne!(a, b);
                assert_eq!((a * 1000.).round(), (b * 1000.).round());
                let before = snapshot(&mut p, a);
                let incremental = snapshot(&mut p, b);
                // Force an unrelated ghost layout between renders so even an
                // incorrectly retained background cannot act as its own oracle.
                snapshot(&mut p, 0.);
                p.invalidate_all();
                let fresh = snapshot(&mut p, b);
                assert!(before != fresh, "{theme} frame {i} must move a ghost");
                assert!(
                    incremental == fresh,
                    "{theme} frame {i} reused stale ghost pixels"
                );
            }
            let original = snapshot(&mut p, 0.6);
            let from = p
                .manifest
                .jacks
                .iter()
                .position(|j| j.id == "eg1_out")
                .unwrap();
            let [x0, y0, x1, y1] = p.output.manifest.stereo_scope;
            let mut last = original.clone();
            for t in [0.25, 0.75] {
                p.pending_jack = Some((from, [x0 + (x1 - x0) * t, (y0 + y1) * 0.5 + 6.]));
                let drag = snapshot(&mut p, 0.6);
                assert!(
                    drag != original && drag != last,
                    "{theme} missing live cord"
                );
                p.invalidate_all();
                assert!(drag == snapshot(&mut p, 0.6), "{theme} stale drag");
                last = drag;
            }
            p.pending_jack = None;
            assert!(
                original == snapshot(&mut p, 0.6),
                "{theme} cord left a trail"
            );
        }
    }

    #[test]
    fn patch_cord_drag_moves_and_cancels_across_panel_and_drawer() {
        let params = Ms20Params::default();
        let fx = DrawerFixture::new(&params);
        let mut r = PanelRenderer::new();
        r.active_drawer = ActiveDrawer::Output;
        render(&mut r, &params, &fx);
        let jack = r
            .manifest
            .jacks
            .iter()
            .position(|j| j.id == "sig_out")
            .unwrap();
        let snap = r
            .manifest
            .jacks
            .iter()
            .position(|j| j.id == "init_gain")
            .unwrap();
        let full = [0, 0, r.frame.width(), r.active_h()];
        let original = region(&r, full);
        let out_leds = LedLevels {
            on: 0.15,
            ..LedLevels::default()
        };
        let get = |id: &str| params.normalized_by_id(id);

        for pending in [
            Some((jack, [300.0, 450.0])),
            Some((jack, [185.0, r.output_y as f32 + 90.0])),
            Some((jack, r.manifest.jacks[snap].pos)),
            None,
        ] {
            let before = region(&r, full);
            r.pending_jack = pending;
            let dirty = render(&mut r, &params, &fx);
            assert!(!dirty.contains(&full));
            check_partial_repaint(&mut r, &before, &dirty, get, LedLevels::default(), &fx);
        }
        assert!(
            region(&r, full) == original,
            "cancel should restore the original frame"
        );

        assert!(r.toggle_or_connect_jack(jack, snap));
        render(&mut r, &params, &fx);
        let before = region(&r, full);
        let dirty = r.render_dirty(get, false, out_leds, &fx.input());
        check_partial_repaint(&mut r, &before, &dirty, get, out_leds, &fx);
        let before = region(&r, full);
        assert!(r.unplug_jack(snap));
        let dirty = r.render_dirty(get, false, out_leds, &fx.input());
        check_partial_repaint(&mut r, &before, &dirty, get, out_leds, &fx);
    }

    #[test]
    fn lfo_ring_travel_and_glow_repaint_without_stacking_other_rings() {
        use crate::lfo::LfoAssign;

        let params = Ms20Params::default();
        let mut fx = DrawerFixture::new(&params);
        let mut r = PanelRenderer::new();
        r.active_drawer = ActiveDrawer::Panel;
        fx.lfo_routing.to[0][0] = Some(LfoAssign {
            target: LfoModTarget::LpCut,
            depth: 0.7,
        });
        let distant_target = LfoModTarget::Volume;
        let distant_anchor = r.anchor_for_target(distant_target).unwrap();
        let pad = distant_anchor.r + 15.0;
        let [x, y] = [distant_anchor.cx, distant_anchor.cy];
        let distant = to_face_rect([x - pad, y - pad, x + pad, y + pad]);
        fx.lfo_routing.to[1][0] = Some(LfoAssign {
            target: distant_target,
            depth: 0.2,
        });
        let params = &params;
        let get = |travel| {
            move |id: &str| {
                if id == LfoModTarget::LpCut.id() {
                    travel
                } else {
                    params.normalized_by_id(id)
                }
            }
        };
        let leds = LedLevels::default();
        let old_get = get(0.15);
        r.render(old_get, false, leds, &fx.input());
        let full = [0, 0, r.frame.width(), r.active_h()];
        let original_ring = region(&r, distant);

        let moved = get(0.55);
        let before = region(&r, full);
        let dirty = r.render_dirty(moved, false, leds, &fx.input());
        assert!(!dirty.iter().any(|&d| rects_intersect(d, distant)));
        assert!(
            region(&r, distant) == original_ring,
            "the distant ring should stay untouched"
        );
        check_partial_repaint(&mut r, &before, &dirty, moved, leds, &fx);

        let before = region(&r, full);
        fx.lfo_readings[0].active = true;
        let dirty = r.render_dirty(moved, false, leds, &fx.input());
        assert!(!dirty.iter().any(|&d| rects_intersect(d, distant)));
        check_partial_repaint(&mut r, &before, &dirty, moved, leds, &fx);
        assert!(r.render_dirty(moved, false, leds, &fx.input()).is_empty());

        let before = region(&r, full);
        fx.lfo_routing.to[0][0] = None;
        let dirty = r.render_dirty(moved, false, leds, &fx.input());
        check_partial_repaint(&mut r, &before, &dirty, moved, leds, &fx);
    }

    #[test]
    fn lfo_drawer_repaints_at_sub_centihertz_rate_changes_and_active_edges() {
        let params = Ms20Params::default();
        let mut fx = DrawerFixture::new(&params);
        let mut r = PanelRenderer::new();
        r.active_drawer = ActiveDrawer::Lfo;
        // Keep the dial and OUT halo in view. The unrelated small CRT and button
        // legends can hit tiny-skia's debug assertion for fractional text dots.
        let offscreen = r.active_h() as f32;
        for bay in &mut r.lfo.manifest.lfos {
            bay.screen[1] += offscreen;
            bay.screen[3] += offscreen;
            bay.buttons.clear();
        }
        fx.lfo_routing.to[0][0] = Some(crate::lfo::LfoAssign {
            target: LfoModTarget::LpCut,
            depth: 0.5,
        });
        fx.lfo_settings[0].rate_hz = 0.01000;
        let get = |id: &str| params.normalized_by_id(id);
        let leds = LedLevels::default();
        r.render(get, false, leds, &fx.input());
        let full = [0, 0, r.frame.width(), r.active_h()];

        let before = region(&r, full);
        fx.lfo_settings[0].rate_hz = 0.01153;
        let dirty = r.render_dirty(get, false, leds, &fx.input());
        check_partial_repaint(&mut r, &before, &dirty, get, leds, &fx);

        let [x, y] = r.lfo.jack_pos(0);
        let jack = to_face_rect([x - 42.0, y - 42.0, x + 42.0, y + 42.0]);
        let inactive = region(&r, jack);
        let before = region(&r, full);
        fx.lfo_readings[0].active = true;
        let dirty = r.render_dirty(get, false, leds, &fx.input());
        assert!(region(&r, jack) != inactive, "the OUT halo should change");
        check_partial_repaint(&mut r, &before, &dirty, get, leds, &fx);
    }

    #[test]
    fn render_dirty_arp_off_keys_invalidate_preview() {
        let params = Ms20Params::default();
        let mut fx = DrawerFixture::new(&params);
        fx.arp_params.on = false;
        let mut input = fx.input();
        let mut r = PanelRenderer::new();
        r.active_drawer = ActiveDrawer::Arp;
        let drawer = [0, r.output_y, r.frame.width(), r.active_h()];
        let [x0, y0, x1, y1] = r.arp.manifest.display;
        let display = to_face_rect([x0, y0 + r.arp_ui.origin[1], x1, y1 + r.arp_ui.origin[1]]);
        let render = |r: &mut PanelRenderer, input: &DrawerRenderInput<'_>| {
            r.render_dirty(
                |id| params.normalized_by_id(id),
                false,
                LedLevels::default(),
                input,
            )
        };

        render(&mut r, &input);
        let preview = region(&r, display);
        input.arp_sequence.keys = arp_contour::KeySet([1 << 60, 0]);
        input.arp_sequence.down = input.arp_sequence.keys;
        assert_eq!(render(&mut r, &input), vec![drawer]);
        assert_ne!(region(&r, display), preview);
        assert!(render(&mut r, &input).is_empty());

        input.arp_sequence = arp_contour::Sequence::default();
        assert_eq!(render(&mut r, &input), vec![drawer]);
        assert_eq!(region(&r, display), preview);

        // MIDI 28 and 92 have the same bit index within their respective halves.
        for keys in [[1 << 28, 0], [0, 1 << 28], [0, 1 << 63]] {
            input.arp_sequence.keys = arp_contour::KeySet(keys);
            input.arp_sequence.down = input.arp_sequence.keys;
            assert_eq!(render(&mut r, &input), vec![drawer]);
        }
    }

    #[test]
    fn render_dirty_arp_tracks_visual_hover_and_drag() {
        use crate::arp::{on_arp_pointer_down, on_arp_pointer_up, ArpButton, ArpHit, ArpWell, At};

        let params = Ms20Params::default();
        let fx = DrawerFixture::new(&params);
        let mut r = PanelRenderer::new();
        r.active_drawer = ActiveDrawer::Arp;
        let drawer = [0, r.output_y, r.frame.width(), r.active_h()];
        render(&mut r, &params, &fx);

        let button = Some(ArpHit::Button(ArpButton::On));
        r.arp_ui.hover = button;
        assert_eq!(render(&mut r, &params, &fx), vec![drawer]);

        let (gx, gy) = mid(r.arp.well_spec(ArpWell::Gate).unwrap().rect);
        let y = gy + r.arp_ui.origin[1];
        let model = ArpModel {
            params: &fx.arp_params,
            records: &fx.arp_records,
            sequence: arp_contour::Sequence::default(),
        };
        r.arp_ui.hover = Some(ArpHit::Well {
            well: ArpWell::Gate,
            right: false,
        });
        assert_eq!(render(&mut r, &params, &fx), vec![drawer]);
        r.arp_ui.hover = Some(ArpHit::Well {
            well: ArpWell::Gate,
            right: true,
        });
        assert!(render(&mut r, &params, &fx).is_empty());
        assert!(
            on_arp_pointer_down(&mut r.arp_ui, &r.arp, &model, gx, y, Default::default()).is_some()
        );
        assert!(r.arp_ui.dragging());
        assert!(render(&mut r, &params, &fx).is_empty());

        r.arp_ui.hover = button;
        assert_eq!(render(&mut r, &params, &fx), vec![drawer]);
        assert!(on_arp_pointer_up(&mut r.arp_ui).is_some());
        assert_eq!(render(&mut r, &params, &fx), vec![drawer]);

        r.arp_ui.hover = Some(ArpHit::Plot(At { x: 0.25, y: 0.5 }));
        assert_eq!(render(&mut r, &params, &fx), vec![drawer]);
        r.arp_ui.hover = Some(ArpHit::Plot(At { x: 0.5, y: 0.5 }));
        assert!(render(&mut r, &params, &fx).is_empty());
    }

    fn mid(rect: [f32; 4]) -> (f32, f32) {
        ((rect[0] + rect[2]) * 0.5, (rect[1] + rect[3]) * 0.5)
    }

    fn overlaps(a: [f32; 4], b: [f32; 4]) -> bool {
        a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
    }

    fn inside(inner: [f32; 4], outer: [f32; 4]) -> bool {
        inner[0] >= outer[0] && inner[1] >= outer[1] && inner[2] <= outer[2] && inner[3] <= outer[3]
    }

    fn fake_user_presets(n: usize) -> Vec<UserPresetSummary> {
        (0..n)
            .map(|i| UserPresetSummary {
                name: format!("My Patch {i}"),
                category: "User".to_string(),
                path: std::path::PathBuf::from(format!("/nonexistent/if20/my-patch-{i}.json")),
                ..Default::default()
            })
            .collect()
    }

    /// Copies face rect `r` out of the rendered frame.
    fn region(r: &PanelRenderer, rect: FaceRect) -> Vec<u8> {
        let stride = r.frame.width() as usize * 4;
        let mut out = Vec::new();
        for y in rect[1] as usize..rect[3] as usize {
            out.extend_from_slice(
                &r.frame.data()
                    [y * stride + rect[0] as usize * 4..y * stride + rect[2] as usize * 4],
            );
        }
        out
    }

    fn to_face_rect(b: [f32; 4]) -> FaceRect {
        [
            b[0].floor() as u32,
            b[1].floor() as u32,
            b[2].ceil() as u32,
            b[3].ceil() as u32,
        ]
    }

    #[test]
    fn render_preset_selector_and_dropdown_smoke() {
        let params = Ms20Params::default();
        let mut r = PanelRenderer::new();
        let b = &r.output.manifest.bar;
        let (px, py) = mid(b.prev);
        let (nx, ny) = mid(b.next);
        let (tx, ty) = mid(b.preset_box);
        let (cx, cy) = mid(b.clear_btn);
        let (ppx, ppy) = mid(b.tab_panel);
        let (opx, opy) = mid(b.tab_output);
        let (lpx, lpy) = mid(b.tab_lfo);
        let (apx, apy) = mid(b.tab_arp);
        assert_eq!(r.hit_test(px, py), Some(HitTarget::PresetPrev));
        assert_eq!(r.hit_test(nx, ny), Some(HitTarget::PresetNext));
        assert_eq!(r.hit_test(tx, ty), Some(HitTarget::PresetToggle));
        assert_eq!(r.hit_test(cx, cy), Some(HitTarget::PresetClearCables));
        assert_eq!(r.hit_test(ppx, ppy), Some(HitTarget::TabPanel));
        assert_eq!(r.hit_test(opx, opy), Some(HitTarget::TabOutput));
        assert_eq!(r.hit_test(lpx, lpy), Some(HitTarget::TabLfo));
        assert_eq!(r.hit_test(apx, apy), Some(HitTarget::TabArp));

        let fx = DrawerFixture::new(&params);
        assert!(!render(&mut r, &params, &fx).is_empty());

        // Open the upward two-column menu and hit-test every factory preset through the
        // shared layout (the exact rects the renderer draws).
        r.preset_menu_open = true;
        r.preset_idx = 2;
        r.preset_hover = Some(HitTarget::PresetItem(2));
        let dirty = render(&mut r, &params, &fx);
        assert!(!dirty.is_empty());
        let lay = r.preset_menu_layout();
        let m = lay.bounds;
        assert_eq!(m, r.preset_menu_bounds());
        assert!(
            m[1] >= 16.0,
            "menu top {} clamped against the window top",
            m[1]
        );
        assert!(
            m[3] <= r.output.manifest.bar.preset_box[1],
            "menu opens upward above the VFD"
        );
        assert!(
            m[3] - m[1] < r.main_face_h as f32,
            "menu fits inside the faceplate"
        );
        let unclamped = lay.pad * 2.0 + lay.header_h + lay.rows as f32 * lay.row_h;
        assert!(
            ((m[3] - m[1]) - unclamped).abs() < 0.01,
            "menu height is never clamped (all rows fit)"
        );
        let n = lay.factory_slots();
        assert_eq!(lay.rows, 12, "two columns of 12 visible factory presets");
        assert!(
            crate::presets::FACTORY_PRESETS.len() > n,
            "the list scrolls"
        );
        let rects: Vec<[f32; 4]> = (0..n).map(|i| lay.factory_rect(i)).collect();
        for (i, &rr) in rects.iter().enumerate() {
            assert!(
                rr[1] >= 16.0 && inside(rr, m),
                "preset {i} row {rr:?} inside {m:?}"
            );
            let (mx, my) = mid(rr);
            assert_eq!(
                r.hit_test(mx, my),
                Some(HitTarget::PresetItem(i)),
                "preset {i}"
            );
            for (j, &other) in rects.iter().enumerate().skip(i + 1) {
                assert!(!overlaps(rr, other), "preset rows {i} and {j} overlap");
            }
        }
        // Column-major: 0..12 in column A, 12..24 in column B at the same heights
        assert!(rects[12][0] > rects[0][2]);
        assert!((rects[12][1] - rects[0][1]).abs() < 0.01);
        // The header holds the category filter and the search field, clear of the rows.
        let (cx0, cy0) = mid(lay.category_rect());
        assert_eq!(r.hit_test(cx0, cy0), Some(HitTarget::PresetCategory));
        let (sx0, sy0) = mid(lay.search_rect());
        assert_eq!(r.hit_test(sx0, sy0), Some(HitTarget::PresetSearch));
        for rr in &rects {
            assert!(!overlaps(*rr, lay.category_rect()) && !overlaps(*rr, lay.search_rect()));
        }
        // The header over the user column is part of the menu (closes it), not a preset.
        let (ux0, _) = mid(lay.user_column_rect());
        assert_eq!(
            r.hit_test(ux0, m[1] + lay.pad + lay.header_h * 0.5),
            Some(HitTarget::PresetToggle)
        );

        // Scrolled: the first row is the scroll's first shown preset.
        r.factory_scroll = 5;
        let (mx, my) = mid(rects[0]);
        assert_eq!(r.hit_test(mx, my), Some(HitTarget::PresetItem(5)));
        r.factory_scroll = 999;
        let last = crate::presets::FACTORY_PRESETS.len() - 1;
        let (lx, ly) = mid(rects[n - 1]);
        assert_eq!(
            r.hit_test(lx, ly),
            Some(HitTarget::PresetItem(last)),
            "clamped"
        );
        r.factory_scroll = 0;

        // Filtered by category and search: rows answer the presets shown, in order.
        r.step_preset_category(1);
        assert_eq!(r.preset_category_name(), Some("Init"));
        r.step_preset_category(-1);
        assert_eq!(r.preset_category_name(), None);
        r.step_preset_category(-1);
        assert_eq!(r.preset_category_name(), Some("Modular"));
        let shown = r.shown_factory();
        assert!(shown.len() >= 2);
        let (mx, my) = mid(rects[1]);
        assert_eq!(r.hit_test(mx, my), Some(HitTarget::PresetItem(shown[1])));
        let (px, py) = mid(rects[shown.len()]);
        assert_eq!(
            r.hit_test(px, py),
            Some(HitTarget::PresetToggle),
            "past the shown"
        );
        assert!(
            !render(&mut r, &params, &fx).is_empty(),
            "the filter redraws"
        );
        r.preset_category = None;
        r.preset_search = "kick".into();
        let shown = r.shown_factory();
        assert_eq!(shown.len(), 1);
        assert!(
            !render(&mut r, &params, &fx).is_empty(),
            "the search redraws"
        );
        r.preset_search = "zzz no match".into();
        assert!(r.shown_factory().is_empty());
        let _ = render(&mut r, &params, &fx);
        r.preset_search.clear();
        // Revealing a preset scrolls it into view.
        r.reveal_factory(last);
        assert!(r.factory_scroll > 0);
        r.reveal_factory(0);
        assert_eq!(r.factory_scroll, 0);

        r.preset_menu_open = false;
        r.preset_hover = None;
        let dirty_close = render(&mut r, &params, &fx);
        assert!(!dirty_close.is_empty());
        // The whole menu area is restored when it closes
        let menu_face = to_face_rect(m);
        assert!(dirty_close.iter().any(|d| d[0] <= menu_face[0]
            && d[1] <= menu_face[1]
            && d[2] >= menu_face[2]
            && d[3] >= menu_face[3]));
    }

    #[test]
    fn the_wheels_sit_in_the_display_s_glass_and_the_typed_popover_inside_the_face() {
        let params = Ms20Params::default();
        let mut r = PanelRenderer::new();
        let fx = DrawerFixture::new(&params);
        let _ = render(&mut r, &params, &fx);
        let bar = &r.output.manifest.bar;
        let [pitch, wheel] = crate::output_panel::wheel_rects(bar);
        let preset_box = bar.preset_box;
        for w in [pitch, wheel] {
            assert!(inside(w, preset_box), "{w:?} outside {preset_box:?}");
        }
        assert!(!overlaps(pitch, wheel));
        // Clear of the menu's caret at the display's right end.
        assert!(wheel[2] < preset_box[2] - 40.0);
        let (px, py) = mid(pitch);
        let (mx, my) = mid(wheel);
        assert_eq!(r.hit_test(px, py), Some(HitTarget::Wheel(0)));
        assert_eq!(r.hit_test(mx, my), Some(HitTarget::Wheel(1)));
        // The display's middle still opens the menu.
        let (bx, by) = mid(preset_box);
        assert_eq!(r.hit_test(bx, by), Some(HitTarget::PresetToggle));
        // PITCH from -1 (bottom) through 0 (middle) to 1 (top); MOD from 0 to 1.
        use crate::output_panel::wheel_value;
        assert_eq!(wheel_value(0, pitch, pitch[3]), -1.0);
        assert_eq!(wheel_value(0, pitch, pitch[1]), 1.0);
        assert!(wheel_value(0, pitch, py).abs() < 1e-3);
        assert_eq!(wheel_value(1, wheel, wheel[3] + 50.0), 0.0);
        assert_eq!(wheel_value(1, wheel, wheel[1]), 1.0);
        // Drawn with the wheels moved, and with the typed-value popover over a corner knob.
        r.wheels = [0.7, 0.4];
        let k = &r.manifest.knobs[0];
        r.typed_popover = Some(TypedPopover {
            cx: k.pos[0],
            cy: k.pos[1],
            name: "CUTOFF".into(),
            text: "5.5_".into(),
        });
        let _ = render(&mut r, &params, &fx);
        let (fw, fh) = (r.manifest.face.w as f32, r.active_h() as f32);
        for (cx, cy) in [(0.0, 0.0), (fw, fh), (fw, 0.0), (0.0, fh)] {
            let pop = TypedPopover {
                cx,
                cy,
                name: String::new(),
                text: String::new(),
            };
            let b = typed_popover_rect(&pop, fw, fh, r.scale_k());
            assert!(
                b[0] >= 0.0 && b[1] >= 0.0 && b[2] <= fw && b[3] <= fh,
                "{b:?}"
            );
        }
    }

    #[test]
    fn the_settings_card_opens_from_its_chip_hits_its_rows_and_takes_the_accent() {
        let params = Ms20Params::default();
        let mut r = PanelRenderer::new();
        let fx = DrawerFixture::new(&params);
        let _ = render(&mut r, &params, &fx);
        r.preset_menu_open = true;
        let lay = r.preset_menu_layout();
        let chip = lay.settings_rect();
        assert!(inside(chip, lay.bounds));
        assert!(!overlaps(chip, lay.search_rect()) && !overlaps(chip, lay.category_rect()));
        let (cx, cy) = mid(chip);
        assert_eq!(r.hit_test(cx, cy), Some(HitTarget::PresetSettings));
        let _ = render(&mut r, &params, &fx);

        r.settings_open = true;
        r.settings_rows = vec![
            SettingsRow {
                label: "THEME".into(),
                value: "IF-20".into(),
                action: true,
            },
            SettingsRow {
                label: String::new(),
                value: "1 SKIN INSTALLED".into(),
                action: false,
            },
        ];
        let (x0, y0) = mid(crate::output_panel::settings_row_rect(&lay, 0));
        assert_eq!(r.hit_test(x0, y0), Some(HitTarget::SettingsRow(0)));
        let (x1, y1) = mid(crate::output_panel::settings_row_rect(&lay, 1));
        assert_eq!(r.hit_test(x1, y1), Some(HitTarget::SettingsCard));
        // The preset rows under the card are not reachable while it is open.
        let (fx0, fy0) = mid(lay.save_footer_rect());
        assert_eq!(r.hit_test(fx0, fy0), Some(HitTarget::SettingsCard));
        let d = render(&mut r, &params, &fx);
        assert!(!d.is_empty(), "opening the card redraws the menu");
        let row0 = region(
            &r,
            to_face_rect(crate::output_panel::settings_row_rect(&lay, 0)),
        );
        r.preset_hover = Some(HitTarget::SettingsRow(0));
        assert!(!render(&mut r, &params, &fx).is_empty());
        assert_ne!(
            row0,
            region(
                &r,
                to_face_rect(crate::output_panel::settings_row_rect(&lay, 0))
            )
        );

        // A skin's accent repaints the preset display in its ink.
        let bar = r.preset_bar_rect();
        let before = region(&r, bar);
        r.accent = Some([64, 192, 255]);
        let d = render(&mut r, &params, &fx);
        assert!(d.iter().any(|x| rects_intersect(*x, bar)));
        assert_ne!(before, region(&r, bar));
    }

    #[test]
    fn the_search_and_category_filter_the_user_column_too() {
        let params = Ms20Params::default();
        let mut r = PanelRenderer::new();
        let fx = DrawerFixture::new(&params);
        let _ = render(&mut r, &params, &fx);
        let summary =
            |name: &str, category: &str, tags: &[&str], description: &str| UserPresetSummary {
                name: name.into(),
                category: category.into(),
                path: std::path::PathBuf::from(format!("/nonexistent/if20/{name}.toml")),
                tags: tags.iter().map(|t| t.to_string()).collect(),
                description: description.into(),
            };
        r.set_user_presets(vec![
            summary("Night Bass", "Bass", &["dark"], "A low growl."),
            summary("Glass Bell", "Keys", &["bright", "fm"], "Struck glass."),
            summary("Wide Pad", "User", &[], "Slow strings."),
        ]);
        r.preset_menu_open = true;
        let names = |r: &PanelRenderer| -> Vec<String> {
            r.user_presets.iter().map(|s| s.name.clone()).collect()
        };
        assert_eq!(names(&r).len(), 3);

        // The search filters names, categories, tags and descriptions, every word matching.
        r.preset_search = "bright".into();
        let _ = render(&mut r, &params, &fx);
        assert_eq!(names(&r), vec!["Glass Bell"]);
        r.preset_search = "slow strings".into();
        let _ = render(&mut r, &params, &fx);
        assert_eq!(names(&r), vec!["Wide Pad"]);
        // The visible row hits the filtered list's preset.
        let lay = r.preset_menu_layout();
        let ur = lay.user_rect(0);
        let (x, y) = mid(ur);
        assert_eq!(
            r.hit_test((ur[0] + x) * 0.5, y),
            Some(HitTarget::UserPresetItem(0))
        );
        r.preset_search = "nothing like this".into();
        let _ = render(&mut r, &params, &fx);
        assert!(names(&r).is_empty());
        assert_eq!(r.all_user_presets.len(), 3, "the folder's list is kept");

        // The category filter, with and without a search.
        r.preset_search.clear();
        while r.preset_category_name() != Some("Bass") {
            r.step_preset_category(1);
        }
        assert_eq!(names(&r), vec!["Night Bass"]);
        r.preset_search = "glass".into();
        let _ = render(&mut r, &params, &fx);
        assert!(names(&r).is_empty());
        r.preset_search.clear();
        while r.preset_category.is_some() {
            r.step_preset_category(1);
        }
        let _ = render(&mut r, &params, &fx);
        assert_eq!(names(&r).len(), 3);
    }

    #[test]
    fn preset_menu_user_presets_hit_test_and_render() {
        let params = Ms20Params::default();
        let mut r = PanelRenderer::new();
        let fx = DrawerFixture::new(&params);
        let _ = render(&mut r, &params, &fx);

        // Empty user column: footer still offers SAVE CURRENT
        r.preset_menu_open = true;
        let lay = r.preset_menu_layout();
        let (fx0, fy0) = mid(lay.save_footer_rect());
        assert_eq!(r.hit_test(fx0, fy0), Some(HitTarget::PresetSave));
        let (ux, uy) = mid(lay.user_rect(0));
        assert_eq!(r.hit_test(ux, uy), Some(HitTarget::PresetToggle));
        assert!(!render(&mut r, &params, &fx).is_empty());

        // More user presets than visible slots: scroll window + delete buttons
        let n_user = 15;
        r.set_user_presets(fake_user_presets(n_user));
        let slots = lay.user_slots();
        assert_eq!(slots, 11);
        assert_eq!(lay.max_user_scroll(n_user), n_user - slots);
        let factory: Vec<[f32; 4]> = (0..lay.factory_slots())
            .map(|i| lay.factory_rect(i))
            .collect();
        for slot in 0..slots {
            let ur = lay.user_rect(slot);
            let dr = lay.user_delete_rect(slot);
            assert!(inside(ur, lay.bounds) && inside(dr, ur), "slot {slot}");
            assert!(
                factory.iter().all(|&f| !overlaps(f, ur)),
                "user slot {slot} overlaps factory"
            );
            assert!(!overlaps(ur, lay.save_footer_rect()));
            let (x, y) = mid(ur);
            let x = (ur[0] + x) * 0.5; // left half: the name, clear of the delete button
            assert_eq!(r.hit_test(x, y), Some(HitTarget::UserPresetItem(slot)));
            let (dx, dy) = mid(dr);
            assert_eq!(r.hit_test(dx, dy), Some(HitTarget::UserPresetDelete(slot)));
        }
        r.user_scroll = 3;
        let (x, y) = mid(lay.user_rect(0));
        assert_eq!(r.hit_test(x - 40.0, y), Some(HitTarget::UserPresetItem(3)));
        // An over-large scroll is clamped to the last full window
        r.user_scroll = 99;
        assert_eq!(
            r.hit_test(x - 40.0, y),
            Some(HitTarget::UserPresetItem(n_user - slots))
        );
        r.user_scroll = 0;

        // Fewer presets than slots: rows past the end are menu background
        r.set_user_presets(fake_user_presets(2));
        let (x2, y2) = mid(lay.user_rect(2));
        assert_eq!(r.hit_test(x2, y2), Some(HitTarget::PresetToggle));

        // Render with a loaded user preset, hover on its row and on a delete button
        r.set_user_presets(fake_user_presets(n_user));
        r.active_user = Some(r.user_presets[1].clone());
        r.preset_hover = Some(HitTarget::UserPresetItem(1));
        let d1 = render(&mut r, &params, &fx);
        assert!(!d1.is_empty());
        let row = region(&r, to_face_rect(lay.user_rect(1)));
        r.preset_hover = Some(HitTarget::UserPresetDelete(1));
        let d2 = render(&mut r, &params, &fx);
        assert!(!d2.is_empty(), "hover change redraws the menu");
        assert_ne!(row, region(&r, to_face_rect(lay.user_rect(1))));
        // VFD shows the user preset (rendered without panicking, bar repainted)
        let bar = r.preset_bar_rect();
        assert!(d2.iter().any(|d| rects_intersect(*d, bar)));
        if let Ok(out_path) = std::env::var("IF20_SAVE_MENU_PREVIEW") {
            let _ = r.frame.save_png(out_path);
        }
    }

    #[test]
    fn steel_rail_quality_toggle_and_save_hit_test() {
        let params = Ms20Params::default();
        let mut r = PanelRenderer::new();
        let rail = r.rail_rects();
        let bar = &r.output.manifest.bar;
        for (name, rect) in [
            ("lo", rail.quality_lo),
            ("hi", rail.quality_hi),
            ("save", rail.save),
        ] {
            assert!(rect[0] >= bar.clear_btn[2], "{name} right of CLEAR CABLES");
            assert!(rect[2] <= bar.tab_panel[0], "{name} left of the PANEL tab");
            assert_eq!(
                [rect[1], rect[3]],
                [bar.clear_btn[1], bar.clear_btn[3]],
                "{name} band"
            );
            assert!(rect[2] - rect[0] > 60.0, "{name} wide enough to click");
        }
        assert!(!overlaps(rail.quality_lo, rail.quality_hi));
        assert!(!overlaps(rail.quality_hi, rail.save));
        assert_eq!(
            rail.quality_lo[2], rail.quality_hi[0],
            "LO | HI halves meet"
        );
        let (lx, ly) = mid(rail.quality_lo);
        let (hx, hy) = mid(rail.quality_hi);
        let (sx, sy) = mid(rail.save);
        assert_eq!(r.hit_test(lx, ly), Some(HitTarget::QualityLo));
        assert_eq!(r.hit_test(hx, hy), Some(HitTarget::QualityHi));
        assert_eq!(r.hit_test(sx, sy), Some(HitTarget::PresetSave));
        // Nominal 4K placement from the brief (gap 2320..2690)
        assert_eq!(rail.quality_lo[0], 2344.0);
        assert_eq!(rail.quality_hi[2], 2528.0);
        assert_eq!([rail.save[0], rail.save[2]], [2542.0, 2670.0]);

        // Rendering: the LO/HI lit half follows `quality_hi`
        let fx = DrawerFixture::new(&params);
        let _ = render(&mut r, &params, &fx);
        let lo_face = to_face_rect(rail.quality_lo);
        let lo_px = region(&r, lo_face);
        let hi_get = |id: &str| {
            if id == "quality_hi" {
                1.0
            } else {
                params.normalized_by_id(id)
            }
        };
        let d = r.render_dirty(hi_get, false, LedLevels::default(), &fx.input());
        assert!(
            d.iter().any(|d| rects_intersect(*d, lo_face)),
            "quality change repaints rail"
        );
        assert_ne!(lo_px, region(&r, lo_face));
        // Hover + save prompt render
        r.preset_hover = Some(HitTarget::PresetSave);
        r.save_prompt = Some("My Bass_ 'Take 2'!".to_string());
        let d = r.render_dirty(hi_get, false, LedLevels::default(), &fx.input());
        assert!(d.iter().any(|d| rects_intersect(*d, r.preset_bar_rect())));
        r.save_prompt = None;
        r.vfd_message = Some("SAVED: MY BASS".to_string());
        assert!(!r
            .render_dirty(hi_get, false, LedLevels::default(), &fx.input())
            .is_empty());
    }

    #[test]
    fn midi_learn_targets_map_to_learnables() {
        let r = PanelRenderer::new();
        let ki = r
            .manifest
            .knobs
            .iter()
            .position(|k| k.id == "lp_cut")
            .unwrap();
        assert_eq!(
            r.learn_index_for_hit(HitTarget::Knob(ki)),
            learnable_index("lp_cut")
        );
        let si = r
            .manifest
            .switches
            .iter()
            .position(|s| s.id == "ftype")
            .unwrap();
        assert_eq!(
            r.learn_index_for_hit(HitTarget::Switch(si)),
            learnable_index("ftype")
        );
        let bi = r
            .output
            .manifest
            .buttons
            .iter()
            .position(|b| b.id == "prio_last")
            .unwrap();
        assert_eq!(
            r.learn_index_for_hit(HitTarget::OutputButton(bi)),
            learnable_index("note_priority")
        );
        assert_eq!(r.learn_index_for_hit(HitTarget::Trig), None);
        assert_eq!(r.learn_index_for_hit(HitTarget::PresetSave), None);
        // Every Output button and every knob / switch on the faceplate is learnable
        for b in &r.output.manifest.buttons {
            assert!(
                output_button_param_id(&b.id)
                    .and_then(learnable_index)
                    .is_some(),
                "{}",
                b.id
            );
        }
        for k in &r.manifest.knobs {
            assert!(learnable_index(&k.id).is_some(), "knob {}", k.id);
        }
        for s in &r.manifest.switches {
            assert!(learnable_index(&s.id).is_some(), "switch {}", s.id);
        }
        // One pill per parameter for button groups
        let spots = r.midi_spots();
        let prio = learnable_index("note_priority").unwrap();
        assert_eq!(spots.iter().filter(|s| s.learn == prio).count(), 3);
        assert_eq!(
            spots.iter().filter(|s| s.learn == prio && s.badge).count(),
            1
        );
    }

    #[test]
    fn midi_learn_ring_and_cc_badge_render_and_invalidate() {
        let params = Ms20Params::default();
        let mut r = PanelRenderer::new();
        let fx = DrawerFixture::new(&params);
        let _ = render(&mut r, &params, &fx);
        assert!(
            render(&mut r, &params, &fx).is_empty(),
            "idle frame is clean"
        );

        let learn = learnable_index("lp_cut").unwrap();
        let spot = *r.midi_spots().iter().find(|s| s.learn == learn).unwrap();
        let decor = r.midi_decor_rect(&spot);
        let before = region(&r, decor);
        let bar = r.preset_bar_rect();
        let bar_before = region(&r, bar);

        // Arm: ring around the knob + cyan badge over the VFD
        r.midi_armed = Some(learn);
        let d = render(&mut r, &params, &fx);
        assert!(d
            .iter()
            .any(|d| d[0] <= decor[0] && d[1] <= decor[1] && d[2] >= decor[2] && d[3] >= decor[3]));
        assert!(
            d.iter().any(|d| rects_intersect(*d, bar)),
            "VFD shows the learn badge"
        );
        let armed_px = region(&r, decor);
        assert_ne!(before, armed_px, "armed ring drawn");
        assert_ne!(bar_before, region(&r, bar));

        // Learned: disarmed, bound to CC 74 -> pill only
        r.midi_armed = None;
        r.midi_cc[learn] = Some(Cc { channel: 0, cc: 74 });
        let d = render(&mut r, &params, &fx);
        assert!(!d.is_empty());
        let bound_px = region(&r, decor);
        assert_ne!(before, bound_px, "CC pill drawn");
        assert_ne!(armed_px, bound_px);
        assert_eq!(bar_before, region(&r, bar), "VFD back to the preset name");

        // A neighbouring knob change re-composites the overlay without stacking alpha
        let peak_get = |id: &str| {
            if id == "lp_peak" {
                0.9
            } else {
                params.normalized_by_id(id)
            }
        };
        let _ = r.render_dirty(peak_get, false, LedLevels::default(), &fx.input());
        let _ = r.render_dirty(
            |id| params.normalized_by_id(id),
            false,
            LedLevels::default(),
            &fx.input(),
        );
        let after = region(&r, decor);
        if after != bound_px {
            let w = (decor[2] - decor[0]) as usize;
            let diffs: Vec<(usize, usize, [u8; 4], [u8; 4])> = (0..after.len() / 4)
                .filter(|&i| after[i * 4..i * 4 + 4] != bound_px[i * 4..i * 4 + 4])
                .take(8)
                .map(|i| {
                    (
                        decor[0] as usize + i % w,
                        decor[1] as usize + i / w,
                        bound_px[i * 4..i * 4 + 4].try_into().unwrap(),
                        after[i * 4..i * 4 + 4].try_into().unwrap(),
                    )
                })
                .collect();
            let n = (0..after.len() / 4)
                .filter(|&i| after[i * 4..i * 4 + 4] != bound_px[i * 4..i * 4 + 4])
                .count();
            panic!(
                "overlay changed after neighbour redraws: {n} px, decor {decor:?}, first {diffs:?}"
            );
        }

        // Cleared: pixels return exactly to the unbound frame
        r.midi_cc[learn] = None;
        let d = render(&mut r, &params, &fx);
        assert!(!d.is_empty());
        assert_eq!(before, region(&r, decor), "clean invalidation when unbound");

        // Bound switch + Output button render without panicking
        let ftype = learnable_index("ftype").unwrap();
        let auto = learnable_index("auto_gain").unwrap();
        r.midi_cc[ftype] = Some(Cc { channel: 1, cc: 20 });
        r.midi_cc[auto] = Some(Cc {
            channel: 0,
            cc: 127,
        });
        r.midi_armed = Some(auto);
        assert!(!render(&mut r, &params, &fx).is_empty());
        r.render(
            |id| params.normalized_by_id(id),
            false,
            LedLevels::default(),
            &fx.input(),
        );
        if let Ok(out_path) = std::env::var("IF20_SAVE_MIDI_PREVIEW") {
            let _ = r.frame.save_png(out_path);
        }
    }
}
