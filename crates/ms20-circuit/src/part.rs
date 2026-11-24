//! The transcription's unit: a part, with the reference the service manual gives it, its kind and
//! value, and the node on each of its terminals; and the builder each section's module uses to
//! list its parts.
//!
//! Node names: a name written with a leading `@` is global (a rail, ground's `0`, or a net
//! that sections share); every other name is local to its section and is written into
//! the netlist with that section's prefix (`ac_a` becomes `power_ac_a`).
//! `0` is always ground. `docs/circuit/conventions.md`
//! lists the global nets.

use serde::{Deserialize, Serialize};

/// Kilo-, mega-, micro-, nano- and pico-: `4.7 * K`.
pub const K: f64 = 1e3;
pub const MEG: f64 = 1e6;
pub const U: f64 = 1e-6;
pub const N: f64 = 1e-9;
pub const P: f64 = 1e-12;

/// The smallest resistance a pot's section is given, ohm: a wiper at an end
/// (`docs/circuit/conventions.md`).
pub const POT_MIN: f64 = 0.1;

/// A closed switch contact, ohm.
pub const CLOSED: f64 = 0.1;

/// The board identifies the drawing; Korg35 instances retain their own references.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
pub enum Board {
    Klm127Old,
    Klm128,
    Klm129,
    Korg35,
    /// The later production's panel-side filter controls, as the KLM-307 drawing shows them (D93).
    Klm127New,
    /// The later production's filter board (D93).
    Klm307,
    /// TI's LM13700 equivalent circuit inside each LM13600 section (D93).
    Lm13600,
}

/// Each block named by the early-production manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Section {
    Keyboard,
    Vco1,
    Vco2,
    Ring,
    Mixer,
    HighPass,
    LowPass,
    VcaOutput,
    Eg1,
    Eg2,
    ModulationGenerator,
    TotalModulation,
    Wheel,
    Noise,
    SampleHold,
    ModulationVca,
    ExternalSignalProcessor,
    Power,
}
impl Section {
    pub const ALL: [Self; 18] = [
        Self::Keyboard,
        Self::Vco1,
        Self::Vco2,
        Self::Ring,
        Self::Mixer,
        Self::HighPass,
        Self::LowPass,
        Self::VcaOutput,
        Self::Eg1,
        Self::Eg2,
        Self::ModulationGenerator,
        Self::TotalModulation,
        Self::Wheel,
        Self::Noise,
        Self::SampleHold,
        Self::ModulationVca,
        Self::ExternalSignalProcessor,
        Self::Power,
    ];
    pub fn id(self) -> &'static str {
        match self {
            Self::Keyboard => "keyboard",
            Self::Vco1 => "vco1",
            Self::Vco2 => "vco2",
            Self::Ring => "ring",
            Self::Mixer => "mixer",
            Self::HighPass => "hp",
            Self::LowPass => "lp",
            Self::VcaOutput => "vca",
            Self::Eg1 => "eg1",
            Self::Eg2 => "eg2",
            Self::ModulationGenerator => "mg",
            Self::TotalModulation => "total",
            Self::Wheel => "wheel",
            Self::Noise => "noise",
            Self::SampleHold => "sh",
            Self::ModulationVca => "mvca",
            Self::ExternalSignalProcessor => "esp",
            Self::Power => "power",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Keyboard => "Keyboard pitch, trigger and portamento",
            Self::Vco1 => "VCO1",
            Self::Vco2 => "VCO2",
            Self::Ring => "Ring modulator",
            Self::Mixer => "Waveform selectors and mixer",
            Self::HighPass => "High-pass filter",
            Self::LowPass => "Low-pass filter",
            Self::VcaOutput => "VCA and main output",
            Self::Eg1 => "EG1",
            Self::Eg2 => "EG2",
            Self::ModulationGenerator => "Modulation generator",
            Self::TotalModulation => "Total modulation",
            Self::Wheel => "Wheel and momentary switch",
            Self::Noise => "Noise",
            Self::SampleHold => "Sample-and-hold",
            Self::ModulationVca => "Modulation VCA",
            Self::ExternalSignalProcessor => "External signal processor",
            Self::Power => "Power supply",
        }
    }
    pub fn board(self) -> Board {
        match self {
            Self::Keyboard => Board::Klm127Old,
            Self::Vco1 => Board::Klm127Old,
            Self::Vco2 => Board::Klm127Old,
            Self::Ring => Board::Klm127Old,
            Self::Mixer => Board::Klm127Old,
            Self::HighPass => Board::Klm127Old,
            Self::LowPass => Board::Klm127Old,
            Self::VcaOutput => Board::Klm127Old,
            Self::Eg1 => Board::Klm127Old,
            Self::Eg2 => Board::Klm127Old,
            Self::ModulationGenerator => Board::Klm127Old,
            Self::TotalModulation => Board::Klm127Old,
            Self::Wheel => Board::Klm128,
            Self::Noise => Board::Klm128,
            Self::SampleHold => Board::Klm128,
            Self::ModulationVca => Board::Klm128,
            Self::ExternalSignalProcessor => Board::Klm129,
            Self::Power => Board::Klm127Old,
        }
    }
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.id() == id)
    }
}

