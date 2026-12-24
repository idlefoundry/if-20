//! The editor's share of the CA-72's P2 parity (a child of `editor.rs`, so it reaches the
//! window's state): the settings card's pages and what they hand back (COPY SOUND and PASTE
//! SOUND, the update check, the agents' permission, the macros' assignment), What's New on the
//! first frame after an update, and the desktop application's agents answered a few at a time
//! each frame. Everything here runs on the editor's thread; the clipboard's tools run on a
//! thread of their own so a slow one never stalls a frame, and nothing here touches the audio
//! thread but through the parameters.

use super::Ms20Window;
use crate::agent;
use crate::macros;
use crate::output_panel::ActiveDrawer;
use crate::panel::{PanelRenderer, TypedPopover};
use crate::presets::FACTORY_PRESETS;
use crate::settings_card::{Effect, MacroRelease, MacroView, Outcome};
use crate::typed_entry::{EntryKey, KeyOutcome, TypedEntry};
use crate::user_presets::list_user_presets;
use nih_plug::prelude::{Param, ParamSetter};
use std::sync::mpsc;

/// What a clipboard job finished with.
pub(super) enum ClipDone {
    Copied(Result<(), String>),
    Pasted(Result<String, String>),
}

/// The editor's Wave 5 state.
pub(super) struct Wave5 {
    /// The update check (its button is the card's UPDATES line).
    pub update: plugin_kit_update::Update,
    /// The macro armed for assignment from the MACROS page.
    pub armed: Option<usize>,
    /// A clipboard job under way.
    pub clip: Option<mpsc::Receiver<ClipDone>>,
    /// Whether What's New has been looked for since the editor opened.
    pub whats_new_checked: bool,
    /// The desktop application's agents' server, while allowed.
    pub agents: Option<plugin_kit_agent::server::Server>,
    /// The PITCH and MOD wheels.
    pub wheels: Wheels,
    /// When the wheels were last stepped (the PITCH wheel's spring).
    pub wheel_tick: Option<std::time::Instant>,
}

/// A macro's parameter id.
fn macro_id(m: usize) -> String {
    format!("macro{}", m + 1)
}

impl Wave5 {
    /// The macro a click or scroll on the panel assigns to: the armed one, and only while the
    /// settings card that armed it is showing.
    pub(super) fn assigning(&self, panel: &PanelRenderer) -> Option<usize> {
        self.armed
            .filter(|_| panel.preset_menu_open && panel.settings_open)
    }

    /// A rail tab's drawer takes over: the settings card closes with the old drawer, so the
    /// macro armed on its MACROS page is disarmed too (no click or scroll on the new drawer
    /// reaches an assignment the card no longer shows).
    pub(super) fn open_drawer(&mut self, panel: &mut PanelRenderer, drawer: ActiveDrawer) {
        self.armed = None;
        panel.open_drawer(drawer);
    }
}

/// An armed macro's click at `pt`: the knob under it assigned at the default depth, or
/// unassigned if it was. The status line's message when the click was taken.
fn macro_toggle(
    wave5: &Wave5,
    panel: &PanelRenderer,
    patch: &macros::MacroPatch,
    pt: [f32; 2],
) -> Option<String> {
    let m = wave5.assigning(panel)?;
    let b = panel.preset_menu_bounds();
    if pt[0] >= b[0] && pt[0] <= b[2] && pt[1] >= b[1] && pt[1] <= b[3] {
        return None;
    }
    let target = panel
        .modulatable_target_at(pt[0], pt[1])
        .filter(|t| macros::assignable(*t))?;
    let msg = if patch.depth(m, target).is_some() {
        patch.remove(m, target);
        format!("MACRO {}: {} REMOVED", m + 1, target.short_name())
    } else {
        match patch.assign(m, target, macros::DEFAULT_DEPTH) {
            Ok(()) => format!(
                "MACRO {}: {} {:+.0} %",
                m + 1,
                target.short_name(),
                macros::DEFAULT_DEPTH * 100.0
            ),
            Err(_) => format!("MACRO {}: FULL", m + 1),
        }
    };
    Some(msg.to_uppercase())
}

/// The armed macro's depth on the knob at `pt` moved by `step`, if it is assigned there. The
/// status line's message when the scroll was taken.
fn macro_depth(
    wave5: &Wave5,
    panel: &PanelRenderer,
    patch: &macros::MacroPatch,
    pt: [f32; 2],
    step: f32,
) -> Option<String> {
    let m = wave5.assigning(panel)?;
    let target = panel.modulatable_target_at(pt[0], pt[1])?;
    let next = (patch.depth(m, target)? + step).clamp(-1.0, 1.0);
    patch.set_depth(m, target, next);
    Some(
        format!(
            "MACRO {}: {} {:+.0} %",
            m + 1,
            target.short_name(),
            next * 100.0
        )
        .to_uppercase(),
    )
}

