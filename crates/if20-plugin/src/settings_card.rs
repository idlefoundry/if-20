//! What the editor's settings card shows and does, apart from drawing it. The card is opened
//! from the preset menu's SETTINGS chip, in the preset menu's footprint and style (nothing of
//! the panel's artwork changes); clicking a line takes its next choice, right clicking its
//! previous one. It has pages, as the CA-72's settings drawer has sections:
//!
//! - **SETTINGS**: the THEME (the skin pack), the SCROLL direction, COPY SOUND and PASTE SOUND
//!   (the patch as text on the clipboard, `sound.rs`), MACROS, WHAT'S NEW, the update check
//!   and, in the desktop application, AGENTS (`agent.rs`) and AUDIO & MIDI.
//! - **AUDIO & MIDI** (the desktop application only): its devices, and what is running.
//! - **MACROS**: each macro's value and the knobs it moves. Clicking a macro arms it: the next
//!   knob clicked on the panel is assigned to it (or unassigned, if it was), and the scroll
//!   wheel over an assigned knob sets its depth. Dragging a macro's line sideways, or scrolling
//!   over it, sets the macro's value (Shift: finely). Right clicking a macro arms MIDI Learn for
//!   it, as right clicking a knob does (Shift: forgets its controller); Alt and right click
//!   clears what it moves.
//! - **WHAT'S NEW**: this release's highlights (`whats_new.rs`), a page at a time.
//!
//! The scroll direction, the agents' permission and the theme are kept in the computer's
//! `settings.toml`. What needs the editor (the clipboard, the parameters, the update check, the
//! agents' server) the card hands back as an [`Effect`].

use crate::lfo::LfoModTarget;
use crate::macros::{MacroPatch, MACROS};
use crate::output_panel::SettingsRow;
use crate::settings::{self, Settings};
use crate::skins::{self, Discovery, Skin};
use crate::whats_new::Notes;

/// The card's pages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Main,
    #[cfg(feature = "standalone-production")]
    AudioMidi,
    Macros,
    Expression,
    WhatsNew,
}

impl Page {
    /// The card's heading on this page.
    pub fn title(self) -> &'static str {
        match self {
            Page::Main => "SETTINGS   CLICK: NEXT   RIGHT CLICK: PREVIOUS   ESC: CLOSE",
            #[cfg(feature = "standalone-production")]
            Page::AudioMidi => "AUDIO & MIDI   CLICK: NEXT   RIGHT CLICK: PREVIOUS   ESC: CLOSE",
            Page::Macros => "MACROS  CLICK: ARM  DRAG: VALUE  RIGHT: LEARN  ALT+RIGHT: CLEAR",
            Page::Expression => "MIDI EXPRESSION   CLICK +   RIGHT CLICK -   SHIFT + SCROLL: FINE",
            Page::WhatsNew => "WHAT'S NEW   ESC: CLOSE",
        }
    }
}

/// What a line of the card changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowAction {
    /// The skin pack.
    Theme,
    /// The scroll wheel's direction.
    Scroll,
    CopySound,
    PasteSound,
    /// Opens a page.
    Open(Page),
    /// The update check's button.
    Update,
    /// Whether agents may operate the desktop application.
    Agents,
    /// Arms (click) a macro for assignment, or MIDI Learn for it (right click); its value
    /// dragged or scrolled.
    Macro(usize),
    Expression(usize),
    Bypass,
    /// The next (or previous) page of What's New.
    NotesPage,
    /// One of the desktop application's audio or MIDI settings.
    #[cfg(feature = "standalone-production")]
    Device(crate::standalone_settings::Setting),
}

/// What the editor does for a line the card cannot carry out alone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effect {
    CopySound,
    PasteSound,
    /// The update check's button pressed.
    Update,
    /// The agents' permission changed (to this).
    Agents(bool),
    /// A macro armed for assignment (`None`: disarmed).
    ArmMacro(Option<usize>),
    /// A macro's assignments cleared.
    ClearMacro(usize),
    /// A macro set to this value (0..1), as one gesture.
    SetMacro(usize, f32),
    AdjustExpression(usize, f32),
    ToggleBypass,
    /// MIDI Learn armed for a macro (or disarmed, if it was).
    LearnMacro(usize),
    /// A macro's MIDI controller forgotten.
    ForgetMacroCc(usize),
}

/// What a click on a line did: what to flash in the preset display, and what the editor does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    pub flash: Option<String>,
    pub effect: Option<Effect>,
}

/// What the macros page shows (the editor's parameters, read as it opens or redraws).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MacroView {
    /// Each macro's value, 0..1.
    pub values: [f32; MACROS],
    /// Each macro's knobs and depths.
    pub assigns: [Vec<(LfoModTarget, f32)>; MACROS],
    /// The macro armed for assignment.
    pub armed: Option<usize>,
    /// Each macro's MIDI controller, as the editor shows one (`CC 74 CH 1`).
    pub cc: [Option<String>; MACROS],
    /// The macro MIDI Learn is armed for.
    pub learning: Option<usize>,
}

/// The pointer travel, in face pixels, that drags a macro from 0 to 100 % (ten times that with
/// Shift).
pub const MACRO_DRAG_PX: f32 = 300.0;

/// The pointer travel, in face pixels, that turns a press on a macro's line into a drag.
pub const MACRO_DRAG_SLOP: f32 = 3.0;

/// A macro's line held on the MACROS page.
#[derive(Clone, Copy, Debug, PartialEq)]
struct MacroPress {
    row: usize,
    m: usize,
    /// Where the press was (face pixels across) and the macro's value then.
    x0: f32,
    start: f32,
    /// Whether it has moved far enough to be a drag (its gesture begun).
    moved: bool,
}

/// A held macro line dragged: the macro, its new value, and whether this is the drag's first
/// step (its gesture begins).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MacroDragStep {
    pub m: usize,
    pub value: f32,
    pub begins: bool,
}

/// What letting go of a held macro line did.
#[derive(Clone, Debug, PartialEq)]
pub enum MacroRelease {
    /// No line was held (or the press was dropped: the page changed, Escape, the card closed).
    Nothing,
    /// A click: the line's action.
    Click(Outcome),
    /// The end of a drag of this macro (its gesture ends).
    DragEnded(usize),
}

/// A macro's value dragged `dx` face pixels from `start` (finely with `fine`), within 0..1.
pub fn macro_drag_value(start: f32, dx: f32, fine: bool) -> f32 {
    let per_px = if fine { 0.1 } else { 1.0 } / MACRO_DRAG_PX;
    let v = start + dx * per_px;
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        start.clamp(0.0, 1.0)
    }
}

