//! One editor's star prompt. The window owns the command until it finishes or the window closes.
use super::wave5::APP;
use crate::panel::star_card::Hit;
use crate::panel::PanelRenderer;
use crate::settings;
use baseview::{MouseButton, MouseEvent};
use plugin_kit_settings::Settings;
use plugin_kit_update::star::{Scene, StarConfig, StarPrompt};
use std::path::PathBuf;
use std::time::Instant;

fn config() -> StarConfig {
    StarConfig {
        app_name: APP.name,
        repository: Some(APP.repository),
        ..StarConfig::default()
    }
}

pub(super) struct Star {
    prompt: StarPrompt,
    // The kit restarts the initial wait. Also give a previously visible question a
    // full idle interval when it gets covered by another card.
    pause: Pause,
}

#[derive(Clone, Copy)]
enum Pause {
    None,
    Covered,
    Waiting(Instant),
}

impl Star {
    pub(super) fn open(path: PathBuf, now: Instant) -> Option<Self> {
        let file = Settings::at(path);
        let record = settings::change_star(&file, Settings::record_open)?;
        let writer = file.clone();
        let prompt = StarPrompt::new(config(), record.opens, record.dismissed, now, move || {
            settings::change_star(&writer, |s| s.dismiss_star_prompt().ok());
        })
        .with_dismissal_check(move || {
            settings::load_from(file.path()).1.is_some() || file.is_star_prompt_dismissed()
        });
        Some(Self {
            prompt,
            pause: Pause::None,
        })
    }

    pub(super) fn record_activity(&mut self, now: Instant) {
        self.prompt.record_activity(now);
        if matches!(self.pause, Pause::Waiting(_)) {
            self.pause = Pause::Waiting(now);
        }
    }

    pub(super) fn set_blocked(&mut self, blocked: bool, now: Instant) {
        self.pause = match (blocked, self.pause) {
            (true, Pause::None) if matches!(self.prompt.scene(), Scene::Prompt { .. }) => {
                Pause::Covered
            }
            (true, Pause::Waiting(_)) => Pause::Covered,
            (false, Pause::Covered) => Pause::Waiting(now),
            (false, Pause::Waiting(since))
                if now.duration_since(since) >= config().idle_before_showing =>
            {
                Pause::None
            }
            (_, pause) => pause,
        };
        self.prompt
            .set_blocked(blocked || !matches!(self.pause, Pause::None));
    }

    pub(super) fn frame(&mut self, blocked: bool, now: Instant) -> Scene {
        self.set_blocked(blocked, now);
        self.prompt.tick(now);
        self.prompt.scene()
    }

    pub(super) fn escape(&mut self) -> bool {
        if !matches!(
            self.prompt.scene(),
            Scene::Prompt { .. } | Scene::Thanks { .. }
        ) {
            return false;
        }
        self.prompt.press_dismiss();
        true
    }

    pub(super) fn mouse(&mut self, hit: Hit, event: &MouseEvent, now: Instant) {
        if let MouseEvent::ButtonPressed {
            button: MouseButton::Left,
            ..
        } = event
        {
            match hit {
                Hit::Star => self.prompt.press_star(now),
                Hit::Dismiss => self.prompt.press_dismiss(),
                Hit::Card => {}
            }
        }
    }
}