/// The editor's PITCH (0, -1..1) and MOD (1, 0..1) wheels, and the one being dragged. Every
/// change goes straight to the audio thread ([`crate::SharedUiState::ui_bend`], `ui_mod`). A
/// dragged PITCH wheel takes the shared bend whoever had it; once let go, its spring (and the
/// editor's close) writes only while this editor's last write is still the latest, so neither
/// undoes a MIDI bend that came after it nor another editor's drag.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wheels {
    pub value: [f32; 2],
    pub drag: Option<usize>,
    pub on_keys: bool,
    /// This editor's last PITCH write ([`crate::BendSlot`]'s token), while it is the latest one
    /// this editor knows of; `None` once someone else wrote.
    pub bend_token: Option<u64>,
}

impl Wheels {
    /// Wheel `w` to `v`, and on to the audio thread.
    pub fn set(&mut self, w: usize, v: f32, ui: &crate::SharedUiState) {
        let v = if v.is_finite() { v } else { 0.0 };
        let v = if w == 0 {
            v.clamp(-1.0, 1.0)
        } else {
            v.clamp(0.0, 1.0)
        };
        self.value[w] = v;
        if w == 0 {
            self.bend_token = Some(ui.ui_bend.claim(v));
        } else {
            ui.ui_mod
                .store(v.to_bits(), std::sync::atomic::Ordering::Relaxed);
        }
    }

    /// The released PITCH wheel to `v`: shown, and written only while this editor's last write
    /// is still the latest (a MIDI bend or another editor since keeps its own).
    fn follow(&mut self, v: f32, ui: &crate::SharedUiState) {
        self.value[0] = v;
        self.bend_token = self
            .bend_token
            .and_then(|token| ui.ui_bend.write_if_latest(token, v));
    }

    /// The mouse let go (or the window lost the focus mid-drag): no wheel is held, so the PITCH
    /// wheel's spring takes it back from the next frame.
    pub fn release(&mut self) {
        self.drag = None;
    }

    /// `dt` seconds of the released PITCH wheel's spring. True when it moved.
    pub fn step(&mut self, dt: f32, ui: &crate::SharedUiState) -> bool {
        if self.drag == Some(0) || self.value[0] == 0.0 {
            return false;
        }
        self.follow(spring_step(self.value[0], dt), ui);
        true
    }

    /// The editor closing: no frame will run the spring again, so the PITCH wheel goes to its
    /// centre at once, if this editor is still the bend's latest writer (the MOD wheel stays
    /// where it was left, as on the hardware).
    pub fn close(&mut self, ui: &crate::SharedUiState) {
        self.drag = None;
        if self.value[0] != 0.0 {
            self.follow(0.0, ui);
        }
    }
}

/// The IF-20 as the update check knows it.
pub(super) const APP: plugin_kit_update::App = plugin_kit_update::App {
    name: "IF-20",
    version: env!("CARGO_PKG_VERSION"),
    repository: "https://github.com/idlefoundry/if-20",
};

impl Wave5 {
    pub fn new() -> Self {
        Self {
            update: plugin_kit_update::Update::new(APP),
            armed: None,
            clip: None,
            whats_new_checked: false,
            agents: None,
            wheels: Wheels::default(),
            wheel_tick: None,
        }
    }
}

/// Whether this editor belongs to the desktop application (agents only ever listen there).
fn desktop_app() -> bool {
    #[cfg(feature = "standalone-production")]
    {
        plugin_kit_standalone::AppHandle::current().is_some()
    }
    #[cfg(not(feature = "standalone-production"))]
    {
        false
    }
}

/// The scroll wheel's turn as knobs take it: the other way round when `reverse` (SETTINGS >
/// SCROLL: REVERSED).
pub fn knob_delta(delta: baseview::ScrollDelta, reverse: bool) -> baseview::ScrollDelta {
    use baseview::ScrollDelta::{Lines, Pixels};
    if !reverse {
        return delta;
    }
    match delta {
        Lines { x, y } => Lines { x: -x, y: -y },
        Pixels { x, y } => Pixels { x: -x, y: -y },
    }
}

/// The PITCH wheel's spring: how long it takes to fall to about a third of the way back.
pub const SPRING_SECS: f32 = 0.06;

/// The released PITCH wheel `dt` seconds on: it eases back to its centre (exponentially, so it
/// never overshoots), and sits exactly at it once within a hair.
pub fn spring_step(v: f32, dt: f32) -> f32 {
    if !v.is_finite() {
        return 0.0;
    }
    let next = v * (-dt.max(0.0) / SPRING_SECS).exp();
    if next.abs() < 0.002 {
        0.0
    } else {
        next
    }
}

/// The depth a scroll notch moves an armed macro's assignment by (a fine step with Shift).
pub fn depth_step(notches: f32, fine: bool) -> f32 {
    notches * if fine { 0.01 } else { 0.05 }
}

