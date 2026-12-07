//! What the editor's settings card shows and does, apart from drawing it: the THEME (the skin
//! pack, kept in the computer's `settings.toml`) and, in the desktop application, the audio and
//! MIDI devices with a readout of what is running. The card is opened from the preset menu's
//! SETTINGS chip; clicking a line takes its next choice, right clicking its previous one.

use crate::output_panel::SettingsRow;
use crate::settings::{self, Settings};
use crate::skins::{self, Discovery, Skin};

/// What a line of the card changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowAction {
    /// The skin pack.
    Theme,
    /// One of the desktop application's audio or MIDI settings.
    #[cfg(feature = "standalone-production")]
    Device(crate::standalone_settings::Setting),
}

/// The settings card's model.
pub struct SettingsCard {
    pub settings: Settings,
    pub discovery: Discovery,
    /// The skin the editor draws with (the built-in one when the chosen one cannot be used).
    pub skin: Skin,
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
            path,
        };
        (card, why.or(err))
    }

    /// The skin's ink (`None`: the built-in amber).
    pub fn accent(&self) -> Option<[u8; 3]> {
        self.skin.accent
    }

    /// The card's lines and what each changes (`None`: information only).
    pub fn rows(&self) -> Vec<(SettingsRow, Option<RowAction>)> {
        let mut rows = vec![(
            SettingsRow {
                label: "THEME".into(),
                value: self.skin.name.to_uppercase(),
                action: true,
            },
            Some(RowAction::Theme),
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
        #[cfg(feature = "standalone-production")]
        if let Some(app) = plugin_kit_standalone::AppHandle::current() {
            use crate::standalone_settings as ss;
            let snap = app.snapshot();
            for setting in ss::Setting::ALL {
                rows.push((
                    SettingsRow {
                        label: setting.name().to_uppercase(),
                        value: ss::value_label(setting, &snap.config, &snap.devices).to_uppercase(),
                        action: true,
                    },
                    Some(RowAction::Device(setting)),
                ));
            }
            let state = ss::summary_lines(&snap);
            if let Some(first) = state.first() {
                rows.push(info("STATUS", first.to_uppercase()));
            }
        }
        rows
    }

    /// The card's lines as the panel draws them.
    pub fn panel_rows(&self) -> Vec<SettingsRow> {
        self.rows().into_iter().map(|(r, _)| r).collect()
    }

    /// Takes line `row`'s next (`step` 1) or previous (-1) choice. Returns what to flash in the
    /// preset display, or `None` when the line changes nothing.
    pub fn activate(&mut self, row: usize, step: i32) -> Option<String> {
        let action = self.rows().get(row)?.1?;
        match action {
            RowAction::Theme => Some(self.step_theme(step as isize)),
            #[cfg(feature = "standalone-production")]
            RowAction::Device(setting) => {
                let app = plugin_kit_standalone::AppHandle::current()?;
                let snap = app.snapshot();
                let next =
                    crate::standalone_settings::step(setting, &snap.config, &snap.devices, step);
                Some(match app.apply(next) {
                    Ok(()) => format!("{}: OK", setting.name().to_uppercase()),
                    Err(e) => format!("NOT APPLIED: {e}").to_uppercase(),
                })
            }
        }
    }

    /// Steps the theme and saves it.
    fn step_theme(&mut self, step: isize) -> String {
        let next = self.discovery.step(&self.skin.id, step);
        self.settings.look.skin = next.id.clone();
        self.skin = next;
        let saved = match &self.path {
            Some(p) => settings::save_to(p, &self.settings),
            None => settings::save(&self.settings),
        };
        match saved {
            Ok(()) => format!("THEME: {}", self.skin.name.to_uppercase()),
            Err(_) => format!("THEME: {} (NOT SAVED)", self.skin.name.to_uppercase()),
        }
    }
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

    #[test]
    fn the_theme_steps_through_the_skins_saves_and_falls_back_when_missing() {
        let d = std::env::temp_dir().join(format!("if20-card-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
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
        assert_eq!(card.activate(1, 1), None);

        if card.discovery.skins.len() < 2 {
            // The pack was refused: say why rather than pass silently.
            panic!("pack not discovered: {:?}", card.discovery.rejected);
        }
        let msg = card.activate(0, 1).unwrap();
        assert_eq!(msg, "THEME: NIGHT");
        assert_eq!(card.accent(), Some([0x40, 0xc0, 0xff]));
        let (again, why) = SettingsCard::load_from(&file, &skins);
        assert!(why.is_none(), "{why:?}");
        assert_eq!(again.skin.id, "org.example.night");
        // Back round to the built-in look.
        assert!(card.activate(0, 1).unwrap().starts_with("THEME: "));
        assert!(card.skin.is_builtin());

        // The chosen pack removed: the built-in look, and a reason.
        card.activate(0, -1);
        fs::remove_dir_all(&pack).unwrap();
        let (gone, why) = SettingsCard::load_from(&file, &skins);
        assert!(gone.skin.is_builtin());
        assert!(why.is_some());
        let _ = fs::remove_dir_all(&d);
    }
}