/// A panel pot's taper.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Taper {
    /// "A": audio (logarithmic).
    A,
    /// "B": linear.
    B,
    /// "C": reverse audio.
    C,
    /// A law measured on a hardware reference: the electrical fraction at each printed dial mark,
    /// fitted in ngspice so the block gives the measured value there (a calibrated build only).
    Measured(MeasuredLaw),
}

impl Taper {
    // A taper letter is metadata, not an invented mechanical response curve.
    pub fn letter(self) -> char {
        match self {
            Taper::A => 'A',
            Taper::B => 'B',
            Taper::C => 'C',
            Taper::Measured(_) => 'M',
        }
    }
}

/// The knob laws measured on the hardware reference (the owner's Behringer K-2 MK II) on
/// 2026-11-23 (`docs/calibration/reference-2026-11-23.md`), each a table of the pot's electrical
/// fraction at the printed marks 0 to 10, fitted in ngspice against the block's measured value at
/// each mark (`docs/work/reference-2026-11-23-build-report.md`). Between marks the fraction is
/// interpolated linearly. A law belongs to `circuit::Tapers::Reference20261123`; the drawing's
/// pots keep their printed letters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub enum MeasuredLaw {
    /// Every EG time pot: EG1's DELAY, ATTACK and RELEASE (VR27 to VR29), EG2's HOLD, ATTACK, DECAY
    /// and RELEASE (VR34, VR33, VR32, VR31.RELEASE): one law (D121).
    EgTime,
    /// Both LEVEL pots (VR13, VR14).
    Level,
    /// VCO 1's PW (VR9).
    PulseWidth,
    /// PORTAMENTO (VR10).
    Portamento,
    /// MG FREQ (VR25).
    MgFrequency,
    /// REV 1's high-pass PEAK (VR19).
    HpPeak,
    /// REV 1's low-pass PEAK (VR22).
    LpPeak,
    /// REV 1's high-pass CUTOFF (VR20), with D87's R91 and VR7.
    HpCutoff,
    /// REV 1's low-pass CUTOFF (VR21), with D87's R129 and VR8.
    LpCutoff,
    /// REV 2's low-pass CUTOFF (VR21 on the later KLM-127), with D97's sum and FCA ADJ.
    Klm307LpCutoff,
    // Round 2 of the session (the build report's part "Round 2").
    /// FM MG and FM EG1 (VR15, VR16): one law, as the clone's two pots share one taper.
    FmDepth,
    /// REV 1's high-pass EG2 depth (VR17).
    HpEg2Depth,
    /// REV 1's high-pass MG depth (VR18).
    HpMgDepth,
    /// REV 1's low-pass EG2 depth (VR24).
    LpEg2Depth,
    /// REV 1's low-pass MG depth (VR23).
    LpMgDepth,
    /// VCO 2 PITCH (VR2.PITCH), indexed by marks 0 to 10 of the whole travel (centre 5).
    Vco2Pitch,
    /// REV 2's high-pass CUTOFF (VR20 on the later KLM-127), with D97's sum and FCA ADJ.
    Klm307HpCutoff,
    /// REV 2's high-pass PEAK (VR19 on the later KLM-127).
    Klm307HpPeak,
    /// REV 2's low-pass PEAK (VR22 on the later KLM-127).
    Klm307LpPeak,
}

