//! Panel jacks and patch cables, read from the early-production drawings.
use ms20_circuit::{Panel, part::Section};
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

impl Jack {
    pub fn info(self) -> &'static JackInfo {
        JACKS
            .iter()
            .find(|j| j.jack == self)
            .expect("complete jack inventory")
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