impl Ms20Window {
    /// Re-reads what the settings card shows (its page, the update check, the macros) into the
    /// panel.
    pub(super) fn refresh_card(&mut self) {
        let scene = self.wave5.update.scene();
        self.settings_card.update_line = (scene.text, scene.button);
        self.settings_card.macros = MacroView::of(
            &self.params.macro_patch.patch,
            self.params.macro_targets(),
            self.wave5.armed,
        );
        let map = &self.params.midi_map;
        let (ccs, armed) = (map.assignments(), map.armed());
        for m in 0..crate::macros::MACROS {
            let learn = crate::midi_learn::learnable_index(&macro_id(m));
            self.settings_card.macros.cc[m] = learn
                .and_then(|l| ccs[l])
                .map(|c| format!("CC {} CH {}", c.cc, u32::from(c.channel) + 1));
            if learn.is_some() && learn == armed {
                self.settings_card.macros.learning = Some(m);
            }
        }
        self.settings_card.read_performance(&self.params);
        let rows = self.settings_card.panel_rows();
        let title = self.settings_card.page.title();
        if rows != self.panel.settings_rows || title != self.panel.settings_title {
            self.panel.settings_rows = rows;
            self.panel.settings_title = title;
        }
    }

    /// Carries out what a line of the card handed back.
    pub(super) fn apply_card_outcome(&mut self, outcome: Outcome) {
        if let Some(msg) = outcome.flash {
            self.flash(msg);
        }
        match outcome.effect {
            None => {}
            Some(Effect::AdjustExpression(i, amount)) => self.adjust_expression(i, amount),
            Some(Effect::ToggleBypass) => {
                let setter = ParamSetter::new(self.context.as_ref());
                let p = &self.params.bypass;
                setter.begin_set_parameter(p);
                setter.set_parameter(p, !p.value());
                setter.end_set_parameter(p);
            }
            Some(Effect::CopySound) => self.copy_sound(),
            Some(Effect::PasteSound) => self.paste_sound(),
            Some(Effect::Update) => self.wave5.update.press(),
            Some(Effect::Agents(allow)) => self.set_agents(allow),
            Some(Effect::ArmMacro(m)) => self.wave5.armed = m,
            Some(Effect::ClearMacro(m)) => {
                for (t, _) in self.params.macro_patch.patch.assignments(m) {
                    self.params.macro_patch.patch.remove(m, t);
                }
                self.panel.preset_modified = true;
            }
            Some(Effect::SetMacro(m, v)) => {
                let setter = ParamSetter::new(self.context.as_ref());
                let id = macro_id(m);
                self.params.begin_gesture(&setter, &id);
                self.params.set_normalized(&setter, &id, v);
                self.params.end_gesture(&setter, &id);
                self.panel.preset_modified = true;
            }
            Some(Effect::LearnMacro(m)) => {
                if let Some(learn) = crate::midi_learn::learnable_index(&macro_id(m)) {
                    let map = &self.params.midi_map;
                    if map.armed() == Some(learn) {
                        map.cancel();
                    } else {
                        map.arm(learn);
                    }
                    self.sync_midi_state();
                }
            }
            Some(Effect::ForgetMacroCc(m)) => {
                if let Some(learn) = crate::midi_learn::learnable_index(&macro_id(m)) {
                    let map = &self.params.midi_map;
                    map.remove(learn);
                    if map.armed() == Some(learn) {
                        map.cancel();
                    }
                    self.sync_midi_state();
                }
            }
        }
        self.refresh_card();
    }

    pub(super) fn adjust_expression(&mut self, index: usize, amount: f32) {
        let Some(&(p, step)) = self.params.expression_controls().get(index) else {
            return;
        };
        let setter = ParamSetter::new(self.context.as_ref());
        setter.begin_set_parameter(p);
        setter.set_parameter_normalized(
            p,
            p.preview_normalized(p.unmodulated_plain_value() + amount * step),
        );
        setter.end_set_parameter(p);
    }

    /// Escape in the settings card: back a page, or closed (an armed macro disarmed).
    pub(super) fn settings_escape(&mut self) {
        self.cancel_macro_press();
        let went_back = self.settings_card.back();
        self.end_dropped_macro_gesture();
        if went_back {
            self.wave5.armed = None;
            self.refresh_card();
            return;
        }
        self.wave5.armed = None;
        self.panel.settings_open = false;
        self.panel.preset_hover = None;
    }

