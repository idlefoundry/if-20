//! Editor theme packs: the embedded default 3D pack plus installed Stage 2 theme packs.
//!
//! A pack is the directory layout of `vst-pack/` (four manifests, faces and sprite atlases,
//! every atlas named by its manifest's `file` field) plus an optional `theme.json` holding the
//! per-pack geometry and colours that used to be hand-edited into `panel.rs` / `lfo.rs` on the
//! theme branches. Loading from a directory is fallible and never panics; callers fall back to
//! [`PanelPack::embedded`] as a whole (never per file).
//!
//! Decoding and compositing happen on the GUI thread only; nothing here is touched by the
//! audio thread.
use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use tiny_skia::Pixmap;

/// Stable id of the embedded default pack (`crates/if20-plugin/vst-pack`).
pub const DEFAULT_THEME_ID: &str = "default";

/// Themes the editor offers, in cycle order. `default` is embedded; the rest are loaded from
/// the installed theme directory (see [`theme_root`]).
pub const THEME_IDS: &[&str] = &[DEFAULT_THEME_ID, "brass-orrery", "eastern-bloc"];

macro_rules! embedded_files {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../vst-pack/", $name)) as &'static [u8])),*]
    };
}

static EMBEDDED: &[(&str, &[u8])] = embedded_files![
    "manifest.json",
    "lfo-manifest.json",
    "output-manifest.json",
    "arp-manifest.json",
    "face-3d.png",
    "bar-3d.png",
    "output-face-3d.png",
    "lfo-face-3d.png",
    "arp-face-3d.png",
    "knob-large-atlas.png",
    "knob-large-detent-atlas.png",
    "knob-small-atlas.png",
    "slide-switch-atlas.png",
    "trig-button-atlas.png",
    "patch-plugs-atlas.png",
    "illum-btn-atlas.png",
    "illum-btn-sm-atlas.png",
    "illum-btn-xs-atlas.png",
];

#[derive(Debug, Clone, PartialEq)]
pub enum PackError {
    UnknownTheme(String),
    NoThemeRoot,
    Missing(PathBuf, String),
    BadJson(String, String),
    BadPng(String),
    BadSprite(String),
}

impl fmt::Display for PackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PackError::UnknownTheme(id) => write!(f, "unknown theme '{id}'"),
            PackError::NoThemeRoot => write!(f, "no theme folder (APPDATA / HOME unset)"),
            PackError::Missing(p, e) => write!(f, "cannot read {}: {e}", p.display()),
            PackError::BadJson(n, e) => write!(f, "invalid {n}: {e}"),
            PackError::BadPng(n) => write!(f, "cannot decode {n}"),
            PackError::BadSprite(s) => write!(f, "bad sprite atlas: {s}"),
        }
    }
}

impl std::error::Error for PackError {}

/// Radii in either 2400-wide design units (multiplied by `face.w / 2400`) or face pixels.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Units {
    #[default]
    Design,
    Face,
}

/// Per-pack geometry and colour that the compositor cannot read from the manifests.
/// `Default` reproduces the embedded pack's hard-coded values exactly.
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct PackStyle {
    pub name: String,
    pub radius_units: Units,
    /// Body radius per knob sprite inside which a rotating knob is rotated (shadow locked outside).
    pub knob_body_r: HashMap<String, f32>,
    pub knob_body_r_default: f32,
    /// MIDI Learn ring radius per knob sprite, plus padding.
    pub midi_body_r: HashMap<String, f32>,
    pub midi_body_r_default: f32,
    pub midi_ring_pad: f32,
    /// Studio light gain `a - bu*u - bc*|2u-1| - bv*v`.
    pub light: [f32; 4],
    /// LED colour per LED id: "amber" or "red".
    pub led_colors: HashMap<String, String>,
    /// Left edge of the patchbay redraw band, in design units.
    pub patchbay_x: f32,
    /// LFO knob sprite in `lfo-manifest.json`, and an optional fluted sprite for WAVE / RATE.
    pub lfo_knob_sprite: String,
    pub lfo_fluted_sprite: Option<String>,
    /// Optional wider LFO button sprite used when a button is at least 96 px wide.
    pub lfo_wide_button_sprite: Option<String>,
    /// LFO button legend ink, lit and unlit (RGBA).
    pub lfo_ink_lit: [u8; 4],
    pub lfo_ink_unlit: [u8; 4],
}

