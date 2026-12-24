#![allow(dead_code, clippy::collapsible_match)]
use std::any::Any;
use std::num::{NonZeroIsize, NonZeroU32};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr::NonNull;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use baseview::{
    Event, EventStatus, MouseButton, MouseCursor, MouseEvent, ScrollDelta, Size, Window,
    WindowEvent, WindowHandle, WindowHandler, WindowOpenOptions, WindowScalePolicy,
};
use keyboard_types::{Key, KeyState, Modifiers};
use nih_plug::prelude::*;
use raw_window_handle::{
    HasRawDisplayHandle, HasRawWindowHandle, RawDisplayHandle, RawWindowHandle,
};
use raw_window_handle_06 as rwh6;

use crate::arp::{
    on_arp_pointer_down, on_arp_pointer_move, on_arp_pointer_up, on_arp_scroll, ArpAction,
    ArpModel, ArpModifiers,
};
use crate::lfo::{
    hit_popup, popup_hover_zone_contains, LfoHit, LfoKnobKind, LfoModTarget, LfoSettings, PopupHit,
};
use crate::output_panel::{ActiveDrawer, OutputUiState, SAVE_NAME_MAX};
use crate::panel::{Cable, DrawerRenderInput, FaceRect, HitTarget, LedLevels, PanelRenderer};
use crate::params::{Ms20Params, SavedCable};
use crate::presets::{apply_preset, FACTORY_PRESETS};
use crate::user_presets::{
    apply_user_preset, capture_user_preset, delete_preset, list_user_presets, load_from_path,
    save_user_preset, UserPresetSummary,
};

/// How long a VFD status line (saved / learned / error) stays up.
const VFD_MESSAGE_SECS: f32 = 2.4;
/// The longest search the preset menu takes (characters).
const SEARCH_MAX: usize = 24;

/// Name offered by the Save-As prompt when the current preset has none.
const DEFAULT_SAVE_NAME: &str = "Custom Patch";
use crate::SharedUiState;

mod star;
#[path = "editor_wave5.rs"]
mod wave5;

// Aspect ratio locked to the 3840-wide 3-tier Blender Cycles stack:
// - Collapsed (PANEL tab): 3840 x (1245 + 116) = 3840 x 1361
// - Expanded  (OUTPUT / LFO / ARP tabs): 3840 x (1245 + 116 + 900) = 3840 x 2261
pub const ASPECT_W: f64 = 3840.0;
pub const ASPECT_H_COLLAPSED: f64 = 1361.0;
pub const ASPECT_H_EXPANDED: f64 = 2261.0;
pub const DEFAULT_LOGICAL_W: u32 = 1480;
pub const MIN_LOGICAL_W: u32 = 960;
pub const MAX_LOGICAL_W: u32 = 2400;

pub fn height_for_width(w: u32, output_open: bool) -> u32 {
    let ah = if output_open {
        ASPECT_H_EXPANDED
    } else {
        ASPECT_H_COLLAPSED
    };
    ((f64::from(w) * ah / ASPECT_W).round() as u32).max(1)
}

pub fn clamp_width(w: f64) -> u32 {
    (w.round() as i64).clamp(MIN_LOGICAL_W as i64, MAX_LOGICAL_W as i64) as u32
}

// Reserve room for the host title bar and taskbar on a 768-pixel display.
fn panel_size(w: u32, index: u32, drawer: ActiveDrawer) -> (u32, u32) {
    let header = crate::panel::wave4::header(index);
    let main = header.main_h + 116;
    let height = match drawer {
        ActiveDrawer::Panel => main,
        ActiveDrawer::Output => header.native_h.unwrap_or(main + 900),
        ActiveDrawer::Lfo | ActiveDrawer::Arp | ActiveDrawer::Keys => main + 900,
    };
    let min = if header.native_h.is_some() {
        768.min(680 * 3840 / height)
    } else {
        MIN_LOGICAL_W.min(680 * 3840 / height)
    };
    let w = w.clamp(min, MAX_LOGICAL_W);
    (w, (w * height + 1920) / 3840)
}

fn apply_output_button(
    id: &str,
    auto_gain: bool,
    mut set_param: impl FnMut(&'static str, f32),
) -> bool {
    match id {
        "mode_mono" => {
            set_param("poly", 0.0);
            set_param("unison", 0.0);
        }
        "mode_poly" => {
            set_param("unison", 0.0);
            set_param("poly", 1.0);
        }
        "mode_unison" => {
            set_param("poly", 0.0);
            set_param("unison", 1.0);
        }
        "prio_low" => set_param("note_priority", 0.0),
        "prio_last" => set_param("note_priority", 0.5),
        "prio_high" => set_param("note_priority", 1.0),
        "st_scatter" => set_param("doubled", 0.0),
        "st_double" => set_param("doubled", 1.0),
        "pl_even" => set_param("placement", 0.0),
        "pl_center" => set_param("placement", 1.0),
        "auto_gain" => set_param("auto_gain", if auto_gain { 0.0 } else { 1.0 }),
        _ => return false,
    }
    true
}

pub struct Ms20Editor {
    params: Arc<Ms20Params>,
    ui: Arc<SharedUiState>,
    scale_bits: Arc<std::sync::atomic::AtomicU32>,
    theme_index: Arc<std::sync::atomic::AtomicU32>,
}

impl Ms20Editor {
    pub fn new(params: Arc<Ms20Params>, ui: Arc<SharedUiState>) -> Self {
        // Read the saved skin once here. Host size queries never touch disk or decode artwork.
        let index = crate::panel::wave4::theme_index(crate::settings::load().0.skin());
        Self {
            params,
            ui,
            theme_index: Arc::new(std::sync::atomic::AtomicU32::new(index)),
            scale_bits: Arc::new(std::sync::atomic::AtomicU32::new(1.0f32.to_bits())),
        }
    }
}

struct Parent(ParentWindowHandle);

unsafe impl HasRawWindowHandle for Parent {
    fn raw_window_handle(&self) -> RawWindowHandle {
        self.0.raw_window_handle()
    }
}

struct EditorHandle(Option<WindowHandle>);
unsafe impl Send for EditorHandle {}
impl Drop for EditorHandle {
    fn drop(&mut self) {
        if let Some(mut h) = self.0.take() {
            h.close();
        }
    }
}

#[derive(Clone)]
struct SurfaceTarget {
    display: rwh6::RawDisplayHandle,
    window: rwh6::RawWindowHandle,
}

impl rwh6::HasDisplayHandle for SurfaceTarget {
    fn display_handle(&self) -> Result<rwh6::DisplayHandle<'_>, rwh6::HandleError> {
        Ok(unsafe { rwh6::DisplayHandle::borrow_raw(self.display) })
    }
}

impl rwh6::HasWindowHandle for SurfaceTarget {
    fn window_handle(&self) -> Result<rwh6::WindowHandle<'_>, rwh6::HandleError> {
        Ok(unsafe { rwh6::WindowHandle::borrow_raw(self.window) })
    }
}

fn make_target(window: &Window<'_>) -> Option<SurfaceTarget> {
    let display = match window.raw_display_handle() {
        RawDisplayHandle::Xlib(d) => rwh6::RawDisplayHandle::Xlib(rwh6::XlibDisplayHandle::new(
            NonNull::new(d.display),
            d.screen,
        )),
        RawDisplayHandle::Xcb(d) => rwh6::RawDisplayHandle::Xcb(rwh6::XcbDisplayHandle::new(
            NonNull::new(d.connection),
            d.screen,
        )),
        RawDisplayHandle::AppKit(_) => {
            rwh6::RawDisplayHandle::AppKit(rwh6::AppKitDisplayHandle::new())
        }
        RawDisplayHandle::Windows(_) => {
            rwh6::RawDisplayHandle::Windows(rwh6::WindowsDisplayHandle::new())
        }
        _ => return None,
    };
    let window = match window.raw_window_handle() {
        RawWindowHandle::Xlib(h) => {
            if h.window == 0 {
                return None;
            }
            let mut xh = rwh6::XlibWindowHandle::new(h.window);
            xh.visual_id = h.visual_id;
            rwh6::RawWindowHandle::Xlib(xh)
        }
        RawWindowHandle::Xcb(h) => {
            let mut xh = rwh6::XcbWindowHandle::new(NonZeroU32::new(h.window)?);
            xh.visual_id = NonZeroU32::new(h.visual_id);
            rwh6::RawWindowHandle::Xcb(xh)
        }
        RawWindowHandle::AppKit(h) => {
            rwh6::RawWindowHandle::AppKit(rwh6::AppKitWindowHandle::new(NonNull::new(h.ns_view)?))
        }
        RawWindowHandle::Win32(h) => {
            let mut wh = rwh6::Win32WindowHandle::new(NonZeroIsize::new(h.hwnd as isize)?);
            wh.hinstance = NonZeroIsize::new(h.hinstance as isize);
            rwh6::RawWindowHandle::Win32(wh)
        }
        _ => return None,
    };
    Some(SurfaceTarget { display, window })
}

struct PanelSurface {
    // Drop Surface BEFORE Context so X11/XCB handles remain valid during teardown.
    inner: Option<(
        softbuffer::Surface<SurfaceTarget, SurfaceTarget>,
        softbuffer::Context<SurfaceTarget>,
    )>,
    phys: (u32, u32),
    dirty_buf: Vec<FaceRect>,
    rects_buf: Vec<[u32; 4]>,
    damage_buf: Vec<softbuffer::Rect>,
}

impl PanelSurface {
    fn new(window: &Window<'_>, phys: (u32, u32)) -> Self {
        let inner = match make_target(window) {
            None => {
                eprintln!("[if-20] PanelSurface::new: unsupported raw window/display handle");
                None
            }
            Some(t) => catch_unwind(AssertUnwindSafe(|| {
                let ctx = match softbuffer::Context::new(t.clone()) {
                    Ok(c) => c,
                    Err(e) => {
                        eprintln!("[if-20] softbuffer::Context::new failed: {e}");
                        return None;
                    }
                };
                let mut surf = match softbuffer::Surface::new(&ctx, t) {
                    Ok(s) => s,
                    Err(e) => {
                        eprintln!("[if-20] softbuffer::Surface::new failed: {e}");
                        return None;
                    }
                };
                if let (Some(w), Some(h)) = (NonZeroU32::new(phys.0), NonZeroU32::new(phys.1)) {
                    if let Err(e) = surf.resize(w, h) {
                        eprintln!("[if-20] softbuffer::Surface::resize({w}x{h}) failed: {e}");
                    }
                }
                Some((surf, ctx))
            }))
            .ok()
            .flatten(),
        };
        Self {
            inner,
            phys,
            dirty_buf: Vec::with_capacity(128),
            rects_buf: Vec::with_capacity(128),
            damage_buf: Vec::with_capacity(128),
        }
    }

    fn resize(&mut self, phys: (u32, u32)) -> bool {
        if phys == self.phys {
            return false;
        }
        if let (Some((surf, _)), Some(w), Some(h)) = (
            &mut self.inner,
            NonZeroU32::new(phys.0),
            NonZeroU32::new(phys.1),
        ) {
            let _ = catch_unwind(AssertUnwindSafe(|| surf.resize(w, h)));
            self.phys = phys;
            return true;
        }
        false
    }