impl MeasuredLaw {
    /// Every law, for the tables' checks.
    pub const ALL: [Self; 19] = [
        Self::EgTime,
        Self::Level,
        Self::PulseWidth,
        Self::Portamento,
        Self::MgFrequency,
        Self::HpPeak,
        Self::LpPeak,
        Self::HpCutoff,
        Self::LpCutoff,
        Self::Klm307LpCutoff,
        Self::FmDepth,
        Self::HpEg2Depth,
        Self::HpMgDepth,
        Self::LpEg2Depth,
        Self::LpMgDepth,
        Self::Vco2Pitch,
        Self::Klm307HpCutoff,
        Self::Klm307HpPeak,
        Self::Klm307LpPeak,
    ];

    /// The electrical fraction at marks 0 to 10, each fitted in ngspice 47 against the reference's
    /// measurement at that mark (the build report gives each fit and its residual). Where the drawn
    /// circuit cannot reach a measurement the mark sits at the track's end and the report says so.
    pub fn marks(self) -> &'static [f64; 11] {
        match self {
            // The median over EG1's attack, release and DELAY and EG2's attack, decay and release
            // of each control's fraction for its measured share of its full range (envelopes.md,
            // section 1); every control's time is linear in its track within 2.4 %.
            Self::EgTime => &[
                0.0, 0.0161, 0.0555, 0.0950, 0.1303, 0.1528, 0.1799, 0.3524, 0.6452, 0.9122, 1.0,
            ],
            // The mean of VR13's and VR14's fits to their levels re mark 10 (oscillators.md, The
            // mixer); mark 0 is the track's end (the reference's -66.6 dB is its noise).
            Self::Level => &[
                0.0, 0.01256, 0.04402, 0.07813, 0.11157, 0.14228, 0.17288, 0.38820, 0.64874,
                0.92072, 1.0,
            ],
            // The narrow duty at MIDI 48 (oscillators.md, Pulse width), with VCO 1's PWM IN normal
            // at R10 402 kΩ (about 2.77 V; the build report's part "PWM IN"); mark 9 puts the
            // pulse's end (fraction 0.9916 in ngspice) at the measured 8.93. With a cable in PWM IN
            // the same law is the jack's depth: about 18.4 points per volt times the fraction.
            Self::PulseWidth => &[
                0.0032839, 0.053993, 0.18237, 0.29571, 0.42023, 0.53041, 0.64781, 0.76651, 0.89042,
                0.99922, 1.0,
            ],
            // The glide's time constant on KBD CV (oscillators.md, Portamento), with the reference
            // build's C6 at 270 nF (the owner's answers; the drawn 220 nF ends the track at 388 ms,
            // short of marks 9 and 10): the track ends at 476 ms and every mark from 1 is inside it.
            // Mark 0 (a 1.2 ms slew) is the track's end.
            Self::Portamento => &[
                0.0, 0.015871, 0.046679, 0.073967, 0.10204, 0.11561, 0.13952, 0.3395, 0.60558,
                0.89784, 0.9947,
            ],
            // MG FREQ at WAVE 5 (oscillators.md, The MG); mark 10 (20.505 Hz) lies 1.7 % past the
            // drawn track's 20.16 Hz.
            Self::MgFrequency => &[
                0.0, 0.04339, 0.1583, 0.2825, 0.39018, 0.49938, 0.59938, 0.70919, 0.8252, 0.93951,
                1.0,
            ],
            // The peak at CUTOFF 6, 0.3 V p-p (filters.md, The PEAK law), read as the analysis read
            // it: the high-pass's output over the open take's, relative to the open take (the build
            // report's part "High-pass PEAK reading"; round 1's reading put every mark about
            // 5.7 dB low). Marks 1 to 8 fitted, mark 0 the track's end; mark 9 puts the drawn
            // circuit's onset (fraction 0.752) at the measured 1/Q zero, 8.59.
            Self::HpPeak => &[
                0.0, 0.070591, 0.155, 0.2478, 0.3321, 0.40153, 0.46989, 0.52639, 0.57107, 0.87773,
                1.0,
            ],
            // As `HpPeak`, the onset at 8.57.
            Self::LpPeak => &[
                0.0, 0.13485, 0.14935, 0.23561, 0.31652, 0.38831, 0.47087, 0.55998, 0.64633,
                0.83172, 1.0,
            ],
            // The PEAK 10 self-oscillation (filters.md, section 1); mark 10 has nothing in the
            // converter's band and is the track's end.
            Self::HpCutoff => &[
                0.07595, 0.11349, 0.22283, 0.32851, 0.42019, 0.50711, 0.59462, 0.69612, 0.80769,
                0.91957, 1.0,
            ],
            // With LP OUT loaded by the reference build's KLM-307 VCA, as the voice loads it (the owner's
            // answers; unloaded, marks 0 to 2 read 125, 113 and 56 cents sharp).
            Self::LpCutoff => &[
                0.063804, 0.084057, 0.19958, 0.31168, 0.41681, 0.50997, 0.60091, 0.69636, 0.79901,
                0.90541, 1.0,
            ],
            // REV 2's PEAK 10 self-oscillation, every mark in band, with LP OUT loaded by the KLM-307
            // VCA (the owner's answers; unloaded, marks 0 to 2 read 91, 84 and 48 cents sharp).
            Self::Klm307LpCutoff => &[
                0.095272, 0.11579, 0.21978, 0.32252, 0.42636, 0.51654, 0.60284, 0.69471, 0.80267,
                0.89013, 0.93149,
            ],
            // The mean of VR15's and VR16's fits to their cents per volt at marks 1, 2, 4, 6, 8 and 10
            // (round2-oscillators.md, FM EG1 and FM MG depth laws), refitted with R55 at 36 kohm (the
            // owner's answers; the bench carries VCO 2); marks 3, 5, 7 and 9 (not measured) in the
            // LEVEL law's shape between their neighbours, mark 0 the track's end.
            Self::FmDepth => &[
                0.0, 0.012384, 0.043022, 0.072949, 0.10229, 0.12968, 0.15697, 0.35188, 0.58773,
                0.87994, 0.96512,
            ],
            // Octaves per volt of EG2 at CUTOFF 2, PEAK 10, marks 2 to 10 (round2-filters.md, section 4);
            // marks 1, 3, 5, 7 and 9 in the LEVEL law's shape, mark 0 the track's end. Mark 10 (1.84
            // octaves per volt) lies past the drawn track's 1.48, so it is the track's end.
            Self::HpEg2Depth => &[
                0.0, 0.015944, 0.055882, 0.094611, 0.13258, 0.17454, 0.21635, 0.4758, 0.78974,
                0.95254, 1.0,
            ],
            // As `HpEg2Depth`, per volt of the MG triangle; mark 10 (1.73) lies past the track's 1.62.
            Self::HpMgDepth => &[
                0.0, 0.014605, 0.051188, 0.083768, 0.11571, 0.14614, 0.17646, 0.40896, 0.69028,
                0.9301, 1.0,
            ],
            // As `HpEg2Depth`, with LP OUT loaded by the reference build's KLM-307 VCA (the owner's
            // answers); mark 10 (1.87) lies past the track's 1.49.
            Self::LpEg2Depth => &[
                0.0, 0.016487, 0.057785, 0.096238, 0.133935, 0.1725, 0.21092, 0.4796, 0.80469,
                0.95592, 1.0,
            ],
            // As `HpEg2Depth`, per volt of the MG triangle, LP OUT loaded as `LpEg2Depth`; mark 10
            // (1.76) lies past the track's 1.63.
            Self::LpMgDepth => &[
                0.0, 0.013203, 0.046275, 0.080908, 0.11486, 0.14717, 0.17936, 0.40644, 0.68121,
                0.92805, 1.0,
            ],
            // Cents against the centre at MIDI 60 (round2-oscillators.md, VCO 2 PITCH law), with the
            // reference build's R55 at 36 kohm (the owner's answers; the drawn 75 kohm reaches only
            // -1343 to +1343 cents): the track spans -2795 to +2794 cents and every mark is inside it.
            // Mark 5 is the centre, the wiper at 0 V.
            Self::Vco2Pitch => &[
                0.012552, 0.028063, 0.10174, 0.19085, 0.32959, 0.5, 0.66168, 0.80678, 0.90416,
                0.98177, 0.99817,
            ],
            // REV 2's high-pass PEAK 10 self-oscillation (round2-filters.md, section 1), every mark in
            // band; mark 6 is from the PEAK sweep take's quiet stretch, as those takes set the knob.
            Self::Klm307HpCutoff => &[
                0.16978, 0.19839, 0.27343, 0.36355, 0.44933, 0.53039, 0.60647, 0.69906, 0.80024,
                0.89575, 0.93112,
            ],
            // The 0.3 V p-p peak at CUTOFF 6 (round2-filters.md, section 3), read re the open take
            // as `HpPeak` (mark 6 at 11.56 dB re open): marks 2 to 7 fitted, mark 1 (under the
            // 0.5 dB ripple floor) spaced linearly; mark 8 puts the drawn onset (fraction 0.786) at
            // the measured 1/Q zero, 7.82; mark 9 halfway to the track's end. Fitted with the open
            // take's dials through the laws (HP CUTOFF mark 0, LP CUTOFF mark 10; the build
            // report's part "Open take through the laws").
            Self::Klm307HpPeak => &[
                0.0, 0.082972, 0.16594, 0.27372, 0.37318, 0.47695, 0.56879, 0.62994, 0.82026,
                0.91013, 1.0,
            ],
            // As `Klm307HpPeak`: marks 3 to 8 fitted, 1 and 2 spaced linearly; the onset rule asks for
            // mark 9 past the track's end, so marks 9 and 10 are its end (the onset at 8.39, measured
            // 8.36). LP OUT loaded by the KLM-307 VCA (the owner's answers).
            Self::Klm307LpPeak => &[
                0.0, 0.094844, 0.18969, 0.28453, 0.39187, 0.48902, 0.5812, 0.67519, 0.72043, 1.0,
                1.0,
            ],
        }
    }

    /// The electrical fraction at a dial position from 0 to 10 (marks interpolated linearly).
    pub fn fraction(self, dial: f64) -> Result<f64, String> {
        if !dial.is_finite() || !(0.0..=10.0).contains(&dial) {
            return Err("dial position must be finite and in 0..=10".into());
        }
        let m = self.marks();
        let i = (dial.floor() as usize).min(9);
        let t = dial - i as f64;
        Ok(m[i] + (m[i + 1] - m[i]) * t)
    }
}