impl Default for PackStyle {
    fn default() -> Self {
        Self {
            name: "Default".into(),
            radius_units: Units::Design,
            knob_body_r: HashMap::from([("knob_large".to_string(), 48.1)]),
            knob_body_r_default: 37.2,
            midi_body_r: HashMap::from([("knob_small".to_string(), 37.2)]),
            midi_body_r_default: 48.1,
            midi_ring_pad: 7.0,
            light: [1.03, 0.14, 0.0, 0.02],
            led_colors: HashMap::from([("on".to_string(), "amber".to_string())]),
            patchbay_x: 1380.0,
            lfo_knob_sprite: "knob_small".into(),
            lfo_fluted_sprite: None,
            lfo_wide_button_sprite: None,
            lfo_ink_lit: [24, 11, 4, 242],
            lfo_ink_unlit: [216, 178, 138, 215],
        }
    }
}

impl PackStyle {
    /// Knob body radius in face pixels for `sprite`.
    pub fn knob_body_r(&self, sprite: &str, sk: f32) -> f32 {
        let r = *self
            .knob_body_r
            .get(sprite)
            .unwrap_or(&self.knob_body_r_default);
        self.scale(r, sk)
    }

    /// MIDI Learn ring radius (body + pad) in face pixels for `sprite`.
    pub fn midi_ring_r(&self, sprite: &str, sk: f32) -> f32 {
        let r = *self
            .midi_body_r
            .get(sprite)
            .unwrap_or(&self.midi_body_r_default);
        self.scale(r, sk) + self.scale(self.midi_ring_pad, sk)
    }

    fn scale(&self, v: f32, sk: f32) -> f32 {
        match self.radius_units {
            Units::Design => v * sk,
            Units::Face => v,
        }
    }

    pub fn light_gain(&self, u: f32, v: f32) -> f32 {
        let [a, bu, bc, bv] = self.light;
        a - bu * u - bc * ((u - 0.5).abs() * 2.0) - bv * v
    }

    pub fn led_is_amber(&self, id: &str) -> bool {
        self.led_colors.get(id).is_some_and(|c| c == "amber")
    }
}

/// Where a pack came from (tests assert this so a silent fallback cannot pass).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackSource {
    Embedded,
    Directory(PathBuf),
}

/// Every file of one pack, read up front, plus its style.
#[derive(Clone)]
pub struct PanelPack {
    pub id: String,
    pub source: PackSource,
    pub style: PackStyle,
    files: HashMap<String, Cow<'static, [u8]>>,
}

impl fmt::Debug for PanelPack {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PanelPack")
            .field("id", &self.id)
            .field("source", &self.source)
            .field("files", &self.files.len())
            .finish()
    }
}

#[derive(Deserialize)]
struct SpriteFiles {
    #[serde(default)]
    sprites: HashMap<String, SpriteFile>,
}

#[derive(Deserialize)]
struct SpriteFile {
    file: Option<String>,
}

const MANIFESTS: [&str; 4] = [
    "manifest.json",
    "lfo-manifest.json",
    "output-manifest.json",
    "arp-manifest.json",
];
const FACES: [&str; 5] = [
    "face-3d.png",
    "bar-3d.png",
    "output-face-3d.png",
    "lfo-face-3d.png",
    "arp-face-3d.png",
];

