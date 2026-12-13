//! The computer's own settings, as the CA-72 keeps its `settings.toml`: what belongs to this
//! machine rather than to a session or a preset, shared by every IF-20 instance on it (the
//! plug-in in any host, and the desktop application): the skin pack the editor draws with
//! ([`Settings::skin`]), the scroll wheel's direction ([`InputSettings::reverse_scroll`]), whether
//! the desktop application listens for AI agents ([`AgentSettings::allow`]) and the last version
//! whose What's New was shown ([`claim_whats_new`]). The shared star prompt keeps its open
//! count and dismissal in the same file.
//!
//! The file is `<user data>/IF-20/settings.toml` beside the presets' folder (`settings.toml` in
//! `~/Library/Application Support/Idle Foundry/IF-20`, `%APPDATA%\Idle Foundry\IF-20`, or
//! `$XDG_DATA_HOME/idle-foundry/if-20`). An explicit `IDLE_FOUNDRY_SHARED` root selects its
//! `IF-20` folder. `IF20_SETTINGS_FILE` takes precedence over both. It is read when an
//! editor opens and written, whole, when a setting changes there (a temporary file in the same
//! folder, then renamed into place, so another instance never reads half of one). A missing,
//! unreadable or malformed file reads as the defaults and is left as it is until a setting is
//! changed; keys this version does not know are kept when it is written.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::skins::DEFAULT_SKIN;
use crate::user_presets::{nonempty_env, user_data_dir};

/// Files larger than this are not read as settings.
const MAX_BYTES: u64 = 64 << 10;

/// The editor's look.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LookSettings {
    /// The skin pack's id ([`DEFAULT_SKIN`]: the built-in IF-20 panel).
    pub skin: String,
    /// What this version does not know, kept as it was.
    #[serde(flatten)]
    pub other: toml::Table,
}

impl Default for LookSettings {
    fn default() -> Self {
        Self {
            skin: DEFAULT_SKIN.to_string(),
            other: toml::Table::new(),
        }
    }
}

/// The mouse and the keyboard.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InputSettings {
    /// The scroll wheel the other way round (a trackpad's "natural" scrolling): scrolling up
    /// turns a knob down. Off: scrolling up turns it up.
    pub reverse_scroll: bool,
    /// What this version does not know, kept as it was.
    #[serde(flatten)]
    pub other: toml::Table,
}

/// AI agents (MCP, the desktop application only: [`crate::agent`]).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentSettings {
    /// Whether the desktop application listens for agents (off unless the player allows it).
    pub allow: bool,
    /// What this version does not know, kept as it was.
    #[serde(flatten)]
    pub other: toml::Table,
}

/// The settings file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The file's format.
    pub format: u32,
    /// The newest version whose What's New was shown on this computer (the CA-72's
    /// `last_version_shown`: never lowered by an older version).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub last_version_shown: String,
    pub look: LookSettings,
    pub input: InputSettings,
    pub agents: AgentSettings,
    /// What this version does not know, kept as it was.
    #[serde(flatten)]
    pub other: toml::Table,
}

/// The settings file's format this version writes.
pub const FORMAT: u32 = 1;

impl Default for Settings {
    fn default() -> Self {
        Self {
            format: FORMAT,
            last_version_shown: String::new(),
            look: LookSettings::default(),
            input: InputSettings::default(),
            agents: AgentSettings::default(),
            other: toml::Table::new(),
        }
    }
}

impl Settings {
    /// The chosen skin's id (the default when none is named).
    pub fn skin(&self) -> &str {
        let s = self.look.skin.trim();
        if s.is_empty() {
            DEFAULT_SKIN
        } else {
            s
        }
    }
}

/// What's New for this computer: the release notes newer than the last version shown here up
/// to `installed`, the first time `installed` (or anything newer than the last shown) opens an
/// editor, and records `installed` as shown straight away (so another editor opening meanwhile
/// does not show them again). `None` when there is nothing new or the settings cannot be kept
/// (rather than show the notes on every opening).
pub fn claim_whats_new(path: &Path, installed: &str) -> Option<crate::whats_new::Notes> {
    locked(path, || -> Option<crate::whats_new::Notes> {
        let (mut s, err) = load_from(path);
        if err.is_some() {
            return None;
        }
        let previous =
            (!s.last_version_shown.trim().is_empty()).then(|| s.last_version_shown.clone());
        let notes = crate::whats_new::assemble(previous.as_deref(), installed)?;
        s.last_version_shown = installed.to_string();
        save_to(path, &s).ok()?;
        Some(notes)
    })
    .ok()
    .flatten()
}

/// The hidden file beside `settings.toml` whose lock serialises changes to it across processes
/// (as the presets' folder has `.if20-presets.lock`).
pub const LOCK_FILE: &str = ".if20-settings.lock";