    fn present_dirty(&mut self, panel: &PanelRenderer) {
        if self.dirty_buf.is_empty() {
            return;
        }
        let Some((surf, _)) = &mut self.inner else {
            return;
        };
        let (pw, ph) = self.phys;
        let dirty = &self.dirty_buf;
        let rects = &mut self.rects_buf;
        let damage = &mut self.damage_buf;
        let _ = catch_unwind(AssertUnwindSafe(|| {
            if let Ok(mut buf) = surf.buffer_mut() {
                panel.blit_dirty_into(dirty, &mut buf, pw, ph, rects);
                if rects.is_empty() {
                    return;
                }
                damage.clear();
                for r in rects.iter() {
                    if let (Some(width), Some(height)) =
                        (NonZeroU32::new(r[2]), NonZeroU32::new(r[3]))
                    {
                        damage.push(softbuffer::Rect {
                            x: r[0],
                            y: r[1],
                            width,
                            height,
                        });
                    }
                }
                if !damage.is_empty() {
                    let _ = buf.present_with_damage(damage);
                }
            }
        }));
    }
}

struct DragKnob {
    id: String,
    last_x: f64,
    last_y: f64,
    moved_px: f64,
    accum: f32,
    detent_steps: Option<usize>,
    fine: bool,
}

struct DragLfoKnob {
    lfo: usize,
    kind: LfoKnobKind,
    last_y: f64,
    travel: f32,
}

struct DragLfoDepth {
    lfo: usize,
    target: LfoModTarget,
    last_y: f64,
    depth: f32,
}

/// The LFO drawer's drags: an LFO's knob (RATE, PHASE, ...) or a route's depth held.
#[derive(Default)]
struct LfoDrags {
    knob: Option<DragLfoKnob>,
    depth: Option<DragLfoDepth>,
}

impl LfoDrags {
    /// Whether either is held.
    fn held(&self) -> bool {
        self.knob.is_some() || self.depth.is_some()
    }

    /// Both let go (the focus lost, the editor closing: no button-up will come). Each move
    /// wrote its own value, so no gesture is left open.
    fn release(&mut self) {
        self.knob = None;
        self.depth = None;
    }
}

/// Whether the scroll wheel is held off: a drag (a panel knob, an LFO knob or depth, a macro's
/// line) is under way, and a gesture must not open inside it.
fn wheel_held_off(knob_drag: bool, lfo: &LfoDrags, macro_held: bool) -> bool {
    knob_drag || lfo.held() || macro_held
}

struct DragResize {
    /// Distance from mouse x/y to the window's right/bottom edge at drag start
    offset_x: f64,
    offset_y: f64,
}

struct Ms20Window {
    context: Arc<dyn GuiContext>,
    params: Arc<Ms20Params>,
    ui: Arc<SharedUiState>,
    panel: PanelRenderer,
    theme_index: Arc<std::sync::atomic::AtomicU32>,
    /// The settings card's model (the theme, and the desktop application's devices).
    settings_card: crate::settings_card::SettingsCard,
    star: Option<star::Star>,
    surface: PanelSurface,
    logical_size: (f64, f64),
    scale: f64,
    cursor: (f64, f64),
    shift: bool,
    alt: bool,
    drag_knob: Option<DragKnob>,
    lfo_drags: LfoDrags,
    drag_resize: Option<DragResize>,
    arp_records_cache: arp_contour::Records,
    arp_records_gen: u64,
    pending_resize_w: Option<u32>,
    last_click: Option<(Instant, String)>,
    trig_held: bool,
    cables_gen: u64,
    /// When the VFD status line expires.
    vfd_message_until: Option<Instant>,
    /// Last `midi_map.version()` copied into the panel.
    midi_version: u32,
    /// The update check, the armed macro, the clipboard and the MCP bridge (`editor_wave5.rs`).
    wave5: wave5::Wave5,
    /// A knob's value being typed (Ctrl-click, Cmd-click on macOS).
    typing: Option<crate::typed_entry::TypedEntry>,
}

impl Drop for Ms20Window {
    fn drop(&mut self) {
        self.ui.meter.watch(false);
        self.cancel_held_controls();
        // No frame will run the PITCH wheel's spring again: centred now.
        self.wave5.wheels.close(&self.ui);
        // Closing the editor never leaves MIDI Learn silently armed.
        self.params.midi_map.cancel();
    }
}

impl Ms20Window {
    fn release_trig(&mut self) {
        if self.trig_held {
            self.trig_held = false;
            self.ui.trig_button.store(false, Ordering::Relaxed);
        }
    }

    /// The focus lost or the editor closing: every drag let go (no button-up will come), each
    /// open host gesture ended once.
    fn cancel_held_controls(&mut self) {
        self.release_trig();
        if let Some(drag) = self.drag_knob.take() {
            let setter = ParamSetter::new(self.context.as_ref());
            self.params.end_gesture(&setter, &drag.id);
            self.last_click = None;
        }
        self.lfo_drags.release();
        self.panel.lfo_depth_drag_lfo = None;
        // An LFO's cord being dragged to a target, and the window being resized.
        self.panel.lfo_drag = None;
        self.drag_resize = None;
        if let Some(action) = on_arp_pointer_up(&mut self.panel.arp_ui) {
            self.apply_arp_action(action);
        }
    }

    fn new(
        window: &mut Window<'_>,
        context: Arc<dyn GuiContext>,
        params: Arc<Ms20Params>,
        ui: Arc<SharedUiState>,
        initial_scale: f64,
        theme_index: Arc<std::sync::atomic::AtomicU32>,
    ) -> Self {
        let scale = initial_scale; // Updated on WindowEvent::Resized
        let persisted_w = params.editor_width.load(Ordering::Relaxed);
        let drawer = ActiveDrawer::from_u32(params.active_drawer.load(Ordering::Relaxed));
        let (settings_card, skin_fallback) = crate::settings_card::SettingsCard::load();
        let face = crate::panel::wave4::theme_index(&settings_card.skin.id);
        let drawer = if face == 1 && drawer == ActiveDrawer::Keys {
            ActiveDrawer::Output
        } else {
            drawer
        };
        theme_index.store(face, Ordering::Relaxed);
        let (lw, lh) = panel_size(persisted_w, face, drawer);
        ui.editor_width.store(lw, Ordering::Relaxed);
        ui.output_panel_open
            .store(drawer.is_open(), Ordering::Relaxed);

        let logical_size = (f64::from(lw), f64::from(lh));
        let phys = (
            (logical_size.0 * scale).round() as u32,
            (logical_size.1 * scale).round() as u32,
        );
        let surface = PanelSurface::new(window, phys);
        let mut panel = PanelRenderer::new();
        panel.set_theme(&settings_card.skin.id);
        panel.active_drawer = drawer;
        panel.preset_idx = (params.preset_idx.load(Ordering::Relaxed) as usize)
            .min(FACTORY_PRESETS.len().saturating_sub(1));
        let cables_gen = params.cables.generation();
        let arp_records_cache = params.arp_records.snapshot();
        let arp_records_gen = params.arp_records.generation();
        Self::load_cables_into_panel(&params, &mut panel);

        let mut handler = Self {
            context,
            params,
            ui,
            panel,
            theme_index,
            surface,
            logical_size,
            scale,
            cursor: (0.0, 0.0),
            shift: false,
            alt: false,
            drag_knob: None,
            lfo_drags: LfoDrags::default(),
            drag_resize: None,
            arp_records_cache,
            arp_records_gen,
            pending_resize_w: None,
            last_click: None,
            trig_held: false,
            cables_gen,
            vfd_message_until: None,
            midi_version: u32::MAX,
            settings_card,
            star: crate::settings::settings_path()
                .and_then(|path| star::Star::open(path, Instant::now())),
            wave5: wave5::Wave5::new(),
            typing: None,
        };
        handler.panel.accent = handler.settings_card.accent();
        if let Some(why) = skin_fallback {
            nih_log!("IF-20 settings: {why}");
            handler.flash("SKIN UNAVAILABLE: USING DEFAULT");
        }
        handler
    }

    /// Opens the settings card in the preset menu, re-reading the skins and settings.
    fn open_settings(&mut self) {
        self.cancel_macro_press();
        let (card, why) = crate::settings_card::SettingsCard::load();
        self.settings_card = card;
        self.sync_panel();
        self.wave5.armed = None;
        self.refresh_card();
        self.panel.settings_open = true;
        self.panel.preset_menu_open = true;
        self.panel.preset_hover = None;
        if why.is_some() {
            self.flash("SKIN UNAVAILABLE: USING DEFAULT");
        }
    }

    /// Takes the settings card's line `row`'s next or previous choice.
    fn activate_setting(&mut self, row: usize, step: i32) {
        let before = self.settings_card.skin.id.clone();
        let outcome = self.settings_card.activate(row, step);
        // A held macro drag the line's page change dropped: its host gesture ends here.
        self.end_dropped_macro_gesture();
        self.apply_card_outcome(outcome);
        if before != self.settings_card.skin.id {
            self.sync_panel();
        }
    }

    fn sync_panel(&mut self) {
        let previous = self.panel.active_drawer;
        self.panel.set_theme(&self.settings_card.skin.id);
        if previous != self.panel.active_drawer {
            self.params
                .active_drawer
                .store(self.panel.active_drawer as u32, Ordering::Relaxed);
        }
        self.panel.accent = self.settings_card.accent();
        self.panel.invalidate_all();
        let index = crate::panel::wave4::theme_index(&self.settings_card.skin.id);
        if self.theme_index.swap(index, Ordering::Relaxed) != index {
            let w = self.logical_size.0.round() as u32;
            // Preserve the current height when switching to a taller panel.
            let fit =
                (self.logical_size.1 * ASPECT_W / f64::from(self.panel.active_h())).round() as u32;
            self.pending_resize_w = Some(w.min(fit));
        }
    }

    /// Shows `msg` in the preset VFD for a moment.
    fn flash(&mut self, msg: impl Into<String>) {
        self.panel.vfd_message = Some(msg.into());
        self.vfd_message_until = Some(Instant::now() + Duration::from_secs_f32(VFD_MESSAGE_SECS));
    }

    /// Re-reads the user preset folder into the panel's cached list.
    fn refresh_user_presets(&mut self) {
        self.panel.set_user_presets(list_user_presets());
        let max = self
            .panel
            .preset_menu_layout()
            .max_user_scroll(self.panel.user_presets.len());
        self.panel.user_scroll = self.panel.user_scroll.min(max);
    }

    fn reset_transient_ui(&mut self) {
        self.cancel_macro_press();
        self.panel.preset_menu_open = false;
        self.panel.settings_open = false;
        self.wave5.armed = None;
        self.panel.preset_hover = None;
        self.panel.lfo_popup = None;
        self.panel.lfo_popup_hover = None;
        self.panel.lfo_depth_drag_lfo = None;
        self.panel.lfo_drag = None;
        self.lfo_drags.depth = None;
    }

    fn apply_user_preset_at(&mut self, idx: usize) {
        let Some(summary) = self.panel.user_presets.get(idx).cloned() else {
            return;
        };
        match load_from_path(&summary.path) {
            Ok(preset) => {
                let setter = ParamSetter::new(self.context.as_ref());
                apply_user_preset(&preset, &self.params, &setter);
                self.ui.request_preset_reset();
                Self::load_cables_into_panel(&self.params, &mut self.panel);
                self.cables_gen = self.params.cables.generation();
                self.panel.active_user = Some(UserPresetSummary {
                    name: preset.name.clone(),
                    category: preset.category.clone(),
                    path: summary.path,
                    tags: preset.tags.clone(),
                    description: preset.description.clone(),
                });
                self.panel.preset_modified = false;
                self.reset_transient_ui();
            }
            Err(e) => {
                eprintln!("[if-20] load user preset failed: {e}");
                self.flash("LOAD FAILED");
                self.refresh_user_presets();
            }
        }
    }

