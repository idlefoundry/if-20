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
//!   wheel over an assigned knob sets its depth. Right clicking a macro clears it.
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
    WhatsNew,
}

impl Page {
    /// The card's heading on this page.
    pub fn title(self) -> &'static str {
        match self {
            Page::Main => "SETTINGS   CLICK: NEXT   RIGHT CLICK: PREVIOUS   ESC: CLOSE",
            #[cfg(feature = "standalone-production")]
            Page::AudioMidi => "AUDIO & MIDI   CLICK: NEXT   RIGHT CLICK: PREVIOUS   ESC: CLOSE",
            Page::Macros => "MACROS   CLICK: ARM, THEN CLICK A KNOB   RIGHT CLICK: CLEAR",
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
    /// Arms (click) or clears (right click) a macro.
    Macro(usize),
    /// The next (or previous) page of What's New.
    NotesPage,
    /// One of the desktop application's audio or MIDI settings.
    #[cfg(feature = "standalone-production")]
    Device(crate::standalone_settings::Setting),
}

/// What the editor does for a line the card cannot carry out alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
}

/// What a click on a line did: what to flash in the preset display, and what the editor does.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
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
}

impl MacroView {
    pub fn of(patch: &MacroPatch, values: [f32; MACROS], armed: Option<usize>) -> Self {
        Self {
            values,
            assigns: std::array::from_fn(|m| patch.assignments(m)),
            armed,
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
            skins::discover_in(skins_dir),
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
        rows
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
            let armed = if v.armed == Some(m) {
                "CLICK A KNOB  "
            } else {
                ""
            };
            rows.push(act(
                &format!("MACRO {}", m + 1),
                format!("{armed}{pct:.0} %  {}", moves.to_uppercase()),
                RowAction::Macro(m),
            ));
        }
        rows.push(info(
            "",
            "SCROLL OVER AN ASSIGNED KNOB: DEPTH (ARMED)".into(),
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
                self.settings.input.reverse_scroll = !self.settings.input.reverse_scroll;
                let saved = self.save();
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
            RowAction::CopySound => effect(Effect::CopySound),
            RowAction::PasteSound => effect(Effect::PasteSound),
            RowAction::Update => effect(Effect::Update),
            RowAction::Agents => {
                self.settings.agents.allow = !self.settings.agents.allow;
                let saved = self.save();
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
                    return Outcome {
                        flash: Some(format!("MACRO {} CLEARED", m + 1)),
                        effect: Some(Effect::ClearMacro(m)),
                    };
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
    pub fn back(&mut self) -> bool {
        if self.page == Page::Main {
            return false;
        }
        self.page = Page::Main;
        true
    }

    fn save(&self) -> bool {
        match &self.path {
            Some(p) => settings::save_to(p, &self.settings),
            None => settings::save(&self.settings),
        }
        .is_ok()
    }

    /// Steps the theme and saves it.
    fn step_theme(&mut self, step: isize) -> String {
        let next = self.discovery.step(&self.skin.id, step);
        self.settings.look.skin = next.id.clone();
        self.skin = next;
        if self.save() {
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
        assert_eq!(card.activate(m2, -1).effect, Some(Effect::ClearMacro(1)));
        // Leaving the page while armed disarms.
        card.activate(m2, 1);
        assert_eq!(card.activate(0, 1).effect, Some(Effect::ArmMacro(None)));
        assert_eq!(card.page, Page::Main);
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