/// Runs `f` while holding the settings' lock: a mutex within this process, and an exclusive
/// lock on [`LOCK_FILE`] beside `path` across processes (released by the system when its holder
/// ends, even by a crash). When the lock cannot be had (its file cannot be opened, is a folder,
/// or the system refuses to lock it), `f` does not run at all and the reason is returned: an
/// unlocked write could lose another process's change.
fn locked<R>(path: &Path, f: impl FnOnce() -> R) -> Result<R, String> {
    static CHANGES: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one_at_a_time = CHANGES.lock().unwrap_or_else(|e| e.into_inner());
    let dir = path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let _ = fs::create_dir_all(dir);
    let lock_path = dir.join(LOCK_FILE);
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&lock_path)
        .map_err(|e| format!("{}: {e}", lock_path.display()))?;
    lock.lock()
        .map_err(|e| format!("{}: cannot lock: {e}", lock_path.display()))?;
    let r = f();
    drop(lock);
    Ok(r)
}

/// Changes one setting without losing anyone else's: under the settings' lock, reads the file
/// as it is now (another editor or the desktop application may have changed it since this one
/// read it), lets `change` alter only what it means to, and writes it back atomically. Returns
/// the settings as written, for the caller's own view. A file that cannot be read is replaced by
/// the defaults with the change (as a save always did).
pub fn update_at(path: &Path, change: impl FnOnce(&mut Settings)) -> Result<Settings, String> {
    locked(path, || {
        let (mut s, _) = load_from(path);
        change(&mut s);
        save_to(path, &s)?;
        Ok(s)
    })?
}

/// [`update_at`] of the computer's settings ([`settings_path`]).
pub fn update(change: impl FnOnce(&mut Settings)) -> Result<Settings, String> {
    let path = settings_path().ok_or("no settings folder (HOME / APPDATA unset)")?;
    update_at(&path, change)
}

/// The settings file's path (see the module docs), or `None` when the environment names no home
/// folder.
pub fn settings_path() -> Option<PathBuf> {
    nonempty_env("IF20_SETTINGS_FILE").or_else(|| {
        // Keep the existing lower-case XDG path unless a shared root is explicitly set.
        if nonempty_env("IDLE_FOUNDRY_SHARED").is_some() {
            return Some(
                plugin_kit_settings::plugin_dir("IF-20")
                    .ok()?
                    .join("settings.toml"),
            );
        }
        user_data_dir("settings.toml")
    })
}

/// Take IF-20's lock before the kit's own transaction so a concurrent settings card or
/// What's New claim cannot overwrite it. Also enforce IF-20's schema and file size limit.
pub(crate) fn change_star<T>(
    file: &plugin_kit_settings::Settings,
    change: impl FnOnce(&plugin_kit_settings::Settings) -> Option<T>,
) -> Option<T> {
    locked(file.path(), || {
        if load_from(file.path()).1.is_some() {
            return None;
        }
        change(file)
    })
    .ok()?
}

/// The settings at `path`, and what went wrong reading them (`None` when the file is fine or
/// simply missing). Never fails: what cannot be read is the defaults.
pub fn load_from(path: &Path) -> (Settings, Option<String>) {
    let meta = match fs::metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (Settings::default(), None),
        Err(e) => {
            return (
                Settings::default(),
                Some(format!("{}: {e}", path.display())),
            )
        }
    };
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return (
            Settings::default(),
            Some(format!("{}: not a settings file", path.display())),
        );
    }
    match fs::read_to_string(path)
        .map_err(|e| e.to_string())
        .and_then(|t| toml::from_str::<Settings>(&t).map_err(|e| e.to_string()))
    {
        Ok(s) => (s, None),
        Err(e) => (
            Settings::default(),
            Some(format!("{}: {e}", path.display())),
        ),
    }
}

/// The computer's settings ([`load_from`] of [`settings_path`]).
pub fn load() -> (Settings, Option<String>) {
    match settings_path() {
        Some(p) => load_from(&p),
        None => (Settings::default(), None),
    }
}

/// Writes `settings` to `path`, whole and atomically.
pub fn save_to(path: &Path, settings: &Settings) -> Result<(), String> {
    let mut s = settings.clone();
    s.format = FORMAT;
    let text = toml::to_string_pretty(&s).map_err(|e| format!("settings: {e}"))?;
    let dir = path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    static WRITES: AtomicU64 = AtomicU64::new(0);
    let n = WRITES.fetch_add(1, Ordering::Relaxed);
    let tmp = dir.join(format!(".settings.{}-{n}.tmp", std::process::id()));
    fs::write(&tmp, text.as_bytes()).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("{}: {e}", tmp.display())
    })?;
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("{}: {e}", path.display())
    })
}

