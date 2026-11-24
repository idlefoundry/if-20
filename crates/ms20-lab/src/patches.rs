//! Panel jacks and patch cables, read from the early-production drawings.
use ms20_circuit::{
    Panel, Trims,
    circuit::{self, Build},
    part::{Kind, Section, Taper},
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Jack {
    J1,
    J2,
    J3,
    J4,
    J5,
    J6,
    J7,
    J8,
    J9,
    J10,
    J11,
    J12,
    J13,
    J14,
    J15,
    J16,
    J17,
    J18,
    J19,
    J20,
    J21,
    J22,
    J23,
    J24,
    J25,
    J26,
    J27,
    J28,
    J29,
    J30,
    J31,
    J32,
    J33,
    J34,
    J35,
    /// Not on the drawing: the K-2 MK II's PWM IN, on builds whose `circuit::PwmIn` has the jack
    /// (`Jack::exists_on`). Its inventory is `PWM_IN`, apart from the drawing's `JACKS`.
    PwmIn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Direction {
    Input,
    Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JackInfo {
    pub jack: Jack,
    pub name: &'static str,
    pub direction: Direction,
    pub net: &'static str,
    /// PHONES is inventoried but excluded from the voice under D4.
    pub section: Option<Section>,
    pub normal: Option<&'static str>,
}

macro_rules! jack {
    ($id:ident, $name:literal, $dir:ident, $net:literal, $section:ident, $normal:expr) => {
        JackInfo {
            jack: Jack::$id,
            name: $name,
            direction: Direction::$dir,
            net: $net,
            section: Some(Section::$section),
            normal: $normal,
        }
    };
}

pub const JACKS: [JackInfo; 35] = [
    jack!(
        J1,
        "ESP SIGNAL IN",
        Input,
        "esp_input",
        ExternalSignalProcessor,
        None
    ),
    jack!(J2, "S/H IN", Input, "sh_input", SampleHold, None),
    jack!(
        J3,
        "MG TRIANGLE OUT",
        Output,
        "mg_triangle",
        ModulationGenerator,
        None
    ),
    jack!(
        J4,
        "TOTAL EXT",
        Input,
        "total_modulation",
        TotalModulation,
        Some("mg_triangle")
    ),
    jack!(J5, "S/H CLOCK", Input, "sh_clock", SampleHold, None),
    jack!(
        J6,
        "VCO 1+2 EXT FREQ",
        Input,
        "external_pitch",
        TotalModulation,
        Some("eg1_vco")
    ),
    jack!(
        J7,
        "MG RECTANGLE OUT",
        Output,
        "mg_pulse",
        ModulationGenerator,
        None
    ),
    jack!(J8, "S/H OUT", Output, "sh_output", SampleHold, None),
    jack!(
        J9,
        "ESP AMP OUT",
        Output,
        "esp_amplifier_out",
        ExternalSignalProcessor,
        None
    ),
    jack!(J10, "MVCA IN", Input, "mvca_input", ModulationVca, None),
    jack!(J11, "EG1 REVERSE OUT", Output, "eg1_reverse", Eg1, None),
    jack!(J12, "EG1 OUT", Output, "eg1_j12", Eg1, None),
    jack!(J13, "EXT SIGNAL IN", Input, "ext_signal", Mixer, Some("0")),
    jack!(
        J14,
        "HPF EXT CUTOFF FREQ",
        Input,
        "hp_eg",
        HighPass,
        Some("eg2_vcf")
    ),
    jack!(J15, "MVCA CONTROL", Input, "eg1_mvca", ModulationVca, None),
    jack!(J16, "MVCA OUT", Output, "mvca_output", ModulationVca, None),
    jack!(
        J17,
        "ESP BPF OUT",
        Output,
        "esp_filter_out",
        ExternalSignalProcessor,
        None
    ),
    jack!(
        J18,
        "ESP F-V CV OUT",
        Output,
        "esp_cv_out",
        ExternalSignalProcessor,
        None
    ),
    jack!(J19, "PINK NOISE", Output, "pink", Noise, None),
    jack!(
        J20,
        "EG1 TRIG IN",
        Input,
        "eg1_trigger",
        Eg1,
        Some("eg2_trigger")
    ),
    jack!(
        J21,
        "LPF EXT CUTOFF FREQ",
        Input,
        "lp_eg",
        LowPass,
        Some("eg2_vcf")
    ),
    jack!(J22, "INITIAL GAIN", Input, "initial", VcaOutput, None),
    jack!(J23, "EG2 REVERSE OUT", Output, "eg2_reverse", Eg2, None),
    jack!(J24, "VCO2 CV IN", Input, "vco2_cv", Vco2, Some("vco1_cv")),
    jack!(J25, "WHITE NOISE", Output, "white", Noise, None),
    jack!(
        J26,
        "VCO1+2 CV IN",
        Input,
        "vco1_cv",
        Keyboard,
        Some("keyboard_cv")
    ),
    jack!(
        J27,
        "EG1+2 TRIG IN",
        Input,
        "eg2_trigger",
        Eg2,
        Some("keyboard_normal_trigger")
    ),
    jack!(J28, "CONTROL WHEEL OUT", Output, "wheel", Wheel, None),
    jack!(
        J29,
        "ESP ENV OUT",
        Output,
        "esp_envelope_out",
        ExternalSignalProcessor,
        None
    ),
    jack!(
        J30,
        "ESP TRIG OUT",
        Output,
        "esp_trigger_out",
        ExternalSignalProcessor,
        None
    ),
    jack!(J31, "MOMENTARY SWITCH OUT", Output, "button", Wheel, None),
    jack!(
        J32,
        "KBD TRIG OUT",
        Output,
        "keyboard_trigger",
        Keyboard,
        None
    ),
    jack!(J33, "KBD CV OUT", Output, "keyboard_cv", Keyboard, None),
    JackInfo {
        jack: Jack::J34,
        name: "PHONES",
        direction: Direction::Output,
        net: "phones_left / phones_right",
        section: None,
        normal: None,
    },
    jack!(J35, "SIGNAL OUT", Output, "signal_output", VcaOutput, None),
];

/// VCO 1's PWM IN, a switched jack at VR9's top whose normal is the PW divider. It isn't on the
/// drawing, so it isn't in `JACKS`; only a build with `circuit::PwmIn::Reference20261123` has it, and
/// a cable into it on any other build is refused (`validate_cables_for`).
pub const PWM_IN: JackInfo = JackInfo {
    jack: Jack::PwmIn,
    name: "PWM IN",
    direction: Direction::Input,
    net: "vco1_pw_reference",
    section: Some(Section::Vco1),
    normal: Some("vco1_pw_normal"),
};

impl Jack {
    pub fn info(self) -> &'static JackInfo {
        if self == Self::PwmIn {
            return &PWM_IN;
        }
        JACKS
            .iter()
            .find(|j| j.jack == self)
            .expect("complete jack inventory")
    }
    /// Whether `build` has this jack: every drawn jack is on every build; PWM IN only where the
    /// build's `pwm_in` has it.
    pub fn exists_on(self, build: Build) -> bool {
        self != Self::PwmIn || build.pwm_in.jack()
    }
    pub fn designator(self) -> String {
        format!("{self:?}")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cable {
    pub ends: [Jack; 2],
}
impl Cable {
    pub const fn new(a: Jack, b: Jack) -> Self {
        Self { ends: [a, b] }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Patch {
    pub panel: Panel,
    pub cables: Vec<Cable>,
}

pub fn validate_cables(cables: &[Cable]) -> Result<(), String> {
    let mut occupied = HashSet::new();
    for cable in cables {
        for jack in cable.ends {
            if jack.info().section.is_none() {
                return Err("PHONES is outside the reference voice".into());
            }
            if !occupied.insert(jack) {
                return Err(format!("{} has more than one plug", jack.designator()));
            }
        }
    }
    Ok(())
}

/// As `validate_cables`, and every plugged jack exists on `build` (PWM IN only on a build with it).
pub fn validate_cables_for(cables: &[Cable], build: Build) -> Result<(), String> {
    validate_cables(cables)?;
    match cables
        .iter()
        .flat_map(|c| c.ends)
        .find(|j| !j.exists_on(build))
    {
        Some(j) => Err(format!("{} is not on this build", j.info().name)),
        None => Ok(()),
    }
}

pub fn opened_normal(cables: &[Cable], section: Section, refdes: &str) -> bool {
    cables.iter().flat_map(|c| c.ends).any(|j| {
        let info = j.info();
        info.section == Some(section)
            && info.normal.is_some()
            && refdes == format!("{}.normal", j.designator())
    })
}

pub fn cable_elements(cables: &[Cable], selected: &[Section]) -> Result<String, String> {
    use std::fmt::Write;
    validate_cables(cables)?;
    let mut result = String::new();
    for cable in cables {
        let [a, b] = cable.ends.map(Jack::info);
        if [a, b]
            .iter()
            .all(|j| j.section.is_some_and(|s| selected.contains(&s)))
        {
            // D16's contact idealisation: one closed 0.1 ohm connection.
            writeln!(
                result,
                "r_patch_{}_{} {} {} 0.1 $ cable {} to {}",
                a.jack.designator().to_ascii_lowercase(),
                b.jack.designator().to_ascii_lowercase(),
                a.net,
                b.net,
                a.name,
                b.name
            )
            .expect("write string");
        }
    }
    Ok(result)
}

pub fn jack_table() -> String {
    use std::fmt::Write;
    let mut result = String::from(
        "| Jack | Panel name | Direction | Net | Switched normal | Section |\n|---|---|---|---|---|---|\n",
    );
    for j in JACKS {
        writeln!(
            result,
            "| {:?} | {} | {:?} | {} | {} | {} |",
            j.jack,
            j.name,
            j.direction,
            j.net,
            j.normal.unwrap_or("None"),
            j.section
                .map_or("Excluded headphone amplifier", Section::id)
        )
        .expect("write string");
    }
    result
}

/// The drawing gives a taper letter, not a curve. Proposed A28 uses this
/// explicitly generic two-decade curve only for manual mechanical positions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioLaw {
    GenericTwoDecades,
}
impl AudioLaw {
    pub fn fraction(self, position: f64) -> Result<f64, String> {
        if !position.is_finite() || !(0.0..=10.0).contains(&position) {
            return Err("drawn position must be finite and in 0..=10".into());
        }
        Ok((10_f64.powf(2.0 * position / 10.0) - 1.0) / 99.0)
    }
    /// Assumed Japanese C convention: the complement of the reflected A curve.
    /// The two-decade shape is generic, not a measured Korg track (panel.md).
    pub fn reverse_fraction(self, position: f64) -> Result<f64, String> {
        Ok(1.0 - self.fraction(10.0 - position)?)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Control {
    Portamento,
    MasterTune,
    Interval,
    PulseWidth,
    MixerOne,
    MixerTwo,
    PitchMg,
    PitchEg,
    HpCutoff,
    HpPeak,
    HpMg,
    HpEg,
    LpCutoff,
    LpPeak,
    LpMg,
    LpEg,
    Eg1Delay,
    Eg1Attack,
    Eg1Release,
    Eg2Hold,
    Eg2Attack,
    Eg2Decay,
    Eg2Sustain,
    Eg2Release,
    MgRate,
    MgShape,
    Volume,
    Wheel,
    EspGain,
    EspLowCut,
    EspHighCut,
    EspCvAdjust,
    EspThreshold,
}
impl Control {
    pub const ALL: [Self; 33] = [
        Self::Portamento,
        Self::MasterTune,
        Self::Interval,
        Self::PulseWidth,
        Self::MixerOne,
        Self::MixerTwo,
        Self::PitchMg,
        Self::PitchEg,
        Self::HpCutoff,
        Self::HpPeak,
        Self::HpMg,
        Self::HpEg,
        Self::LpCutoff,
        Self::LpPeak,
        Self::LpMg,
        Self::LpEg,
        Self::Eg1Delay,
        Self::Eg1Attack,
        Self::Eg1Release,
        Self::Eg2Hold,
        Self::Eg2Attack,
        Self::Eg2Decay,
        Self::Eg2Sustain,
        Self::Eg2Release,
        Self::MgRate,
        Self::MgShape,
        Self::Volume,
        Self::Wheel,
        Self::EspGain,
        Self::EspLowCut,
        Self::EspHighCut,
        Self::EspCvAdjust,
        Self::EspThreshold,
    ];
    /// Read the chosen build's printed taper; the control map names parts, never curves.
    pub fn taper(self, build: Build) -> Result<Taper, String> {
        use Section::*;
        let (section, id) = match self {
            Self::Portamento => (Keyboard, "VR10"),
            Self::MasterTune => (TotalModulation, "VR11"),
            Self::Interval => (Vco2, "VR2.PITCH"),
            Self::PulseWidth => (Vco1, "VR9"),
            Self::MixerOne => (Mixer, "VR13"),
            Self::MixerTwo => (Mixer, "VR14"),
            Self::PitchMg => (TotalModulation, "VR15"),
            Self::PitchEg => (TotalModulation, "VR16"),
            Self::HpCutoff => (HighPass, "VR20"),
            Self::HpPeak => (HighPass, "VR19"),
            Self::HpMg => (HighPass, "VR18"),
            Self::HpEg => (HighPass, "VR17"),
            Self::LpCutoff => (LowPass, "VR21"),
            Self::LpPeak => (LowPass, "VR22"),
            Self::LpMg => (LowPass, "VR23"),
            Self::LpEg => (LowPass, "VR24"),
            Self::Eg1Delay => (Eg1, "VR27"),
            Self::Eg1Attack => (Eg1, "VR28"),
            Self::Eg1Release => (Eg1, "VR29"),
            Self::Eg2Hold => (Eg2, "VR34"),
            Self::Eg2Attack => (Eg2, "VR33"),
            Self::Eg2Decay => (Eg2, "VR32"),
            Self::Eg2Sustain => (Eg2, "VR31.SUSTAIN"),
            Self::Eg2Release => (Eg2, "VR31.RELEASE"),
            Self::MgRate => (ModulationGenerator, "VR25"),
            Self::MgShape => (ModulationGenerator, "VR26"),
            Self::Volume => (VcaOutput, "VOLUME_UNNUMBERED"),
            Self::Wheel => (Wheel, "WHEEL.lower"),
            Self::EspGain => (ExternalSignalProcessor, "VR7"),
            Self::EspLowCut => (ExternalSignalProcessor, "VR6.hp_ground"),
            Self::EspHighCut => (ExternalSignalProcessor, "VR5.one_first"),
            Self::EspCvAdjust => (ExternalSignalProcessor, "VR4"),
            Self::EspThreshold => (ExternalSignalProcessor, "VR2"),
        };
        let parts = circuit::section_with(section, &Panel::default(), &Trims::default(), build)?;
        let part = parts
            .iter()
            .find(|p| p.refdes == id && p.instance.is_empty())
            .ok_or_else(|| format!("missing control {section:?} {id}"))?;
        match part.kind {
            Kind::Pot { taper, .. } | Kind::Rheostat { taper, .. } => Ok(taper),
            _ => Err(format!("{section:?} {id} is not a panel track")),
        }
    }
    pub fn is_audio(self) -> bool {
        self.taper(Build::DRAWING).expect("typed panel control") == Taper::A
    }
    pub fn electrical(self, position: f64, law: AudioLaw) -> Result<f64, String> {
        self.electrical_with(position, law, Build::DRAWING)
    }
    pub fn electrical_with(
        self,
        position: f64,
        law: AudioLaw,
        build: Build,
    ) -> Result<f64, String> {
        let bipolar = matches!(self, Self::MasterTune | Self::Interval);
        if !position.is_finite()
            || if bipolar {
                !(-5.0..=5.0).contains(&position)
            } else {
                !(0.0..=10.0).contains(&position)
            }
        {
            return Err(format!("invalid drawn position for {self:?}"));
        }
        let dial = if bipolar { position + 5.0 } else { position };
        match self.taper(build)? {
            Taper::A => law.fraction(dial),
            Taper::B => Ok(dial / 10.0),
            Taper::C => law.reverse_fraction(dial),
            // A measured law (a calibrated build's `circuit::Tapers`) replaces the generic curve.
            Taper::Measured(measured) => measured.fraction(dial),
        }
    }
    pub fn set_electrical(self, p: &mut Panel, fraction: f64) -> Result<(), String> {
        if !fraction.is_finite() || !(0.0..=1.0).contains(&fraction) {
            return Err("electrical fraction must be finite and in 0..=1".into());
        }
        match self {
            Self::Portamento => p.portamento = fraction,
            Self::MasterTune => p.master_tune = fraction,
            Self::Interval => p.interval = fraction,
            Self::PulseWidth => p.pulse_width = fraction,
            Self::MixerOne => p.mixer_one = fraction,
            Self::MixerTwo => p.mixer_two = fraction,
            Self::PitchMg => p.pitch_mg_depth = fraction,
            Self::PitchEg => p.pitch_eg_depth = fraction,
            Self::HpCutoff => p.high_pass.cutoff = fraction,
            Self::HpPeak => p.high_pass.peak = fraction,
            Self::HpMg => p.high_pass.modulation_depth = fraction,
            Self::HpEg => p.high_pass.eg_depth = fraction,
            Self::LpCutoff => p.low_pass.cutoff = fraction,
            Self::LpPeak => p.low_pass.peak = fraction,
            Self::LpMg => p.low_pass.modulation_depth = fraction,
            Self::LpEg => p.low_pass.eg_depth = fraction,
            Self::Eg1Delay => p.eg1.delay = fraction,
            Self::Eg1Attack => p.eg1.attack = fraction,
            Self::Eg1Release => p.eg1.release = fraction,
            Self::Eg2Hold => p.eg2.hold = fraction,
            Self::Eg2Attack => p.eg2.attack = fraction,
            Self::Eg2Decay => p.eg2.decay = fraction,
            Self::Eg2Sustain => p.eg2.sustain = fraction,
            Self::Eg2Release => p.eg2.release = fraction,
            Self::MgRate => p.mg_rate = fraction,
            Self::MgShape => p.mg_shape = fraction,
            Self::Volume => p.volume = fraction,
            Self::Wheel => p.wheel = fraction,
            Self::EspGain => p.esp_gain = fraction,
            Self::EspLowCut => p.esp_low_cut = fraction,
            Self::EspHighCut => p.esp_high_cut = fraction,
            Self::EspCvAdjust => p.esp_cv_adjust = fraction,
            Self::EspThreshold => p.esp_threshold = fraction,
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DrawnPosition {
    Number(f64),
    Range {
        from: f64,
        to: f64,
        chosen: f64,
    },
    Pointer {
        description: String,
        chosen: f64,
    },
    /// A blank control adopts the Normal Setting; ESP controls use 5.
    Unmarked {
        chosen: f64,
    },
    /// The textual patch specifies wiring, but gives no numeric setting.
    ExampleChoice {
        chosen: f64,
    },
}
impl DrawnPosition {
    pub fn chosen(&self) -> f64 {
        match self {
            Self::Number(n) => *n,
            Self::Range { chosen, .. }
            | Self::Pointer { chosen, .. }
            | Self::Unmarked { chosen }
            | Self::ExampleChoice { chosen } => *chosen,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Knob {
    pub control: Control,
    pub drawn: DrawnPosition,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ManualPatch {
    pub id: String,
    pub name: String,
    pub manual_page: usize,
    pub law: AudioLaw,
    pub knobs: Vec<Knob>,
    /// Includes which selectors were blank, and any figure/text discrepancy.
    pub reading: String,
    pub patch: Patch,
}
impl ManualPatch {
    pub fn panel_for_build(&self, build: Build) -> Result<Panel, String> {
        let mut panel = self.patch.panel;
        for knob in &self.knobs {
            knob.control.set_electrical(
                &mut panel,
                knob.control
                    .electrical_with(knob.drawn.chosen(), self.law, build)?,
            )?;
        }
        Ok(panel)
    }
    pub fn validate(&self) -> Result<(), String> {
        validate_cables(&self.patch.cables)?;
        if self.knobs.len() != Control::ALL.len() {
            return Err("incomplete knobs".into());
        }
        let mut seen = HashSet::new();
        let mut reconstructed = Panel::default();
        for knob in &self.knobs {
            if !seen.insert(knob.control) {
                return Err("duplicate knob".into());
            }
            if let DrawnPosition::Range { from, to, chosen } = knob.drawn
                && (!from.is_finite() || !to.is_finite() || from > chosen || chosen > to)
            {
                return Err("invalid drawn range".into());
            }
            knob.control.set_electrical(
                &mut reconstructed,
                knob.control.electrical(knob.drawn.chosen(), self.law)?,
            )?;
        }
        // The selectors and button are discrete; copy only these before the comparison.
        reconstructed.waveform_one = self.patch.panel.waveform_one;
        reconstructed.waveform_two = self.patch.panel.waveform_two;
        reconstructed.range_one = self.patch.panel.range_one;
        reconstructed.range_two = self.patch.panel.range_two;
        reconstructed.button_pressed = self.patch.panel.button_pressed;
        if reconstructed != self.patch.panel
            || ![1, 2, 4, 8].contains(&reconstructed.range_one)
            || ![1, 2, 4, 8].contains(&reconstructed.range_two)
        {
            return Err("panel differs from drawn knob conversion or has an invalid scale".into());
        }
        Ok(())
    }
    fn set(&mut self, control: Control, drawn: DrawnPosition) -> Result<(), String> {
        control.set_electrical(
            &mut self.patch.panel,
            control.electrical(drawn.chosen(), self.law)?,
        )?;
        self.knobs
            .iter_mut()
            .find(|k| k.control == control)
            .ok_or("missing knob")?
            .drawn = drawn;
        Ok(())
    }
    fn numbers(&mut self, positions: &[(Control, f64)]) -> Result<(), String> {
        for &(control, number) in positions {
            self.set(control, DrawnPosition::Number(number))?;
        }
        Ok(())
    }
}

/// PDF pages count from the scan's cover; its footer has the same number.
/// Blank knobs are explicitly retained as unmarked and adopt page 9's setting.
pub fn manual() -> Result<Vec<ManualPatch>, String> {
    use Control::*;
    use Jack::*;
    use ms20_circuit::panel::{WaveformOne as W1, WaveformTwo as W2};
    let mut normal = ManualPatch { id: "normal".into(), name: "Normal Setting".into(), manual_page: 9,
        law: AudioLaw::GenericTwoDecades, knobs: Control::ALL.into_iter().map(|control| Knob {
            control, drawn: DrawnPosition::Unmarked { chosen: 5.0 }
        }).collect(), reading: "Both VCOs are saw at 8 feet; MASTER TUNE and PITCH 0 mean the centre of the bipolar scales. Volume's upright pointer is read as 5; wheel is centred. ESP knobs are blank and use 5.".into(),
        patch: Patch { panel: Panel::default(), cables: vec![] } };
    for control in Control::ALL {
        normal.set(
            control,
            DrawnPosition::Unmarked {
                chosen: if matches!(control, MasterTune | Interval) {
                    0.0
                } else {
                    5.0
                },
            },
        )?;
    }
    normal.numbers(&[
        (Portamento, 0.),
        (MasterTune, 0.),
        (Interval, 0.),
        (PulseWidth, 0.),
        (MixerOne, 10.),
        (MixerTwo, 10.),
        (PitchMg, 0.),
        (PitchEg, 0.),
        (HpCutoff, 0.),
        (HpPeak, 0.),
        (HpMg, 0.),
        (HpEg, 0.),
        (LpCutoff, 10.),
        (LpPeak, 0.),
        (LpMg, 0.),
        (LpEg, 0.),
        (Eg1Delay, 0.),
        (Eg1Attack, 0.),
        (Eg1Release, 0.),
        (Eg2Hold, 0.),
        (Eg2Attack, 0.),
        (Eg2Decay, 0.),
        (Eg2Sustain, 10.),
        (Eg2Release, 0.),
        (MgRate, 5.),
    ])?;
    normal.set(
        MgShape,
        DrawnPosition::Pointer {
            description: "triangle, page 11's 5".into(),
            chosen: 5.,
        },
    )?;
    normal.set(
        Volume,
        DrawnPosition::Pointer {
            description: "upright pointer".into(),
            chosen: 5.,
        },
    )?;
    let mut result = vec![normal.clone()];
    let chart = |id: &str,
                 name: &str,
                 page,
                 positions: &[(Control, f64)],
                 one,
                 two,
                 ranges: [usize; 2],
                 cables: &[(Jack, Jack)],
                 reading: &str|
     -> Result<ManualPatch, String> {
        let mut p = normal.clone();
        p.id = id.into();
        p.name = name.into();
        p.manual_page = page;
        for knob in &mut p.knobs {
            knob.drawn = DrawnPosition::Unmarked {
                chosen: knob.drawn.chosen(),
            };
        }
        p.reading = reading.into();
        p.patch.panel.waveform_one = one;
        p.patch.panel.waveform_two = two;
        p.patch.panel.range_one = ranges[0];
        p.patch.panel.range_two = ranges[1];
        p.patch.cables = cables.iter().map(|&(a, b)| Cable::new(a, b)).collect();
        p.numbers(positions)?;
        Ok(p)
    };
    result.push(chart("synth-bass","Synthe Bass",30,
        &[(Portamento,0.),(MasterTune,0.),(MixerOne,10.),(MixerTwo,0.),(PitchMg,5.),(PitchEg,0.),(HpCutoff,3.),(HpPeak,5.),(HpMg,0.),(HpEg,5.),(LpCutoff,4.),(LpPeak,5.),(LpMg,0.),(LpEg,6.),(Eg2Hold,0.),(Eg2Attack,0.),(Eg2Decay,2.),(Eg2Sustain,3.),(Eg2Release,1.)],
        W1::Triangle,W2::Saw,[8,4],&[(J28,J26)],"VCO2 waveform, pitch and scale, PW, MG rate/shape, EG1 and ESP are blank. The wheel arrow requests movement; the gate uses its centre.")?);
    let mut organ = chart(
        "organ",
        "Hammond Organ",
        31,
        &[
            (Portamento, 0.),
            (MasterTune, 0.),
            (Interval, 3.),
            (MixerOne, 8.),
            (MixerTwo, 10.),
            (PitchMg, 0.),
            (PitchEg, 0.),
            (HpCutoff, 0.),
            (HpPeak, 0.),
            (HpMg, 0.),
            (HpEg, 0.),
            (LpCutoff, 3.5),
            (LpPeak, 5.),
            (LpMg, 7.),
            (LpEg, 5.),
            (Eg2Hold, 0.),
            (Eg2Attack, 0.),
            (Eg2Decay, 0.),
            (Eg2Sustain, 3.),
            (Eg2Release, 1.),
        ],
        W1::Pulse,
        W2::Square,
        [4, 2],
        &[(J33, J26)],
        "The text asks for PITCH +5, but the figure says +3; the data retain the figure's +3. VCO2 is 4 feet. Blank MG/EG1/ESP knobs adopt Normal Setting.",
    )?;
    organ.set(
        PulseWidth,
        DrawnPosition::Pointer {
            description: "lower-left pointer, minimum".into(),
            chosen: 0.,
        },
    )?;
    result.push(organ);
    result.push(chart("parallel-thirds","Parallel thirds and fifths",32,
        &[(Portamento,0.),(MasterTune,0.),(Interval,3.),(MixerOne,10.),(MixerTwo,10.),(PitchMg,0.),(PitchEg,0.),(HpCutoff,3.),(HpPeak,5.),(HpMg,0.),(HpEg,0.),(LpCutoff,4.),(LpPeak,5.),(LpMg,0.),(LpEg,0.),(Eg2Hold,0.),(Eg2Attack,1.5),(Eg2Decay,4.),(Eg2Sustain,5.),(Eg2Release,2.)],
        W1::Saw,W2::Saw,[8,8],&[],"The figure chooses +3rd; the text also suggests +5th, which is a playing variant. PW, MG, EG1 and ESP are blank.")?);
    result.push(chart("voice","Voice",33,
        &[(Portamento,0.),(MasterTune,0.),(MixerOne,10.),(MixerTwo,0.),(PitchMg,0.),(PitchEg,0.),(HpCutoff,5.),(HpPeak,5.),(HpMg,5.),(HpEg,8.),(LpCutoff,5.),(LpPeak,5.),(LpMg,7.),(LpEg,3.),(Eg2Hold,0.),(Eg2Attack,1.),(Eg2Decay,2.),(Eg2Sustain,5.),(Eg2Release,0.)],
        W1::Saw,W2::Saw,[8,4],&[(J28,J26)],"The wheel controls vowels; the gate uses its centre. VCO2 waveform/pitch/scale, PW, MG, EG1 and ESP are blank.")?);
    result.push(chart(
        "pitch-bend",
        "Pitch Bend",
        34,
        &[
            (Portamento, 0.),
            (MasterTune, 0.),
            (Interval, 0.),
            (MixerOne, 0.),
            (MixerTwo, 10.),
            (PitchMg, 0.),
            (PitchEg, 7.),
            (HpCutoff, 4.),
            (HpPeak, 2.),
            (HpMg, 0.),
            (HpEg, 5.),
            (LpCutoff, 5.),
            (LpPeak, 5.),
            (LpMg, 0.),
            (LpEg, 5.),
            (Eg2Hold, 0.),
            (Eg2Attack, 0.),
            (Eg2Decay, 3.),
            (Eg2Sustain, 5.),
            (Eg2Release, 0.),
        ],
        W1::Saw,
        W2::Square,
        [2, 8],
        &[(J28, J24)],
        "VCO1 waveform/scale, PW, MG, EG1 and ESP are blank; the wheel is centred for the gate.",
    )?);
    let mut steam = chart(
        "steam",
        "Steam locomotive",
        35,
        &[
            (Portamento, 0.),
            (MasterTune, 0.),
            (MixerOne, 10.),
            (MixerTwo, 0.),
            (PitchMg, 0.),
            (PitchEg, 0.),
            (HpCutoff, 4.),
            (HpPeak, 2.),
            (HpMg, 0.),
            (HpEg, 10.),
            (LpCutoff, 4.5),
            (LpPeak, 5.),
            (LpMg, 0.),
            (LpEg, 3.),
            (MgRate, 4.5),
            (Eg2Hold, 0.),
            (Eg2Attack, 1.),
            (Eg2Decay, 1.),
            (Eg2Sustain, 0.),
            (Eg2Release, 1.),
        ],
        W1::Noise,
        W2::Saw,
        [2, 4],
        &[(J7, J27), (J28, J14)],
        "VCO1 selects white noise; MG RECTANGLE drives EG1+2 TRIG IN and the wheel drives HPF EXT CUTOFF. Unmarked oscillator settings adopt Normal Setting; the pictured scale is blank and thus 8 feet, not a claim about noise pitch.",
    )?;
    steam.patch.panel.range_one = 2;
    steam.set(
        MgShape,
        DrawnPosition::Pointer {
            description: "triangle, page 11's 5".into(),
            chosen: 5.,
        },
    )?;
    result.push(steam);
    let mut ufo = chart(
        "ufo",
        "UFO",
        36,
        &[
            (Portamento, 10.),
            (MasterTune, 0.),
            (MixerOne, 5.),
            (MixerTwo, 0.),
            (PitchMg, 5.),
            (PitchEg, 0.),
            (HpCutoff, 6.),
            (HpPeak, 10.),
            (HpMg, 5.),
            (HpEg, 0.),
            (LpCutoff, 6.),
            (LpPeak, 10.),
            (LpMg, 5.),
            (LpEg, 0.),
            (Eg2Hold, 10.),
            (Eg2Attack, 5.),
            (Eg2Decay, 5.),
            (Eg2Sustain, 5.),
            (Eg2Release, 5.),
        ],
        W1::Triangle,
        W2::Saw,
        [2, 4],
        &[],
        "MG rate is drawn as 0 to 5; the bounded gate uses the starting value 0. VCO2, PW, EG1 and ESP are blank. The right-pointing MG knob is read at 8.33 on the 0 to 10 arc.",
    )?;
    ufo.set(
        MgRate,
        DrawnPosition::Range {
            from: 0.,
            to: 5.,
            chosen: 0.,
        },
    )?;
    ufo.set(
        MgShape,
        DrawnPosition::Pointer {
            description: "right-pointing dial".into(),
            chosen: 25. / 3.,
        },
    )?;
    result.push(ufo);
    let mut horn = chart(
        "horn",
        "Horn/Brass",
        37,
        &[
            (Portamento, 0.),
            (MasterTune, 0.),
            (MixerOne, 10.),
            (MixerTwo, 0.),
            (PitchMg, 1.5),
            (PitchEg, 0.),
            (HpCutoff, 0.),
            (HpPeak, 0.),
            (HpMg, 0.),
            (HpEg, 0.),
            (LpPeak, 2.),
            (LpMg, 0.),
            (LpEg, 10.),
            (MgRate, 4.5),
            (Eg2Hold, 0.),
            (Eg2Attack, 1.),
            (Eg2Decay, 4.),
            (Eg2Sustain, 5.),
            (Eg2Release, 0.),
        ],
        W1::Saw,
        W2::Saw,
        [4, 4],
        &[],
        "LPF cutoff is drawn 3 to 4; the data choose its middle 3.5. VCO2, PW, EG1 and ESP are blank; MG is triangle.",
    )?;
    horn.set(
        LpCutoff,
        DrawnPosition::Range {
            from: 3.,
            to: 4.,
            chosen: 3.5,
        },
    )?;
    horn.set(
        MgShape,
        DrawnPosition::Pointer {
            description: "triangle, page 11's 5".into(),
            chosen: 5.,
        },
    )?;
    result.push(horn);
    let mut violin = chart(
        "violin",
        "Violin",
        38,
        &[
            (Portamento, 0.),
            (MasterTune, 0.),
            (MixerOne, 10.),
            (MixerTwo, 0.),
            (PitchMg, 1.5),
            (PitchEg, 0.),
            (HpCutoff, 0.),
            (HpPeak, 0.),
            (HpMg, 0.),
            (HpEg, 0.),
            (LpCutoff, 7.),
            (LpPeak, 5.),
            (LpMg, 0.),
            (LpEg, 10.),
            (MgRate, 4.5),
            (Eg2Hold, 0.),
            (Eg2Attack, 1.5),
            (Eg2Decay, 5.),
            (Eg2Sustain, 5.),
            (Eg2Release, 1.),
        ],
        W1::Saw,
        W2::Saw,
        [2, 4],
        &[],
        "VCO2 waveform is drawn saw at 8 feet, but its level is zero; raising it is the text's ensemble variant. PW, VCO2 pitch, EG1 and ESP are blank; MG is triangle.",
    )?;
    violin.set(
        MgShape,
        DrawnPosition::Pointer {
            description: "triangle, page 11's 5".into(),
            chosen: 5.,
        },
    )?;
    result.push(violin);
    let mut sh = chart(
        "sample-hold",
        "S/H sound",
        39,
        &[
            (Portamento, 0.),
            (MasterTune, 0.),
            (Interval, 3.),
            (MixerOne, 10.),
            (MixerTwo, 10.),
            (PitchMg, 10.),
            (PitchEg, 0.),
            (HpCutoff, 5.),
            (HpPeak, 5.),
            (HpMg, 0.),
            (HpEg, 0.),
            (LpCutoff, 6.),
            (LpPeak, 5.),
            (LpMg, 0.),
            (LpEg, 10.),
            (MgRate, 5.),
            (Eg2Hold, 5.),
            (Eg2Attack, 5.),
            (Eg2Decay, 10.),
            (Eg2Sustain, 10.),
            (Eg2Release, 10.),
        ],
        W1::Saw,
        W2::Saw,
        [2, 2],
        &[(J19, J2), (J7, J5), (J8, J26)],
        "The drawing sends S/H OUT to VCO1+2 CV IN, although its text refers to EG1/EXT intensity. Pink noise feeds S/H IN and MG RECTANGLE feeds CLOCK. The near-clockwise MG pointer follows page 12's instruction to use the extreme clockwise position. PW, EG1 and ESP are blank.",
    )?;
    sh.set(
        MgShape,
        DrawnPosition::Pointer {
            description: "extreme clockwise under page 12".into(),
            chosen: 10.,
        },
    )?;
    result.push(sh);
    for (id, name, cables) in [
        (
            "delayed-vibrato",
            "Delayed vibrato",
            vec![Cable::new(J3, J10), Cable::new(J16, J4)],
        ),
        (
            "wheel-vibrato",
            "Modulation wheel",
            vec![
                Cable::new(J3, J10),
                Cable::new(J16, J4),
                Cable::new(J28, J15),
            ],
        ),
        (
            "pink-audio",
            "Pink noise through EXT SIGNAL IN",
            vec![Cable::new(J19, J13)],
        ),
    ] {
        let mut p = normal.clone();
        p.id = id.into();
        p.name = name.into();
        p.manual_page = 12;
        p.patch.cables = cables;
        for knob in &mut p.knobs {
            knob.drawn = DrawnPosition::Unmarked {
                chosen: knob.drawn.chosen(),
            };
        }
        p.reading="Page 12 specifies the wiring but no numeric knobs; other settings adopt Normal Setting. The listed ExampleChoice values are explicit bench choices, not numbers printed in the manual.".into();
        if id == "pink-audio" {
            for c in [MixerOne, MixerTwo] {
                p.set(c, DrawnPosition::ExampleChoice { chosen: 0. })?;
            }
        } else {
            p.set(PitchMg, DrawnPosition::ExampleChoice { chosen: 5. })?;
            if id == "delayed-vibrato" {
                p.set(Eg1Delay, DrawnPosition::ExampleChoice { chosen: 3. })?;
                p.set(Eg1Attack, DrawnPosition::ExampleChoice { chosen: 5. })?;
            } else {
                p.set(Wheel, DrawnPosition::ExampleChoice { chosen: 7. })?;
            }
        }
        result.push(p);
    }
    for p in &result {
        p.validate()?;
    }
    Ok(result)
}

pub const GATE_SECONDS: f64 = 0.025;
pub const GATE_CPU_SECONDS: u64 = 120;

pub fn gate_deck(patch: &ManualPatch) -> Result<String, String> {
    patch.validate()?;
    let setup = crate::voice::Setup {
        panel: patch.patch.panel,
        key_on_seconds: 10.0,
        ..Default::default()
    };
    crate::voice::deck_with_cables(&setup, GATE_SECONDS, &patch.patch.cables)
}

pub fn deck_hash(deck: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(deck)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn validate_gate(plot: &plugin_kit_spice::Plot, patch: &ManualPatch) -> Result<(), String> {
    crate::voice::validate(plot, GATE_SECONDS)?;
    let selected = crate::voice::sections_for_panel(&patch.patch.panel, &patch.patch.cables)?;
    for jack in JACKS {
        if jack.section.is_some_and(|s| selected.contains(&s)) && plot.get(jack.net).is_none() {
            return Err(format!("missing patch vector {}", jack.net));
        }
    }
    Ok(())
}

/// One attempt per patch at the unchanged provisional settings. A blocked patch
/// is evidence, never an accepted note or a reason to change the solver.
pub fn run_gate(
    ng: &plugin_kit_spice::Ngspice,
    patch: &ManualPatch,
    out: &std::path::Path,
) -> Result<serde_json::Value, String> {
    use serde_json::json;
    if !ng.path.is_file() || ng.version != plugin_kit_spice::REFERENCE {
        return Err("patch gate requires an existing ngspice 47 executable".into());
    }
    #[cfg(target_os = "linux")]
    {
        let load = std::fs::read_to_string("/proc/loadavg").map_err(|e| e.to_string())?;
        let load: f64 = load
            .split_whitespace()
            .next()
            .ok_or("missing load")?
            .parse::<f64>()
            .map_err(|e| e.to_string())?;
        if !load.is_finite() || load >= 24.0 {
            return Err("patch gate requires omarchy load below 24".into());
        }
    }
    let deck = gate_deck(patch)?;
    std::fs::create_dir(out).map_err(|e| format!("fresh gate directory: {e}"))?;
    let mut info = json!({
        "patch":patch, "deck_sha256":deck_hash(&deck), "machine":crate::power::machine(),
        "ngspice":ng.version, "ngspice_path":ng.path, "duration_seconds":GATE_SECONDS,
        "options":crate::voice::OPTIONS, "maximum_step_seconds":2e-6,
        "cpu_limit_seconds":GATE_CPU_SECONDS, "previous_note_hold_seconds":crate::voice::PREVIOUS_NOTE_HOLD,
        "sections":crate::voice::sections_for_panel(&patch.patch.panel,&patch.patch.cables)?,
        "status":"running"
    });
    crate::note::write_json(&out.join("settings.json"), &info)?;
    let start = std::time::Instant::now();
    let run = crate::voice::run_deck(ng, &deck, GATE_SECONDS, 2e-6, out, GATE_CPU_SECONDS);
    info["wall_seconds"] = json!(start.elapsed().as_secs_f64());
    let log = std::fs::read_to_string(out.join("ngspice.log")).map_err(|e| e.to_string())?;
    info["statistics"] = crate::note::statistics(&log);
    info["operating_point"] = match crate::voice::validate_log(&log) {
        Ok(path) => json!(path),
        Err(error) => json!({"error":error}),
    };
    match run {
        Ok(plot) => {
            validate_gate(&plot, patch)?;
            info["status"] = json!("complete");
            info["time_steps"] = crate::note::time_steps(&plot)?;
            info["hold_capacitor_volts_at_20_ms"] = json!(crate::measurements::voltage_at(
                &plot,
                "keyboard_key_storage",
                crate::voice::PREVIOUS_NOTE_HOLD
            )?);
        }
        Err(error) => {
            info["status"] = json!("blocked");
            info["error"] = json!(error);
            info["diagnostics"] = json!(
                log.lines()
                    .filter(|l| {
                        let l = l.to_ascii_lowercase();
                        l.contains("timestep too small")
                            || l.contains("doanalyses:")
                            || l.contains("aborted")
                            || l.contains("singular matrix")
                    })
                    .collect::<Vec<_>>()
            );
            if let Ok(bytes) = std::fs::read(out.join("plot0.raw"))
                && let Ok(plots) = plugin_kit_spice::parse_raw(&bytes)
                && plots.len() == 1
            {
                info["partial_time_steps"] = crate::note::time_steps(&plots[0])?;
            }
        }
    }
    crate::note::write_json(&out.join("settings.json"), &info)?;
    Ok(info)
}

pub fn gate_all(out: &std::path::Path) -> Result<(), String> {
    let ng = plugin_kit_spice::Ngspice::find().map_err(|e| e.to_string())?;
    std::fs::create_dir(out).map_err(|e| format!("fresh output directory: {e}"))?;
    std::fs::write(out.join(".gitignore"), "*.raw\nngspice-bounded.sh\n")
        .map_err(|e| e.to_string())?;
    let mut results = Vec::new();
    for patch in manual()? {
        eprintln!("{}: one 25 ms gate", patch.id);
        let info = run_gate(&ng, &patch, &out.join(&patch.id))?;
        eprintln!("{}: {}", patch.id, info["status"]);
        results.push(info);
        crate::note::write_json(&out.join("results.json"), &serde_json::json!(results))?;
    }
    Ok(())
}

/// The cache includes settings as well as machine, simulator and deck identity.
/// A failed or incomplete entry is never silently retried or accepted.
pub fn cache_work(
    ng: &plugin_kit_spice::Ngspice,
    patch: &ManualPatch,
    root: &std::path::Path,
) -> Result<std::path::PathBuf, String> {
    let key = deck_hash(&format!(
        "{}\n{}\n{}\n{}",
        crate::power::machine(),
        ng.version,
        deck_hash(&gate_deck(patch)?),
        serde_json::to_string(patch).map_err(|e| e.to_string())?
    ));
    Ok(root.join(key))
}

pub fn run_gate_cached(
    ng: &plugin_kit_spice::Ngspice,
    patch: &ManualPatch,
    root: &std::path::Path,
) -> Result<serde_json::Value, String> {
    use serde_json::json;
    if !ng.path.is_file() || ng.version != plugin_kit_spice::REFERENCE {
        return Err("cached patch gate requires an existing ngspice 47 executable".into());
    }
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let work = cache_work(ng, patch, root)?;
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(work.with_extension("lock"))
        .map_err(|e| e.to_string())?;
    lock.lock().map_err(|e| e.to_string())?;
    if !work.exists() {
        let info = run_gate(ng, patch, &work)?;
        if info["status"] != "complete" {
            return Err(format!(
                "{} blocked: {}; {}",
                patch.id,
                info["error"],
                work.display()
            ));
        }
    }
    let deck = gate_deck(patch)?;
    let bytes = |name: &str| {
        std::fs::read(work.join(name)).map_err(|e| format!("{name}: {e}; {}", work.display()))
    };
    let settings = bytes("settings.json")?;
    let mut info: serde_json::Value =
        serde_json::from_slice(&settings).map_err(|e| e.to_string())?;
    if info["status"] != "complete"
        || info["deck_sha256"] != deck_hash(&deck)
        || info["patch"] != serde_json::to_value(patch).map_err(|e| e.to_string())?
        || info["machine"] != crate::power::machine()
        || info["ngspice"] != ng.version
        || info["options"] != crate::voice::OPTIONS
        || info["maximum_step_seconds"] != json!(2e-6)
        || info["duration_seconds"] != json!(GATE_SECONDS)
        || info["cpu_limit_seconds"] != json!(GATE_CPU_SECONDS)
    {
        return Err(format!("invalid cached patch settings; {}", work.display()));
    }
    let executable = bytes("circuit.cir")?;
    let log = bytes("ngspice.log")?;
    let raw = bytes("plot0.raw")?;
    let log_text = std::str::from_utf8(&log).map_err(|e| e.to_string())?;
    if !executable.starts_with(deck.as_bytes()) {
        return Err("cached executable deck differs from the current patch".into());
    }
    crate::voice::validate_log(log_text)?;
    let plots = plugin_kit_spice::parse_raw(&raw).map_err(|e| e.to_string())?;
    if plots.len() != 1 {
        return Err("cached patch has missing or extra transients".into());
    }
    let plot = &plots[0];
    validate_gate(plot, patch)?;
    if info["statistics"] != crate::note::statistics(log_text)
        || !info["statistics"]["Total analysis time (seconds)"]
            .as_f64()
            .is_some_and(|v| v.is_finite() && v > 0.)
        || info["time_steps"] != crate::note::time_steps(plot)?
        || info["hold_capacitor_volts_at_20_ms"]
            != json!(crate::measurements::voltage_at(
                plot,
                "keyboard_key_storage",
                crate::voice::PREVIOUS_NOTE_HOLD
            )?)
    {
        return Err("cached measurements differ from their native run".into());
    }
    let mut hashes = serde_json::Map::new();
    for (name, data) in [
        ("settings.json", settings),
        ("circuit.cir", executable),
        ("ngspice.log", log),
        ("plot0.raw", raw),
    ] {
        use sha2::{Digest, Sha256};
        hashes.insert(
            name.into(),
            json!(
                Sha256::digest(data)
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>()
            ),
        );
    }
    let checkpoint = work.join("verified.json");
    if checkpoint.exists() {
        let recorded: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&checkpoint).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        if recorded != json!(hashes) {
            return Err("cached patch files changed after validation".into());
        }
    } else {
        // Also permits explicitly importing a prior completed, native gate.
        // Every input, log and vector guard above still runs before it is marked.
        crate::note::write_json(&checkpoint, &json!(hashes))?;
    }
    info["cache_directory"] = json!(work);
    Ok(info)
}