/// Root of installed theme packs: `IF20_THEME_DIR` if set, else
/// `%APPDATA%\Idle Foundry\IF-20\Themes` (Windows),
/// `~/Library/Application Support/Idle Foundry/IF-20/Themes` (macOS),
/// `$XDG_DATA_HOME|~/.local/share/idle-foundry/if-20/themes` (Linux).
pub fn theme_root() -> Option<PathBuf> {
    let env = |k: &str| {
        std::env::var_os(k)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    if let Some(d) = env("IF20_THEME_DIR") {
        return Some(d);
    }
    if cfg!(target_os = "windows") {
        env("APPDATA").map(|a| a.join("Idle Foundry").join("IF-20").join("Themes"))
    } else if cfg!(target_os = "macos") {
        env("HOME").map(|h| {
            h.join("Library/Application Support")
                .join("Idle Foundry")
                .join("IF-20")
                .join("Themes")
        })
    } else {
        env("XDG_DATA_HOME")
            .or_else(|| env("HOME").map(|h| h.join(".local/share")))
            .map(|d| d.join("idle-foundry").join("if-20").join("themes"))
    }
}

/// Stack heights of theme `id` from its two manifests only (no PNG decode, cheap).
pub fn aspect_for_theme(id: &str) -> Result<(f64, f64), PackError> {
    let id = canonical_theme_id(id);
    if id == DEFAULT_THEME_ID {
        return PanelPack::embedded().aspect_heights();
    }
    let dir = theme_root().ok_or(PackError::NoThemeRoot)?.join(id);
    let mut files = HashMap::new();
    for m in ["manifest.json", "output-manifest.json"] {
        let p = dir.join(m);
        let b = std::fs::read(&p).map_err(|e| PackError::Missing(p, e.to_string()))?;
        files.insert(m.to_string(), Cow::Owned(b));
    }
    PanelPack {
        id: id.into(),
        source: PackSource::Directory(dir),
        style: PackStyle::default(),
        files,
    }
    .aspect_heights()
}

/// Canonical theme id for a stored string: unknown ids map to the default.
pub fn canonical_theme_id(id: &str) -> &'static str {
    THEME_IDS
        .iter()
        .copied()
        .find(|t| *t == id)
        .unwrap_or(DEFAULT_THEME_ID)
}

/// Next theme id in cycle order.
pub fn next_theme_id(id: &str) -> &'static str {
    let i = THEME_IDS.iter().position(|t| *t == id).unwrap_or(0);
    THEME_IDS[(i + 1) % THEME_IDS.len()]
}

impl PanelPack {
    /// The default pack compiled into the binary. Always valid (tested).
    pub fn embedded() -> Self {
        Self {
            id: DEFAULT_THEME_ID.into(),
            source: PackSource::Embedded,
            style: PackStyle::default(),
            files: EMBEDDED
                .iter()
                .map(|(n, b)| (n.to_string(), Cow::Borrowed(*b)))
                .collect(),
        }
    }

    /// Loads theme `id`: the embedded pack for `default`, otherwise `<theme_root>/<id>/`.
    pub fn load(id: &str) -> Result<Self, PackError> {
        if id == DEFAULT_THEME_ID {
            return Ok(Self::embedded());
        }
        if !THEME_IDS.contains(&id) {
            return Err(PackError::UnknownTheme(id.into()));
        }
        let root = theme_root().ok_or(PackError::NoThemeRoot)?;
        Self::from_directory(id, &root.join(id))
    }