    /// The patch on the clipboard as text, a TOML preset (`sound.rs`).
    fn copy_sound(&mut self) {
        if self.wave5.clip.is_some() {
            return;
        }
        let name = match &self.panel.active_user {
            Some(u) => u.name.clone(),
            None => FACTORY_PRESETS
                .get(self.panel.preset_idx)
                .map(|p| p.name.to_string())
                .unwrap_or_else(|| "IF-20 Sound".into()),
        };
        let name = if self.panel.preset_modified {
            format!("{name} (edited)")
        } else {
            name
        };
        let text = match crate::sound::copy_text(&self.params, &name) {
            Ok(t) => t,
            Err(e) => {
                self.flash(format!("COPY FAILED: {e}").to_uppercase());
                return;
            }
        };
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(ClipDone::Copied(crate::clipboard::copy(&text)));
        });
        self.wave5.clip = Some(rx);
        self.flash("COPYING SOUND...");
    }

    /// Reads the clipboard on a thread; [`Self::poll_wave5`] applies what it read.
    fn paste_sound(&mut self) {
        if self.wave5.clip.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(ClipDone::Pasted(crate::clipboard::paste()));
        });
        self.wave5.clip = Some(rx);
        self.flash("PASTING SOUND...");
    }

    /// Applies pasted text as the patch when it is a sound; anything else is refused whole,
    /// with the reason in the preset display, and nothing changes.
    pub(super) fn apply_pasted(&mut self, text: &str) {
        match crate::sound::parse(text) {
            Ok(preset) => {
                let setter = ParamSetter::new(self.context.as_ref());
                crate::user_presets::apply_user_preset(&preset, &self.params, &setter);
                self.ui.request_preset_reset();
                Self::load_cables_into_panel(&self.params, &mut self.panel);
                self.cables_gen = self.params.cables.generation();
                self.panel.active_user = None;
                self.panel.preset_modified = true;
                self.flash(format!("PASTED: {}", preset.name).to_uppercase());
            }
            Err(why) => self.flash(format!("NOT A SOUND: {why}").to_uppercase()),
        }
    }

    /// Starts or stops listening for agents (the desktop application only).
    fn set_agents(&mut self, allow: bool) {
        if !allow {
            if let Some(server) = self.wave5.agents.take() {
                server.shutdown();
            }
            return;
        }
        if self.wave5.agents.is_some() || !desktop_app() {
            return;
        }
        let id = plugin_kit_agent::server::own_id("standalone");
        match plugin_kit_agent::server::Server::start_in(
            &agent::dir(),
            "standalone",
            &id,
            agent::config(),
        ) {
            Ok(server) => self.wave5.agents = Some(server),
            Err(e) => {
                nih_plug::nih_log!("IF-20 agents: {e}");
                self.flash("AGENTS UNAVAILABLE ON THIS SYSTEM");
            }
        }
    }

    /// An armed macro's click on the panel: the knob under `pt` assigned to it (or unassigned,
    /// if it was). True when the click was taken.
    pub(super) fn macro_click(&mut self, pt: [f32; 2]) -> bool {
        let Some(msg) = macro_toggle(&self.wave5, &self.panel, &self.params.macro_patch.patch, pt)
        else {
            return false;
        };
        self.panel.preset_modified = true;
        self.flash(msg);
        self.refresh_card();
        true
    }

    /// The scroll wheel over a knob assigned to the armed macro: its depth. True when taken.
    pub(super) fn macro_scroll(&mut self, pt: [f32; 2], notches: f32, fine: bool) -> bool {
        let Some(msg) = macro_depth(
            &self.wave5,
            &self.panel,
            &self.params.macro_patch.patch,
            pt,
            depth_step(notches, fine),
        ) else {
            return false;
        };
        self.panel.preset_modified = true;
        self.flash(msg);
        self.refresh_card();
        true
    }

    /// The dragged wheel to the pointer's height `fy` (face pixels), and on to the audio thread.
    pub(super) fn drag_wheel_to(&mut self, fy: f32) {
        let Some(w) = self.wave5.wheels.drag else {
            return;
        };
        let rect = if self.wave5.wheels.on_keys {
            crate::panel::wave4::key_wheels(self.panel.output_y as f32)[w]
        } else {
            crate::output_panel::wheel_rects(&self.panel.output.manifest.bar)[w]
        };
        let v = crate::output_panel::wheel_value(w, rect, fy);
        self.wave5.wheels.set(w, v, &self.ui);
        self.panel.wheels = self.wave5.wheels.value;
    }

    /// Focus lost, or the editor closing (`closing`): any wheel held is let go, and on closing
    /// the PITCH wheel is centred at once (no frame will run its spring); a typed value still
    /// open is left unset.
    pub(super) fn release_wave5_controls(&mut self, closing: bool) {
        self.cancel_macro_press();
        let was_typing = let_go(&mut self.wave5.wheels, &mut self.typing, closing, &self.ui);
        self.panel.wheels = self.wave5.wheels.value;
        if was_typing {
            self.close_typing();
        }
    }

    /// A press on settings line `row` at `x` (face pixels): held by the card, if it is a
    /// macro's line (a click arms it on release, a drag sets its value).
    pub(super) fn macro_press(&mut self, row: usize, x: f32) -> bool {
        self.settings_card.macro_press(row, x)
    }

    /// The held macro line dragged to `x` (face pixels; finely with `fine`).
    pub(super) fn macro_drag_to(&mut self, x: f32, fine: bool) {
        let Some(step) = self.settings_card.macro_drag(x, fine) else {
            return;
        };
        let setter = ParamSetter::new(self.context.as_ref());
        let id = macro_id(step.m);
        if step.begins {
            self.params.begin_gesture(&setter, &id);
        }
        self.params.set_normalized(&setter, &id, step.value);
        self.panel.preset_modified = true;
        self.flash(format!("MACRO {}: {:.0} %", step.m + 1, step.value * 100.0));
        self.refresh_card();
    }

    /// The held macro line let go: a click arms the macro, a drag ends its gesture. Whether a
    /// line was held.
    pub(super) fn macro_release(&mut self) -> bool {
        match self.settings_card.macro_release() {
            MacroRelease::Nothing => false,
            MacroRelease::Click(outcome) => {
                self.apply_card_outcome(outcome);
                true
            }
            MacroRelease::DragEnded(m) => {
                let setter = ParamSetter::new(self.context.as_ref());
                self.params.end_gesture(&setter, &macro_id(m));
                true
            }
        }
    }

    /// Drops a held macro line without its click (Escape, the card going back or closing, the
    /// focus lost), ending its drag's gesture if it had begun.
    pub(super) fn cancel_macro_press(&mut self) {
        if let Some(m) = self.settings_card.cancel_macro_press() {
            let setter = ParamSetter::new(self.context.as_ref());
            self.params.end_gesture(&setter, &macro_id(m));
        }
    }

    /// Ends the host gesture of a macro drag the card dropped on its own (its page changed
    /// while the line was held).
    pub(super) fn end_dropped_macro_gesture(&mut self) {
        if let Some(m) = self.settings_card.take_dropped_gesture() {
            let setter = ParamSetter::new(self.context.as_ref());
            self.params.end_gesture(&setter, &macro_id(m));
        }
    }

    /// Once a frame: the released PITCH wheel springs back.
    fn step_wheels(&mut self) {
        let now = std::time::Instant::now();
        let dt = self
            .wave5
            .wheel_tick
            .replace(now)
            .map_or(0.0, |t| now.duration_since(t).as_secs_f32().min(0.1));
        if self.wave5.wheels.step(dt, &self.ui) {
            self.panel.wheels = self.wave5.wheels.value;
        }
    }

    /// The HI half of the QUALITY toggle: HI, then ULTRA, then back to HI.
    pub(super) fn click_quality_hi(&mut self) {
        if self.params.quality_ultra.value() {
            self.set_ultra(false);
            self.set_quality(true);
            self.flash("QUALITY: HI");
        } else if self.params.quality_hi.value() {
            self.set_ultra(true);
            self.flash("QUALITY: ULTRA (4X FILTER, BOUNCES TOO)");
        } else {
            self.set_quality(true);
        }
    }

    pub(super) fn set_ultra(&mut self, on: bool) {
        if self.params.quality_ultra.value() == on {
            return;
        }
        let setter = ParamSetter::new(self.context.as_ref());
        self.params.begin_gesture(&setter, "quality_ultra");
        self.params
            .set_normalized(&setter, "quality_ultra", if on { 1.0 } else { 0.0 });
        self.params.end_gesture(&setter, "quality_ultra");
        self.panel.preset_modified = true;
    }

    /// Ctrl-click (Cmd-click) on knob `idx`: its typed-value popover.
    pub(super) fn open_typing(&mut self, idx: usize) {
        let Some(k) = self.panel.manifest.knobs.get(idx) else {
            return;
        };
        let (id, name, pos) = (k.id.clone(), k.name.clone(), k.pos);
        let Some(entry) = TypedEntry::open(&self.params, &id, &name) else {
            return;
        };
        let (name, text) = entry.shown();
        self.panel.typed_popover = Some(TypedPopover {
            cx: pos[0],
            cy: pos[1],
            name,
            text,
        });
        self.typing = Some(entry);
        self.last_click = None;
        self.panel.invalidate_all();
    }

    /// Closes the typed-value popover, the knob as it was.
    pub(super) fn close_typing(&mut self) {
        self.typing = None;
        self.panel.typed_popover = None;
        self.panel.invalidate_all();
    }

    /// One key into the typed value: Enter sets it (one gesture), Escape cancels.
    pub(super) fn typed_key(&mut self, key: EntryKey) {
        let Some(entry) = self.typing.as_mut() else {
            return;
        };
        match entry.key(&self.params, key) {
            KeyOutcome::Typing => {
                let (_, text) = entry.shown();
                if let Some(pop) = self.panel.typed_popover.as_mut() {
                    pop.text = text;
                }
                self.panel.invalidate_all();
            }
            KeyOutcome::Cancelled => self.close_typing(),
            KeyOutcome::Refused(why) => self.flash(why),
            KeyOutcome::Commit(v) => {
                let (id, name) = (entry.id.clone(), entry.name.clone());
                let setter = ParamSetter::new(self.context.as_ref());
                self.params.begin_gesture(&setter, &id);
                self.params.set_normalized(&setter, &id, v);
                self.params.end_gesture(&setter, &id);
                self.panel.preset_modified = true;
                let shown = self.params.text_by_id(&id, v).unwrap_or_default();
                self.close_typing();
                self.flash(format!("{name}: {shown}").to_uppercase());
            }
        }
    }

    /// Once a frame: What's New after an update, the update check, a finished clipboard job,
    /// and the agents' requests.
    pub(super) fn poll_wave5(&mut self) {
        if !self.wave5.whats_new_checked {
            self.wave5.whats_new_checked = true;
            if let Some(notes) = crate::settings::settings_path()
                .and_then(|p| crate::settings::claim_whats_new(&p, crate::whats_new::VERSION))
            {
                if !notes.releases.is_empty() {
                    self.open_settings();
                    self.settings_card.show_notes(notes);
                    self.refresh_card();
                }
            }
            if self.settings_card.agents_allowed() {
                self.set_agents(true);
            }
        }
        self.step_wheels();
        let before = self.panel.settings_open.then(|| self.wave5.update.scene());
        self.wave5.update.tick();
        if before.is_some_and(|scene| self.wave5.update.scene() != scene) {
            self.refresh_card();
        }
        if let Some(rx) = &self.wave5.clip {
            match rx.try_recv() {
                Ok(done) => {
                    self.wave5.clip = None;
                    match done {
                        ClipDone::Copied(Ok(())) => self.flash("SOUND COPIED"),
                        ClipDone::Copied(Err(e)) => {
                            self.flash(format!("COPY FAILED: {e}").to_uppercase())
                        }
                        ClipDone::Pasted(Ok(text)) => self.apply_pasted(&text),
                        ClipDone::Pasted(Err(e)) => {
                            self.flash(format!("PASTE FAILED: {e}").to_uppercase())
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => self.wave5.clip = None,
            }
        }
        if self.panel.settings_open
            && (self.settings_card.page == crate::settings_card::Page::Macros
                || self.settings_card.animated()
                    && (self.settings_card.page == crate::settings_card::Page::Expression
                        || self.settings_card.page == crate::settings_card::Page::Main
                            && self.settings_card.bypass_changed(&self.params)))
        {
            self.refresh_card();
        }
        self.answer_agents();
    }

    /// At most [`agent::PER_FRAME`] of the agents' requests.
    fn answer_agents(&mut self) {
        let Some(inbox) = self.wave5.agents.as_ref().map(|s| s.inbox().clone()) else {
            return;
        };
        for _ in 0..agent::PER_FRAME {
            let Some(job) = inbox.take() else { break };
            let reply = agent::dispatch(&job.method, &job.params, &mut EditorHost { w: self });
            job.answer(reply);
        }
    }
}

/// The editor as the agents' [`agent::Host`].
struct EditorHost<'a> {
    w: &'a mut Ms20Window,
}

impl agent::Host for EditorHost<'_> {
    fn params(&self) -> &crate::params::Ms20Params {
        &self.w.params
    }

    fn set(&mut self, id: &str, normalized: f32) {
        let setter = ParamSetter::new(self.w.context.as_ref());
        self.w.params.begin_gesture(&setter, id);
        self.w.params.set_normalized(&setter, id, normalized);
        self.w.params.end_gesture(&setter, id);
        self.w.panel.preset_modified = true;
    }

    fn presets(&self) -> Vec<(String, &'static str)> {
        FACTORY_PRESETS
            .iter()
            .map(|p| (p.name.to_string(), "factory"))
            .chain(list_user_presets().into_iter().map(|u| (u.name, "user")))
            .collect()
    }

    fn load_preset(&mut self, name: &str) -> Result<String, String> {
        if let Some(i) = FACTORY_PRESETS
            .iter()
            .position(|p| p.name.eq_ignore_ascii_case(name))
        {
            self.w.apply_factory_preset(i);
            return Ok(FACTORY_PRESETS[i].name.to_string());
        }
        self.w.refresh_user_presets();
        let idx = self
            .w
            .panel
            .user_presets
            .iter()
            .position(|u| u.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| format!("no preset named `{name}`"))?;
        let shown = self.w.panel.user_presets[idx].name.clone();
        self.w.apply_user_preset_at(idx);
        Ok(shown)
    }
}