    fn delete_user_preset_at(&mut self, idx: usize) {
        let Some(summary) = self.panel.user_presets.get(idx).cloned() else {
            return;
        };
        match delete_preset(&summary.path) {
            Ok(()) => {
                if self
                    .panel
                    .active_user
                    .as_ref()
                    .is_some_and(|u| u.path == summary.path)
                {
                    // The patch is still loaded, but no longer saved anywhere.
                    self.panel.preset_modified = true;
                }
                self.flash(format!("DELETED: {}", summary.name));
            }
            Err(e) => {
                eprintln!("[if-20] delete user preset failed: {e}");
                self.flash("DELETE FAILED");
            }
        }
        self.refresh_user_presets();
    }

    /// Opens the inline Save-As prompt in the VFD, pre-filled with the current preset name.
    fn begin_save_prompt(&mut self) {
        let current = match &self.panel.active_user {
            Some(u) => u.name.clone(),
            None => FACTORY_PRESETS
                .get(self.panel.preset_idx)
                .map(|p| p.name.to_string())
                .unwrap_or_default(),
        };
        let mut name: String = current
            .chars()
            .filter(|c| (' '..='~').contains(c))
            .take(SAVE_NAME_MAX)
            .collect();
        if name.trim().is_empty() {
            name = DEFAULT_SAVE_NAME.to_string();
        }
        self.panel.preset_menu_open = false;
        self.panel.preset_hover = None;
        self.panel.vfd_message = None;
        self.vfd_message_until = None;
        self.panel.save_prompt = Some(name);
    }

    /// Saves the current patch under the prompt's name and closes the prompt.
    fn commit_save(&mut self) {
        let Some(raw) = self.panel.save_prompt.take() else {
            return;
        };
        let name = if raw.trim().is_empty() {
            DEFAULT_SAVE_NAME.to_string()
        } else {
            raw.trim().to_string()
        };
        let preset = capture_user_preset(&self.params, name);
        match save_user_preset(&preset) {
            Ok(path) => {
                self.panel.active_user = Some(UserPresetSummary {
                    name: preset.name.clone(),
                    category: preset.category.clone(),
                    path,
                    ..Default::default()
                });
                self.panel.preset_modified = false;
                self.refresh_user_presets();
                self.flash(format!("SAVED: {}", preset.name));
            }
            Err(e) => {
                eprintln!("[if-20] save user preset failed: {e}");
                self.flash("SAVE FAILED");
            }
        }
    }

    fn set_quality(&mut self, hi: bool) {
        if self.params.quality_hi.value() == hi {
            return;
        }
        let setter = ParamSetter::new(self.context.as_ref());
        self.params.begin_gesture(&setter, "quality_hi");
        self.params
            .set_normalized(&setter, "quality_hi", if hi { 1.0 } else { 0.0 });
        self.params.end_gesture(&setter, "quality_hi");
        self.panel.preset_modified = true;
    }

    /// Copies MIDI Learn's armed parameter and (when changed) its bindings into the panel.
    fn sync_midi_state(&mut self) {
        let map = &self.params.midi_map;
        self.panel.midi_armed = map.armed();
        let v = map.version();
        if v != self.midi_version {
            self.panel.midi_cc = map.assignments();
            self.midi_version = v;
        }
    }

    /// Right/middle-click MIDI Learn on the control at `pt`: arms it (or disarms it if it is
    /// already armed), or with `clear` removes its binding. Returns whether a learnable
    /// control was hit.
    fn midi_learn_click(&mut self, pt: [f32; 2], clear: bool) -> bool {
        let Some(learn) = self
            .panel
            .hit_test(pt[0], pt[1])
            .and_then(|h| self.panel.learn_index_for_hit(h))
        else {
            return false;
        };
        let map = &self.params.midi_map;
        if clear {
            map.remove(learn);
            if map.armed() == Some(learn) {
                map.cancel();
            }
        } else if map.armed() == Some(learn) {
            map.cancel();
        } else {
            map.arm(learn);
        }
        self.sync_midi_state();
        true
    }

    fn load_cables_into_panel(params: &Ms20Params, panel: &mut PanelRenderer) {
        let saved = params.cables.snapshot();
        panel.cables.clear();
        for sc in saved {
            let a = panel.manifest.jacks.iter().position(|j| j.id == sc.from);
            let b = panel.manifest.jacks.iter().position(|j| j.id == sc.to);
            if let (Some(ia), Some(ib)) = (a, b) {
                if panel.can_connect(ia, ib) {
                    panel.cables.push(Cable {
                        a: ia,
                        b: ib,
                        color_idx: sc.color_idx % panel.plug_color_count(),
                    });
                }
            }
        }
    }

    fn apply_factory_preset(&mut self, idx: usize) {
        let n = FACTORY_PRESETS.len();
        if n == 0 {
            return;
        }
        let i = idx % n;
        let setter = ParamSetter::new(self.context.as_ref());
        apply_preset(&self.params, &setter, &FACTORY_PRESETS[i]);
        self.ui.request_preset_reset();
        Self::load_cables_into_panel(&self.params, &mut self.panel);
        self.cables_gen = self.params.cables.generation();
        self.params.preset_idx.store(i as u32, Ordering::Relaxed);
        self.panel.preset_idx = i;
        self.panel.active_user = None;
        self.panel.preset_modified = false;
        self.reset_transient_ui();
        self.panel.reveal_factory(i);
    }

    /// The factory preset after (`step` 1) or before (-1) the current one among those the
    /// browser's category filter and search show (all of them when neither is set), wrapping.
    fn step_factory_preset(&mut self, step: isize) {
        let shown = self.panel.shown_factory();
        if let Some(i) = crate::presets::step_in(&shown, self.panel.preset_idx, step) {
            self.apply_factory_preset(i);
        }
    }

    /// Whether a drag holds a host parameter gesture open.
    fn gesture_held(&self) -> bool {
        wheel_held_off(
            self.drag_knob.is_some(),
            &self.lfo_drags,
            self.settings_card.macro_held(),
        )
    }

    fn star_blocked(&self) -> bool {
        star::overlay_open(&self.panel)
            || self.gesture_held()
            || self.drag_resize.is_some()
            || self.wave5.wheels.drag.is_some()
            || self.trig_held
    }

    fn update_lfo_popup_hover(&mut self, pt: [f32; 2]) {
        if self.panel.preset_menu_open
            || self.panel.lfo_drag.is_some()
            || self.drag_knob.is_some()
            || self.lfo_drags.knob.is_some()
            || self.drag_resize.is_some()
            || self.panel.pending_jack.is_some()
        {
            return;
        }
        let routing = self.params.lfo_patch.patch.routing();
        Self::hover_lfo_target(&mut self.panel, &routing, pt);
    }

    fn hover_lfo_target(panel: &mut PanelRenderer, routing: &crate::lfo::LfoRouting, pt: [f32; 2]) {
        let fw = panel.manifest.face.w as f32;
        let fh = panel.active_h() as f32;

        if let Some(cur_t) = panel.lfo_popup {
            if let Some(anc) = panel.popup_anchor(cur_t) {
                let sources = routing.sources_on(cur_t);
                if !sources.is_empty()
                    && popup_hover_zone_contains(anc, sources.len(), fw, fh, pt[0], pt[1])
                {
                    panel.lfo_popup_hover = hit_popup(anc, &sources, fw, fh, pt[0], pt[1]);
                    return;
                }
            }
        }

        if let Some(target) = panel.modulatable_target_at(pt[0], pt[1]) {
            let sources = routing.sources_on(target);
            if !sources.is_empty() {
                panel.lfo_popup = Some(target);
                panel.lfo_popup_hover = panel
                    .popup_anchor(target)
                    .and_then(|anc| hit_popup(anc, &sources, fw, fh, pt[0], pt[1]));
                return;
            }
        }
        panel.lfo_popup = None;
        panel.lfo_popup_hover = None;
    }

    fn save_panel_cables(&mut self) {
        let saved: Vec<SavedCable> = self
            .panel
            .cables
            .iter()
            .map(|c| SavedCable {
                from: self.panel.manifest.jacks[c.a].id.clone(),
                to: self.panel.manifest.jacks[c.b].id.clone(),
                color_idx: c.color_idx,
            })
            .collect();
        self.params.cables.set_cables(saved);
        self.cables_gen = self.params.cables.generation();
    }

    fn to_face_px(&self, lx: f64, ly: f64) -> [f32; 2] {
        let fx = (lx / self.logical_size.0) as f32 * self.panel.manifest.face.w as f32;
        let fy = (ly / self.logical_size.1) as f32 * self.panel.active_h() as f32;
        [fx, fy]
    }

    /// A rail tab: its drawer becomes the only one open. The preset browser, the settings
    /// card on it, any LFO popup and the ARP drawer's hover close with the old drawer, and a
    /// macro armed on the card is disarmed; the card keeps its page (a MACRO page left for
    /// ARP is the page the browser opens on next).
    fn open_drawer(&mut self, window: &mut Window<'_>, drawer: ActiveDrawer) {
        self.cancel_macro_press();
        let previous = self.panel.active_drawer;
        let cur_w = self.logical_size.0.round() as u32;
        self.apply_drawer(window, cur_w, drawer);
        // A refused resize leaves the old drawer: keep the overlays it had then.
        if self.panel.active_drawer == drawer || previous == drawer {
            self.wave5.open_drawer(&mut self.panel, drawer);
        }
    }

    fn apply_drawer(&mut self, window: &mut Window<'_>, new_w: u32, drawer: ActiveDrawer) {
        let (new_w, new_h) = panel_size(new_w, self.theme_index.load(Ordering::Relaxed), drawer);
        let cur_w = self.logical_size.0.round() as u32;
        let cur_drawer = self.panel.active_drawer;
        let was_open = cur_drawer.is_open();
        let now_open = drawer.is_open();

        // Switching between two 3840x900 drawers at the same width requires ZERO window resize!
        if new_w == cur_w && was_open == now_open && new_h == self.logical_size.1.round() as u32 {
            if drawer != cur_drawer {
                self.panel.active_drawer = drawer;
                self.params
                    .active_drawer
                    .store(drawer as u32, Ordering::Relaxed);
                self.panel.invalidate_all();
            }
            return;
        }

        let prev_w = self.ui.editor_width.swap(new_w, Ordering::Relaxed);
        let prev_open = self.ui.output_panel_open.swap(now_open, Ordering::Relaxed);
        let prev_drawer = self
            .params
            .active_drawer
            .swap(drawer as u32, Ordering::Relaxed);
        self.params.editor_width.store(new_w, Ordering::Relaxed);
        self.params
            .output_panel_open
            .store(now_open, Ordering::Relaxed);
        if self.context.request_resize() {
            self.panel.active_drawer = drawer;
            self.logical_size = (f64::from(new_w), f64::from(new_h));
            window.resize(Size::new(self.logical_size.0, self.logical_size.1));
            let pw = (self.logical_size.0 * self.scale).round().max(1.0) as u32;
            let ph = (self.logical_size.1 * self.scale).round().max(1.0) as u32;
            let _ = self.surface.resize((pw, ph));
            self.panel.invalidate_all();
        } else {
            self.ui.editor_width.store(prev_w, Ordering::Relaxed);
            self.ui
                .output_panel_open
                .store(prev_open, Ordering::Relaxed);
            self.params.editor_width.store(prev_w, Ordering::Relaxed);
            self.params
                .output_panel_open
                .store(prev_open, Ordering::Relaxed);
            self.params
                .active_drawer
                .store(prev_drawer, Ordering::Relaxed);
        }
    }