pub(super) fn overlay_open(p: &PanelRenderer) -> bool {
    // The preset menu also hosts Settings and What's New. Its selected page can
    // remain set after a tab closes the menu.
    p.preset_menu_open
        || p.save_prompt.is_some()
        || p.typed_popover.is_some()
        || p.lfo_drag.is_some()
        || p.pending_jack.is_some()
        || p.midi_armed.is_some()
        || p.arp_ui.dragging()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings_card::{Page, SettingsCard};
    use crate::whats_new;
    use std::fs;
    use std::process::{Command, Stdio};
    use std::time::Duration;

    const IDLE: Duration = Duration::from_secs(30);
    const STEP: Duration = Duration::from_millis(1);

    #[test]
    fn fifth_open_shares_settings_with_notes_and_dismisses_across_editors() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        fs::write(&path, "extra = 42\n[look]\nskin = 'default'\n").unwrap();
        let now = Instant::now();
        for _ in 1..5 {
            let mut early = Star::open(path.clone(), now).unwrap();
            assert_eq!(early.frame(false, now + IDLE), Scene::Hidden);
        }
        assert!(settings::claim_whats_new(&path, whats_new::VERSION).is_some());
        let mut fifth = Star::open(path.clone(), now).unwrap();
        assert!(!fifth.escape());
        let mut other = Star::open(path.clone(), now).unwrap();
        assert_eq!(fifth.frame(false, now + IDLE - STEP), Scene::Hidden);
        assert_eq!(
            fifth.frame(false, now + IDLE),
            Scene::Prompt {
                title: "Enjoying IF-20?".into(),
                body: "Give us a star on GitHub to let us know!",
                primary: "Star on GitHub",
                secondary: "Dismiss",
            }
        );
        assert!(fifth.escape());
        assert!(!fifth.escape());
        settings::update_at(&path, |s| s.input.reverse_scroll = true).unwrap();
        assert_eq!(other.frame(false, now + IDLE), Scene::Hidden);
        let mut reopened = Star::open(path.clone(), now).unwrap();
        assert_eq!(reopened.frame(false, now + IDLE), Scene::Hidden);
        let (s, err) = settings::load_from(&path);
        assert!(err.is_none() && s.input.reverse_scroll);
        assert_eq!(s.last_version_shown, whats_new::VERSION);
        assert_eq!(s.other["extra"].as_integer(), Some(42));
        assert_eq!(s.other["star_prompt_opens"].as_integer(), Some(6));
        assert_eq!(s.other["star_prompt_dismissed"].as_bool(), Some(true));
    }

    #[test]
    fn invalid_or_locked_settings_never_arm_or_get_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        let now = Instant::now();
        for bad in ["[look", "look = 3", "format = 2", "star_prompt_opens = -1"] {
            fs::write(&path, bad).unwrap();
            assert!(Star::open(path.clone(), now).is_none());
            assert_eq!(fs::read_to_string(&path).unwrap(), bad);
        }
        fs::write(&path, "star_prompt_opens = 4").unwrap();
        let mut fifth = Star::open(path.clone(), now).unwrap();
        fs::write(&path, "[look").unwrap();
        assert_eq!(fifth.frame(false, now + IDLE), Scene::Hidden);
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        assert!(Star::open(path.clone(), now).is_none());
        fs::remove_dir(&path).unwrap();
        let lock = dir.path().join(settings::LOCK_FILE);
        fs::remove_file(&lock).unwrap();
        fs::create_dir(lock).unwrap();
        assert!(Star::open(path.clone(), now).is_none());
        assert!(!path.exists());
    }

    #[test]
    fn notes_settings_and_presets_own_escape_and_restart_idle() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        fs::write(&path, "star_prompt_opens = 4").unwrap();
        let now = Instant::now();
        let mut star = Star::open(path.clone(), now).unwrap();
        let (mut card, _) = SettingsCard::load_from(&path, dir.path());
        card.show_notes(settings::claim_whats_new(&path, whats_new::VERSION).unwrap());
        let mut panel = PanelRenderer::new();
        panel.preset_menu_open = true;
        panel.settings_open = true;
        for page in [Page::WhatsNew, Page::Main] {
            assert_eq!(card.page, page);
            panel.settings_title = page.title();
            assert_eq!(star.frame(overlay_open(&panel), now + IDLE), Scene::Hidden);
            assert!(!star.escape());
            panel.settings_open = card.back();
        }
        assert!(!panel.settings_open);
        assert_eq!(
            star.frame(overlay_open(&panel), now + IDLE * 2),
            Scene::Hidden
        );
        assert!(!star.escape());
        panel.preset_menu_open = false;
        let close = now + IDLE * 3;
        assert_eq!(star.frame(overlay_open(&panel), close), Scene::Hidden);
        star.record_activity(close + IDLE - STEP);
        let show = close + IDLE * 2 - STEP;
        assert_eq!(star.frame(false, show - STEP), Scene::Hidden);
        assert!(matches!(star.frame(false, show), Scene::Prompt { .. }));

        panel.save_prompt = Some(String::new());
        assert_eq!(star.frame(overlay_open(&panel), show), Scene::Hidden);
        assert!(!star.escape());
        panel.save_prompt = None;
        let close = show + IDLE;
        assert_eq!(star.frame(overlay_open(&panel), close), Scene::Hidden);
        assert_eq!(star.frame(false, close + IDLE - STEP), Scene::Hidden);
        assert!(matches!(
            star.frame(false, close + IDLE),
            Scene::Prompt { .. }
        ));
        star.mouse(Hit::Dismiss, &press(MouseButton::Left), close + IDLE);
        assert!(Settings::at(path).is_star_prompt_dismissed());
    }

    fn press(button: MouseButton) -> MouseEvent {
        MouseEvent::ButtonPressed {
            button,
            modifiers: keyboard_types::Modifiers::empty(),
        }
    }

    fn star_with_successful_command(now: Instant) -> Star {
        let prompt = StarPrompt::with(
            config(),
            5,
            false,
            now,
            || {},
            |slug| {
                assert_eq!(slug, "idlefoundry/if-20");
                // A completed local process gives tick a deterministic successful exit.
                let mut child = Command::new(std::env::current_exe()?)
                    .arg("--help")
                    .stdout(Stdio::null())
                    .spawn()?;
                assert!(child.wait()?.success());
                Ok(child)
            },
            |_| panic!("unexpected browser"),
        );
        Star {
            prompt,
            pause: Pause::None,
        }
    }

    #[test]
    fn star_card_stays_clickable_across_an_lfo_routed_knob() {
        use crate::editor::Ms20Window;
        use crate::lfo::{LfoModTarget, LfoPatch};

        let mut panel = PanelRenderer::new();
        let target = LfoModTarget::LpCut;
        let knob = panel.anchor_for_target(target).unwrap();
        let patch = LfoPatch::new();
        patch.assign(0, target, 0.5).unwrap();
        let routing = patch.routing();
        let start = Instant::now();
        let mut star = star_with_successful_command(start);
        let mut now = start + IDLE;
        panel.set_star_scene(star.frame(overlay_open(&panel), now));
        let button = [3000., 265.];
        assert_eq!(panel.star_hit(button), Some(Hit::Star));

        // Start before the knob, cross its centre and finish on Star on GitHub.
        for step in -8..=32 {
            let t = step as f32 / 32.;
            let pt = [
                knob.cx + t * (button[0] - knob.cx),
                knob.cy + t * (button[1] - knob.cy),
            ];
            now += STEP;
            star.record_activity(now);
            if panel.star_hit(pt).is_none() {
                Ms20Window::hover_lfo_target(&mut panel, &routing, pt);
            }
            if step == 0 {
                assert_eq!(panel.lfo_popup, Some(target));
            }
            panel.set_star_scene(star.frame(overlay_open(&panel), now));
            assert_eq!(
                panel.star_hit(button),
                Some(Hit::Star),
                "step {step}, hover {:?}",
                panel.lfo_popup
            );
        }

        let hit = panel.star_hit(button).unwrap();
        star.mouse(hit, &press(MouseButton::Left), now);
        assert!(matches!(star.prompt.scene(), Scene::Starring { .. }));
        assert!(matches!(
            star.frame(overlay_open(&panel), now + STEP),
            Scene::Thanks { .. }
        ));
    }

    #[test]
    fn only_a_primary_click_starts_a_command_and_blocking_does_not_stop_polling() {
        let now = Instant::now();
        let mut star = star_with_successful_command(now);
        let click = now + IDLE;
        assert!(matches!(star.frame(false, click), Scene::Prompt { .. }));
        star.mouse(Hit::Card, &press(MouseButton::Left), click);
        star.mouse(Hit::Star, &press(MouseButton::Right), click);
        assert!(matches!(star.frame(false, click), Scene::Prompt { .. }));
        star.mouse(Hit::Star, &press(MouseButton::Left), click);
        assert_eq!(
            star.prompt.scene(),
            Scene::Starring {
                label: "Starring..."
            }
        );
        assert!(!star.escape());
        assert_eq!(star.frame(true, click), Scene::Hidden);
        assert!(!star.escape());
        let end = click + Duration::from_secs(5);
        assert_eq!(
            star.frame(false, end - STEP),
            Scene::Thanks {
                title: "Thanks for the star!",
                body: "It really helps IF-20 grow.".into(),
            }
        );
        assert_eq!(star.frame(false, end), Scene::Hidden);
    }
}