    /// Reads every manifest, face and referenced atlas of a pack directory. Fails (never
    /// panics) on any missing or unparsable file; PNG decoding is checked by the renderer.
    pub fn from_directory(id: &str, dir: &Path) -> Result<Self, PackError> {
        let read = |name: &str| -> Result<Vec<u8>, PackError> {
            let p = dir.join(name);
            std::fs::read(&p).map_err(|e| PackError::Missing(p, e.to_string()))
        };
        let mut files: HashMap<String, Cow<'static, [u8]>> = HashMap::new();
        let mut wanted: Vec<String> = FACES.iter().map(|s| s.to_string()).collect();
        for m in MANIFESTS {
            let bytes = read(m)?;
            let parsed: SpriteFiles = serde_json::from_slice(&bytes)
                .map_err(|e| PackError::BadJson(m.into(), e.to_string()))?;
            for s in parsed.sprites.values() {
                if let Some(f) = &s.file {
                    if f.contains("..") || f.contains('/') || f.contains('\\') {
                        return Err(PackError::BadSprite(format!("{m}: file name {f}")));
                    }
                    wanted.push(f.clone());
                }
            }
            files.insert(m.into(), Cow::Owned(bytes));
        }
        wanted.sort();
        wanted.dedup();
        for f in wanted {
            let bytes = read(&f)?;
            files.insert(f, Cow::Owned(bytes));
        }
        let style = match std::fs::read(dir.join("theme.json")) {
            Ok(b) => serde_json::from_slice(&b)
                .map_err(|e| PackError::BadJson("theme.json".into(), e.to_string()))?,
            Err(_) => PackStyle::default(),
        };
        Ok(Self {
            id: id.into(),
            source: PackSource::Directory(dir.to_path_buf()),
            style,
            files,
        })
    }

    pub fn bytes(&self, name: &str) -> Result<&[u8], PackError> {
        self.files
            .get(name)
            .map(|c| c.as_ref())
            .ok_or_else(|| PackError::Missing(PathBuf::from(name), "not in pack".into()))
    }

    pub fn json(&self, name: &str) -> Result<&str, PackError> {
        std::str::from_utf8(self.bytes(name)?)
            .map_err(|e| PackError::BadJson(name.into(), e.to_string()))
    }

    pub fn png(&self, name: &str) -> Result<Pixmap, PackError> {
        Pixmap::decode_png(self.bytes(name)?).map_err(|_| PackError::BadPng(name.into()))
    }

    /// Logical aspect heights (collapsed, expanded) for a 3840-wide stack, from the manifests
    /// alone (no PNG decode), so `Editor::size()` can answer before any window exists.
    pub fn aspect_heights(&self) -> Result<(f64, f64), PackError> {
        #[derive(Deserialize)]
        struct Face {
            h: f64,
        }
        #[derive(Deserialize)]
        struct Main {
            face: Face,
        }
        #[derive(Deserialize)]
        struct OutFace {
            h: f64,
            bar_h: f64,
        }
        #[derive(Deserialize)]
        struct Out {
            face: OutFace,
        }
        let m: Main = serde_json::from_str(self.json("manifest.json")?)
            .map_err(|e| PackError::BadJson("manifest.json".into(), e.to_string()))?;
        let o: Out = serde_json::from_str(self.json("output-manifest.json")?)
            .map_err(|e| PackError::BadJson("output-manifest.json".into(), e.to_string()))?;
        let collapsed = m.face.h + o.face.bar_h;
        Ok((collapsed, collapsed + o.face.h))
    }

    /// Decodes a sprite atlas named by a manifest's `file`, checking the atlas covers the cells.
    pub fn atlas(
        &self,
        file: &str,
        cell_w: u32,
        cell_h: u32,
        cols: u32,
        frames: u32,
    ) -> Result<Vec<Pixmap>, PackError> {
        let img = self.png(file)?;
        let cols = cols.max(1);
        let rows = frames.div_ceil(cols);
        if cell_w == 0
            || cell_h == 0
            || frames == 0
            || img.width() < cell_w * cols
            || img.height() < cell_h * rows
        {
            return Err(PackError::BadSprite(format!(
                "{file}: {}x{} too small for {frames} cells of {cell_w}x{cell_h} in {cols} columns",
                img.width(),
                img.height()
            )));
        }
        Ok(crate::panel::slice_atlas(
            &img, cell_w, cell_h, cols, frames,
        ))
    }
}