/// What losing focus (or closing, `closing`) lets go of: a wheel held is released (and, closing,
/// PITCH is centred at once), and a value being typed is cancelled, the knob as it was. Whether
/// a value was being typed.
pub(super) fn let_go(
    wheels: &mut Wheels,
    typing: &mut Option<TypedEntry>,
    closing: bool,
    ui: &crate::SharedUiState,
) -> bool {
    wheels.release();
    if closing {
        wheels.close(ui);
    }
    typing.take().is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opening_arp_disarms_a_macro_so_no_hidden_click_or_scroll_assigns() {
        use crate::lfo::LfoModTarget::LpCut;
        let mut panel = PanelRenderer::new();
        let patch = macros::MacroPatch::new();
        let mut wave5 = Wave5::new();
        // CUTOFF stays on the main panel above every drawer.
        let knob = panel.anchor_for_target(LpCut).expect("CUTOFF");
        let pt = [knob.cx, knob.cy];
        // MACRO 1 armed on the MACROS page: a click assigns, a scroll sets the depth, a
        // second click removes.
        panel.preset_menu_open = true;
        panel.settings_open = true;
        wave5.armed = Some(0);
        assert!(macro_toggle(&wave5, &panel, &patch, pt).is_some());
        assert_eq!(patch.depth(0, LpCut), Some(macros::DEFAULT_DEPTH));
        assert!(macro_depth(&wave5, &panel, &patch, pt, 0.05).is_some());
        assert_eq!(patch.depth(0, LpCut), Some(macros::DEFAULT_DEPTH + 0.05));
        assert!(macro_toggle(&wave5, &panel, &patch, pt).is_some());
        assert_eq!(patch.depth(0, LpCut), None);

        // ARP from the rail: the card closes with the old drawer, and the macro is disarmed.
        wave5.open_drawer(&mut panel, ActiveDrawer::Arp);
        assert_eq!(panel.active_drawer, ActiveDrawer::Arp);
        assert!(!panel.preset_menu_open && !panel.settings_open);
        assert_eq!(wave5.armed, None);
        assert_eq!(wave5.assigning(&panel), None);
        // The knob is still under the pointer, but neither a click nor a scroll reaches it.
        assert_eq!(panel.modulatable_target_at(pt[0], pt[1]), Some(LpCut));
        assert_eq!(macro_toggle(&wave5, &panel, &patch, pt), None);
        assert_eq!(patch.depth(0, LpCut), None, "a hidden click assigned");
        patch.assign(0, LpCut, 0.4).expect("assign");
        assert_eq!(macro_depth(&wave5, &panel, &patch, pt, 0.05), None);
        assert_eq!(macro_toggle(&wave5, &panel, &patch, pt), None);
        assert_eq!(
            patch.depth(0, LpCut),
            Some(0.4),
            "a hidden scroll or click moved it"
        );
        // Even an arm left behind assigns nothing while no card shows it.
        wave5.armed = Some(0);
        assert_eq!(wave5.assigning(&panel), None);
        assert_eq!(macro_toggle(&wave5, &panel, &patch, pt), None);
        assert_eq!(macro_depth(&wave5, &panel, &patch, pt, -0.05), None);
        assert_eq!(patch.depth(0, LpCut), Some(0.4));
    }

    #[test]
    fn losing_focus_cancels_a_typed_value_and_lets_go_of_the_wheel() {
        let ui = crate::SharedUiState::default();
        let params = crate::params::Ms20Params::default();
        let before = params.normalized_by_id("lp_cut");
        let mut typing = TypedEntry::open(&params, "lp_cut", "Cutoff");
        if let Some(e) = typing.as_mut() {
            e.key(&params, EntryKey::Text("0".into()));
        }
        let mut wheels = Wheels {
            drag: Some(0),
            ..Wheels::default()
        };
        wheels.set(0, 0.8, &ui);
        assert!(
            let_go(&mut wheels, &mut typing, false, &ui),
            "it was typing"
        );
        assert!(typing.is_none(), "the typed value was not cancelled");
        assert_eq!(params.normalized_by_id("lp_cut"), before, "the knob moved");
        assert_eq!(wheels.drag, None);
        // Not closing: the spring brings PITCH home on the frames that follow.
        assert_eq!(ui.ui_bend.bend(), 0.8);
        // Closing: centred at once; nothing was being typed now.
        assert!(!let_go(&mut wheels, &mut typing, true, &ui));
        assert_eq!(ui.ui_bend.bend(), 0.0);
    }

    #[test]
    fn the_pitch_wheel_never_stays_bent_when_the_editor_loses_focus_or_closes() {
        use std::sync::atomic::Ordering;
        let ui = crate::SharedUiState::default();
        let bend = |ui: &crate::SharedUiState| ui.ui_bend.bend();
        let wheel = |ui: &crate::SharedUiState| f32::from_bits(ui.ui_mod.load(Ordering::Relaxed));

        // Focus lost mid-drag: let go, and the spring brings it home on the frames that follow.
        let mut w = Wheels {
            drag: Some(0),
            ..Wheels::default()
        };
        w.set(0, 0.9, &ui);
        w.set(1, 0.6, &ui);
        assert!(!w.step(1.0 / 60.0, &ui), "held: no spring");
        assert_eq!(bend(&ui), 0.9);
        w.release();
        let mut frames = 0;
        while w.step(1.0 / 60.0, &ui) {
            frames += 1;
            assert!(frames < 120);
        }
        assert_eq!(bend(&ui), 0.0);
        assert_eq!(wheel(&ui), 0.6, "the MOD wheel stays");

        // Closed mid-drag: centred at once, no frame needed.
        let mut w = Wheels {
            drag: Some(0),
            ..Wheels::default()
        };
        w.set(0, -0.7, &ui);
        w.close(&ui);
        assert_eq!(w.drag, None);
        assert_eq!(bend(&ui), 0.0);
        assert_eq!(w.value[0], 0.0);

        // Closed mid-spring: centred at once too.
        let mut w = Wheels::default();
        w.set(0, 0.5, &ui);
        w.step(0.01, &ui);
        assert!(bend(&ui) > 0.0);
        w.close(&ui);
        assert_eq!(bend(&ui), 0.0);

        // Closing with the wheel already centred writes nothing (a MIDI bend is not undone).
        ui.ui_bend.midi(0.0);
        let mut w = Wheels::default();
        w.close(&ui);
        assert_eq!(bend(&ui), 0.0);
        // Out-of-range and non-finite values are held within the wheel's range.
        w.set(0, 7.0, &ui);
        assert_eq!(bend(&ui), 1.0);
        w.set(1, f32::NAN, &ui);
        assert_eq!(wheel(&ui), 0.0);
    }

    #[test]
    fn a_stale_editor_never_undoes_a_newer_midi_bend_or_another_editor_s_drag() {
        let ui = crate::SharedUiState::default();
        // (a) Let go at 0.8; a MIDI bend arrives mid-spring (the audio thread writes it).
        let mut w = Wheels {
            drag: Some(0),
            ..Wheels::default()
        };
        w.set(0, 0.8, &ui);
        w.release();
        assert!(w.step(1.0 / 60.0, &ui));
        assert!(
            ui.ui_bend.bend() < 0.8 && ui.ui_bend.bend() > 0.0,
            "springing"
        );
        ui.ui_bend.midi(-0.3);
        // The spring still shows on the wheel but no longer writes; closing writes nothing.
        let mut frames = 0;
        while w.step(1.0 / 60.0, &ui) {
            frames += 1;
            assert!(frames < 120);
        }
        assert_eq!(w.value[0], 0.0, "the wheel itself is home");
        assert_eq!(ui.ui_bend.bend(), -0.3, "the spring undid the MIDI bend");
        let mut w = Wheels {
            drag: Some(0),
            ..Wheels::default()
        };
        w.set(0, 0.6, &ui);
        w.release();
        w.step(1.0 / 60.0, &ui);
        ui.ui_bend.midi(0.25);
        w.close(&ui);
        assert_eq!(ui.ui_bend.bend(), 0.25, "the close undid the MIDI bend");

        // (b) An old editor let go and is closing; a reopened one is already dragging.
        let mut old = Wheels {
            drag: Some(0),
            ..Wheels::default()
        };
        old.set(0, -0.9, &ui);
        old.release();
        let mut new = Wheels {
            drag: Some(0),
            ..Wheels::default()
        };
        new.set(0, 0.4, &ui);
        assert!(old.step(1.0 / 60.0, &ui));
        assert_eq!(
            ui.ui_bend.bend(),
            0.4,
            "the old spring wrote over the new drag"
        );
        old.close(&ui);
        assert_eq!(ui.ui_bend.bend(), 0.4, "the old close zeroed the new drag");
        // The new editor, still the latest writer, springs and closes as before.
        new.release();
        new.step(1.0 / 60.0, &ui);
        assert!(ui.ui_bend.bend() < 0.4);
        new.close(&ui);
        assert_eq!(ui.ui_bend.bend(), 0.0);
        // A new drag always takes the bend, whoever had it.
        ui.ui_bend.midi(0.7);
        new.drag = Some(0);
        new.set(0, -0.2, &ui);
        assert_eq!(ui.ui_bend.bend(), -0.2);
    }

    #[test]
    fn the_depth_steps_are_the_lfos_and_the_update_check_is_the_if_20_s() {
        assert_eq!(depth_step(1.0, false), 0.05);
        assert_eq!(depth_step(-2.0, true), -0.02);
        use baseview::ScrollDelta::{Lines, Pixels};
        assert!(matches!(knob_delta(Lines { x: 0.0, y: 1.0 }, false), Lines { y, .. } if y == 1.0));
        assert!(matches!(knob_delta(Lines { x: 0.0, y: 1.0 }, true), Lines { y, .. } if y == -1.0));
        assert!(
            matches!(knob_delta(Pixels { x: 2.0, y: -3.0 }, true), Pixels { x, y } if x == -2.0 && y == 3.0)
        );
        assert_eq!(APP.name, "IF-20");
        // The PITCH wheel's spring: back towards the centre, never past it, then exactly there.
        let mut v = 1.0f32;
        let mut frames = 0;
        while v != 0.0 {
            let next = spring_step(v, 1.0 / 60.0);
            assert!(next >= 0.0 && next < v, "{next} after {v}");
            v = next;
            frames += 1;
            assert!(frames < 60, "still {v} after a second");
        }
        assert!(frames > 3, "it snapped rather than eased: {frames} frames");
        assert_eq!(spring_step(-0.5, 0.0), -0.5);
        assert!(spring_step(-0.5, 0.02) > -0.5);
        assert_eq!(spring_step(f32::NAN, 0.01), 0.0);
        assert!(APP.repository.ends_with("/if-20"));
        let scene = plugin_kit_update::Update::with(
            APP,
            plugin_kit_update::fake::no_curl,
            plugin_kit_update::fake::no_browser,
        )
        .scene();
        assert!(scene.text.contains(env!("CARGO_PKG_VERSION")));
    }
}