impl MacroView {
    pub fn of(patch: &MacroPatch, values: [f32; MACROS], armed: Option<usize>) -> Self {
        Self {
            values,
            assigns: std::array::from_fn(|m| patch.assignments(m)),
            armed,
            ..Self::default()
        }
    }
}

/// The lines What's New shows a page.
pub const NOTES_PER_PAGE: usize = crate::output_panel::MENU_ROWS - 2;

/// The width, in characters, of a What's New line.
pub const NOTES_WIDTH: usize = 64;

/// The settings card's model.
pub struct SettingsCard {
    pub settings: Settings,
    pub discovery: Discovery,
    /// The skin the editor draws with (the built-in one when the chosen one cannot be used).
    pub skin: Skin,
    /// The page shown.
    pub page: Page,
    /// The update check's line (the editor's check, as its scene: text and button).
    pub update_line: (String, String),
    /// The macros' page's contents.
    pub macros: MacroView,
    expression: [String; crate::params::WAVE3_IDS.len()],
    bypass: bool,
    /// A macro's line held down (a click arms it on release, a drag sets its value); dropped
    /// whenever the page changes or the card goes back or closes, so a release never lands on
    /// another page's line.
    pressed: Option<MacroPress>,
    /// A dragged macro whose press was dropped by the card itself (a page change, BACK): its
    /// host gesture is still open, for the editor to end ([`take_dropped_gesture`]).
    ///
    /// [`take_dropped_gesture`]: Self::take_dropped_gesture
    dropped_gesture: Option<usize>,
    /// What's New's notes and the page shown.
    pub notes: Option<Notes>,
    pub notes_page: usize,
    /// Where settings are written (`None`: the computer's own, [`settings::settings_path`]).
    path: Option<std::path::PathBuf>,
}

impl SettingsCard {
    /// The computer's settings and skin packs, and why the chosen skin is not the one used (it is
    /// missing or broken: the built-in look is drawn instead), or why the settings file could not
    /// be read.
    pub fn load() -> (Self, Option<String>) {
        let (s, err) = settings::load();
        Self::with(s, err, skins::discover(), None)
    }

    /// [`load`](Self::load) of a given settings file and skins folder.
    pub fn load_from(
        settings_file: &std::path::Path,
        skins_dir: &std::path::Path,
    ) -> (Self, Option<String>) {
        let (s, err) = settings::load_from(settings_file);
        Self::with(
            s,
            err,
            {
                let mut d = skins::discover_in(skins_dir);
                d.add_panels();
                d
            },
            Some(settings_file.to_path_buf()),
        )
    }

    fn with(
        settings: Settings,
        err: Option<String>,
        discovery: Discovery,
        path: Option<std::path::PathBuf>,
    ) -> (Self, Option<String>) {
        let (skin, why) = discovery.resolve(settings.skin());
        let card = Self {
            settings,
            discovery,
            skin,
            page: Page::Main,
            update_line: (String::new(), "CHECK FOR UPDATES".into()),
            macros: MacroView::default(),
            expression: Default::default(),
            bypass: false,
            pressed: None,
            dropped_gesture: None,
            notes: None,
            notes_page: 0,
            path,
        };
        (card, why.or(err))
    }

    /// The skin's ink (`None`: the built-in amber).
    pub fn accent(&self) -> Option<[u8; 3]> {
        self.skin.accent
    }

    /// Whether the scroll wheel turns knobs the other way round.
    pub fn reverse_scroll(&self) -> bool {
        self.settings.input.reverse_scroll
    }

    /// Whether agents may operate the desktop application.
    pub fn agents_allowed(&self) -> bool {
        self.settings.agents.allow
    }

    /// Opens What's New on `notes` (the editor's first frame after an update, or the WHAT'S NEW
    /// line).
    pub fn show_notes(&mut self, notes: Notes) {
        self.notes = Some(notes);
        self.notes_page = 0;
        self.page = Page::WhatsNew;
    }

    fn notes_lines(&self) -> Vec<(String, String)> {
        self.notes
            .as_ref()
            .map(|n| n.lines(NOTES_WIDTH))
            .unwrap_or_default()
    }

    fn notes_pages(&self) -> usize {
        self.notes_lines().len().div_ceil(NOTES_PER_PAGE).max(1)
    }

    /// The card's lines and what each changes (`None`: information only).
    pub fn rows(&self) -> Vec<(SettingsRow, Option<RowAction>)> {
        match self.page {
            Page::Main => self.main_rows(),
            #[cfg(feature = "standalone-production")]
            Page::AudioMidi => self.audio_rows(),
            Page::Macros => self.macro_rows(),
            Page::Expression => {
                let mut rows = vec![back()];
                for (i, value) in self.expression.iter().enumerate() {
                    let label = crate::params::WAVE3_IDS[i].replace('_', " ").to_uppercase();
                    rows.push(act(&label, value.clone(), RowAction::Expression(i)));
                }
                rows
            }
            Page::WhatsNew => self.notes_rows(),
        }
    }

    fn main_rows(&self) -> Vec<(SettingsRow, Option<RowAction>)> {
        let mut rows = vec![act(
            "THEME",
            self.skin.name.to_uppercase(),
            RowAction::Theme,
        )];
        let n = self.discovery.skins.len();
        rows.push(info(
            "",
            format!(
                "{n} SKIN{} INSTALLED{}",
                if n == 1 { "" } else { "S" },
                if self.discovery.rejected.is_empty() {
                    String::new()
                } else {
                    format!(", {} UNUSABLE", self.discovery.rejected.len())
                }
            ),
        ));
        rows.push(act(
            "SCROLL",
            if self.reverse_scroll() {
                "REVERSED (NATURAL)"
            } else {
                "STANDARD"
            }
            .into(),
            RowAction::Scroll,
        ));
        rows.push(act(
            "COPY SOUND",
            "TO THE CLIPBOARD".into(),
            RowAction::CopySound,
        ));
        rows.push(act(
            "PASTE SOUND",
            "FROM THE CLIPBOARD".into(),
            RowAction::PasteSound,
        ));
        rows.push(act("MACROS", "OPEN".into(), RowAction::Open(Page::Macros)));
        rows.push(act(
            "WHAT'S NEW",
            format!("IF-20 {}", crate::whats_new::VERSION),
            RowAction::Open(Page::WhatsNew),
        ));
        let (text, button) = &self.update_line;
        rows.push(act(
            "UPDATES",
            if text.is_empty() {
                ascii(button)
            } else {
                format!("{}: {}", ascii(button), ascii(text))
            },
            RowAction::Update,
        ));
        #[cfg(feature = "standalone-production")]
        if plugin_kit_standalone::AppHandle::current().is_some() {
            rows.push(act(
                "AGENTS",
                if self.agents_allowed() {
                    "ALLOWED (MCP: IF20-MCP)"
                } else {
                    "OFF"
                }
                .into(),
                RowAction::Agents,
            ));
            rows.push(act(
                "AUDIO & MIDI",
                "OPEN".into(),
                RowAction::Open(Page::AudioMidi),
            ));
        }
        if self.animated() {
            rows.push(act(
                "MIDI EXPRESSION",
                "OPEN".into(),
                RowAction::Open(Page::Expression),
            ));
            rows.push(act(
                "BYPASS",
                if self.bypass { "ON" } else { "OFF" }.into(),
                RowAction::Bypass,
            ));
        }
        rows
    }