/// Writes the computer's settings ([`save_to`] of [`settings_path`]).
pub fn save(settings: &Settings) -> Result<(), String> {
    let path = settings_path().ok_or("no settings folder (HOME / APPDATA unset)")?;
    save_to(&path, settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "if20-settings-{tag}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_missing_file_is_the_defaults_and_a_save_reads_back() {
        let d = temp("roundtrip");
        let path = d.join("nested").join("settings.toml");
        let (s, err) = load_from(&path);
        assert_eq!(s, Settings::default());
        assert!(err.is_none());
        assert_eq!(s.skin(), DEFAULT_SKIN);

        let mut s = s;
        s.look.skin = "org.example.night".into();
        save_to(&path, &s).unwrap();
        let (back, err) = load_from(&path);
        assert!(err.is_none(), "{err:?}");
        assert_eq!(back, s);
        assert_eq!(back.skin(), "org.example.night");
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("format = 1"), "{text}");
        assert!(text.contains("[look]"), "{text}");
        // No temporary file is left behind.
        let left: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(left, vec!["settings.toml".to_string()]);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn unknown_keys_are_kept_and_a_bad_file_reads_as_the_defaults() {
        let d = temp("unknown");
        let path = d.join("settings.toml");
        fs::write(
            &path,
            "format = 1\nfuture = 3\n[look]\nskin = \"org.example.a\"\nscale = 1.5\n[audio]\nx = \"y\"\n",
        )
        .unwrap();
        let (mut s, err) = load_from(&path);
        assert!(err.is_none());
        assert_eq!(s.skin(), "org.example.a");
        s.look.skin = DEFAULT_SKIN.into();
        save_to(&path, &s).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        for kept in ["future = 3", "scale = 1.5", "[audio]", "x = \"y\""] {
            assert!(text.contains(kept), "{kept} lost: {text}");
        }

        for bad in ["[look\nskin = 1", "look = 3", "[look]\nskin = 42\n"] {
            fs::write(&path, bad).unwrap();
            let (s, err) = load_from(&path);
            assert_eq!(s, Settings::default(), "{bad}");
            assert!(err.is_some(), "{bad}");
        }
        fs::write(&path, vec![b'#'; (MAX_BYTES + 1) as usize]).unwrap();
        assert!(load_from(&path).1.is_some());
        // A folder where the file should be.
        let (s, err) = load_from(&d);
        assert_eq!(s, Settings::default());
        assert!(err.is_some());
        // An empty skin is the default one.
        fs::write(&path, "[look]\nskin = \"  \"\n").unwrap();
        assert_eq!(load_from(&path).0.skin(), DEFAULT_SKIN);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn the_scroll_direction_and_agents_are_kept_and_default_off() {
        let d = temp("input");
        let path = d.join("settings.toml");
        let (mut s, _) = load_from(&path);
        assert!(!s.input.reverse_scroll);
        assert!(!s.agents.allow);
        s.input.reverse_scroll = true;
        s.agents.allow = true;
        save_to(&path, &s).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(
            text.contains("[input]") && text.contains("reverse_scroll = true"),
            "{text}"
        );
        assert!(
            text.contains("[agents]") && text.contains("allow = true"),
            "{text}"
        );
        let (back, err) = load_from(&path);
        assert!(err.is_none());
        assert!(back.input.reverse_scroll && back.agents.allow);
        // A Wave 4 file (no [input], no [agents]) reads them off.
        fs::write(&path, "format = 1\n[look]\nskin = \"default\"\n").unwrap();
        let (old, err) = load_from(&path);
        assert!(err.is_none());
        assert!(!old.input.reverse_scroll && !old.agents.allow);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn what_s_new_is_claimed_once_per_version_and_never_by_an_older_one() {
        let d = temp("whatsnew");
        let path = d.join("settings.toml");
        let v = env!("CARGO_PKG_VERSION");
        // First opening on this computer: the current release's notes, then never again.
        let first = claim_whats_new(&path, v).expect("first opening shows the notes");
        assert_eq!(first.installed, v);
        assert!(claim_whats_new(&path, v).is_none(), "shown twice");
        assert_eq!(load_from(&path).0.last_version_shown, v);
        // An older version opening afterwards neither shows them nor lowers the mark.
        assert!(claim_whats_new(&path, "0.0.1").is_none());
        assert_eq!(load_from(&path).0.last_version_shown, v);
        // A file that cannot be read shows nothing (rather than on every opening).
        fs::write(&path, "[look\n").unwrap();
        assert!(claim_whats_new(&path, "99.0.0").is_none());
        let _ = fs::remove_dir_all(&d);
    }
}