/// What a part is, with its value or model. The node order is given for each kind.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum Kind {
    /// A drawn boundary part retained as connectivity and a netlist comment.
    /// It is excluded electrically for the standalone secondary-driven bench.
    Boundary {
        description: &'static str,
        terminals: usize,
    },
    /// Resistor, ohm (a, b).
    R(f64),
    /// Non-polar capacitor, F (a, b).
    C(f64),
    /// Polarised (electrolytic or tantalum) capacitor, F (+, -).
    Ce(f64),
    /// Panel potentiometer: total ohm, printed taper, and electrical wiper fraction (terminal 3, wiper 2, terminal 1). Turning
    /// clockwise moves the wiper towards terminal 3.
    Pot { r: f64, taper: Taper, pos: f64 },
    /// Semi-fixed trimmer (linear): total ohm and its position as a pot's (3, 2, 1).
    Trim { r: f64, pos: f64 },
    /// Two-terminal variable track, electrical fraction of total resistance (a, b).
    Rheostat { r: f64, taper: Taper, pos: f64 },
    /// Ideal voltage-controlled key contact (a, b, control+, control-).
    KeyContact,
    /// Bipolar transistor of the named model (collector, base, emitter).
    Q(&'static str),
    /// Diode of the named model (anode, cathode).
    D(&'static str),
    /// N-channel JFET (drain, gate, source).
    J(&'static str),
    /// One amplifier of a dual op-amp (+, -, out, V+, V-).
    OpAmp(&'static str),
    /// One inverter of a CMOS hex Schmitt trigger (in, out, VDD, VSS).
    Schmitt(&'static str),
    /// A CMOS device or other typed subcircuit, with explicitly stated arity.
    Subcircuit {
        model: &'static str,
        terminals: usize,
    },
    /// Fixed regulator (input, common, output); polarity is in the typed model.
    Regulator(&'static str),
    /// One comparator of a quad open-collector comparator (+, -, out, VCC, GND).
    Comparator(&'static str),
    /// A closed switch contact or a wire link, ohm (a, b).
    Link(f64),
}

impl Kind {
    /// How many nodes a part of this kind has.
    pub fn arity(&self) -> usize {
        match self {
            Kind::Boundary { terminals, .. } => *terminals,
            Kind::R(_)
            | Kind::C(_)
            | Kind::Ce(_)
            | Kind::D(_)
            | Kind::Link(_)
            | Kind::Rheostat { .. } => 2,
            Kind::Pot { .. } | Kind::Trim { .. } | Kind::Q(_) | Kind::J(_) => 3,
            Kind::Schmitt(_) | Kind::KeyContact => 4,
            Kind::OpAmp(_) | Kind::Comparator(_) => 5,
            Kind::Regulator(_) => 3,
            Kind::Subcircuit { terminals, .. } => *terminals,
        }
    }
}

/// One part of the transcription.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Part {
    /// The service manual's reference (`C23`, `IC16`), unique within a section.
    pub refdes: String,
    pub kind: Kind,
    /// The node on each terminal, in the kind's order, with the section's prefix applied to
    /// local names.
    pub nodes: Vec<String>,
    pub section: Section,
    pub board: Board,
    /// Empty for board parts; chip instance name for internal Korg35 parts.
    pub instance: String,
    /// The block of the section it belongs to (a subsection of the transcription's page).
    pub block: &'static str,
    /// The package pins of the nodes, where the drawing gives them (`"3,2,1,8,4"` for an
    /// op-amp's +, -, out, V+, V-); empty otherwise.
    pub pins: &'static str,
    /// A remark for the parts table: a production change, an erratum, a reading.
    pub note: &'static str,
}

impl Part {
    pub fn board(&self) -> Board {
        self.board
    }
}

/// Anything that names a device model: a model's constant (`devices::Q2SC945`) or its name.
pub trait Model {
    fn model_name(&self) -> &'static str;
}

impl Model for &'static str {
    fn model_name(&self) -> &'static str {
        self
    }
}

macro_rules! model_names {
    ($($t:ty),*) => {$(
        impl Model for $t {
            fn model_name(&self) -> &'static str {
                self.name
            }
        }
        impl Model for &$t {
            fn model_name(&self) -> &'static str {
                self.name
            }
        }
    )*};
}

model_names!(
    crate::devices::Bjt,
    crate::devices::Diode,
    crate::devices::Jfet,
    crate::devices::OpAmp,
    crate::devices::Cmos,
    crate::devices::Regulator,
    crate::devices::Comparator
);

/// The builder a section's module lists its parts with.
#[derive(Debug)]
pub struct Parts {
    pub section: Section,
    pub parts: Vec<Part>,
    block: &'static str,
    board: Board,
    instance: String,
}

impl Parts {
    pub fn new(section: Section) -> Parts {
        Parts {
            section,
            parts: Vec::new(),
            block: "",
            board: section.board(),
            instance: String::new(),
        }
    }

    /// Internal chip parts keep their own drawing references and node namespace.
    pub fn in_chip(section: Section, instance: &str) -> Parts {
        Self::in_package(section, instance, Board::Korg35)
    }
    /// Parts inside a package instance of `board`'s drawing (the Korg35, an LM13600 section).
    pub fn in_package(section: Section, instance: &str, board: Board) -> Parts {
        assert!(
            !instance.is_empty()
                && instance
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_')
        );
        let mut p = Self::new(section);
        p.board = board;
        p.instance = instance.into();
        p
    }

    /// Starts a block: the parts added after this belong to it.
    pub fn block(&mut self, name: &'static str) {
        self.block = name;
    }

    /// A node's netlist name: `@name` is global, `0` ground, anything else local.
    pub fn node(&self, name: &str) -> String {
        if let Some(g) = name.strip_prefix('@') {
            g.to_string()
        } else if name == "0" {
            "0".to_string()
        } else {
            if self.instance.is_empty() {
                format!("{}_{}", self.section.id(), name)
            } else {
                format!("{}_{}_{}", self.section.id(), self.instance, name)
            }
        }
    }

    /// Adds a part (the general form the helpers below use).
    pub fn add(
        &mut self,
        refdes: &str,
        kind: Kind,
        nodes: &[&str],
        pins: &'static str,
        note: &'static str,
    ) {
        assert_eq!(
            nodes.len(),
            kind.arity(),
            "{refdes}: {} nodes for {kind:?}",
            nodes.len()
        );
        assert!(
            !self.parts.iter().any(|p| p.refdes == refdes),
            "{refdes} twice in {:?}",
            self.section
        );
        assert!(
            nodes.iter().all(|n| !n.is_empty()
                && n.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "_@".contains(c))),
            "invalid node for {refdes}"
        );
        match kind {
            Kind::R(v) | Kind::C(v) | Kind::Ce(v) | Kind::Link(v) => {
                assert!(v.is_finite() && v > 0.0, "invalid value for {refdes}")
            }
            Kind::Pot { r, pos, .. } | Kind::Trim { r, pos } | Kind::Rheostat { r, pos, .. } => {
                assert!(
                    r.is_finite()
                        && r > 2.0 * POT_MIN
                        && pos.is_finite()
                        && (0.0..=1.0).contains(&pos),
                    "invalid pot for {refdes}"
                )
            }
            _ => {}
        }
        let nodes = nodes.iter().map(|n| self.node(n)).collect();
        self.parts.push(Part {
            refdes: refdes.to_string(),
            kind,
            nodes,
            section: self.section,
            board: self.board,
            instance: self.instance.clone(),
            block: self.block,
            pins,
            note,
        });
    }

    /// Resistor.
    pub fn r(&mut self, refdes: &str, ohm: f64, a: &str, b: &str) {
        self.add(refdes, Kind::R(ohm), &[a, b], "", "");
    }

    /// Non-polar capacitor.
    pub fn c(&mut self, refdes: &str, farad: f64, a: &str, b: &str) {
        self.add(refdes, Kind::C(farad), &[a, b], "", "");
    }

    /// Electrolytic or tantalum capacitor (+, -).
    pub fn ce(&mut self, refdes: &str, farad: f64, plus: &str, minus: &str) {
        self.add(refdes, Kind::Ce(farad), &[plus, minus], "", "");
    }

    /// Panel pot (terminal 3, wiper, terminal 1).
    #[allow(clippy::too_many_arguments)]
    pub fn pot(
        &mut self,
        refdes: &str,
        ohm: f64,
        taper: Taper,
        pos: f64,
        t3: &str,
        wiper: &str,
        t1: &str,
    ) {
        self.add(
            refdes,
            Kind::Pot { r: ohm, taper, pos },
            &[t3, wiper, t1],
            "",
            "",
        );
    }

    /// Trimmer (terminal 3, wiper, terminal 1), linear.
    pub fn trim(&mut self, refdes: &str, ohm: f64, pos: f64, t3: &str, wiper: &str, t1: &str) {
        self.add(refdes, Kind::Trim { r: ohm, pos }, &[t3, wiper, t1], "", "");
    }

    /// Bipolar transistor (collector, base, emitter).
    pub fn q(&mut self, refdes: &str, model: impl Model, c: &str, b: &str, e: &str) {
        self.add(refdes, Kind::Q(model.model_name()), &[c, b, e], "", "");
    }

    /// Diode (anode, cathode).
    pub fn d(&mut self, refdes: &str, model: impl Model, anode: &str, cathode: &str) {
        self.add(
            refdes,
            Kind::D(model.model_name()),
            &[anode, cathode],
            "",
            "",
        );
    }

    /// N-channel JFET (drain, gate, source).
    pub fn j(&mut self, refdes: &str, model: impl Model, d: &str, g: &str, s: &str) {
        self.add(refdes, Kind::J(model.model_name()), &[d, g, s], "", "");
    }

    /// One op-amp of a dual (+, -, out, V+, V-) with its pins (`"3,2,1,8,4"`).
    #[allow(clippy::too_many_arguments)]
    pub fn oa(
        &mut self,
        refdes: &str,
        model: impl Model,
        plus: &str,
        minus: &str,
        out: &str,
        vpos: &str,
        vneg: &str,
        pins: &'static str,
    ) {
        self.add(
            refdes,
            Kind::OpAmp(model.model_name()),
            &[plus, minus, out, vpos, vneg],
            pins,
            "",
        );
    }

    /// One Schmitt inverter (in, out, VDD, VSS) with its pins (`"1,2,14,7"`).
    #[allow(clippy::too_many_arguments)]
    pub fn schmitt(
        &mut self,
        refdes: &str,
        model: impl Model,
        input: &str,
        out: &str,
        vdd: &str,
        vss: &str,
        pins: &'static str,
    ) {
        self.add(
            refdes,
            Kind::Schmitt(model.model_name()),
            &[input, out, vdd, vss],
            pins,
            "",
        );
    }

    /// One comparator of a quad (+, -, out, VCC, GND) with its pins.
    #[allow(clippy::too_many_arguments)]
    pub fn cmp(
        &mut self,
        refdes: &str,
        model: impl Model,
        plus: &str,
        minus: &str,
        out: &str,
        vcc: &str,
        gnd: &str,
        pins: &'static str,
    ) {
        self.add(
            refdes,
            Kind::Comparator(model.model_name()),
            &[plus, minus, out, vcc, gnd],
            pins,
            "",
        );
    }

    /// A typed subcircuit with explicitly named pins.
    pub fn subcircuit(
        &mut self,
        refdes: &str,
        model: impl Model,
        nodes: &[&str],
        pins: &'static str,
    ) {
        self.add(
            refdes,
            Kind::Subcircuit {
                model: model.model_name(),
                terminals: nodes.len(),
            },
            nodes,
            pins,
            "",
        );
    }

    /// A switch contact: present (as [`CLOSED`]) only when `closed`.
    pub fn contact(&mut self, refdes: &str, closed: bool, a: &str, b: &str) {
        if closed {
            self.add(refdes, Kind::Link(CLOSED), &[a, b], "", "");
        }
    }

    /// A wire link or jumper that the transcription keeps as a part.
    pub fn link(&mut self, refdes: &str, a: &str, b: &str) {
        self.add(refdes, Kind::Link(CLOSED), &[a, b], "", "");
    }

    /// Sets the last part's note.
    pub fn note(&mut self, note: &'static str) {
        if let Some(p) = self.parts.last_mut() {
            p.note = note;
        }
    }

    /// Sets the last part's pins.
    pub fn pins(&mut self, pins: &'static str) {
        if let Some(p) = self.parts.last_mut() {
            p.pins = pins;
        }
    }

    pub fn finish(self) -> Vec<Part> {
        self.parts
    }
}
