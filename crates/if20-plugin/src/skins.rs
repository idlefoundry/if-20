//! Skin packs for the IF-20's editor, in Idle Foundry's skin pack format (plugin-kit's
//! K-SKIN-PACK, the CA-72's `docs/skin-packs.md`): a folder (or one `.ifskin` file) holding a
//! `skin.toml` manifest, its licence and its assets, read as untrusted input by
//! `plugin-kit-skin-pack` (no link followed, no path outside the pack, nothing executable,
//! every file within its limits). A pack for another plug-in, under a malformed manifest, or
//! breaking a limit is rejected and never drawn with.
//!
//! The built-in skin, [`DEFAULT_SKIN`], is the IF-20's own panel and is always there. Packs are
//! found in `<user data>/IF-20/Skins` (`IF20_SKINS_DIR` names another folder). The editor draws
//! with the one `settings.toml` names ([`crate::settings`]); a pack that has gone, or no longer
//! passes its checks, falls back to the built-in skin, which the editor says.
//!
//! The IF-20's `[look]` table: `base = "default"` (the panel the pack dresses: the only one),
//! and `accent = "#rrggbb"`, the ink of the preset display and the preset menu. The panel's
//! artwork itself is shared by external packs; what a pack may change grows here,
//! one checked property at a time.

use std::fs;
use std::path::{Path, PathBuf};

use plugin_kit_skin_pack::{Context, Limits, Pack, Severity};

use crate::user_presets::{nonempty_env, user_data_dir};

/// The built-in skin's id: the IF-20's own panel.
pub const DEFAULT_SKIN: &str = "default";
/// The plug-in id packs name in their manifest (`plugin = "if-20"`).
pub const PLUGIN_ID: &str = "if-20";
/// The most packs a folder is searched for.
const MOST_PACKS: usize = 64;

/// A skin the editor can draw with.
#[derive(Clone, Debug, PartialEq)]
pub struct Skin {
    /// The manifest's id ([`DEFAULT_SKIN`] for the built-in one).
    pub id: String,
    /// What the theme selector shows.
    pub name: String,
    pub summary: Option<String>,
    /// The preset display's and preset menu's ink (`None`: the built-in amber).
    pub accent: Option<[u8; 3]>,
    /// Where the pack was found (`None` for the built-in skin).
    pub source: Option<PathBuf>,
}

impl Skin {
    /// The IF-20's own panel.
    pub fn builtin() -> Self {
        Self {
            id: DEFAULT_SKIN.to_string(),
            name: "DEFAULT".to_string(),
            summary: Some("The IF-20's own panel.".to_string()),
            accent: None,
            source: None,
        }
    }

    /// Whether this is the built-in skin.
    pub fn is_builtin(&self) -> bool {
        self.source.is_none()
    }
}

/// The skins found: the built-in one first, then the packs that passed their checks (by name),
/// and the packs that did not, with why.
#[derive(Clone, Debug, Default)]
pub struct Discovery {
    pub skins: Vec<Skin>,
    pub rejected: Vec<(PathBuf, String)>,
}

impl Discovery {
    /// The skin `id` names, or the built-in skin and why when no usable pack has that id.
    pub fn resolve(&self, id: &str) -> (Skin, Option<String>) {
        if let Some(s) = self.skins.iter().find(|s| s.id == id) {
            return (s.clone(), None);
        }
        let why = self
            .rejected
            .iter()
            .find(|(p, _)| p.file_stem().and_then(|n| n.to_str()) == Some(id))
            .map_or_else(
                || format!("skin {id} not found"),
                |(_, e)| format!("skin {id} rejected: {e}"),
            );
        (Skin::builtin(), Some(why))
    }

    /// The skin after (`step` 1) or before (-1) `id`, wrapping (the first after an unknown id).
    pub fn step(&self, id: &str, step: isize) -> Skin {
        if self.skins.is_empty() {
            return Skin::builtin();
        }
        let n = self.skins.len() as isize;
        let at = self.skins.iter().position(|s| s.id == id);
        let i = match at {
            Some(i) => (i as isize + step).rem_euclid(n),
            None => 0,
        };
        self.skins[i as usize].clone()
    }
}

/// The folder skin packs are installed in (see the module docs).
pub fn skins_dir() -> Option<PathBuf> {
    nonempty_env("IF20_SKINS_DIR").or_else(|| user_data_dir("Skins"))
}

/// The checks' context for an installed (third-party) pack.
fn context() -> Context<'static> {
    Context {
        plugin: PLUGIN_ID,
        official: &[],
        official_licence: "GPL-3.0-or-later",
        built_in: false,
        test_drawings: true,
        keys: &[],
        plugin_version: Some(env!("CARGO_PKG_VERSION")),
    }
}