    fn apply_arp_action(&mut self, action: ArpAction) {
        let setter = ParamSetter::new(self.context.as_ref());
        match action {
            ArpAction::ToggleParam(p) => {
                let vals = self.params.arp_values();
                let next = vals.stepped(p, 1);
                self.params.begin_arp_gesture(&setter, p);
                self.params.set_arp_plain(&setter, p, next);
                self.params.end_arp_gesture(&setter, p);
                self.panel.preset_modified = true;
            }
            ArpAction::SetParam { param, value } => {
                self.params.begin_arp_gesture(&setter, param);
                self.params.set_arp_plain(&setter, param, value);
                self.params.end_arp_gesture(&setter, param);
                self.panel.preset_modified = true;
            }
            ArpAction::StepParam { param, delta } => {
                let vals = self.params.arp_values();
                let next = vals.stepped(param, delta);
                self.params.begin_arp_gesture(&setter, param);
                self.params.set_arp_plain(&setter, param, next);
                self.params.end_arp_gesture(&setter, param);
                self.panel.preset_modified = true;
            }
            ArpAction::BeginGesture(p) => {
                self.params.begin_arp_gesture(&setter, p);
            }
            ArpAction::DragParam { param, value } => {
                self.params.set_arp_plain(&setter, param, value);
                self.panel.preset_modified = true;
            }
            ArpAction::EndGesture(p) => {
                self.params.end_arp_gesture(&setter, p);
            }
            ArpAction::UpdateRecords(recs) => {
                self.arp_records_cache = recs.clone();
                self.params.arp_records.set_records(recs);
                self.arp_records_gen = self.params.arp_records.generation();
                self.panel.preset_modified = true;
            }
            ArpAction::SetParamAndRecords {
                param,
                value,
                records,
            } => {
                self.params.begin_arp_gesture(&setter, param);
                self.params.set_arp_plain(&setter, param, value);
                self.params.end_arp_gesture(&setter, param);
                self.arp_records_cache = records.clone();
                self.params.arp_records.set_records(records);
                self.arp_records_gen = self.params.arp_records.generation();
                self.panel.preset_modified = true;
            }
            ArpAction::Ui => {}
        }
    }

    fn handle_output_button(&mut self, idx: usize) {
        let id = &self.panel.output.manifest.buttons[idx].id;
        let setter = ParamSetter::new(self.context.as_ref());
        let set_p = |p_id: &str, norm: f32| {
            self.params.begin_gesture(&setter, p_id);
            self.params.set_normalized(&setter, p_id, norm);
            self.params.end_gesture(&setter, p_id);
        };
        if apply_output_button(id, self.params.auto_gain.value(), set_p) {
            self.panel.preset_modified = true;
        }
    }
}

impl WindowHandler for Ms20Window {
    fn on_frame(&mut self, window: &mut Window<'_>) {
        if let Some(target_w) = self.pending_resize_w.take() {
            let drawer = self.panel.active_drawer;
            self.apply_drawer(window, target_w, drawer);
        }

        let pw = (self.logical_size.0 * self.scale).round().max(1.0) as u32;
        let ph = (self.logical_size.1 * self.scale).round().max(1.0) as u32;
        if self.surface.resize((pw, ph)) {
            self.panel.invalidate_all();
        }

        // MIDI Learn: commit a CC caught while armed, then mirror armed / bindings into the panel
        if let Some(assigned) = self.params.midi_map.poll() {
            let label = PanelRenderer::learn_label(assigned.param);
            let plugin_kit_learn::Cc { channel, cc } = assigned.cc;
            self.flash(format!("LEARNED: {label} = CC{cc} CH{}", channel + 1));
        }
        self.sync_midi_state();
        self.poll_wave5();
        // What's New can open the settings card on this very frame.
        let blocked = self.star_blocked();
        if let Some(star) = &mut self.star {
            self.panel
                .set_star_scene(star.frame(blocked, Instant::now()));
        }
        if self.vfd_message_until.is_some_and(|t| Instant::now() >= t) {
            self.vfd_message_until = None;
            self.panel.vfd_message = None;
        }

        let cur_gen = self.params.cables.generation();
        if cur_gen != self.cables_gen {
            Self::load_cables_into_panel(&self.params, &mut self.panel);
            self.cables_gen = cur_gen;
        }

        let mg = f32::from_bits(self.ui.mg_led.load(Ordering::Relaxed));
        let eg = f32::from_bits(self.ui.eg_led.load(Ordering::Relaxed));
        let peak = f32::from_bits(self.ui.peak_led.load(Ordering::Relaxed));
        let esptrig = f32::from_bits(self.ui.esp_trig_led.load(Ordering::Relaxed));
        let params = &self.params;
        let leds = LedLevels {
            on: 0.72,
            mg: mg.clamp(0.0, 1.0),
            eg: eg.clamp(0.0, 1.0),
            peak: peak.clamp(0.0, 1.0),
            esptrig: esptrig.clamp(0.0, 1.0),
        };
        let mut voice_dots = [(0.0f32, 0.0f32); 20];
        for (i, slot) in self.ui.voice_dots.iter().enumerate() {
            let packed = slot.load(Ordering::Relaxed);
            let pan_u = (packed >> 16) as u16;
            let br_u = (packed & 0xffff) as u16;
            let pan = (f32::from(pan_u) / 65535.0) * 2.0 - 1.0;
            let br = f32::from(br_u) / 65535.0;
            voice_dots[i] = (pan, br);
        }
        let cur_arp_gen = self.params.arp_records.generation();
        if cur_arp_gen != self.arp_records_gen {
            self.arp_records_cache = self.params.arp_records.snapshot();
            self.arp_records_gen = cur_arp_gen;
        }
        let out_ui = OutputUiState {
            auto_gain_db: f32::from_bits(self.ui.auto_gain_db.load(Ordering::Relaxed)),
            voice_dots,
            rev2_active: params.ftype.value(),
        };
        let lfo_settings = params.lfo_settings();
        let lfo_readings = self.ui.lfo_scope.read_all();
        let lfo_routing = params.lfo_patch.patch.routing();
        let lfo_patch_gen = params.lfo_patch.patch.generation();
        let arp_params = params.arp_values();
        let arp_sequence = self.ui.arp_watch.read();
        let drawer_in = DrawerRenderInput {
            output: out_ui,
            lfo_settings: &lfo_settings,
            lfo_readings: &lfo_readings,
            lfo_routing: &lfo_routing,
            lfo_patch_gen,
            arp_params: &arp_params,
            arp_records: &self.arp_records_cache,
            arp_records_gen: self.arp_records_gen,
            arp_sequence,
        };
        self.panel.read_meter(&self.ui.meter, self.trig_held);
        self.panel.render_dirty_into(
            |id| params.normalized_by_id(id),
            self.trig_held,
            leds,
            &drawer_in,
            &mut self.surface.dirty_buf,
        );
        self.surface.present_dirty(&self.panel);
    }

