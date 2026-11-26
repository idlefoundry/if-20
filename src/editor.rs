#![allow(dead_code, clippy::collapsible_match)]
use std::any::Any;
use std::num::NonZeroU32;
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

use crate::panel::{Cable, FaceRect, HitTarget, LedLevels, PanelRenderer};
use crate::params::{Ms20Params, SavedCable};
use crate::presets::{apply_preset, FACTORY_PRESETS};
use crate::SharedUiState;

// Aspect ratio locked to the 2400x778 Blender Cycles master plate.
pub const ASPECT_W: f64 = 2400.0;
pub const ASPECT_H: f64 = 778.0;
pub const DEFAULT_LOGICAL_W: u32 = 1480;
pub const MIN_LOGICAL_W: u32 = 960;
pub const MAX_LOGICAL_W: u32 = 2400;

pub fn height_for_width(w: u32) -> u32 {
    ((f64::from(w) * ASPECT_H / ASPECT_W).round() as u32).max(1)
}

pub fn clamp_width(w: f64) -> u32 {
    (w.round() as i64).clamp(MIN_LOGICAL_W as i64, MAX_LOGICAL_W as i64) as u32
}

pub struct Ms20Editor {
    params: Arc<Ms20Params>,
    ui: Arc<SharedUiState>,
    scale_bits: Arc<std::sync::atomic::AtomicU32>,
}