/// The IF-20's reading of a checked pack's `[look]` table.
fn read_look(pack: &Pack) -> Result<Option<[u8; 3]>, String> {
    let Some(look) = &pack.manifest.look else {
        return Ok(None);
    };
    let table = look.as_table().ok_or("[look] is not a table")?;
    for key in table.keys() {
        if key != "base" && key != "accent" {
            return Err(format!("[look] {key}: not something an IF-20 skin sets"));
        }
    }
    if let Some(base) = table.get("base") {
        if base.as_str() != Some(DEFAULT_SKIN) {
            return Err(format!(
                "[look] base: {base} (the IF-20 has \"{DEFAULT_SKIN}\")"
            ));
        }
    }
    match table.get("accent") {
        None => Ok(None),
        Some(v) => v
            .as_str()
            .and_then(parse_hex_colour)
            .map(Some)
            .ok_or_else(|| format!("[look] accent: {v} is not \"#rrggbb\"")),
    }
}

/// `#rrggbb` as its three bytes.
pub fn parse_hex_colour(s: &str) -> Option<[u8; 3]> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let b = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some([b(0)?, b(2)?, b(4)?])
}

/// The pack at `path`, checked, as a skin; or why it is not one.
pub fn open_pack(path: &Path) -> Result<Skin, String> {
    let pack = Pack::open(path, &Limits::default(), &context()).map_err(|report| {
        report
            .findings
            .iter()
            .find(|f| f.severity == Severity::Reject)
            .map_or_else(|| "rejected".to_string(), |f| f.message.clone())
    })?;
    let accent = read_look(&pack)?;
    if pack.manifest.id == DEFAULT_SKIN
        || crate::panel::wave4::THEMES
            .iter()
            .any(|t| t.id == pack.manifest.id)
    {
        return Err(format!(
            "the id {} belongs to a built-in skin",
            pack.manifest.id
        ));
    }
    Ok(Skin {
        id: pack.manifest.id.clone(),
        name: pack.manifest.name.to_uppercase(),
        summary: pack.manifest.summary.clone(),
        accent,
        source: Some(path.to_path_buf()),
    })
}

/// The skins in `dir` (each folder or `.ifskin` file a pack; hidden entries skipped), the
/// built-in one first. A missing folder holds only the built-in skin.
pub fn discover_in(dir: &Path) -> Discovery {
    let mut d = Discovery {
        skins: vec![Skin::builtin()],
        rejected: Vec::new(),
    };
    let Ok(rd) = fs::read_dir(dir) else {
        return d;
    };
    let mut paths: Vec<PathBuf> = rd
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or(".");
            if name.starts_with('.') {
                return false;
            }
            // A link is never followed (`symlink_metadata`), as the pack reader never follows one.
            match fs::symlink_metadata(p) {
                Ok(m) if m.is_dir() => true,
                Ok(m) if m.is_file() => p
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("ifskin")),
                _ => false,
            }
        })
        .collect();
    paths.sort();
    paths.truncate(MOST_PACKS);
    for p in paths {
        match open_pack(&p) {
            Ok(s) if d.skins.iter().any(|o| o.id == s.id) => d
                .rejected
                .push((p, format!("a second pack with the id {}", s.id))),
            Ok(s) => d.skins.push(s),
            Err(e) => d.rejected.push((p, e)),
        }
    }
    d.skins[1..].sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
    d
}

/// The installed skins ([`discover_in`] of [`skins_dir`]).
pub fn discover() -> Discovery {
    let mut d = match skins_dir() {
        Some(d) => discover_in(&d),
        None => Discovery {
            skins: vec![Skin::builtin()],
            rejected: Vec::new(),
        },
    };
    d.add_panels();
    d
}