    fn on_event(&mut self, window: &mut Window<'_>, event: Event) -> EventStatus {
        if let Event::Mouse(MouseEvent::CursorMoved {
            position,
            modifiers,
        }) = &event
        {
            self.cursor = (position.x, position.y);
            self.shift = modifiers.contains(Modifiers::SHIFT);
        }
        if matches!(event, Event::Mouse(_) | Event::Keyboard(_)) {
            let now = Instant::now();
            let blocked = self.star_blocked();
            let pt = self.to_face_px(self.cursor.0, self.cursor.1);
            if let Some(star) = &mut self.star {
                star.record_activity(now);
                star.set_blocked(blocked, now);
                // A panel gesture already in progress keeps its release.
                if !blocked {
                    if let (Event::Mouse(mouse), Some(hit)) = (&event, self.panel.star_hit(pt)) {
                        self.panel.preset_hover = None;
                        window.set_mouse_cursor(hit.cursor());
                        star.mouse(hit, mouse, now);
                        return EventStatus::Captured;
                    }
                }
            }
        }
        match event {
            Event::Window(WindowEvent::Unfocused) => {
                self.cancel_held_controls();
                self.release_wave5_controls(false);
                EventStatus::Ignored
            }
            Event::Window(WindowEvent::WillClose) => {
                self.cancel_held_controls();
                self.release_wave5_controls(true);
                EventStatus::Ignored
            }
            Event::Window(WindowEvent::Resized(info)) => {
                self.logical_size = (info.logical_size().width, info.logical_size().height);
                self.scale = info.scale();
                let phys = info.physical_size();
                let _ = self.surface.resize((phys.width, phys.height));
                // Always invalidate on Resized (including the initial Resized after open
                // where phys matches the constructor size) so X11/XWayland maps cleanly.
                self.panel.invalidate_all();
                EventStatus::Captured
            }
            Event::Window(WindowEvent::Damaged) => {
                self.panel.invalidate_all();
                EventStatus::Captured
            }
            Event::Keyboard(ke) => {
                self.shift = ke.modifiers.contains(Modifiers::SHIFT);
                self.alt = ke.modifiers.contains(Modifiers::ALT);
                if ke.state != KeyState::Down {
                    return if self.panel.save_prompt.is_some() || self.panel.preset_menu_open {
                        EventStatus::Captured
                    } else {
                        EventStatus::Ignored
                    };
                }
                // A typed value owns the keyboard while its popover is open.
                if self.typing.is_some() {
                    let key = match &ke.key {
                        Key::Enter => crate::typed_entry::EntryKey::Enter,
                        Key::Escape => crate::typed_entry::EntryKey::Escape,
                        Key::Backspace => crate::typed_entry::EntryKey::Backspace,
                        Key::Character(s) => crate::typed_entry::EntryKey::Text(s.to_string()),
                        _ => return EventStatus::Captured,
                    };
                    self.typed_key(key);
                    return EventStatus::Captured;
                }
                // Inline Save-As prompt owns the keyboard while open
                if let Some(name) = self.panel.save_prompt.as_mut() {
                    match &ke.key {
                        Key::Enter => self.commit_save(),
                        Key::Escape => self.panel.save_prompt = None,
                        Key::Backspace => {
                            name.pop();
                        }
                        Key::Character(s) => {
                            for c in s.chars() {
                                if (' '..='~').contains(&c) && name.chars().count() < SAVE_NAME_MAX
                                {
                                    name.push(c);
                                }
                            }
                        }
                        _ => {}
                    }
                    return EventStatus::Captured;
                }
                if let Some(idx) = self.params.midi_map.armed() {
                    match &ke.key {
                        Key::Escape => {
                            // A macro line held mid-drag is let go too (its gesture ended).
                            self.cancel_macro_press();
                            self.params.midi_map.cancel();
                            self.sync_midi_state();
                            return EventStatus::Captured;
                        }
                        Key::Backspace | Key::Delete => {
                            self.params.midi_map.remove(idx);
                            self.params.midi_map.cancel();
                            self.sync_midi_state();
                            return EventStatus::Captured;
                        }
                        _ => {}
                    }
                }
                // The open preset menu owns the keyboard: typing searches, the arrows step through
                // what it shows (left and right: the category), Escape clears the search, then
                // closes it.
                if self.panel.preset_menu_open && self.panel.settings_open {
                    match &ke.key {
                        Key::Escape | Key::Enter => self.settings_escape(),
                        _ => return EventStatus::Ignored,
                    }
                    return EventStatus::Captured;
                }
                if self.panel.preset_menu_open {
                    match &ke.key {
                        Key::Escape if !self.panel.preset_search.is_empty() => {
                            self.panel.preset_search.clear();
                            self.panel.factory_scroll = 0;
                        }
                        Key::Escape | Key::Enter => {
                            self.panel.preset_menu_open = false;
                            self.panel.preset_hover = None;
                        }
                        Key::Backspace => {
                            self.panel.preset_search.pop();
                            self.panel.factory_scroll = 0;
                        }
                        Key::ArrowUp => self.step_factory_preset(-1),
                        Key::ArrowDown => self.step_factory_preset(1),
                        Key::ArrowLeft => self.panel.step_preset_category(-1),
                        Key::ArrowRight => self.panel.step_preset_category(1),
                        Key::Character(s) if s.as_str() == "[" => self.step_factory_preset(-1),
                        Key::Character(s) if s.as_str() == "]" => self.step_factory_preset(1),
                        Key::Character(s) => {
                            for c in s.chars() {
                                if (c.is_alphanumeric() || " &-'".contains(c))
                                    && self.panel.preset_search.chars().count() < SEARCH_MAX
                                {
                                    self.panel.preset_search.push(c);
                                }
                            }
                            self.panel.factory_scroll = 0;
                        }
                        _ => return EventStatus::Ignored,
                    }
                    return EventStatus::Captured;
                }
                match &ke.key {
                    Key::Escape if self.panel.lfo_drag.is_some() => {
                        self.panel.lfo_drag = None;
                        return EventStatus::Captured;
                    }
                    Key::Escape if self.panel.pending_jack.is_some() => {
                        self.panel.pending_jack = None;
                        return EventStatus::Captured;
                    }
                    Key::Escape if self.star.as_mut().is_some_and(star::Star::escape) => {
                        return EventStatus::Captured;
                    }
                    Key::Character(s) => {
                        if s.as_str() == "[" {
                            self.step_factory_preset(-1);
                            return EventStatus::Captured;
                        }
                        if s.as_str() == "]" {
                            self.step_factory_preset(1);
                            return EventStatus::Captured;
                        }
                        let cur_w = self.logical_size.0.round() as u32;
                        let target = match s.as_str() {
                            "+" | "=" => Some(cur_w.saturating_add(140)),
                            "-" | "_" => Some(cur_w.saturating_sub(140)),
                            "0" => Some(DEFAULT_LOGICAL_W),
                            "1" => Some(1120),
                            "2" => Some(DEFAULT_LOGICAL_W),
                            "3" => Some(1920),
                            _ => None,
                        };
                        if let Some(w) = target {
                            let d = self.panel.active_drawer;
                            self.apply_drawer(window, w, d);
                            return EventStatus::Captured;
                        }
                    }
                    _ => {}
                }
                EventStatus::Ignored
            }
            Event::Mouse(MouseEvent::CursorMoved { position, .. }) => {
                if self.wave5.wheels.drag.is_some() {
                    let pt = self.to_face_px(self.cursor.0, self.cursor.1);
                    self.drag_wheel_to(pt[1]);
                    return EventStatus::Captured;
                }
                if self.settings_card.macro_held() {
                    let pt = self.to_face_px(self.cursor.0, self.cursor.1);
                    self.macro_drag_to(pt[0], self.shift);
                    return EventStatus::Captured;
                }
                if let Some(grip) = &self.drag_resize {
                    // Use both horizontal and vertical motion so dragging diagonally feels locked 1:1
                    let w_from_x = position.x + grip.offset_x;
                    let w_from_y =
                        (position.y + grip.offset_y) * ASPECT_W / f64::from(self.panel.active_h());
                    let target_w = w_from_x.max(w_from_y).round() as u32;
                    self.pending_resize_w = Some(target_w);
                    window.set_mouse_cursor(MouseCursor::NwseResize);
                    return EventStatus::Captured;
                }
                if let Some(drag) = self.drag_knob.as_mut() {
                    let dx = (position.x - drag.last_x) as f32;
                    let dy = (drag.last_y - position.y) as f32;
                    drag.moved_px += (position.x - drag.last_x).hypot(position.y - drag.last_y);
                    drag.last_x = position.x;
                    drag.last_y = position.y;
                    let delta = if drag.detent_steps.is_some() {
                        // Detented 4-way selector: respond naturally to BOTH vertical and horizontal drag
                        (dy + dx) * 0.0085
                    } else if self.shift || drag.fine {
                        dy * 0.0008
                    } else {
                        dy * 0.0042
                    };
                    drag.accum = (drag.accum + delta).clamp(0.0, 1.0);
                    let setter = ParamSetter::new(self.context.as_ref());
                    self.params.set_normalized(&setter, &drag.id, drag.accum);
                    self.panel.preset_modified = true;
                    return EventStatus::Captured;
                }
                if let Some(ref mut drag) = self.lfo_drags.depth {
                    let dy = drag.last_y - position.y;
                    drag.last_y = position.y;
                    let sens = if self.shift { 0.0014 } else { 0.0065 };
                    drag.depth = (drag.depth + dy as f32 * sens).clamp(-1.0, 1.0);
                    self.params
                        .lfo_patch
                        .patch
                        .set_depth(drag.lfo, drag.target, drag.depth);
                    self.panel.lfo_popup = Some(drag.target);
                    self.panel.lfo_depth_drag_lfo = Some(drag.lfo);
                    self.panel.preset_modified = true;
                    return EventStatus::Captured;
                }
                if let Some(ref mut drag) = self.lfo_drags.knob {
                    let dy = drag.last_y - position.y;
                    drag.last_y = position.y;
                    let sens = if self.shift { 0.0012 } else { 0.0045 };
                    drag.travel = (drag.travel + dy as f32 * sens).clamp(0.0, 1.0);
                    let mut st = self.params.lfo_slot(drag.lfo).to_settings();
                    st.set_knob(drag.kind, drag.travel);
                    let setter = ParamSetter::new(self.context.as_ref());
                    self.params.lfo_slot(drag.lfo).apply_settings(&setter, &st);
                    self.panel.preset_modified = true;
                    return EventStatus::Captured;
                }
                if let Some((lfo_idx, _)) = self.panel.lfo_drag {
                    self.panel.lfo_drag = Some((lfo_idx, self.to_face_px(position.x, position.y)));
                    return EventStatus::Captured;
                }
                if let Some((from, _)) = self.panel.pending_jack {
                    self.panel.pending_jack = Some((from, self.to_face_px(position.x, position.y)));
                    return EventStatus::Captured;
                }
                let pt = self.to_face_px(position.x, position.y);
                if self.panel.active_drawer == ActiveDrawer::Arp
                    && (self.panel.arp_ui.dragging() || pt[1] >= self.panel.output_y as f32)
                {
                    let arp_params = self.params.arp_values();
                    let seq = self.ui.arp_watch.read();
                    let model = ArpModel {
                        params: &arp_params,
                        records: &self.arp_records_cache,
                        sequence: seq,
                    };
                    let mods = ArpModifiers {
                        shift: self.shift,
                        alt: self.alt,
                        right: false,
                    };
                    if let Some(act) = on_arp_pointer_move(
                        &mut self.panel.arp_ui,
                        &self.panel.arp,
                        &model,
                        pt[0],
                        pt[1],
                        mods,
                    ) {
                        self.apply_arp_action(act);
                    }
                    if self.panel.arp_ui.dragging() {
                        return EventStatus::Captured;
                    }
                }
                let hit = self.panel.hit_test(pt[0], pt[1]);
                self.panel.preset_hover = match hit {
                    Some(
                        t @ (HitTarget::PresetPrev
                        | HitTarget::PresetToggle
                        | HitTarget::PresetNext
                        | HitTarget::PresetItem(_)
                        | HitTarget::UserPresetItem(_)
                        | HitTarget::UserPresetDelete(_)
                        | HitTarget::PresetSave
                        | HitTarget::PresetCategory
                        | HitTarget::PresetSearch
                        | HitTarget::PresetSettings
                        | HitTarget::SettingsRow(_)
                        | HitTarget::QualityLo
                        | HitTarget::QualityHi
                        | HitTarget::PresetClearCables
                        | HitTarget::TabPanel
                        | HitTarget::TabOutput
                        | HitTarget::TabLfo
                        | HitTarget::TabArp
                        | HitTarget::TabKeys),
                    ) => Some(t),
                    Some(t @ (HitTarget::Wheel(_) | HitTarget::KeyWheel(_)))
                        if self.panel.themed() =>
                    {
                        Some(t)
                    }
                    _ => None,
                };
                self.update_lfo_popup_hover(pt);
                let cursor = if matches!(
                    self.panel.lfo_popup_hover,
                    Some(PopupHit::Dial(_) | PopupHit::Remove(_))
                ) {
                    MouseCursor::Hand
                } else {
                    match hit {
                        Some(HitTarget::ResizeGrip) => MouseCursor::NwseResize,
                        Some(_) => MouseCursor::Hand,
                        None => MouseCursor::Default,
                    }
                };
                window.set_mouse_cursor(cursor);
                EventStatus::Captured
            }
            Event::Mouse(MouseEvent::ButtonPressed {
                button: MouseButton::Left,
                modifiers,
            }) => {
                self.shift = modifiers.contains(Modifiers::SHIFT);
                let pt = self.to_face_px(self.cursor.0, self.cursor.1);
                // A click anywhere leaves a typed value unset.
                if self.typing.is_some() {
                    self.close_typing();
                    return EventStatus::Captured;
                }
                if !self.panel.preset_menu_open {
                    if let Some(target) = self.panel.lfo_popup {
                        let routing = self.params.lfo_patch.patch.routing();
                        let sources = routing.sources_on(target);
                        if let Some(anc) = self.panel.popup_anchor(target) {
                            let fw = self.panel.manifest.face.w as f32;
                            let fh = self.panel.active_h() as f32;
                            if let Some(phit) = hit_popup(anc, &sources, fw, fh, pt[0], pt[1]) {
                                match phit {
                                    PopupHit::Remove(lfo_idx) => {
                                        self.params.lfo_patch.patch.remove(lfo_idx, target);
                                        self.panel.preset_modified = true;
                                        if self
                                            .params
                                            .lfo_patch
                                            .patch
                                            .routing()
                                            .sources_on(target)
                                            .is_empty()
                                        {
                                            self.panel.lfo_popup = None;
                                            self.panel.lfo_popup_hover = None;
                                        }
                                    }
                                    PopupHit::Dial(lfo_idx) => {
                                        let key = format!("lfo_depth_{lfo_idx}_{target:?}");
                                        let now = Instant::now();
                                        if let Some((prev_t, ref prev_id)) = self.last_click {
                                            if prev_id == &key
                                                && now.duration_since(prev_t)
                                                    < Duration::from_millis(380)
                                            {
                                                self.params.lfo_patch.patch.remove(lfo_idx, target);
                                                self.panel.preset_modified = true;
                                                self.last_click = None;
                                                if self
                                                    .params
                                                    .lfo_patch
                                                    .patch
                                                    .routing()
                                                    .sources_on(target)
                                                    .is_empty()
                                                {
                                                    self.panel.lfo_popup = None;
                                                    self.panel.lfo_popup_hover = None;
                                                }
                                                return EventStatus::Captured;
                                            }
                                        }
                                        self.last_click = Some((now, key));
                                        let depth = self
                                            .params
                                            .lfo_patch
                                            .patch
                                            .depth(lfo_idx, target)
                                            .unwrap_or_else(|| target.default_depth());
                                        self.lfo_drags.depth = Some(DragLfoDepth {
                                            lfo: lfo_idx,
                                            target,
                                            last_y: self.cursor.1,
                                            depth,
                                        });
                                        self.panel.lfo_depth_drag_lfo = Some(lfo_idx);
                                    }
                                    PopupHit::Background => {}
                                }
                                return EventStatus::Captured;
                            }
                        }
                    }
                    if modifiers.contains(Modifiers::ALT) {
                        if let Some(target) = self.panel.modulatable_target_at(pt[0], pt[1]) {
                            let sources = self.params.lfo_patch.patch.routing().sources_on(target);
                            if let Some(&(lfo_idx, depth)) = sources.first() {
                                self.panel.lfo_popup = Some(target);
                                self.panel.lfo_depth_drag_lfo = Some(lfo_idx);
                                self.lfo_drags.depth = Some(DragLfoDepth {
                                    lfo: lfo_idx,
                                    target,
                                    last_y: self.cursor.1,
                                    depth,
                                });
                                return EventStatus::Captured;
                            }
                        }
                    }
                }
                let hit = self.panel.hit_test(pt[0], pt[1]);
                if self.macro_click(pt) {
                    return EventStatus::Captured;
                }
                if self.panel.save_prompt.is_some() && hit != Some(HitTarget::PresetSave) {
                    // Clicking anywhere but SAVE abandons the Save-As prompt
                    self.panel.save_prompt = None;
                }
                if self.panel.preset_menu_open
                    && !matches!(
                        hit,
                        Some(
                            HitTarget::PresetPrev
                                | HitTarget::PresetToggle
                                | HitTarget::PresetNext
                                | HitTarget::PresetItem(_)
                                | HitTarget::UserPresetItem(_)
                                | HitTarget::UserPresetDelete(_)
                                | HitTarget::PresetSave
                                | HitTarget::PresetCategory
                                | HitTarget::PresetSearch
                                | HitTarget::PresetSettings
                                | HitTarget::SettingsRow(_)
                                | HitTarget::SettingsCard
                                | HitTarget::QualityLo
                                | HitTarget::QualityHi
                                | HitTarget::PresetClearCables
                                | HitTarget::TabPanel
                                | HitTarget::TabOutput
                                | HitTarget::TabLfo
                                | HitTarget::TabArp
                                | HitTarget::TabKeys
                        )
                    )
                {
                    self.cancel_macro_press();
                    self.panel.preset_menu_open = false;
                    self.panel.settings_open = false;
                    self.wave5.armed = None;
                    self.panel.preset_hover = None;
                    return EventStatus::Captured;
                }
                match hit {
                    Some(HitTarget::PresetSettings) => {
                        self.open_settings();
                        EventStatus::Captured
                    }
                    Some(HitTarget::SettingsRow(row)) => {
                        let x = self.to_face_px(self.cursor.0, self.cursor.1)[0];
                        if !self.macro_press(row, x) {
                            self.activate_setting(row, 1);
                        }
                        EventStatus::Captured
                    }
                    Some(HitTarget::SettingsCard) => EventStatus::Captured,
                    Some(HitTarget::PresetPrev) => {
                        self.step_factory_preset(-1);
                        EventStatus::Captured
                    }
                    Some(HitTarget::PresetNext) => {
                        self.step_factory_preset(1);
                        EventStatus::Captured
                    }
                    Some(HitTarget::PresetToggle) => {
                        self.cancel_macro_press();
                        self.panel.preset_menu_open = !self.panel.preset_menu_open;
                        self.panel.settings_open = false;
                        self.wave5.armed = None;
                        if self.panel.preset_menu_open {
                            self.refresh_user_presets();
                            let idx = self.panel.preset_idx;
                            self.panel.reveal_factory(idx);
                        }
                        EventStatus::Captured
                    }
                    Some(HitTarget::PresetCategory) => {
                        self.panel.step_preset_category(1);
                        EventStatus::Captured
                    }
                    Some(HitTarget::PresetSearch) => {
                        self.panel.preset_search.clear();
                        self.panel.factory_scroll = 0;
                        EventStatus::Captured
                    }
                    Some(HitTarget::PresetItem(idx)) => {
                        self.apply_factory_preset(idx);
                        EventStatus::Captured
                    }
                    Some(HitTarget::UserPresetItem(idx)) => {
                        self.apply_user_preset_at(idx);
                        EventStatus::Captured
                    }
                    Some(HitTarget::UserPresetDelete(idx)) => {
                        self.delete_user_preset_at(idx);
                        EventStatus::Captured
                    }
                    Some(HitTarget::PresetSave) => {
                        if self.panel.save_prompt.is_some() {
                            self.commit_save();
                        } else {
                            self.begin_save_prompt();
                        }
                        EventStatus::Captured
                    }
                    Some(HitTarget::QualityLo) => {
                        self.set_ultra(false);
                        self.set_quality(false);
                        EventStatus::Captured
                    }
                    Some(HitTarget::QualityHi) => {
                        // HI, then ULTRA, then back to HI.
                        self.click_quality_hi();
                        EventStatus::Captured
                    }
                    Some(t @ (HitTarget::Wheel(w) | HitTarget::KeyWheel(w))) => {
                        let pt = self.to_face_px(self.cursor.0, self.cursor.1);
                        self.wave5.wheels.drag = Some(w);
                        self.wave5.wheels.on_keys = matches!(t, HitTarget::KeyWheel(_));
                        self.drag_wheel_to(pt[1]);
                        EventStatus::Captured
                    }
                    Some(HitTarget::PresetClearCables) => {
                        self.panel.cables.clear();
                        self.panel.pending_jack = None;
                        self.params.lfo_patch.patch.clear_patch_jacks();
                        if self.panel.lfo_popup.is_some_and(|t| t.is_patch_jack()) {
                            self.panel.lfo_popup = None;
                            self.panel.lfo_popup_hover = None;
                        }
                        self.save_panel_cables();
                        self.panel.preset_modified = true;
                        self.panel.preset_menu_open = false;
                        EventStatus::Captured
                    }
                    Some(HitTarget::TabPanel) => {
                        self.open_drawer(window, ActiveDrawer::Panel);
                        EventStatus::Captured
                    }
                    Some(HitTarget::TabOutput) => {
                        self.open_drawer(window, ActiveDrawer::Output);
                        EventStatus::Captured
                    }
                    Some(HitTarget::TabLfo) => {
                        self.open_drawer(window, ActiveDrawer::Lfo);
                        EventStatus::Captured
                    }
                    Some(HitTarget::TabKeys) => {
                        self.open_drawer(window, ActiveDrawer::Keys);
                        EventStatus::Captured
                    }
                    Some(HitTarget::TabArp) => {
                        self.open_drawer(window, ActiveDrawer::Arp);
                        EventStatus::Captured
                    }
                    Some(HitTarget::OutputButton(idx)) => {
                        self.handle_output_button(idx);
                        EventStatus::Captured
                    }
                    Some(HitTarget::Lfo(lfo_hit)) => {
                        match lfo_hit {
                            LfoHit::Button { lfo, kind } => {
                                let mut st = self.params.lfo_slot(lfo).to_settings();
                                st.press(kind);
                                let setter = ParamSetter::new(self.context.as_ref());
                                self.params.lfo_slot(lfo).apply_settings(&setter, &st);
                                self.panel.preset_modified = true;
                            }
                            LfoHit::Knob { lfo, kind } => {
                                let key = format!("lfo{lfo}_{kind:?}");
                                let now = Instant::now();
                                if let Some((prev_t, ref prev_id)) = self.last_click {
                                    if prev_id == &key
                                        && now.duration_since(prev_t) < Duration::from_millis(380)
                                    {
                                        let def_t = LfoSettings::default().knob_travel(kind);
                                        let mut st = self.params.lfo_slot(lfo).to_settings();
                                        st.set_knob(kind, def_t);
                                        let setter = ParamSetter::new(self.context.as_ref());
                                        self.params.lfo_slot(lfo).apply_settings(&setter, &st);
                                        self.last_click = None;
                                        return EventStatus::Captured;
                                    }
                                }
                                self.last_click = Some((now, key));
                                let st = self.params.lfo_slot(lfo).to_settings();
                                self.lfo_drags.knob = Some(DragLfoKnob {
                                    lfo,
                                    kind,
                                    last_y: self.cursor.1,
                                    travel: st.knob_travel(kind),
                                });
                            }
                            LfoHit::Jack(lfo) => {
                                self.panel.lfo_popup = None;
                                self.panel.lfo_popup_hover = None;
                                self.panel.lfo_drag = Some((lfo, pt));
                            }
                            LfoHit::Modulates(lfo) => {
                                if modifiers.contains(Modifiers::ALT)
                                    || modifiers.contains(Modifiers::SHIFT)
                                {
                                    self.params.lfo_patch.patch.clear_lfo(lfo);
                                    self.panel.lfo_popup = None;
                                    self.panel.lfo_popup_hover = None;
                                    self.panel.preset_modified = true;
                                } else if let Some(first) = self
                                    .params
                                    .lfo_patch
                                    .patch
                                    .assignments(lfo)
                                    .into_iter()
                                    .flatten()
                                    .next()
                                {
                                    self.panel.lfo_popup = Some(first.target);
                                }
                            }
                            LfoHit::Screen(_) => {}
                        }
                        EventStatus::Captured
                    }
                    Some(HitTarget::ArpArea) => {
                        let arp_params = self.params.arp_values();
                        let seq = self.ui.arp_watch.read();
                        let model = ArpModel {
                            params: &arp_params,
                            records: &self.arp_records_cache,
                            sequence: seq,
                        };
                        let mods = ArpModifiers {
                            shift: modifiers.contains(Modifiers::SHIFT),
                            alt: modifiers.contains(Modifiers::ALT),
                            right: false,
                        };
                        if let Some(act) = on_arp_pointer_down(
                            &mut self.panel.arp_ui,
                            &self.panel.arp,
                            &model,
                            pt[0],
                            pt[1],
                            mods,
                        ) {
                            self.apply_arp_action(act);
                        }
                        EventStatus::Captured
                    }
                    Some(HitTarget::ResizeGrip) => {
                        self.drag_resize = Some(DragResize {
                            offset_x: self.logical_size.0 - self.cursor.0,
                            offset_y: self.logical_size.1 - self.cursor.1,
                        });
                        window.set_mouse_cursor(MouseCursor::NwseResize);
                        EventStatus::Captured
                    }
                    Some(HitTarget::Knob(idx))
                        if modifiers.contains(Modifiers::CONTROL)
                            || modifiers.contains(Modifiers::META) =>
                    {
                        self.open_typing(idx);
                        EventStatus::Captured
                    }
                    Some(HitTarget::Knob(idx)) => {
                        let id = self.panel.manifest.knobs[idx].id.clone();
                        let now = Instant::now();
                        if let Some((prev_t, ref prev_id)) = self.last_click {
                            if prev_id == &id
                                && now.duration_since(prev_t) < Duration::from_millis(380)
                            {
                                let setter = ParamSetter::new(self.context.as_ref());
                                self.params.begin_gesture(&setter, &id);
                                let def = self.params.default_normalized_by_id(&id);
                                self.params.set_normalized(&setter, &id, def);
                                self.params.end_gesture(&setter, &id);
                                self.last_click = None;
                                return EventStatus::Captured;
                            }
                        }
                        self.last_click = Some((now, id.clone()));
                        let cur = self.params.normalized_by_id(&id);
                        let detent_steps =
                            self.panel.manifest.knobs[idx].det.as_ref().map(|d| d.len());
                        let setter = ParamSetter::new(self.context.as_ref());
                        self.params.begin_gesture(&setter, &id);
                        self.drag_knob = Some(DragKnob {
                            id,
                            last_x: self.cursor.0,
                            last_y: self.cursor.1,
                            moved_px: 0.0,
                            accum: cur,
                            detent_steps,
                            fine: self.shift,
                        });
                        EventStatus::Captured
                    }
                    Some(HitTarget::Switch(idx)) => {
                        let id = self.panel.manifest.switches[idx].id.clone();
                        let next = if self.params.normalized_by_id(&id) >= 0.5 {
                            0.0
                        } else {
                            1.0
                        };
                        let setter = ParamSetter::new(self.context.as_ref());
                        self.params.begin_gesture(&setter, &id);
                        self.params.set_normalized(&setter, &id, next);
                        self.panel.preset_modified = true;
                        self.params.end_gesture(&setter, &id);
                        EventStatus::Captured
                    }
                    Some(HitTarget::Trig) => {
                        self.trig_held = true;
                        self.ui.trig_button.store(true, Ordering::Relaxed);
                        EventStatus::Captured
                    }
                    Some(HitTarget::Jack(idx)) => {
                        if let Some((from, _)) = self.panel.pending_jack {
                            if from != idx && self.panel.toggle_or_connect_jack(from, idx) {
                                self.save_panel_cables();
                            }
                            self.panel.pending_jack = None;
                        } else if self.panel.unplug_jack(idx) {
                            self.save_panel_cables();
                        } else {
                            self.panel.pending_jack = Some((idx, pt));
                        }
                        EventStatus::Captured
                    }
                    None => {
                        if self.panel.pending_jack.is_some() {
                            self.panel.pending_jack = None;
                            return EventStatus::Captured;
                        }
                        EventStatus::Ignored
                    }
                }
            }
            Event::Mouse(MouseEvent::ButtonPressed {
                button: MouseButton::Right,
                modifiers,
            }) => {
                let pt = self.to_face_px(self.cursor.0, self.cursor.1);
                match self.panel.hit_test(pt[0], pt[1]) {
                    Some(HitTarget::PresetCategory) if self.panel.preset_menu_open => {
                        self.panel.step_preset_category(-1);
                        return EventStatus::Captured;
                    }
                    Some(HitTarget::SettingsRow(row)) => {
                        let (shift, alt) = (
                            modifiers.contains(Modifiers::SHIFT),
                            modifiers.contains(Modifiers::ALT),
                        );
                        match self.settings_card.macro_right_click(row, shift, alt) {
                            Some(outcome) => self.apply_card_outcome(outcome),
                            None => self.activate_setting(row, -1),
                        }
                        return EventStatus::Captured;
                    }
                    Some(HitTarget::SettingsCard) => return EventStatus::Captured,
                    // Right clicking the preset display opens the settings card.
                    Some(HitTarget::PresetToggle) if !self.panel.settings_open => {
                        self.open_settings();
                        return EventStatus::Captured;
                    }
                    _ => {}
                }
                if self.panel.active_drawer == ActiveDrawer::Arp
                    && pt[1] >= self.panel.output_y as f32
                {
                    let arp_params = self.params.arp_values();
                    let seq = self.ui.arp_watch.read();
                    let model = ArpModel {
                        params: &arp_params,
                        records: &self.arp_records_cache,
                        sequence: seq,
                    };
                    let mods = ArpModifiers {
                        shift: modifiers.contains(Modifiers::SHIFT),
                        alt: modifiers.contains(Modifiers::ALT),
                        right: true,
                    };
                    if let Some(act) = on_arp_pointer_down(
                        &mut self.panel.arp_ui,
                        &self.panel.arp,
                        &model,
                        pt[0],
                        pt[1],
                        mods,
                    ) {
                        self.apply_arp_action(act);
                    }
                    return EventStatus::Captured;
                }
                if let Some(target) = self.panel.lfo_popup {
                    let routing = self.params.lfo_patch.patch.routing();
                    let sources = routing.sources_on(target);
                    if let Some(anc) = self.panel.popup_anchor(target) {
                        let fw = self.panel.manifest.face.w as f32;
                        let fh = self.panel.active_h() as f32;
                        if let Some(PopupHit::Dial(lfo_idx) | PopupHit::Remove(lfo_idx)) =
                            hit_popup(anc, &sources, fw, fh, pt[0], pt[1])
                        {
                            self.params.lfo_patch.patch.remove(lfo_idx, target);
                            self.panel.preset_modified = true;
                            if self
                                .params
                                .lfo_patch
                                .patch
                                .routing()
                                .sources_on(target)
                                .is_empty()
                            {
                                self.panel.lfo_popup = None;
                                self.panel.lfo_popup_hover = None;
                            }
                            return EventStatus::Captured;
                        }
                    }
                }
                if let Some(HitTarget::Lfo(LfoHit::Modulates(lfo_idx))) =
                    self.panel.hit_test(pt[0], pt[1])
                {
                    self.params.lfo_patch.patch.clear_lfo(lfo_idx);
                    self.panel.lfo_popup = None;
                    self.panel.lfo_popup_hover = None;
                    self.panel.preset_modified = true;
                    return EventStatus::Captured;
                }
                // MIDI Learn: right-click arms / disarms a learnable control, Shift+right-click
                // clears its binding. Alt+right-click keeps the old "remove LFO routes" gesture.
                if !modifiers.contains(Modifiers::ALT)
                    && self.midi_learn_click(pt, modifiers.contains(Modifiers::SHIFT))
                {
                    return EventStatus::Captured;
                }
                if let Some(target) = self.panel.modulatable_target_at(pt[0], pt[1]) {
                    let patch = &self.params.lfo_patch.patch;
                    let mut removed = false;
                    for k in 0..crate::lfo::LFOS {
                        if patch.remove(k, target) {
                            removed = true;
                        }
                    }
                    if removed {
                        if self.panel.lfo_popup == Some(target) {
                            self.panel.lfo_popup = None;
                            self.panel.lfo_popup_hover = None;
                        }
                        self.panel.preset_modified = true;
                        return EventStatus::Captured;
                    }
                }
                if self.panel.pending_jack.is_some() {
                    self.panel.pending_jack = None;
                    return EventStatus::Captured;
                }
                let pt = self.to_face_px(self.cursor.0, self.cursor.1);
                if let Some(HitTarget::Jack(idx)) = self.panel.hit_test(pt[0], pt[1]) {
                    if self.panel.unplug_jack(idx) {
                        self.save_panel_cables();
                        return EventStatus::Captured;
                    }
                }
                EventStatus::Ignored
            }
            Event::Mouse(MouseEvent::ButtonPressed {
                button: MouseButton::Middle,
                ..
            }) => {
                // Middle-click clears a learnable control's MIDI CC binding
                let pt = self.to_face_px(self.cursor.0, self.cursor.1);
                if self.midi_learn_click(pt, true) {
                    EventStatus::Captured
                } else {
                    EventStatus::Ignored
                }
            }
            Event::Mouse(MouseEvent::ButtonReleased {
                button: MouseButton::Left,
                ..
            }) => {
                self.release_trig();
                if self.drag_resize.take().is_some() {
                    window.set_mouse_cursor(MouseCursor::Default);
                }
                // The PITCH wheel springs back to its centre from here; the MOD wheel stays.
                if self.wave5.wheels.drag.take().is_some() {
                    return EventStatus::Captured;
                }
                if self.macro_release() {
                    return EventStatus::Captured;
                }
                if self.lfo_drags.depth.take().is_some() {
                    self.panel.lfo_depth_drag_lfo = None;
                    return EventStatus::Captured;
                }
                if self.lfo_drags.knob.take().is_some() {
                    return EventStatus::Captured;
                }
                if let Some((lfo_idx, _)) = self.panel.lfo_drag.take() {
                    let pt = self.to_face_px(self.cursor.0, self.cursor.1);
                    if let Some(target) = self.panel.modulatable_target_at(pt[0], pt[1]) {
                        let patch = &self.params.lfo_patch.patch;
                        if patch.depth(lfo_idx, target).is_none() {
                            let _ = patch.assign(lfo_idx, target, target.default_depth());
                            self.panel.preset_modified = true;
                        }
                        self.panel.lfo_popup = Some(target);
                        self.panel.lfo_popup_hover = None;
                    }
                    return EventStatus::Captured;
                }
                if let Some(act) = on_arp_pointer_up(&mut self.panel.arp_ui) {
                    self.apply_arp_action(act);
                }
                if let Some(drag) = self.drag_knob.take() {
                    let setter = ParamSetter::new(self.context.as_ref());
                    // A clean click (no drag) on a 4-way rotary selector advances to the next detent
                    if let Some(steps) = drag.detent_steps {
                        if drag.moved_px < 4.0 && steps > 1 {
                            let cur_idx = (drag.accum * (steps - 1) as f32).round() as usize;
                            let next_idx = (cur_idx + 1) % steps;
                            let next_norm = next_idx as f32 / (steps - 1) as f32;
                            self.params.set_normalized(&setter, &drag.id, next_norm);
                        }
                    }
                    self.params.end_gesture(&setter, &drag.id);
                }
                if let Some((from, _)) = self.panel.pending_jack {
                    let pt = self.to_face_px(self.cursor.0, self.cursor.1);
                    let origin = self.panel.manifest.jacks[from].pos;
                    let moved = (pt[0] - origin[0]).hypot(pt[1] - origin[1]);
                    let drag_thresh = 18.0 * (self.panel.manifest.face.w as f32 / 2400.0);
                    if moved > drag_thresh {
                        if let Some(HitTarget::Jack(to)) = self.panel.hit_test(pt[0], pt[1]) {
                            if self.panel.toggle_or_connect_jack(from, to) {
                                self.save_panel_cables();
                            }
                        }
                        self.panel.pending_jack = None;
                    }
                }
                EventStatus::Captured
            }
            Event::Mouse(MouseEvent::WheelScrolled { delta, modifiers }) => {
                // A drag holds a host gesture open (a knob, an LFO knob or depth, a macro's
                // line): the wheel changes nothing until it is let go, so no gesture opens
                // inside it.
                if self.gesture_held() {
                    return EventStatus::Captured;
                }
                let pt = self.to_face_px(self.cursor.0, self.cursor.1);
                // The scroll wheel over a macro's line on the MACROS page: its value.
                if self.panel.settings_open {
                    if let Some(HitTarget::SettingsRow(row)) = self.panel.hit_test(pt[0], pt[1]) {
                        let delta = wave5::knob_delta(delta, self.settings_card.reverse_scroll());
                        let notches = match delta {
                            ScrollDelta::Lines { y, .. } => y,
                            ScrollDelta::Pixels { y, .. } => y / 24.0,
                        };
                        let fine = modifiers.contains(Modifiers::SHIFT);
                        if self.settings_card.page == crate::settings_card::Page::Expression
                            && row > 0
                        {
                            self.adjust_expression(row - 1, notches * if fine { 0.1 } else { 1.0 });
                            return EventStatus::Captured;
                        }
                        if let Some(o) = self.settings_card.macro_scroll(row, notches, fine) {
                            self.apply_card_outcome(o);
                            return EventStatus::Captured;
                        }
                    }
                }
                if self.panel.preset_menu_open {
                    let lay = self.panel.preset_menu_layout();
                    let b = lay.bounds;
                    if pt[0] >= b[0] && pt[0] <= b[2] && pt[1] >= b[1] && pt[1] <= b[3] {
                        let u = lay.user_column_rect();
                        let f = lay.factory_columns_rect();
                        let notches = match delta {
                            ScrollDelta::Lines { y, .. } => y,
                            ScrollDelta::Pixels { y, .. } => y / 24.0,
                        };
                        let steps = notches.abs().round().max(1.0) as usize;
                        if pt[0] >= f[0] && pt[0] <= f[2] && pt[1] >= f[1] {
                            let max = lay.max_factory_scroll(self.panel.shown_factory().len());
                            let s = &mut self.panel.factory_scroll;
                            if notches > 0.0 {
                                *s = s.saturating_sub(steps);
                            } else if notches < 0.0 {
                                *s = (*s + steps).min(max);
                            }
                        }
                        if pt[0] >= u[0] && pt[0] <= u[2] {
                            let max = lay.max_user_scroll(self.panel.user_presets.len());
                            if notches > 0.0 {
                                self.panel.user_scroll =
                                    self.panel.user_scroll.saturating_sub(steps);
                            } else if notches < 0.0 {
                                self.panel.user_scroll = (self.panel.user_scroll + steps).min(max);
                            }
                        }
                        // The open menu swallows the wheel (no knob turns underneath it)
                        return EventStatus::Captured;
                    }
                }
                // SETTINGS > SCROLL: REVERSED turns knobs and depths the other way round.
                let delta = wave5::knob_delta(delta, self.settings_card.reverse_scroll());
                {
                    let notches = match delta {
                        ScrollDelta::Lines { y, .. } => y,
                        ScrollDelta::Pixels { y, .. } => y / 24.0,
                    };
                    if self.macro_scroll(pt, notches, modifiers.contains(Modifiers::SHIFT)) {
                        return EventStatus::Captured;
                    }
                }
                if let Some(target) = self.panel.lfo_popup {
                    let routing = self.params.lfo_patch.patch.routing();
                    let sources = routing.sources_on(target);
                    if let Some(anc) = self.panel.popup_anchor(target) {
                        let fw = self.panel.manifest.face.w as f32;
                        let fh = self.panel.active_h() as f32;
                        if let Some(PopupHit::Dial(lfo_idx)) =
                            hit_popup(anc, &sources, fw, fh, pt[0], pt[1])
                        {
                            let notches = match delta {
                                ScrollDelta::Lines { y, .. } => y,
                                ScrollDelta::Pixels { y, .. } => y / 24.0,
                            };
                            let step = if modifiers.contains(Modifiers::SHIFT) {
                                0.01
                            } else {
                                0.05
                            };
                            if let Some(cur) = self.params.lfo_patch.patch.depth(lfo_idx, target) {
                                let next = (cur + notches * step).clamp(-1.0, 1.0);
                                self.params.lfo_patch.patch.set_depth(lfo_idx, target, next);
                                self.panel.preset_modified = true;
                            }
                            return EventStatus::Captured;
                        }
                    }
                }
                if self.panel.active_drawer == ActiveDrawer::Arp
                    && pt[1] >= self.panel.output_y as f32
                {
                    let notches = match delta {
                        ScrollDelta::Lines { y, .. } => y,
                        ScrollDelta::Pixels { y, .. } => y / 24.0,
                    };
                    let arp_params = self.params.arp_values();
                    let seq = self.ui.arp_watch.read();
                    let model = ArpModel {
                        params: &arp_params,
                        records: &self.arp_records_cache,
                        sequence: seq,
                    };
                    if let Some(act) = on_arp_scroll(
                        &self.panel.arp_ui,
                        &self.panel.arp,
                        &model,
                        pt[0],
                        pt[1],
                        notches,
                    ) {
                        self.apply_arp_action(act);
                        return EventStatus::Captured;
                    }
                }
                if let Some(HitTarget::Knob(idx)) = self.panel.hit_test(pt[0], pt[1]) {
                    let k = &self.panel.manifest.knobs[idx];
                    let id = k.id.clone();
                    let cur = self.params.normalized_by_id(&id);
                    let next = if let Some(det) = &k.det {
                        let raw_y = match delta {
                            ScrollDelta::Lines { y, .. } => y,
                            ScrollDelta::Pixels { y, .. } => y,
                        };
                        if raw_y.abs() < 0.01 {
                            return EventStatus::Captured;
                        }
                        let step = 1.0 / (det.len().saturating_sub(1).max(1) as f32);
                        (cur + raw_y.signum() * step).clamp(0.0, 1.0)
                    } else {
                        let step = match delta {
                            ScrollDelta::Lines { y, .. } => y * 0.04,
                            ScrollDelta::Pixels { y, .. } => y * 0.002,
                        } * if modifiers.contains(Modifiers::SHIFT) {
                            0.25
                        } else {
                            1.0
                        };
                        (cur + step).clamp(0.0, 1.0)
                    };
                    let setter = ParamSetter::new(self.context.as_ref());
                    self.params.begin_gesture(&setter, &id);
                    self.params.set_normalized(&setter, &id, next);
                    self.params.end_gesture(&setter, &id);
                    return EventStatus::Captured;
                }
                EventStatus::Ignored
            }
            _ => EventStatus::Ignored,
        }
    }
}