impl Ms20Editor {
    pub fn new(params: Arc<Ms20Params>, ui: Arc<SharedUiState>) -> Self {
        Self {
            params,
            ui,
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
}

impl PanelSurface {
    fn new(window: &Window<'_>, phys: (u32, u32)) -> Self {
        let inner = match make_target(window) {
            None => {
                eprintln!("[if-20-test] PanelSurface::new: unsupported raw window/display handle");
                None
            }
            Some(t) => catch_unwind(AssertUnwindSafe(|| {
                let ctx = match softbuffer::Context::new(t.clone()) {
                    Ok(c) => c,
                    Err(e) => {
                        eprintln!("[if-20-test] softbuffer::Context::new failed: {e}");
                        return None;
                    }
                };
                let mut surf = match softbuffer::Surface::new(&ctx, t) {
                    Ok(s) => s,
                    Err(e) => {
                        eprintln!("[if-20-test] softbuffer::Surface::new failed: {e}");
                        return None;
                    }
                };
                if let (Some(w), Some(h)) = (NonZeroU32::new(phys.0), NonZeroU32::new(phys.1)) {
                    if let Err(e) = surf.resize(w, h) {
                        eprintln!("[if-20-test] softbuffer::Surface::resize({w}x{h}) failed: {e}");
                    }
                }
                Some((surf, ctx))
            }))
            .ok()
            .flatten(),
        };
        Self { inner, phys }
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

    fn present_dirty(&mut self, panel: &PanelRenderer, dirty: &[FaceRect]) {
        if dirty.is_empty() {
            return;
        }
        let Some((surf, _)) = &mut self.inner else {
            return;
        };
        let (pw, ph) = self.phys;
        let _ = catch_unwind(AssertUnwindSafe(|| {
            if let Ok(mut buf) = surf.buffer_mut() {
                let rects = panel.blit_dirty_to_u32(dirty, &mut buf, pw, ph);
                if rects.is_empty() {
                    return;
                }
                let damage: Vec<softbuffer::Rect> = rects
                    .into_iter()
                    .filter_map(|r| {
                        Some(softbuffer::Rect {
                            x: r[0],
                            y: r[1],
                            width: NonZeroU32::new(r[2])?,
                            height: NonZeroU32::new(r[3])?,
                        })
                    })
                    .collect();
                if !damage.is_empty() {
                    let _ = buf.present_with_damage(&damage);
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
    surface: PanelSurface,
    logical_size: (f64, f64),
    scale: f64,
    cursor: (f64, f64),
    shift: bool,
    drag_knob: Option<DragKnob>,
    drag_resize: Option<DragResize>,
    pending_resize_w: Option<u32>,
    last_click: Option<(Instant, String)>,
    trig_held: bool,
    cables_gen: u64,
}

impl Ms20Window {
    fn new(
        window: &mut Window<'_>,
        context: Arc<dyn GuiContext>,
        params: Arc<Ms20Params>,
        ui: Arc<SharedUiState>,
        initial_scale: f64,
    ) -> Self {
        let scale = initial_scale; // Updated on WindowEvent::Resized
        let persisted_w = params.editor_width.load(Ordering::Relaxed);
        let lw = persisted_w.clamp(MIN_LOGICAL_W, MAX_LOGICAL_W);
        ui.editor_width.store(lw, Ordering::Relaxed);
        let lh = height_for_width(lw);
        let logical_size = (f64::from(lw), f64::from(lh));
        let phys = (
            (logical_size.0 * scale).round() as u32,
            (logical_size.1 * scale).round() as u32,
        );
        let surface = PanelSurface::new(window, phys);
        let mut panel = PanelRenderer::new();
        let cables_gen = params.cables.generation();
        Self::load_cables_into_panel(&params, &mut panel);
        Self {
            context,
            params,
            ui,
            panel,
            surface,
            logical_size,
            scale,
            cursor: (0.0, 0.0),
            shift: false,
            drag_knob: None,
            drag_resize: None,
            pending_resize_w: None,
            last_click: None,
            trig_held: false,
            cables_gen,
        }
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
        Self::load_cables_into_panel(&self.params, &mut self.panel);
        self.cables_gen = self.params.cables.generation();
        self.panel.preset_idx = i;
        self.panel.preset_modified = false;
        self.panel.preset_menu_open = false;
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
        let fy = (ly / self.logical_size.1) as f32 * self.panel.manifest.face.h as f32;
        [fx, fy]
    }

    fn apply_resize(&mut self, window: &mut Window<'_>, new_w: u32) {
        let new_w = new_w.clamp(MIN_LOGICAL_W, MAX_LOGICAL_W);
        let cur_w = self.logical_size.0.round() as u32;
        if new_w == cur_w {
            return;
        }
        let new_h = height_for_width(new_w);
        let prev_w = self.ui.editor_width.swap(new_w, Ordering::Relaxed);
        self.params.editor_width.store(new_w, Ordering::Relaxed);
        if self.context.request_resize() {
            self.logical_size = (f64::from(new_w), f64::from(new_h));
            window.resize(Size::new(self.logical_size.0, self.logical_size.1));
            let pw = (self.logical_size.0 * self.scale).round().max(1.0) as u32;
            let ph = (self.logical_size.1 * self.scale).round().max(1.0) as u32;
            if self.surface.resize((pw, ph)) {
                self.panel.invalidate_all();
            }
        } else {
            self.ui.editor_width.store(prev_w, Ordering::Relaxed);
            self.params.editor_width.store(prev_w, Ordering::Relaxed);
        }
    }
}

impl WindowHandler for Ms20Window {
    fn on_frame(&mut self, window: &mut Window<'_>) {
        if let Some(target_w) = self.pending_resize_w.take() {
            self.apply_resize(window, target_w);
        }

        let pw = (self.logical_size.0 * self.scale).round().max(1.0) as u32;
        let ph = (self.logical_size.1 * self.scale).round().max(1.0) as u32;
        if self.surface.resize((pw, ph)) {
            self.panel.invalidate_all();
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
        let dirty = self
            .panel
            .render_dirty(|id| params.normalized_by_id(id), self.trig_held, leds);
        self.surface.present_dirty(&self.panel, &dirty);
    }

    fn on_event(&mut self, window: &mut Window<'_>, event: Event) -> EventStatus {
        match event {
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
                if ke.state != KeyState::Down {
                    return EventStatus::Ignored;
                }
                match &ke.key {
                    Key::Escape if self.panel.preset_menu_open => {
                        self.panel.preset_menu_open = false;
                        self.panel.preset_hover = None;
                        return EventStatus::Captured;
                    }
                    Key::Escape if self.panel.pending_jack.is_some() => {
                        self.panel.pending_jack = None;
                        return EventStatus::Captured;
                    }
                    Key::Character(s) => {
                        if s.as_str() == "[" {
                            let n = FACTORY_PRESETS.len();
                            let prev = (self.panel.preset_idx + n - 1) % n;
                            self.apply_factory_preset(prev);
                            return EventStatus::Captured;
                        }
                        if s.as_str() == "]" {
                            let next = (self.panel.preset_idx + 1) % FACTORY_PRESETS.len();
                            self.apply_factory_preset(next);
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
                            self.apply_resize(window, w);
                            return EventStatus::Captured;
                        }
                    }
                    _ => {}
                }
                EventStatus::Ignored
            }
            Event::Mouse(MouseEvent::CursorMoved {
                position,
                modifiers,
            }) => {
                self.cursor = (position.x, position.y);
                self.shift = modifiers.contains(Modifiers::SHIFT);
                if let Some(grip) = &self.drag_resize {
                    // Use both horizontal and vertical motion so dragging diagonally feels locked 1:1
                    let w_from_x = position.x + grip.offset_x;
                    let w_from_y = (position.y + grip.offset_y) * (ASPECT_W / ASPECT_H);
                    let target_w = clamp_width(w_from_x.max(w_from_y));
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
                if let Some((from, _)) = self.panel.pending_jack {
                    self.panel.pending_jack = Some((from, self.to_face_px(position.x, position.y)));
                    return EventStatus::Captured;
                }
                let pt = self.to_face_px(position.x, position.y);
                let hit = self.panel.hit_test(pt[0], pt[1]);
                self.panel.preset_hover = match hit {
                    Some(
                        t @ (HitTarget::PresetPrev
                        | HitTarget::PresetToggle
                        | HitTarget::PresetNext
                        | HitTarget::PresetItem(_)
                        | HitTarget::PresetClearCables),
                    ) => Some(t),
                    _ => None,
                };
                window.set_mouse_cursor(match hit {
                    Some(HitTarget::ResizeGrip) => MouseCursor::NwseResize,
                    Some(_) => MouseCursor::Hand,
                    None => MouseCursor::Default,
                });
                EventStatus::Captured
            }
            Event::Mouse(MouseEvent::ButtonPressed {
                button: MouseButton::Left,
                modifiers,
            }) => {
                self.shift = modifiers.contains(Modifiers::SHIFT);
                let pt = self.to_face_px(self.cursor.0, self.cursor.1);
                let hit = self.panel.hit_test(pt[0], pt[1]);
                if self.panel.preset_menu_open
                    && !matches!(
                        hit,
                        Some(
                            HitTarget::PresetPrev
                                | HitTarget::PresetToggle
                                | HitTarget::PresetNext
                                | HitTarget::PresetItem(_)
                                | HitTarget::PresetClearCables
                        )
                    )
                {
                    self.panel.preset_menu_open = false;
                    self.panel.preset_hover = None;
                    return EventStatus::Captured;
                }
                match hit {
                    Some(HitTarget::PresetPrev) => {
                        let n = FACTORY_PRESETS.len();
                        let prev = (self.panel.preset_idx + n - 1) % n;
                        self.apply_factory_preset(prev);
                        EventStatus::Captured
                    }
                    Some(HitTarget::PresetNext) => {
                        let next = (self.panel.preset_idx + 1) % FACTORY_PRESETS.len();
                        self.apply_factory_preset(next);
                        EventStatus::Captured
                    }
                    Some(HitTarget::PresetToggle) => {
                        self.panel.preset_menu_open = !self.panel.preset_menu_open;
                        EventStatus::Captured
                    }
                    Some(HitTarget::PresetItem(idx)) => {
                        self.apply_factory_preset(idx);
                        EventStatus::Captured
                    }
                    Some(HitTarget::PresetClearCables) => {
                        self.panel.cables.clear();
                        self.panel.pending_jack = None;
                        self.save_panel_cables();
                                self.panel.preset_modified = true;
                        self.panel.preset_modified = true;
                        self.panel.preset_menu_open = false;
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
                ..
            }) => {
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
            Event::Mouse(MouseEvent::ButtonReleased {
                button: MouseButton::Left,
                ..
            }) => {
                if self.drag_resize.take().is_some() {
                    window.set_mouse_cursor(MouseCursor::Default);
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
                if self.trig_held {
                    self.trig_held = false;
                    self.ui.trig_button.store(false, Ordering::Relaxed);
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
                let pt = self.to_face_px(self.cursor.0, self.cursor.1);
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
        let (lw, lh) = self.size();
        let handle = Window::open_parented(
            &parent,
            WindowOpenOptions {
                title: String::from("IF-20 test"),
                size: Size::new(f64::from(lw), f64::from(lh)),
                scale: WindowScalePolicy::ScaleFactor(scale),
            },
            move |window: &mut Window<'_>| Ms20Window::new(window, context, params, ui, scale),
        );
        Box::new(EditorHandle(Some(handle)))
    }

    fn size(&self) -> (u32, u32) {
        let w = self
            .params
            .editor_width
            .load(Ordering::Relaxed)
            .clamp(MIN_LOGICAL_W, MAX_LOGICAL_W);
        self.ui.editor_width.store(w, Ordering::Relaxed);
        (w, height_for_width(w))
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
