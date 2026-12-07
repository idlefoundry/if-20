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
use crate::panel::TypedPopover;
use crate::presets::FACTORY_PRESETS;
use crate::settings_card::{Effect, MacroView, Outcome};
use crate::typed_entry::{EntryKey, KeyOutcome, TypedEntry};
use crate::user_presets::list_user_presets;
use nih_plug::prelude::ParamSetter;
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
    /// The wheel being dragged (0: PITCH, 1: MOD).
    pub wheel_drag: Option<usize>,
    /// When the wheels were last stepped (the PITCH wheel's spring).
    pub wheel_tick: Option<std::time::Instant>,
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
            wheel_drag: None,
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
        }
        self.refresh_card();
    }

    /// Escape in the settings card: back a page, or closed (an armed macro disarmed).
    pub(super) fn settings_escape(&mut self) {
        if self.settings_card.back() {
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
        let Some(m) = self.wave5.armed else {
            return false;
        };
        let b = self.panel.preset_menu_bounds();
        if pt[0] >= b[0] && pt[0] <= b[2] && pt[1] >= b[1] && pt[1] <= b[3] {
            return false;
        }
        let Some(target) = self.panel.modulatable_target_at(pt[0], pt[1]) else {
            return false;
        };
        if !macros::assignable(target) {
            return false;
        }
        let patch = &self.params.macro_patch.patch;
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
        self.panel.preset_modified = true;
        self.flash(msg.to_uppercase());
        self.refresh_card();
        true
    }

    /// The scroll wheel over a knob assigned to the armed macro: its depth. True when taken.
    pub(super) fn macro_scroll(&mut self, pt: [f32; 2], notches: f32, fine: bool) -> bool {
        let Some(m) = self.wave5.armed else {
            return false;
        };
        let Some(target) = self.panel.modulatable_target_at(pt[0], pt[1]) else {
            return false;
        };
        let patch = &self.params.macro_patch.patch;
        let Some(cur) = patch.depth(m, target) else {
            return false;
        };
        let next = (cur + depth_step(notches, fine)).clamp(-1.0, 1.0);
        patch.set_depth(m, target, next);
        self.panel.preset_modified = true;
        self.flash(
            format!(
                "MACRO {}: {} {:+.0} %",
                m + 1,
                target.short_name(),
                next * 100.0
            )
            .to_uppercase(),
        );
        self.refresh_card();
        true
    }

    /// The dragged wheel to the pointer's height `fy` (face pixels), and on to the audio thread.
    pub(super) fn drag_wheel_to(&mut self, fy: f32) {
        let Some(w) = self.wave5.wheel_drag else {
            return;
        };
        let rect = crate::output_panel::wheel_rects(&self.panel.output.manifest.bar)[w];
        let v = crate::output_panel::wheel_value(w, rect, fy);
        self.set_wheel(w, v);
    }

    fn set_wheel(&mut self, w: usize, v: f32) {
        self.panel.wheels[w] = v;
        let slot = if w == 0 {
            &self.ui.ui_bend
        } else {
            &self.ui.ui_mod
        };
        slot.store(v.to_bits(), std::sync::atomic::Ordering::Relaxed);
    }

    /// Once a frame: the released PITCH wheel springs back.
    fn step_wheels(&mut self) {
        let now = std::time::Instant::now();
        let dt = self
            .wave5
            .wheel_tick
            .replace(now)
            .map_or(0.0, |t| now.duration_since(t).as_secs_f32().min(0.1));
        if self.wave5.wheel_drag != Some(0) && self.panel.wheels[0] != 0.0 {
            let v = spring_step(self.panel.wheels[0], dt);
            self.set_wheel(0, v);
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
        let before = self.wave5.update.scene();
        self.wave5.update.tick();
        if self.panel.settings_open && self.wave5.update.scene() != before {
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
        if self.panel.settings_open && self.settings_card.page == crate::settings_card::Page::Macros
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

#[cfg(test)]
mod tests {
    use super::*;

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