    pub(crate) fn animated(&self) -> bool {
        crate::panel::wave4::THEMES
            .iter()
            .any(|t| t.id == self.skin.id)
    }

    pub(crate) fn bypass_changed(&self, params: &crate::params::Ms20Params) -> bool {
        self.bypass != params.bypass.value()
    }

    /// Refresh bypass and the current expression page from the instrument.
    pub fn read_performance(&mut self, params: &crate::params::Ms20Params) {
        self.bypass = params.bypass.value();
        if self.page == Page::Expression {
            self.expression = params
                .expression_controls()
                .map(|(p, _)| p.to_string().to_uppercase());
        }
    }

    #[cfg(feature = "standalone-production")]
    fn audio_rows(&self) -> Vec<(SettingsRow, Option<RowAction>)> {
        let mut rows = vec![back()];
        if let Some(app) = plugin_kit_standalone::AppHandle::current() {
            use crate::standalone_settings as ss;
            let snap = app.snapshot();
            for setting in ss::Setting::ALL {
                rows.push(act(
                    &setting.name().to_uppercase(),
                    ss::value_label(setting, &snap.config, &snap.devices).to_uppercase(),
                    RowAction::Device(setting),
                ));
            }
            let state = ss::summary_lines(&snap);
            if let Some(first) = state.first() {
                rows.push(info("STATUS", first.to_uppercase()));
            }
        }
        rows
    }