impl Discovery {
    pub(crate) fn add_panels(&mut self) {
        self.skins
            .extend(crate::panel::wave4::THEMES.iter().map(|t| Skin {
                id: t.id.into(),
                name: t.name.into(),
                summary: Some("Animated Cycles panel".into()),
                accent: Some(t.accent),
                source: None,
            }));
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "if20-skins-{tag}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// A minimal valid IF-20 pack in `dir/<folder>`.
    pub(crate) fn pack(dir: &Path, folder: &str, id: &str, name: &str, look: &str) -> PathBuf {
        let p = dir.join(folder);
        fs::create_dir_all(&p).unwrap();
        fs::write(
            p.join("skin.toml"),
            format!(
                "format = 1\nid = \"{id}\"\nname = \"{name}\"\nversion = \"1.0.0\"\n\
                 plugin = \"if-20\"\nsummary = \"A test skin.\"\nlicense = \"CC0-1.0\"\n\
                 license_files = [\"LICENSE.txt\"]\n\n[[creators]]\nname = \"Test\"\n\
                 role = \"colours\"\n\n{look}"
            ),
        )
        .unwrap();
        fs::write(p.join("LICENSE.txt"), "CC0 1.0 Universal\n").unwrap();
        p
    }

    #[test]
    fn a_missing_folder_has_only_the_builtin_skin() {
        let d = discover_in(Path::new("/nonexistent/if20/skins"));
        assert_eq!(d.skins, vec![Skin::builtin()]);
        assert!(d.rejected.is_empty());
        let (s, why) = d.resolve(DEFAULT_SKIN);
        assert!(s.is_builtin() && why.is_none());
    }

    #[test]
    fn valid_packs_are_found_and_bad_ones_rejected_with_why() {
        let dir = temp("discover");
        pack(
            &dir,
            "night",
            "org.example.night",
            "Night",
            "[look]\nbase = \"default\"\naccent = \"#7fd0ff\"\n",
        );
        pack(&dir, "plain", "org.example.plain", "Plain", "");
        pack(&dir, "other", "org.example.other", "Other", "")
            .join("skin.toml")
            .exists()
            .then(|| {
                let m = dir.join("other").join("skin.toml");
                let t = fs::read_to_string(&m).unwrap().replace("if-20", "ca-72");
                fs::write(m, t).unwrap();
            });
        pack(
            &dir,
            "badlook",
            "org.example.badlook",
            "Bad",
            "[look]\naccent = \"blue\"\n",
        );
        pack(
            &dir,
            "script",
            "org.example.script",
            "Script",
            "[look]\nscript = \"x\"\n",
        );
        pack(&dir, "zz-dupe", "org.example.night", "Night Again", "");
        let official = pack(&dir, "official", "com.idlefoundry.fake", "Fake", "");
        fs::create_dir_all(dir.join("empty")).unwrap();
        fs::create_dir_all(dir.join(".hidden")).unwrap();
        fs::write(dir.join("notes.txt"), "x").unwrap();
        // An executable dressed as a picture.
        let exe = pack(&dir, "exe", "org.example.exe", "Exe", "");
        fs::write(exe.join("panel.png"), b"\x7fELF\x02\x01\x01rest").unwrap();

        let d = discover_in(&dir);
        let ids: Vec<&str> = d.skins.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![DEFAULT_SKIN, "org.example.night", "org.example.plain"]
        );
        let night = &d.skins[1];
        assert_eq!(night.name, "NIGHT");
        assert_eq!(night.accent, Some([0x7f, 0xd0, 0xff]));
        assert_eq!(night.source.as_deref(), Some(dir.join("night").as_path()));
        assert_eq!(d.skins[2].accent, None);

        let rejected: Vec<String> = d
            .rejected
            .iter()
            .map(|(p, _)| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        for r in [
            "other", "badlook", "script", "zz-dupe", "official", "empty", "exe",
        ] {
            assert!(
                rejected.contains(&r.to_string()),
                "{r} not rejected: {:?}",
                d.rejected
            );
        }
        assert!(!rejected.contains(&"notes.txt".to_string()));
        assert!(!rejected.iter().any(|r| r.starts_with('.')));
        assert!(official.exists());

        // Choosing: found, missing and rejected ids; stepping wraps.
        let (s, why) = d.resolve("org.example.night");
        assert_eq!(s.id, "org.example.night");
        assert!(why.is_none());
        let (s, why) = d.resolve("org.example.gone");
        assert!(s.is_builtin());
        assert!(why.unwrap().contains("not found"));
        let (s, why) = d.resolve("badlook");
        assert!(s.is_builtin());
        assert!(why.unwrap().contains("rejected"));
        assert_eq!(d.step(DEFAULT_SKIN, 1).id, "org.example.night");
        assert_eq!(d.step("org.example.plain", 1).id, DEFAULT_SKIN);
        assert_eq!(d.step(DEFAULT_SKIN, -1).id, "org.example.plain");
        assert_eq!(d.step("org.example.gone", 1).id, DEFAULT_SKIN);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn colours_are_six_hex_digits() {
        assert_eq!(parse_hex_colour("#ff8000"), Some([255, 128, 0]));
        assert_eq!(parse_hex_colour("#FFb200"), Some([255, 178, 0]));
        for bad in ["ff8000", "#ff800", "#ff80000", "#gg8000", "", "#"] {
            assert_eq!(parse_hex_colour(bad), None, "{bad}");
        }
    }
}