impl Editor for Ms20Editor {
    fn spawn(
        &self,
        parent: ParentWindowHandle,
        context: Arc<dyn GuiContext>,
    ) -> Box<dyn Any + Send> {
        let parent = Parent(parent);
        let params = Arc::clone(&self.params);
        let ui = Arc::clone(&self.ui);
        let scale =
            f64::from(f32::from_bits(self.scale_bits.load(Ordering::Relaxed)).clamp(0.5, 4.0));
        let theme_index = self.theme_index.clone();
        let (lw, lh) = self.size();
        let handle = Window::open_parented(
            &parent,
            WindowOpenOptions {
                title: String::from("IF-20"),
                size: Size::new(f64::from(lw), f64::from(lh)),
                scale: WindowScalePolicy::ScaleFactor(scale),
            },
            move |window: &mut Window<'_>| {
                Ms20Window::new(window, context, params, ui, scale, theme_index)
            },
        );
        Box::new(EditorHandle(Some(handle)))
    }

    fn size(&self) -> (u32, u32) {
        let face = self.theme_index.load(Ordering::Relaxed);
        let drawer = ActiveDrawer::from_u32(self.params.active_drawer.load(Ordering::Relaxed));
        let open = drawer.is_open();
        let (w, h) = panel_size(
            self.params.editor_width.load(Ordering::Relaxed),
            face,
            drawer,
        );
        self.ui.editor_width.store(w, Ordering::Relaxed);
        self.ui.output_panel_open.store(open, Ordering::Relaxed);
        (w, h)
    }

    fn set_scale_factor(&self, factor: f32) -> bool {
        if factor.is_finite() && (0.5..=4.0).contains(&factor) {
            self.scale_bits.store(factor.to_bits(), Ordering::Relaxed);
            true
        } else {
            false
        }
    }

    fn param_value_changed(&self, _id: &str, _normalized_value: f32) {}
    fn param_modulation_changed(&self, _id: &str, _modulation_offset: f32) {}
    fn param_values_changed(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn losing_focus_lets_go_of_the_lfo_drags_and_the_wheel_works_again() {
        let mut lfo = LfoDrags {
            knob: Some(DragLfoKnob {
                lfo: 1,
                kind: LfoKnobKind::Phase,
                last_y: 10.0,
                travel: 0.3,
            }),
            depth: Some(DragLfoDepth {
                lfo: 2,
                target: LfoModTarget::LpCut,
                last_y: 10.0,
                depth: 0.5,
            }),
        };
        assert!(lfo.held());
        assert!(
            wheel_held_off(false, &lfo, false),
            "a drag holds the wheel off"
        );
        lfo.release();
        assert!(lfo.knob.is_none() && lfo.depth.is_none());
        assert!(!lfo.held());
        assert!(
            !wheel_held_off(false, &lfo, false),
            "the wheel stays held off"
        );
        // Each held alone holds it off too.
        lfo.depth = Some(DragLfoDepth {
            lfo: 0,
            target: LfoModTarget::Pw,
            last_y: 0.0,
            depth: 0.0,
        });
        assert!(wheel_held_off(false, &lfo, false));
        lfo.release();
        assert!(wheel_held_off(true, &lfo, false) && wheel_held_off(false, &lfo, true));
    }

    #[test]
    fn minimum_width_leaves_room_for_host_on_a_768_line_display() {
        for theme in crate::panel::wave4::THEMES {
            for open in [
                ActiveDrawer::Panel,
                ActiveDrawer::Output,
                ActiveDrawer::Arp,
                ActiveDrawer::Lfo,
            ] {
                let face = crate::panel::wave4::theme_index(theme.id);
                let (width, height) = panel_size(0, face, open);
                assert!(height <= 680, "{} {open:?}: {width}x{height}", theme.id);
                assert!(width >= 600);
                if crate::panel::wave4::header(face).native_h.is_some() {
                    assert!(width <= 768, "{} {open:?}: {width}x{height}", theme.id);
                }
                assert_eq!(panel_size(width, face, open), (width, height));
            }
        }
    }

    #[test]
    fn editor_size_tracks_the_current_drawer_without_a_window() {
        let params = Arc::new(Ms20Params::default());
        let ui = Arc::new(SharedUiState::default());
        let editor = Ms20Editor::new(Arc::clone(&params), Arc::clone(&ui));

        assert_eq!(params.active_drawer.load(Ordering::Relaxed), 1);
        assert_eq!(editor.size(), (1480, 871));

        // Stale legacy open state must not override the persisted drawer selection.
        for (drawer, open, height) in [
            (0, false, 525),
            (2, true, 871),
            (3, true, 871),
            (0, false, 525),
            (1, true, 871),
            (99, true, 871),
        ] {
            params.active_drawer.store(drawer, Ordering::Relaxed);
            params.output_panel_open.store(!open, Ordering::Relaxed);
            ui.output_panel_open.store(!open, Ordering::Relaxed);
            assert_eq!(editor.size(), (1480, height), "drawer {drawer}");
            assert_eq!(
                ui.output_panel_open.load(Ordering::Relaxed),
                open,
                "drawer {drawer}"
            );
        }
    }

    #[test]
    fn editor_size_clamps_restored_width_and_updates_shared_state() {
        let params = Arc::new(Ms20Params::default());
        let ui = Arc::new(SharedUiState::default());
        let editor = Ms20Editor::new(Arc::clone(&params), Arc::clone(&ui));
        params.active_drawer.store(0, Ordering::Relaxed);

        for (saved, width, height) in [(800, 960, 340), (1200, 1200, 425), (2500, 2400, 851)] {
            params.editor_width.store(saved, Ordering::Relaxed);
            assert_eq!(editor.size(), (width, height));
            assert_eq!(ui.editor_width.load(Ordering::Relaxed), width);
        }
    }

    #[test]
    fn output_buttons_write_their_normalized_parameters() {
        type ParamWrites = &'static [(&'static str, f32)];
        let cases: &[(&str, ParamWrites)] = &[
            ("mode_mono", &[("poly", 0.0), ("unison", 0.0)]),
            ("mode_poly", &[("unison", 0.0), ("poly", 1.0)]),
            ("mode_unison", &[("poly", 0.0), ("unison", 1.0)]),
            ("prio_low", &[("note_priority", 0.0)]),
            ("prio_last", &[("note_priority", 0.5)]),
            ("prio_high", &[("note_priority", 1.0)]),
            ("st_scatter", &[("doubled", 0.0)]),
            ("st_double", &[("doubled", 1.0)]),
            ("pl_even", &[("placement", 0.0)]),
            ("pl_center", &[("placement", 1.0)]),
        ];
        for &(button, expected) in cases {
            let mut writes = Vec::new();
            assert!(apply_output_button(button, false, |param, norm| {
                writes.push((param, norm));
            }));
            assert_eq!(writes, expected, "{button}");
        }
    }

    #[test]
    fn output_auto_gain_toggles_and_unknown_buttons_do_nothing() {
        for (current, expected) in [(false, 1.0), (true, 0.0)] {
            let mut writes = Vec::new();
            assert!(apply_output_button("auto_gain", current, |param, norm| {
                assert_eq!(param, "auto_gain");
                writes.push(norm);
            }));
            assert_eq!(writes, [expected]);
        }
        assert!(!apply_output_button("unknown", false, |_, _| {
            panic!("unknown button wrote a parameter");
        }));
    }
}