    fn macro_rows(&self) -> Vec<(SettingsRow, Option<RowAction>)> {
        let mut rows = vec![back()];
        let v = &self.macros;
        for m in 0..MACROS {
            let pct = (v.values[m].clamp(0.0, 1.0) * 100.0).round();
            let moves = if v.assigns[m].is_empty() {
                "NOTHING ASSIGNED".to_string()
            } else {
                v.assigns[m]
                    .iter()
                    .map(|(t, d)| format!("{} {:+.0}", t.short_name(), d * 100.0))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let armed = if v.learning == Some(m) {
                "MOVE A CONTROLLER  "
            } else if v.armed == Some(m) {
                "CLICK A KNOB  "
            } else {
                ""
            };
            let cc = v.cc[m]
                .as_deref()
                .map_or(String::new(), |c| format!("  [{c}]"));
            rows.push(act(
                &format!("MACRO {}", m + 1),
                format!("{armed}{pct:.0} %  {}{cc}", moves.to_uppercase()),
                RowAction::Macro(m),
            ));
        }
        rows.push(info(
            "",
            "SCROLL OVER AN ASSIGNED KNOB: DEPTH (ARMED)".into(),
        ));
        rows.push(info(
            "",
            "SCROLL OR DRAG A MACRO: VALUE   SHIFT+RIGHT: FORGET CC".into(),
        ));
        rows
    }

    fn notes_rows(&self) -> Vec<(SettingsRow, Option<RowAction>)> {
        let mut rows = vec![back()];
        let lines = self.notes_lines();
        if lines.is_empty() {
            rows.push(info("", "NO NOTES FOR THIS VERSION".into()));
            return rows;
        }
        let pages = self.notes_pages();
        let page = self.notes_page.min(pages - 1);
        for (label, text) in lines
            .into_iter()
            .skip(page * NOTES_PER_PAGE)
            .take(NOTES_PER_PAGE)
        {
            rows.push(info(&label, text));
        }
        if pages > 1 {
            rows.push(act(
                "PAGE",
                format!("{} OF {pages}", page + 1),
                RowAction::NotesPage,
            ));
        }
        rows
    }

    /// The card's lines as the panel draws them.
    pub fn panel_rows(&self) -> Vec<SettingsRow> {
        self.rows().into_iter().map(|(r, _)| r).collect()
    }

    /// Takes line `row`'s next (`step` 1) or previous (-1) choice.
    pub fn activate(&mut self, row: usize, step: i32) -> Outcome {
        let Some(action) = self.rows().get(row).and_then(|r| r.1) else {
            return Outcome::default();
        };
        let flash = |s: String| Outcome {
            flash: Some(s),
            effect: None,
        };
        let effect = |e: Effect| Outcome {
            flash: None,
            effect: Some(e),
        };
        match action {
            RowAction::Theme => flash(self.step_theme(step as isize)),
            RowAction::Scroll => {
                let saved = self.toggle_scroll();
                flash(format!(
                    "SCROLL: {}{}",
                    if self.reverse_scroll() {
                        "REVERSED"
                    } else {
                        "STANDARD"
                    },
                    if saved { "" } else { " (NOT SAVED)" }
                ))
            }
            RowAction::Expression(i) => effect(Effect::AdjustExpression(i, step as f32)),
            RowAction::Bypass => effect(Effect::ToggleBypass),
            RowAction::CopySound => effect(Effect::CopySound),
            RowAction::PasteSound => effect(Effect::PasteSound),
            RowAction::Update => effect(Effect::Update),
            RowAction::Agents => {
                let saved = self.toggle_agents();
                Outcome {
                    flash: Some(format!(
                        "AGENTS: {}{}",
                        if self.agents_allowed() {
                            "ALLOWED"
                        } else {
                            "OFF"
                        },
                        if saved { "" } else { " (NOT SAVED)" }
                    )),
                    effect: Some(Effect::Agents(self.agents_allowed())),
                }
            }
            RowAction::Open(page) => {
                let leaving_macros = self.page == Page::Macros && page != Page::Macros;
                if page != self.page {
                    self.drop_press();
                }
                self.page = page;
                if page == Page::WhatsNew {
                    self.notes = Some(crate::whats_new::current());
                    self.notes_page = 0;
                }
                if leaving_macros && self.macros.armed.take().is_some() {
                    return effect(Effect::ArmMacro(None));
                }
                Outcome::default()
            }
            RowAction::Macro(m) => {
                if step < 0 {
                    return self.macro_learn(m);
                }
                let armed = if self.macros.armed == Some(m) {
                    None
                } else {
                    Some(m)
                };
                self.macros.armed = armed;
                Outcome {
                    flash: Some(match armed {
                        Some(m) => format!("MACRO {}: CLICK A KNOB TO ASSIGN", m + 1),
                        None => "MACRO ASSIGN: DONE".into(),
                    }),
                    effect: Some(Effect::ArmMacro(armed)),
                }
            }
            RowAction::NotesPage => {
                let pages = self.notes_pages() as i64;
                self.notes_page =
                    (self.notes_page as i64 + i64::from(step)).rem_euclid(pages) as usize;
                Outcome::default()
            }
            #[cfg(feature = "standalone-production")]
            RowAction::Device(setting) => {
                let Some(app) = plugin_kit_standalone::AppHandle::current() else {
                    return Outcome::default();
                };
                let snap = app.snapshot();
                let next =
                    crate::standalone_settings::step(setting, &snap.config, &snap.devices, step);
                flash(match app.apply(next) {
                    Ok(()) => format!("{}: OK", setting.name().to_uppercase()),
                    Err(e) => format!("NOT APPLIED: {e}").to_uppercase(),
                })
            }
        }
    }

    /// Escape: back to the first page from another (true), or nothing to go back to (false:
    /// the card closes).
    /// The macro line `row` is (on the MACROS page).
    pub fn macro_at(&self, row: usize) -> Option<usize> {
        match self.rows().get(row)?.1? {
            RowAction::Macro(m) => Some(m),
            _ => None,
        }
    }

    /// A right click on macro line `row`: MIDI Learn armed (or disarmed) for it, its controller
    /// forgotten with `shift`, what it moves cleared with `alt`. `None`: not a macro line.
    pub fn macro_right_click(&mut self, row: usize, shift: bool, alt: bool) -> Option<Outcome> {
        let m = self.macro_at(row)?;
        Some(if alt {
            Outcome {
                flash: Some(format!("MACRO {} CLEARED", m + 1)),
                effect: Some(Effect::ClearMacro(m)),
            }
        } else if shift {
            Outcome {
                flash: Some(format!("MACRO {}: MIDI CONTROLLER FORGOTTEN", m + 1)),
                effect: Some(Effect::ForgetMacroCc(m)),
            }
        } else {
            self.macro_learn(m)
        })
    }

    fn macro_learn(&self, m: usize) -> Outcome {
        Outcome {
            flash: Some(if self.macros.learning == Some(m) {
                "MIDI LEARN: CANCELLED".into()
            } else {
                format!("MACRO {}: MOVE A MIDI CONTROLLER", m + 1)
            }),
            effect: Some(Effect::LearnMacro(m)),
        }
    }

    /// The scroll wheel over macro line `row`: its value `notches` steps on (5 % each, 1 %
    /// with `fine`). `None`: not a macro line, or a macro line is held (its drag's gesture is
    /// open).
    pub fn macro_scroll(&self, row: usize, notches: f32, fine: bool) -> Option<Outcome> {
        // A held line's drag owns the macro's host gesture: no second one inside it.
        if self.pressed.is_some() {
            return None;
        }
        let m = self.macro_at(row)?;
        let step = notches * if fine { 0.01 } else { 0.05 };
        let v = (self.macros.values[m] + if step.is_finite() { step } else { 0.0 }).clamp(0.0, 1.0);
        Some(Outcome {
            flash: Some(format!("MACRO {}: {:.0} %", m + 1, v * 100.0)),
            effect: Some(Effect::SetMacro(m, v)),
        })
    }

    /// A press on line `row` at `x` (face pixels): held, if it is a macro's line.
    pub fn macro_press(&mut self, row: usize, x: f32) -> bool {
        let Some(m) = self.macro_at(row) else {
            return false;
        };
        self.pressed = Some(MacroPress {
            row,
            m,
            x0: x,
            start: self.macros.values[m].clamp(0.0, 1.0),
            moved: false,
        });
        true
    }

    /// Whether a macro's line is held.
    pub fn macro_held(&self) -> bool {
        self.pressed.is_some()
    }

    /// The held macro line dragged to `x` (finely with `fine`): its new value, once the pointer
    /// has moved past [`MACRO_DRAG_SLOP`].
    pub fn macro_drag(&mut self, x: f32, fine: bool) -> Option<MacroDragStep> {
        let p = self.pressed.as_mut()?;
        let dx = x - p.x0;
        let begins = !p.moved;
        if begins && dx.abs() < MACRO_DRAG_SLOP {
            return None;
        }
        p.moved = true;
        let value = macro_drag_value(p.start, dx, fine);
        let m = p.m;
        self.macros.values[m] = value;
        Some(MacroDragStep { m, value, begins })
    }

    /// The held macro line let go: a click (it never moved, and it is still that macro's line
    /// on this page) takes the line's action; a drag ends.
    pub fn macro_release(&mut self) -> MacroRelease {
        let Some(p) = self.pressed.take() else {
            return MacroRelease::Nothing;
        };
        if p.moved {
            return MacroRelease::DragEnded(p.m);
        }
        if self.macro_at(p.row) != Some(p.m) {
            return MacroRelease::Nothing;
        }
        MacroRelease::Click(self.activate(p.row, 1))
    }

    /// Drops a held macro line without its click (Escape, the page changing, the card closing):
    /// the macro whose drag gesture must end, if it had begun.
    pub fn cancel_macro_press(&mut self) -> Option<usize> {
        let held = self.pressed.take().filter(|p| p.moved).map(|p| p.m);
        held.or(self.dropped_gesture.take())
    }

    /// The macro whose drag the card dropped on its own (a page change, BACK) with its host
    /// gesture still open: taken once, for the editor to end it.
    pub fn take_dropped_gesture(&mut self) -> Option<usize> {
        self.dropped_gesture.take()
    }

    /// Drops the held macro line (the page is changing); a drag's gesture is kept for
    /// [`take_dropped_gesture`](Self::take_dropped_gesture).
    fn drop_press(&mut self) {
        if let Some(p) = self.pressed.take() {
            if p.moved {
                self.dropped_gesture = Some(p.m);
            }
        }
    }

    pub fn back(&mut self) -> bool {
        self.drop_press();
        if self.page == Page::Main {
            return false;
        }
        self.page = Page::Main;
        true
    }

    /// Changes only what `change` touches in the settings file as it is now (never writing this
    /// card's older copy of the rest over another editor's newer choices), then takes the file's
    /// settings as this card's own. False when it could not be written (the card still shows the
    /// change).
    fn update(&mut self, change: impl Fn(&mut Settings)) -> bool {
        let written = match &self.path {
            Some(p) => settings::update_at(p, &change),
            None => settings::update(&change),
        };
        match written {
            Ok(s) => {
                self.settings = s;
                true
            }
            Err(_) => {
                change(&mut self.settings);
                false
            }
        }
    }

    /// Flips the scroll direction, from the file as it is now (another card may have flipped it
    /// since this one read it), not from this card's copy. Whether it was saved.
    fn toggle_scroll(&mut self) -> bool {
        self.update(|s| s.input.reverse_scroll = !s.input.reverse_scroll)
    }

    /// Flips the agents' permission, as [`toggle_scroll`](Self::toggle_scroll) does.
    fn toggle_agents(&mut self) -> bool {
        self.update(|s| s.agents.allow = !s.agents.allow)
    }

    /// Steps the theme and saves it.
    fn step_theme(&mut self, step: isize) -> String {
        let next = self.discovery.step(&self.skin.id, step);
        let id = next.id.clone();
        self.skin = next;
        if self.update(|s| s.look.skin = id.clone()) {
            format!("THEME: {}", self.skin.name.to_uppercase())
        } else {
            format!("THEME: {} (NOT SAVED)", self.skin.name.to_uppercase())
        }
    }
}

/// The dot-matrix font is ASCII: an ellipsis becomes three dots, anything else outside it goes.
fn ascii(s: &str) -> String {
    s.replace('…', "...")
        .chars()
        .filter(|c| c.is_ascii() && !c.is_ascii_control())
        .collect()
}

fn act(label: &str, value: String, action: RowAction) -> (SettingsRow, Option<RowAction>) {
    (
        SettingsRow {
            label: label.into(),
            value,
            action: true,
        },
        Some(action),
    )
}

fn back() -> (SettingsRow, Option<RowAction>) {
    act("BACK", "SETTINGS".into(), RowAction::Open(Page::Main))
}

fn info(label: &str, value: String) -> (SettingsRow, Option<RowAction>) {
    (
        SettingsRow {
            label: label.into(),
            value,
            action: false,
        },
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("if20-card-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn built_in_panels_reopen_from_settings_without_external_files() {
        let dir = temp("wave4");
        let file = dir.join("settings.toml");
        let skins = dir.join("Skins");
        let (mut card, why) = SettingsCard::load_from(&file, &skins);
        assert!(why.is_none());
        for theme in crate::panel::wave4::THEMES {
            card.activate(0, 1);
            let (again, why) = SettingsCard::load_from(&file, &skins);
            assert!(why.is_none());
            assert_eq!(again.skin.id, theme.id);
            assert_eq!(again.accent(), Some(theme.accent));
        }
        card.activate(0, 1);
        assert_eq!(card.skin.id, crate::skins::DEFAULT_SKIN);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_theme_steps_through_the_skins_saves_and_falls_back_when_missing() {
        let d = temp("theme");
        let skins = d.join("Skins");
        let pack = crate::skins::tests::pack(
            &skins,
            "night",
            "org.example.night",
            "Night",
            "[look]\nbase = \"default\"\naccent = \"#40c0ff\"\n",
        );
        let file = d.join("settings.toml");

        let (mut card, why) = SettingsCard::load_from(&file, &skins);
        assert!(why.is_none(), "{why:?}");
        assert!(card.skin.is_builtin());
        assert_eq!(card.accent(), None);
        let rows = card.panel_rows();
        assert_eq!(rows[0].label, "THEME");
        assert!(rows[0].action && !rows[1].action);
        // Information lines change nothing.
        assert_eq!(card.activate(1, 1), Outcome::default());

        if card.discovery.skins.len() < 2 {
            // The pack was refused: say why rather than pass silently.
            panic!("pack not discovered: {:?}", card.discovery.rejected);
        }
        let msg = card.activate(0, 1).flash.unwrap();
        assert_eq!(msg, "THEME: NIGHT");
        assert_eq!(card.accent(), Some([0x40, 0xc0, 0xff]));
        let (again, why) = SettingsCard::load_from(&file, &skins);
        assert!(why.is_none(), "{why:?}");
        assert_eq!(again.skin.id, "org.example.night");
        // Back round to the built-in look.
        assert!(card.activate(0, 1).flash.unwrap().starts_with("THEME: "));
        assert!(card.skin.is_builtin());

        // The chosen pack removed: the built-in look, and a reason.
        card.activate(0, -1);
        fs::remove_dir_all(&pack).unwrap();
        let (gone, why) = SettingsCard::load_from(&file, &skins);
        assert!(gone.skin.is_builtin());
        assert!(why.is_some());
        let _ = fs::remove_dir_all(&d);
    }

    fn row_of(card: &SettingsCard, action: RowAction) -> usize {
        card.rows()
            .iter()
            .position(|r| r.1 == Some(action))
            .unwrap_or_else(|| panic!("no {action:?} line"))
    }

    #[test]
    fn every_page_fits_the_card_and_the_main_page_s_lines_do_what_they_say() {
        let d = temp("main");
        let file = d.join("settings.toml");
        let (mut card, _) = SettingsCard::load_from(&file, &d.join("Skins"));
        for page in [Page::Main, Page::Macros, Page::WhatsNew] {
            card.page = page;
            if page == Page::WhatsNew {
                card.notes = Some(crate::whats_new::current());
            }
            let rows = card.panel_rows();
            assert!(
                rows.len() <= crate::output_panel::MENU_ROWS,
                "{page:?}: {} lines",
                rows.len()
            );
            assert!(rows
                .iter()
                .all(|r| r.label.is_ascii() && r.value.is_ascii()));
            assert!(page.title().is_ascii());
        }
        card.page = Page::Main;

        // SCROLL toggles and is saved.
        let scroll = row_of(&card, RowAction::Scroll);
        assert!(!card.reverse_scroll());
        assert_eq!(card.activate(scroll, 1).flash.unwrap(), "SCROLL: REVERSED");
        assert!(card.reverse_scroll());
        let (again, _) = SettingsCard::load_from(&file, &d.join("Skins"));
        assert!(again.reverse_scroll());

        // The editor's lines.
        let copy = row_of(&card, RowAction::CopySound);
        assert_eq!(card.activate(copy, 1).effect, Some(Effect::CopySound));
        let paste = row_of(&card, RowAction::PasteSound);
        assert_eq!(card.activate(paste, 1).effect, Some(Effect::PasteSound));
        let update = row_of(&card, RowAction::Update);
        assert_eq!(card.activate(update, 1).effect, Some(Effect::Update));
        card.update_line = ("COULD NOT CHECK".into(), "CHECKING…".into());
        assert_eq!(
            card.panel_rows()[update].value,
            "CHECKING...: COULD NOT CHECK"
        );

        // What's New opens on this release's notes; Escape comes back.
        let notes = row_of(&card, RowAction::Open(Page::WhatsNew));
        card.activate(notes, 1);
        assert_eq!(card.page, Page::WhatsNew);
        assert!(card.panel_rows().len() > 2);
        assert!(card.back());
        assert_eq!(card.page, Page::Main);
        assert!(!card.back());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_setting_changed_in_an_older_card_keeps_everything_another_changed_since() {
        let d = temp("merge");
        let file = d.join("settings.toml");
        let skins = d.join("Skins");
        crate::skins::tests::pack(
            &skins,
            "night",
            "org.example.night",
            "Night",
            "[look]\nbase = \"default\"\naccent = \"#40c0ff\"\n",
        );
        // Two editors open on the same file.
        let (mut old, _) = SettingsCard::load_from(&file, &skins);
        let (mut new, _) = SettingsCard::load_from(&file, &skins);
        // The newer one allows agents (as the desktop application would) and changes the theme;
        // What's New is claimed, and a key from a later version is in the file.
        settings::update_at(&file, |s| {
            s.agents.allow = true;
            s.other.insert("future".into(), toml::Value::Integer(7));
        })
        .unwrap();
        assert_eq!(new.activate(0, 1).flash.unwrap(), "THEME: NIGHT");
        assert!(settings::claim_whats_new(&file, crate::whats_new::VERSION).is_some());

        // The older card, which saw none of that, reverses the scroll wheel.
        let scroll = row_of(&old, RowAction::Scroll);
        assert_eq!(old.activate(scroll, 1).flash.unwrap(), "SCROLL: REVERSED");

        let (now, err) = settings::load_from(&file);
        assert!(err.is_none(), "{err:?}");
        assert!(now.input.reverse_scroll, "the change itself");
        assert!(now.agents.allow, "agents.allow lost");
        assert_eq!(now.look.skin, "org.example.night", "the theme lost");
        assert_eq!(
            now.last_version_shown,
            crate::whats_new::VERSION,
            "What's New lost"
        );
        assert_eq!(now.other.get("future"), Some(&toml::Value::Integer(7)));
        // And the older card now shows the file as it is.
        assert!(old.agents_allowed());
        assert_eq!(old.settings.look.skin, "org.example.night");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn toggles_in_two_open_cards_flip_what_the_file_holds_now() {
        let d = temp("toggles");
        let file = d.join("settings.toml");
        let skins = d.join("Skins");
        let (mut a, _) = SettingsCard::load_from(&file, &skins);
        let (mut b, _) = SettingsCard::load_from(&file, &skins);
        let on_disk = || settings::load_from(&file).0;
        // A flips each on; B, still showing both off, flips each again: off, not on twice.
        assert!(a.toggle_scroll());
        assert!(a.toggle_agents());
        assert!(on_disk().input.reverse_scroll && on_disk().agents.allow);
        assert!(
            !b.reverse_scroll() && !b.agents_allowed(),
            "B's copy is stale"
        );
        assert!(b.toggle_scroll());
        assert!(b.toggle_agents());
        assert!(!on_disk().input.reverse_scroll, "B flipped its stale copy");
        assert!(!on_disk().agents.allow, "B flipped its stale copy");
        assert!(!b.reverse_scroll() && !b.agents_allowed());
        // And A, now stale in turn, flips them back on.
        assert!(a.toggle_scroll());
        assert!(a.toggle_agents());
        assert!(on_disk().input.reverse_scroll && on_disk().agents.allow);
        // Through the SCROLL line too.
        let scroll = row_of(&b, RowAction::Scroll);
        assert_eq!(b.activate(scroll, 1).flash.unwrap(), "SCROLL: STANDARD");
        assert!(!on_disk().input.reverse_scroll);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_settings_lock_that_cannot_be_had_writes_nothing() {
        let d = temp("nolock");
        let file = d.join("settings.toml");
        let skins = d.join("Skins");
        settings::update_at(&file, |s| s.input.reverse_scroll = true).unwrap();
        let before = fs::read(&file).unwrap();
        // A folder where the lock file goes: it cannot be opened, so it cannot be locked.
        let _ = fs::remove_file(d.join(settings::LOCK_FILE));
        fs::create_dir_all(d.join(settings::LOCK_FILE)).unwrap();
        let err = settings::update_at(&file, |s| s.agents.allow = true).unwrap_err();
        assert!(err.contains(settings::LOCK_FILE), "{err}");
        assert_eq!(fs::read(&file).unwrap(), before, "written without the lock");
        assert!(settings::claim_whats_new(&file, crate::whats_new::VERSION).is_none());
        assert_eq!(
            fs::read(&file).unwrap(),
            before,
            "What's New written without the lock"
        );
        // A card says so, and keeps the change for itself only.
        let (mut card, _) = SettingsCard::load_from(&file, &skins);
        let scroll = row_of(&card, RowAction::Scroll);
        assert_eq!(
            card.activate(scroll, 1).flash.unwrap(),
            "SCROLL: STANDARD (NOT SAVED)"
        );
        assert_eq!(fs::read(&file).unwrap(), before);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn settings_changed_from_many_threads_at_once_are_all_kept() {
        let d = temp("threads");
        let file = d.join("settings.toml");
        let f2 = file.clone();
        let f3 = file.clone();
        let a = std::thread::spawn(move || {
            for i in 0..40 {
                settings::update_at(&f2, |s| s.input.reverse_scroll = i % 2 == 0).unwrap();
            }
        });
        let b = std::thread::spawn(move || {
            for i in 0..40 {
                settings::update_at(&f3, |s| {
                    s.other.insert(format!("k{i}"), toml::Value::Integer(i));
                })
                .unwrap();
            }
        });
        a.join().unwrap();
        b.join().unwrap();
        let (now, _) = settings::load_from(&file);
        for i in 0..40 {
            assert_eq!(
                now.other.get(&format!("k{i}")),
                Some(&toml::Value::Integer(i))
            );
        }
        assert!(!now.input.reverse_scroll);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn macros_arm_disarm_and_clear_and_show_what_they_move() {
        let d = temp("macros");
        let (mut card, _) = SettingsCard::load_from(&d.join("settings.toml"), &d.join("Skins"));
        let open = row_of(&card, RowAction::Open(Page::Macros));
        card.activate(open, 1);
        assert_eq!(card.page, Page::Macros);
        let patch = MacroPatch::new();
        patch.assign(1, LfoModTarget::LpCut, -0.5).unwrap();
        card.macros = MacroView::of(&patch, [0.0, 0.4, 0.0, 0.0, 0.0, 0.0], None);
        let rows = card.panel_rows();
        assert_eq!(rows[2].label, "MACRO 2");
        assert!(rows[2].value.starts_with("40 %"), "{}", rows[2].value);
        assert!(rows[2].value.contains("-50"), "{}", rows[2].value);
        assert!(rows[1].value.contains("NOTHING"));

        let m2 = row_of(&card, RowAction::Macro(1));
        assert_eq!(card.activate(m2, 1).effect, Some(Effect::ArmMacro(Some(1))));
        assert!(card.panel_rows()[m2].value.starts_with("CLICK A KNOB"));
        assert_eq!(card.activate(m2, 1).effect, Some(Effect::ArmMacro(None)));
        assert_eq!(card.activate(m2, -1).effect, Some(Effect::LearnMacro(1)));
        assert_eq!(
            card.macro_right_click(m2, false, true).unwrap().effect,
            Some(Effect::ClearMacro(1))
        );
        // Leaving the page while armed disarms.
        card.activate(m2, 1);
        assert_eq!(card.activate(0, 1).effect, Some(Effect::ArmMacro(None)));
        assert_eq!(card.page, Page::Main);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_macro_line_sets_its_value_and_takes_midi_learn() {
        let d = temp("macro-value");
        let (mut card, _) = SettingsCard::load_from(&d.join("settings.toml"), &d.join("Skins"));
        let open = row_of(&card, RowAction::Open(Page::Macros));
        card.activate(open, 1);
        let patch = MacroPatch::new();
        card.macros = MacroView::of(&patch, [0.0, 0.4, 0.0, 0.0, 0.0, 0.98], None);
        assert!(card.panel_rows().len() <= crate::output_panel::MENU_ROWS);
        for m in 0..MACROS {
            let row = row_of(&card, RowAction::Macro(m));
            assert_eq!(card.macro_at(row), Some(m));
            // Scrolled: 5 % a notch, 1 % with Shift, held within 0..100 %.
            let set = |o: Option<Outcome>| match o.and_then(|o| o.effect) {
                Some(Effect::SetMacro(k, v)) => {
                    assert_eq!(k, m);
                    v
                }
                e => panic!("{e:?}"),
            };
            let v0 = card.macros.values[m];
            assert!((set(card.macro_scroll(row, 1.0, false)) - (v0 + 0.05).min(1.0)).abs() < 1e-6);
            assert!((set(card.macro_scroll(row, -1.0, true)) - (v0 - 0.01).max(0.0)).abs() < 1e-6);
            assert_eq!(set(card.macro_scroll(row, 100.0, false)), 1.0);
            assert_eq!(set(card.macro_scroll(row, -100.0, false)), 0.0);
            assert_eq!(set(card.macro_scroll(row, f32::NAN, false)), v0);
            // MIDI Learn: a right click; Shift forgets the controller; Alt clears.
            let r = |c: &mut SettingsCard, s, a| c.macro_right_click(row, s, a).unwrap().effect;
            assert_eq!(r(&mut card, false, false), Some(Effect::LearnMacro(m)));
            assert_eq!(r(&mut card, true, false), Some(Effect::ForgetMacroCc(m)));
            assert_eq!(r(&mut card, false, true), Some(Effect::ClearMacro(m)));
        }
        // Other lines are not macros.
        assert_eq!(card.macro_at(0), None);
        assert!(card.macro_scroll(0, 1.0, false).is_none());
        assert!(card.macro_right_click(0, false, false).is_none());
        // What the lines show while learning, and a controller once learnt.
        card.macros.learning = Some(2);
        card.macros.cc[3] = Some("CC 74 CH 1".into());
        let rows = card.panel_rows();
        let m3 = row_of(&card, RowAction::Macro(2));
        let m4 = row_of(&card, RowAction::Macro(3));
        assert!(
            rows[m3].value.starts_with("MOVE A CONTROLLER"),
            "{}",
            rows[m3].value
        );
        assert!(
            rows[m4].value.ends_with("[CC 74 CH 1]"),
            "{}",
            rows[m4].value
        );
        // Dragging: 300 face pixels from 0 to 100 %, ten times finer with Shift.
        assert_eq!(macro_drag_value(0.0, MACRO_DRAG_PX, false), 1.0);
        assert!((macro_drag_value(0.5, -30.0, false) - 0.4).abs() < 1e-6);
        assert!((macro_drag_value(0.5, 30.0, true) - 0.51).abs() < 1e-6);
        assert_eq!(macro_drag_value(0.9, 1e9, false), 1.0);
        assert_eq!(macro_drag_value(0.2, f32::NAN, false), 0.2);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_held_macro_line_never_clicks_another_page_s_line() {
        let d = temp("macro-press");
        let (mut card, _) = SettingsCard::load_from(&d.join("settings.toml"), &d.join("Skins"));
        let open = row_of(&card, RowAction::Open(Page::Macros));
        card.activate(open, 1);
        let m4 = row_of(&card, RowAction::Macro(3));
        // Held, Escape (back to SETTINGS), then let go: nothing, not the line now under it.
        assert!(card.macro_press(m4, 100.0));
        assert!(card.back());
        assert_eq!(card.page, Page::Main);
        assert!(!card.macro_held());
        assert_eq!(card.macro_release(), MacroRelease::Nothing);
        assert_eq!(card.page, Page::Main);
        // The same with the drag begun: Escape's cancel names the gesture to end.
        card.activate(open, 1);
        assert!(card.macro_press(m4, 100.0));
        assert!(card.macro_drag(101.0, false).is_none(), "within the slop");
        let step = card.macro_drag(130.0, false).unwrap();
        assert!(step.begins && step.m == 3 && (step.value - 0.1).abs() < 1e-6);
        assert!(!card.macro_drag(160.0, false).unwrap().begins);
        assert_eq!(card.cancel_macro_press(), Some(3));
        assert_eq!(card.macro_release(), MacroRelease::Nothing);
        // A press that leaves the page another way (BACK chosen) is dropped too.
        assert!(card.macro_press(m4, 0.0));
        card.activate(0, 1);
        assert_eq!(card.page, Page::Main);
        assert_eq!(card.macro_release(), MacroRelease::Nothing);
        // A plain click still arms; a drag ends its gesture.
        card.activate(open, 1);
        assert!(card.macro_press(m4, 0.0));
        assert!(matches!(
            card.macro_release(),
            MacroRelease::Click(Outcome {
                effect: Some(Effect::ArmMacro(Some(3))),
                ..
            })
        ));
        assert!(card.macro_press(m4, 0.0));
        card.macro_drag(-50.0, true);
        assert_eq!(card.macro_release(), MacroRelease::DragEnded(3));
        // Other lines are not held.
        assert!(!card.macro_press(0, 0.0));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn every_macro_drag_gesture_that_begins_ends_once_whatever_drops_it() {
        let d = temp("macro-gestures");
        let (mut card, _) = SettingsCard::load_from(&d.join("settings.toml"), &d.join("Skins"));
        let open = row_of(&card, RowAction::Open(Page::Macros));
        // What the editor does with the card's answers: begins and ends counted.
        let (mut begins, mut ends) = (0, 0);
        let drain = |card: &mut SettingsCard, ends: &mut i32| {
            if card.take_dropped_gesture().is_some() {
                *ends += 1;
            }
        };
        type Leave = fn(&mut SettingsCard) -> Option<usize>;
        let leaves: [(&str, Leave); 4] = [
            ("right click BACK", |c| {
                c.activate(0, -1);
                None
            }),
            ("click BACK", |c| {
                c.activate(0, 1);
                None
            }),
            ("Escape", |c| {
                let m = c.cancel_macro_press();
                c.back();
                m
            }),
            ("back alone", |c| {
                c.back();
                None
            }),
        ];
        for (how, leave) in leaves {
            card.activate(open, 1);
            let m4 = row_of(&card, RowAction::Macro(3));
            assert!(card.macro_press(m4, 100.0));
            for x in [110.0, 120.0, 130.0] {
                if card.macro_drag(x, false).is_some_and(|s| s.begins) {
                    begins += 1;
                }
            }
            // Left held: the page is left, then the mouse let go.
            if leave(&mut card).is_some() {
                ends += 1;
            }
            drain(&mut card, &mut ends);
            match card.macro_release() {
                MacroRelease::DragEnded(_) => ends += 1,
                MacroRelease::Click(_) => panic!("{how}: a release clicked"),
                MacroRelease::Nothing => {}
            }
            drain(&mut card, &mut ends);
            assert_eq!(card.page, Page::Main, "{how}");
            assert_eq!(ends, begins, "{how}: a gesture leaked");
        }
        assert_eq!(begins, 4);
        // Nothing left to end afterwards, and a drag on the page still ends on release.
        assert_eq!(card.take_dropped_gesture(), None);
        assert_eq!(card.cancel_macro_press(), None);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn scrolling_during_a_macro_drag_opens_no_second_gesture() {
        let d = temp("macro-scroll-drag");
        let (mut card, _) = SettingsCard::load_from(&d.join("settings.toml"), &d.join("Skins"));
        let open = row_of(&card, RowAction::Open(Page::Macros));
        // The host's view: the gestures open, and every value set outside one.
        let (mut open_gestures, mut nested, mut stray_sets) = (0i32, 0, 0);
        let mut begin = |open: &mut i32| {
            if *open > 0 {
                nested += 1;
            }
            *open += 1;
        };
        let set = |open: i32, stray: &mut i32| {
            if open == 0 {
                *stray += 1;
            }
        };
        for leave in [
            "right click BACK",
            "release",
            "Escape with MIDI Learn armed",
        ] {
            card.activate(open, 1);
            let m4 = row_of(&card, RowAction::Macro(3));
            assert!(card.macro_press(m4, 100.0));
            for x in [130.0, 150.0] {
                if let Some(step) = card.macro_drag(x, false) {
                    if step.begins {
                        begin(&mut open_gestures);
                    }
                    set(open_gestures, &mut stray_sets);
                }
            }
            // The wheel over the same line while it is held: refused (no Begin/Set/End).
            assert!(card.macro_scroll(m4, 1.0, false).is_none(), "{leave}");
            assert!(card.macro_scroll(m4, -3.0, true).is_none(), "{leave}");
            // Moved again: still the one gesture.
            let step = card.macro_drag(170.0, false).unwrap();
            assert!(!step.begins);
            set(open_gestures, &mut stray_sets);
            match leave {
                "right click BACK" => {
                    card.activate(0, -1);
                    if card.take_dropped_gesture().is_some() {
                        open_gestures -= 1;
                    }
                    assert_eq!(card.macro_release(), MacroRelease::Nothing);
                }
                "release" => {
                    assert_eq!(card.macro_release(), MacroRelease::DragEnded(3));
                    open_gestures -= 1;
                    card.back();
                }
                _ => {
                    // The editor's Escape with MIDI Learn armed drops the press too (as every
                    // Escape does) before disarming the learn.
                    if card.cancel_macro_press().is_some() {
                        open_gestures -= 1;
                    }
                    assert_eq!(card.macro_release(), MacroRelease::Nothing);
                    card.back();
                }
            }
            assert_eq!(open_gestures, 0, "{leave}: a gesture left open");
        }
        assert_eq!((nested, stray_sets), (0, 0));
        // With nothing held, the wheel sets the macro again.
        card.activate(open, 1);
        let m4 = row_of(&card, RowAction::Macro(3));
        assert!(card.macro_scroll(m4, 1.0, false).is_some());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn what_s_new_pages_round() {
        let d = temp("notes");
        let (mut card, _) = SettingsCard::load_from(&d.join("settings.toml"), &d.join("Skins"));
        let long = crate::whats_new::Release {
            version: "9.9.9".into(),
            features: (0..30).map(|i| format!("feature {i}")).collect(),
            performance_improvements: vec![],
            bug_fixes: vec![],
        };
        card.show_notes(Notes {
            installed: "9.9.9".into(),
            previous: None,
            releases: vec![long],
        });
        let pages = card.notes_pages();
        assert!(pages >= 3);
        let rows = card.panel_rows();
        assert!(rows.len() <= crate::output_panel::MENU_ROWS);
        let page_row = row_of(&card, RowAction::NotesPage);
        assert_eq!(rows[page_row].value, format!("1 OF {pages}"));
        card.activate(page_row, -1);
        assert_eq!(card.notes_page, pages - 1);
        // (The last page may be shorter: its PAGE line sits higher.)
        let page_row = row_of(&card, RowAction::NotesPage);
        card.activate(page_row, 1);
        assert_eq!(card.notes_page, 0);
        let _ = fs::remove_dir_all(&d);
    }
}
