//! The drawer's layout manifests and the stock Cycles face.
use super::*;

#[derive(Debug, Deserialize)]
pub struct ArpFaceSpec {
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Deserialize)]
pub struct ArpButtonSpec {
    pub id: String,
    pub label: String,
    pub pos: [f32; 2],
    pub w: f32,
    pub h: f32,
    pub small: bool,
}

#[derive(Debug, Deserialize)]
pub struct ArpWellSpec {
    pub id: String,
    pub label: String,
    pub rect: [f32; 4],
    /// `select`, `drag` or `readout`.
    pub kind: String,
    #[serde(default)]
    pub unit: String,
    /// Drawn as a rotary knob of the cabinet's own hardware, its value in a recessed
    /// seven-segment readout beneath (`[l, t, r, b]`, panel-local).
    #[serde(default)]
    pub knob: Option<ArpKnobSpec>,
}

/// A rotary control: the knob's centre and radius, and the readout window under it.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct ArpKnobSpec {
    pub pos: [f32; 2],
    pub radius: f32,
    pub readout: [f32; 4],
}

#[derive(Debug, Deserialize)]
pub struct ArpManifest {
    pub face: ArpFaceSpec,
    pub border: [f32; 4],
    pub buttons: Vec<ArpButtonSpec>,
    pub wells: Vec<ArpWellSpec>,
    /// The CRT contour well.
    pub display: [f32; 4],
    /// The plot inside it (the pitch rail is to its left).
    pub plot: [f32; 4],
    /// The step-tile trough; tiles span the plot's columns.
    pub steps: [f32; 4],
    /// The centre line of the glass strip above the plot that carries the corner legends.
    #[serde(default)]
    pub legend_y: Option<f32>,
    /// How much larger than their atlas cells the backlit buttons are drawn (the buttons'
    /// `w` / `h` above are already at this size). 1.0 when absent.
    #[serde(default)]
    pub button_scale: Option<f32>,
    #[serde(default)]
    pub sprites: HashMap<String, SpriteMeta>,
    /// The second lane of the cabinets' glass: the layer not being edited, shown live
    /// beneath the plot. A press in it brings that layer up for editing.
    #[serde(default)]
    pub lane: Option<[f32; 4]>,
    /// Engraved captions on the cabinets' plate: `(text, x, y)`, panel-local.
    #[serde(default)]
    pub legends: Vec<(String, f32, f32)>,
    /// Vertical dividers between the cabinets' control groups: `x`.
    #[serde(default)]
    pub dividers: Vec<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ArpButton {
    On,
    LayerPitch,
    LayerVelocity,
    Draw,
    Invert,
    Reverse,
    Auto,
    Skip,
    Wait,
    Hold,
    /// One-shot: ties and muted repeats become attacks again (`Repeats::Retrigger`).
    Retrigger,
    /// One-shot: every step of the loop plays a note (`Repeats::AllNotes`).
    AllNotes,
}

impl ArpButton {
    pub fn from_id(id: &str) -> Option<Self> {
        Some(match id {
            "on" => ArpButton::On,
            "layer_pitch" => ArpButton::LayerPitch,
            "layer_velocity" => ArpButton::LayerVelocity,
            "draw" => ArpButton::Draw,
            "invert" => ArpButton::Invert,
            "reverse" => ArpButton::Reverse,
            "auto" => ArpButton::Auto,
            "skip" => ArpButton::Skip,
            "wait" => ArpButton::Wait,
            "hold" => ArpButton::Hold,
            "retrigger" => ArpButton::Retrigger,
            "all_notes" => ArpButton::AllNotes,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ArpWell {
    Shape,
    Octaves,
    Rate,
    Steps,
    Gate,
    Swing,
    Pattern,
    Loop,
}

impl ArpWell {
    pub fn from_id(id: &str) -> Option<Self> {
        Some(match id {
            "shape" => ArpWell::Shape,
            "octaves" => ArpWell::Octaves,
            "rate" => ArpWell::Rate,
            "steps" => ArpWell::Steps,
            "gate" => ArpWell::Gate,
            "swing" => ArpWell::Swing,
            "pattern" => ArpWell::Pattern,
            "loop" => ArpWell::Loop,
            _ => return None,
        })
    }

    /// The parameter a well sets, if it sets one.
    pub fn param(self) -> Option<ArpParam> {
        match self {
            ArpWell::Shape => Some(ArpParam::Shape),
            ArpWell::Octaves => Some(ArpParam::Octaves),
            ArpWell::Rate => Some(ArpParam::Rate),
            ArpWell::Steps => Some(ArpParam::Steps),
            ArpWell::Gate => Some(ArpParam::Gate),
            ArpWell::Swing => Some(ArpParam::Swing),
            ArpWell::Pattern | ArpWell::Loop => None,
        }
    }
}

/// Each button's and well's place in a manifest's lists.
type Indexes = (Vec<(ArpButton, usize)>, Vec<(ArpWell, usize)>);

/// The arp tab's static plate and sprites. Coordinates are panel-local 4K pixels; the panel
/// is drawn at [`ArpUiState::origin`].
pub struct ArpPanelAssets {
    /// The layout in use: the stock face's, or the animated cabinets' ([`Self::use_cabinet`]).
    pub manifest: ArpManifest,
    /// The layout not in use.
    spare: ArpManifest,
    cabinet: bool,
    pub face: Pixmap,
    pub buttons: Vec<(ArpButton, usize)>,
    pub wells: Vec<(ArpWell, usize)>,
    pub illum_btn: Vec<Pixmap>,
    pub illum_btn_sm: Vec<Pixmap>,
    pub btn_anchor: [f32; 2],
    pub btn_sm_anchor: [f32; 2],
}

impl ArpPanelAssets {
    /// Decodes `arp-face-3d.png`, `arp-manifest.json` and the backlit button atlases.
    pub fn load() -> Self {
        let manifest: ArpManifest =
            serde_json::from_str(ARP_MANIFEST_JSON).expect("arp-manifest.json");
        let spare: ArpManifest = serde_json::from_str(ARP_CABINET_JSON).expect("arp-cabinet.json");
        let face = Pixmap::decode_png(ARP_FACE_PNG).expect("arp-face-3d.png");
        let atlas = |sheet: &Pixmap, key: &str| {
            let m = &manifest.sprites[key];
            let frames = slice_atlas(
                sheet,
                m.cell_w.unwrap_or(196),
                m.cell_h.unwrap_or(100),
                m.cols.unwrap_or(2),
                m.frames.unwrap_or(2),
            );
            (frames, m.anchor)
        };
        let (illum_btn, btn_anchor) = atlas(&crate::panel::atlas::button(), "illum_btn");
        let (illum_btn_sm, btn_sm_anchor) = atlas(&crate::panel::atlas::short(), "illum_btn_sm");
        let (buttons, wells) = Self::index(&manifest);
        Self {
            manifest,
            spare,
            cabinet: false,
            face,
            buttons,
            wells,
            illum_btn,
            illum_btn_sm,
            btn_anchor,
            btn_sm_anchor,
        }
    }

    fn index(m: &ArpManifest) -> Indexes {
        let buttons = m
            .buttons
            .iter()
            .enumerate()
            .filter_map(|(i, b)| ArpButton::from_id(&b.id).map(|k| (k, i)))
            .collect();
        let wells = m
            .wells
            .iter()
            .enumerate()
            .filter_map(|(i, w)| ArpWell::from_id(&w.id).map(|k| (k, i)))
            .collect();
        (buttons, wells)
    }

    /// Lays the drawer out for an animated cabinet (`true`) or the stock face. The two
    /// layouts share the drawer's 3840 x 900 footprint, so only hits and drawing change.
    pub fn use_cabinet(&mut self, cabinet: bool) {
        if self.cabinet != cabinet {
            std::mem::swap(&mut self.manifest, &mut self.spare);
            (self.buttons, self.wells) = Self::index(&self.manifest);
            self.cabinet = cabinet;
        }
    }

    pub fn cabinet(&self) -> bool {
        self.cabinet
    }

    pub fn width(&self) -> u32 {
        self.face.width()
    }

    pub fn height(&self) -> u32 {
        self.face.height()
    }

    /// The scale the button atlases are drawn at (the manifest's `button_scale`, else 1).
    pub fn button_scale(&self) -> f32 {
        self.manifest
            .button_scale
            .filter(|s| s.is_finite() && *s > 0.0)
            .unwrap_or(1.0)
    }

    pub fn button_spec(&self, b: ArpButton) -> Option<&ArpButtonSpec> {
        self.buttons
            .iter()
            .find(|(k, _)| *k == b)
            .map(|(_, i)| &self.manifest.buttons[*i])
    }

    pub fn well_spec(&self, w: ArpWell) -> Option<&ArpWellSpec> {
        self.wells
            .iter()
            .find(|(k, _)| *k == w)
            .map(|(_, i)| &self.manifest.wells[*i])
    }
}
