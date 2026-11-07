//! Device parameters at 25 C, written from the cached data sheets and the owner's labs.
//! The structures and Q2SC945 are reused from tr808-circuit; Q2SC1583 is reused from mc79.
//! Parameter provenance, scope and confidence are in docs/circuit/components.md.
//! No vendor SPICE model is used. The voice's blocks are switched separately.

/// Data-sheet test temperature, C.
pub const TEMP_C: f64 = 25.0;
/// A bipolar transistor's Gummel-Poon parameters (the subset the models use; the rest take
/// SPICE's defaults).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bjt {
    pub name: &'static str,
    pub pnp: bool,
    /// Saturation current, A.
    pub is: f64,
    /// Ideal forward and reverse beta.
    pub bf: f64,
    pub br: f64,
    /// Forward Early voltage, V.
    pub vaf: f64,
    /// Forward high-injection knee current, A.
    pub ikf: f64,
    /// Base, emitter and collector resistance, ohm.
    pub rb: f64,
    pub re: f64,
    pub rc: f64,
    /// Junction capacitances at zero bias (F), built-in potentials (V), grading.
    pub cje: f64,
    pub vje: f64,
    pub mje: f64,
    pub cjc: f64,
    pub vjc: f64,
    pub mjc: f64,
    /// Forward and reverse transit times, s.
    pub tf: f64,
    pub tr: f64,
    /// Emitter-base reverse breakdown, V (infinite: not modelled). Written as a diode in
    /// parallel with the emitter junction where a model needs it.
    pub bv_eb: f64,
}

/// A junction diode.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Diode {
    pub name: &'static str,
    pub is: f64,
    pub n: f64,
    pub rs: f64,
    pub cjo: f64,
    pub tt: f64,
    /// Reverse breakdown, V (infinite: none).
    pub bv: f64,
    pub ibv: f64,
}

/// An N-channel JFET: SPICE level 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Jfet {
    pub name: &'static str,
    pub vto: f64,
    pub beta: f64,
    pub lambda: f64,
    pub cgs: f64,
    pub cgd: f64,
    pub is: f64,
    /// Gate junction potential, V (SPICE PB).
    pub pb: f64,
}

/// Optional ohmic terminal resistances, kept separate from the unchanged device cards.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JfetOhmic {
    pub rd: f64,
    pub rs: f64,
}

/// GS: Toshiba's 2SK30A sheet does not specify or identify the separate ohmic resistances.
/// One ohm per terminal represents finite contacts with little change to the qualified
/// channel anchors. These values are assumptions, not a fit or a convergence guarantee.
pub const J2SK30A_OHMIC: JfetOhmic = JfetOhmic { rd: 1.0, rs: 1.0 };

/// GS under D48: NEC gives total channel resistance, not separate contact values.
pub const J2SK94_OHMIC: JfetOhmic = JfetOhmic { rd: 1.0, rs: 1.0 };

impl Jfet {
    /// Finite contacts for the qualified 2SK30A and 2SK94 cards.
    pub fn ohmic(&self) -> Option<JfetOhmic> {
        match self.name {
            "J2SK30AO" | "J2SK30AGR" => Some(J2SK30A_OHMIC),
            "J2SK94" => Some(J2SK94_OHMIC),
            _ => None,
        }
    }
}

/// An operational amplifier as a behavioural macromodel (mc-79's): a transconductance input
/// stage limited to the slew rate, one dominant pole, an output that saturates `vsat_*` short
/// of the rails, an output resistance, and the inputs' bias current.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpAmp {
    pub name: &'static str,
    /// Open-loop DC gain.
    pub a0: f64,
    /// Gain-bandwidth product, Hz.
    pub gbw: f64,
    /// Slew rate, V/s.
    pub sr: f64,
    /// Load resistance used to specify the terminal slew rate, ohm.
    pub sr_load: f64,
    /// How far short of each rail the output saturates, V.
    pub vsat_pos: f64,
    pub vsat_neg: f64,
    /// Output resistance, ohm.
    pub rout: f64,
    /// Signed current into each input, A; negative means outward.
    pub ib: f64,
}

/// 2SC945 (NEC), class P (hFE 200-400): the boards' default NPN ("ALL NPN TRANSISTORS ARE
/// 2SC945(P)", p. 8). Components C1.
pub const Q2SC945: Bjt = Bjt {
    name: "Q2SC945",
    pnp: false,
    // DS: VBE 0.62 V typ at IC 1 mA, VCE 6 V.
    is: 3.31e-14,
    // DS: the geometric mean of class P.
    bf: 283.0,
    br: 5.0,
    // DS: hoe 18 uS at IC 1 mA (IC / hoe).
    vaf: 55.0,
    // DC: hFE falls about 10 % from its peak by 100 mA.
    ikf: 0.4,
    // DC: the noise curve's 1.8 nV/rtHz floor taken as rbb' alone (an upper bound).
    rb: 200.0,
    re: 0.3,
    rc: 1.0,
    // GS / DC: from the fT-IC curve's low-current slope.
    cje: 10e-12,
    vje: 0.75,
    mje: 0.33,
    // DS: Cob 3.0 pF typ at VCB 6 V, referred to 0 V.
    cjc: 6.2e-12,
    vjc: 0.75,
    mjc: 0.33,
    // DS: fT 250 MHz typ at IE 10 mA.
    tf: 0.6e-9,
    tr: 50e-9,
    bv_eb: f64::INFINITY,
};

/// 2SC1583-G (Mitsubishi): matched dual NPN, hFE class G (400..800). The two halves are
/// identical in the model (`docs/circuit/assumptions.md`).
pub const Q2SC1583: Bjt = Bjt {
    name: "Q2SC1583",
    pnp: false,
    is: 8.8e-14,
    bf: 570.0,
    br: 5.0,
    vaf: 110.0,
    ikf: 0.1,
    rb: 100.0,
    re: 0.5,
    rc: 5.0,
    cje: 8e-12,
    vje: 0.75,
    mje: 0.33,
    cjc: 5.2e-12,
    vjc: 0.75,
    mjc: 0.33,
    tf: 0.8e-9,
    tr: 60e-9,
    bv_eb: f64::INFINITY,
};

/// D38's generic NPN base, frozen for the non-Korg35 devices that inherited it.
const GENERIC_NPN_D38: Bjt = Bjt {
    name: "GENERIC_NPN_D38",
    pnp: false,
    is: 1e-14,
    bf: 200.0,
    br: 4.0,
    vaf: 100.0,
    // Experimental GS for this generic family, borrowed from Q2SC945 (TR-808 C1):
    // NEC nec_2SC945.pdf, printed p. 259 hFE and p. 260 noise curves.
    // RB/IKF are curve-derived in that proxy; RE/RC are generic there too.
    // None is measured for 2SC1623 or its inherited NPN/PNP cards. Lead review pending.
    ikf: 0.4,
    rb: 200.0,
    re: 0.3,
    rc: 1.0,
    cje: 6e-12,
    vje: 0.75,
    mje: 0.33,
    cjc: 4e-12,
    vjc: 0.75,
    mjc: 0.33,
    tf: 0.3e-9,
    tr: 10e-9,
    bv_eb: f64::INFINITY,
};
/// D38's generic PNP base, frozen independently of the Korg35's revised PNP.
const GENERIC_PNP_D38: Bjt = Bjt {
    name: "GENERIC_PNP_D38",
    pnp: true,
    bf: 150.0,
    vaf: 80.0,
    tf: 0.4e-9,
    ..GENERIC_NPN_D38
};

/// NEC TC-1481C, pp. 1-3. Proposed L5 rank includes the sheet's nominal hFE 200.
/// IS/BF reproduce 0.62 V and hFE 200 at IC 1 mA, VCE 6 V; CJC gives 3 pF
/// at VCB 6 V. VAF follows hoe about 20 uS at hfe 200, and IKF the gain rolloff.
/// CJE follows the input-capacitance curve. TF follows fT 250 MHz at IE 10 mA.
/// RB/RC share the saturation constraints with GS RE 0.3 ohm and BR 4; the
/// decomposition is not uniquely identified by the sheet. TR and junction shape are GS.
pub const Q2SC1623: Bjt = Bjt {
    name: "Q2SC1623",
    is: 3.07e-14,
    bf: 180.0,
    vaf: 44.0,
    ikf: 0.3,
    rb: 7.5,
    rc: 0.73,
    cje: 21e-12,
    cjc: 6.2e-12,
    tf: 0.54e-9,
    ..GENERIC_NPN_D38
};
/// NEC D17119EJ2V0DS00, pp. 1-3. Proposed M5 rank includes nominal hFE 200.
/// IS/BF give VBE 0.62 V and hFE 200 at IC 1 mA, |VCE| 6 V. VAF follows
/// hoe 28 uS at IE 1 mA; IKF follows the gain rolloff. CJC gives 4.5 pF at
/// |VCB| 10 V; TF follows fT 180 MHz at IE 10 mA. RC is constrained by
/// VCE(sat) 0.18 V together with GS BR 4 and RE 0.3 ohm. RB/CJE/TR are GS.
pub const Q2SA812: Bjt = Bjt {
    name: "Q2SA812",
    is: 2.92e-14,
    bf: 170.0,
    vaf: 29.7,
    ikf: 0.2,
    rb: 7.5,
    rc: 1.0,
    cjc: 10.83592058e-12,
    tf: 0.84e-9,
    ..GENERIC_PNP_D38
};
/// 2SC1685 S: hFE 290 to 460 at VCE 10 V, IC 2 mA; Cob 3.5 pF at VCB 10 V.
pub const Q2SC1685S: Bjt = Bjt {
    name: "Q2SC1685S",
    bf: 340.0,
    cjc: 8.428e-12,
    ..GENERIC_NPN_D38
};
/// 2SA564 S: hFE 260 to 520 at VCE -5 V, IC -2 mA; Cob 3.5 pF at VCB -10 V.
/// The keyboard's A suffix changes breakdown ratings, which this card does not model.
pub const Q2SA564S: Bjt = Bjt {
    name: "Q2SA564S",
    bf: 360.0,
    cjc: 8.428e-12,
    ..GENERIC_PNP_D38
};
/// The noise transistor's forward behaviour is generic. Its separately assumed avalanche
/// junction is DAVALANCHE; stochastic injection belongs to the noise block.
pub const Q2SC644R: Bjt = Bjt {
    name: "Q2SC644R",
    ..GENERIC_NPN_D38
};
/// 2SA798 (F rank), the KLM-307's dual PNP exponential pair (D93). No sheet is cached: the generic
/// PNP, both halves identical (a matched pair).
pub const Q2SA798: Bjt = Bjt {
    name: "Q2SA798",
    ..GENERIC_PNP_D38
};
/// The LM13600's integrated NPN (D93), from TI's LM13700 sheet (SNOSBW2F) where it speaks: IS gives
/// VBE 0.65 V at 250 uA; BF 130 gives the 26 kOhm typical input resistance at IABC 500 uA (4 BF VT /
/// IABC; the sheet's 0.4 uA typical input bias current would ask BF 600, so the two typicals disagree
/// and the small-signal one is kept). The rest is generic for a small integrated NPN.
pub const QLM13600N: Bjt = Bjt {
    name: "QLM13600N",
    pnp: false,
    is: 2.6e-15,
    bf: 130.0,
    br: 4.0,
    vaf: 100.0,
    ikf: 0.02,
    rb: 100.0,
    re: 1.0,
    rc: 50.0,
    cje: 1e-12,
    vje: 0.75,
    mje: 0.33,
    cjc: 0.5e-12,
    vjc: 0.75,
    mjc: 0.33,
    tf: 0.5e-9,
    tr: 10e-9,
    bv_eb: f64::INFINITY,
};
/// The LM13600's integrated lateral PNP (its current mirrors): generic for a lateral PNP, slow and of
/// low gain; the sheet gives no number for it.
pub const QLM13600P: Bjt = Bjt {
    name: "QLM13600P",
    pnp: true,
    is: 1e-15,
    bf: 50.0,
    vaf: 50.0,
    rc: 100.0,
    cje: 0.5e-12,
    cjc: 1e-12,
    tf: 20e-9,
    ..QLM13600N
};
pub const BJTS: &[&Bjt] = &[
    &Q2SC945, &Q2SC1583, &Q2SC1685S, &Q2SA564S, &Q2SC1623, &Q2SA812, &Q2SC644R,
];
/// The KLM-307 filters' cards, written only into decks that build them, so every other deck keeps
/// its bytes (D93).
pub const KLM307_BJTS: &[&Bjt] = &[&Q2SA798, &QLM13600N, &QLM13600P];

/// The unqualified 1S1555 signal diode, retained from the archive.
pub const D1S1555: Diode = Diode {
    name: "D1S1555",
    is: 2e-9,
    n: 1.8,
    rs: 1.0,
    cjo: 4e-12,
    tt: 5e-9,
    bv: f64::INFINITY,
    ibv: 0.0,
};
/// The unqualified GD4-203RD LED electrical load; no optical-output claim.
pub const DLED: Diode = Diode {
    name: "DLED",
    is: 1e-12,
    n: 2.5,
    rs: 10.0,
    cjo: 5e-12,
    tt: 0.0,
    bv: 5.0,
    ibv: 10e-6,
};
/// The noise source's assumed emitter-base avalanche junction, retained from the archive.
pub const DAVALANCHE: Diode = Diode {
    name: "DAVALANCHE",
    is: 1e-14,
    n: 1.2,
    rs: 100e3,
    cjo: 4e-12,
    tt: 0.0,
    bv: 7.0,
    ibv: 1e-6,
};
/// The LM13600's mirror diodes, matched to its transistors' emitter junctions (D93).
pub const DLM13600N: Diode = Diode {
    name: "DLM13600N",
    is: 2.6e-15,
    n: 1.0,
    rs: 1.0,
    cjo: 1e-12,
    tt: 0.0,
    bv: f64::INFINITY,
    ibv: 0.0,
};
pub const DLM13600P: Diode = Diode {
    name: "DLM13600P",
    is: 1e-15,
    ..DLM13600N
};
pub const DIODES: &[&Diode] = &[&D1S1555, &DLED, &DAVALANCHE];
pub const KLM307_DIODES: &[&Diode] = &[&DLM13600N, &DLM13600P];

/// 2SK30A O: the TR-808's IDSS / VTO squared method, with the MS-20's rank.
/// PB 2 V is assumed; CGS/CGD are derived at the two distinct sheet biases.
/// The associated ohmic resistances are GS. IS 1e-14 A is GS, qualified against the
/// sheet's DS gate-leakage ceiling of 1 nA at VGS -30 V, VDS 0, TA 25 C.
/// ngspice level 1 fixes gate emission coefficient at one; Toshiba gives no forward curve.
pub const J2SK30AO: Jfet = Jfet {
    name: "J2SK30AO",
    vto: -1.0,
    beta: 0.8837e-3,
    lambda: 0.01,
    cgs: 1.8313267e-12,
    cgd: 6.3686733e-12,
    pb: 2.0,
    is: 1e-14,
};
/// 2SK30A GR: geometric-mean rank IDSS, and the sheet's VGS(off)-IDSS curve.
pub const J2SK30AGR: Jfet = Jfet {
    name: "J2SK30AGR",
    vto: -2.21,
    beta: 0.858e-3,
    ..J2SK30AO
};
/// 2SK94: nominal X2 (Korg's selected rank is unknown), IDSS about 2.5 mA,
/// gm at 0.5 mA about 5.3 mS; both sheet capacitances at VDS 10 V, VGS -0.1 V.
pub const J2SK94: Jfet = Jfet {
    name: "J2SK94",
    vto: -0.42,
    beta: 13.5e-3,
    lambda: 0.005,
    // DS-derived terminal charge anchors, including the GS 1 ohm contacts.
    cgs: 11.11283566e-12,
    cgd: 8.27463514e-12,
    pb: 1.0,
    is: 1e-14,
};
pub const JFETS: &[&Jfet] = &[&J2SK30AO, &J2SK30AGR, &J2SK94];

/// NEC uPC4558: TR-808 OA4558, with the sheet's outward PNP input bias direction.
pub const OA4558: OpAmp = OpAmp {
    name: "OA4558",
    a0: 1e5,
    gbw: 3e6,
    sr: 1e6,
    sr_load: 2e3,
    vsat_pos: 1.0,
    vsat_neg: 1.0,
    rout: 75.0,
    ib: -60e-9,
};
/// Classic TL082 half: mc79 OATL082 structure; cached classic NS/PS package figures.
pub const OATL082: OpAmp = OpAmp {
    name: "OATL082",
    a0: 2e5,
    gbw: 3e6,
    sr: 20e6,
    sr_load: 2e3,
    vsat_pos: 1.5,
    vsat_neg: 1.5,
    rout: 75.0,
    ib: 65e-12,
};
/// Classic TL081 single, sharing the specified classic NS/PS electrical figures.
pub const OATL081: OpAmp = OpAmp {
    name: "OATL081",
    ..OATL082
};
/// CA3140: asymmetric swing and 60 ohm output; no short-circuit or overload claim.
pub const OACA3140: OpAmp = OpAmp {
    name: "OACA3140",
    a0: 1e5,
    gbw: 4.5e6,
    sr: 9e6,
    sr_load: 2e3,
    vsat_pos: 1.61,
    vsat_neg: 0.168,
    rout: 60.0,
    ib: 10e-12,
};
pub const OPAMPS: &[&OpAmp] = &[&OA4558, &OATL081, &OATL082, &OACA3140];

/// LM339-class open-collector comparator, adapted from the TR-808 AN6912 method.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Comparator {
    pub name: &'static str,
    pub isink: f64,
    /// Saturation scale, V, in Isink * tanh(Vout / vsat).
    pub vsat: f64,
    pub vin_width: f64,
    /// Relaxation time constant, s; not itself a propagation-delay claim.
    pub tau: f64,
    /// Outward input bias current, A.
    pub ib: f64,
    pub cin: f64,
    pub cout: f64,
    pub vcm_top: f64,
}
/// Original uPC339 represented by the classic TI LM339 proxy (not LM339B).
pub const UPC339: Comparator = Comparator {
    name: "UPC339",
    isink: 16e-3,
    vsat: 0.588,
    vin_width: 1e-3,
    tau: 0.43e-6,
    ib: 25e-9,
    cin: 3e-12,
    cout: 5e-12,
    vcm_top: 1.5,
};
pub const COMPARATORS: &[&Comparator] = &[&UPC339];

/// CMOS function. Array4007 exposes all fourteen package pins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CmosKind {
    Array4007,
    Nand,
    Inverter,
}
/// CMOS square-law parameters and terminal loading. W/L is unity; no geometry is claimed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cmos {
    pub name: &'static str,
    pub kind: CmosKind,
    pub vto: f64,
    pub kp: f64,
    pub lambda: f64,
    pub cin: f64,
    pub cout: f64,
    /// Input-protection series resistance, ohm (4007 sheet figure 1).
    pub protection_r: f64,
    /// Zero-bias capacitance of each drain or source pad's junction to a rail, F (the 4007's channel
    /// pads: their diffusions' junctions to the substrate and well, D99). The input pins' protection
    /// diodes keep none: `cin` already holds the input capacitance.
    pub junction_c: f64,
}
/// CD4007UB proxy for MC14007. Six MOS devices with the sheet's package topology.
pub const CD4007: Cmos = Cmos {
    name: "CD4007",
    kind: CmosKind::Array4007,
    vto: 1.5,
    kp: 0.36e-3,
    lambda: 0.01,
    cin: 10e-12,
    cout: 3e-12,
    protection_r: 1e3,
    // D99: MC14007UB/D page 3, Cin 5.0 pF typical (7.5 maximum) for a pad of gate and two junctions,
    // taken as two equal junctions; a pad's junctions were zero, which left IC22's pins 5 and 9
    // without charge when both channels cut off (D72) and stopped the joined L3 run (D62, D68).
    junction_c: 2.5e-12,
};
/// CD4069UB proxy for MC14069B.
pub const CD4069: Cmos = Cmos {
    name: "CD4069",
    kind: CmosKind::Inverter,
    junction_c: 0.0,
    ..CD4007
};
/// CD4011B proxy for uPD4011C; 5 pF typical input capacitance, 7.5 pF maximum.
pub const CD4011: Cmos = Cmos {
    name: "CD4011",
    kind: CmosKind::Nand,
    cin: 5e-12,
    junction_c: 0.0,
    ..CD4007
};
pub const CMOS: &[&Cmos] = &[&CD4007, &CD4011, &CD4069];

/// D74 isolated candidate 1, not adopted: ON Semiconductor MC14007UB/D (2014),
/// page 3 Cin and 15 V drive anchor. KP = 10 mA / 19.411875 V squared.
/// All other fields, body effect and junction charge retain generic TI-proxy
/// assumptions. See docs/work/cmos-qualification-candidate1.md for limits.
pub const MC14007_CANDIDATE1: Cmos = Cmos {
    name: "MC14007_CANDIDATE1",
    kp: 0.010 / 19.411875,
    cin: 5e-12,
    ..CD4007
};
/// D74 isolated candidate 1, not adopted: MC14069UB/D (2014), page 3.
/// KP = 8.8 mA / 19.411875 V squared; only KP and Cin differ from the proxy.
/// No local channel-pad charge or vintage-die qualification is claimed.
pub const MC14069_CANDIDATE1: Cmos = Cmos {
    name: "MC14069_CANDIDATE1",
    kp: 0.0088 / 19.411875,
    cin: 5e-12,
    ..CD4069
};

/// A provisional amplifier offset-null interface, retained separately from its amplifier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NullPorts {
    pub name: &'static str,
    pub opamp: &'static OpAmp,
    pub rleg: f64,
    pub reference_above_vn: f64,
    pub coupling: f64,
}
pub const TL081_NULL: NullPorts = NullPorts {
    name: "TL081_NULL",
    opamp: &OATL081,
    rleg: 5e3,
    reference_above_vn: 1.0,
    coupling: 0.0125,
};
pub const CA3140_NULL: NullPorts = NullPorts {
    name: "CA3140_NULL",
    opamp: &OACA3140,
    ..TL081_NULL
};
pub const NULL_PORTS: &[&NullPorts] = &[&TL081_NULL, &CA3140_NULL];

/// Unqualified HTV-P873-G35-201B LED/photoresistor law from the archive.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Photocoupler {
    pub name: &'static str,
    pub led: &'static Diode,
    pub dark_r: f64,
    pub lit_r: f64,
    pub reference_i: f64,
    pub exponent: f64,
    pub tau: f64,
}
pub const HTV_PHOTO: Photocoupler = Photocoupler {
    name: "HTV_PHOTO",
    led: &DLED,
    dark_r: 100e6,
    lit_r: 3e3,
    reference_i: 1e-3,
    exponent: 0.7,
    tau: 20e-3,
};

/// Supply rectifier with unqualified historical identity. The drawing's external
/// connections are documented; these junction parameters are generic archive values.
pub const DRECTIFIER: Diode = Diode {
    name: "DRECTIFIER",
    is: 5e-9,
    n: 1.7,
    rs: 0.1,
    cjo: 10e-12,
    tt: 1e-6,
    bv: 200.0,
    ibv: 10e-6,
};

/// Functional fixed regulator, not a reconstruction of the original die.
/// Sheet-derived DC slopes and 120 Hz rejection, with an inferred line-state time
/// constant. Thermal shutdown, noise, stability and safe-area protection are omitted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Regulator {
    pub name: &'static str,
    pub negative: bool,
    pub voltage: f64,
    pub input_nominal: f64,
    pub dropout: f64,
    pub line_gain: f64,
    pub ripple_gain: f64,
    pub load_r: f64,
    pub reference_load: f64,
    pub quiescent: f64,
    pub peak_current: f64,
    pub short_current: f64,
    pub line_tau: f64,
}
/// TI SNOSBT0L, PDF p. 8, LM340 / LM7815 (not LM340A), at 25 C.
/// 4 mV line change over 17.5..30 V; 12 mV load change over 5 mA..1.5 A;
/// 70 dB typical rejection at 120 Hz; 2 V dropout at 1 A; 2.4 A peak,
/// 1.2 A short circuit. Quiescent 6 mA is an inference below the 8 mA maximum.
pub const LM7815: Regulator = Regulator {
    name: "REG7815",
    negative: false,
    voltage: 15.0,
    input_nominal: 23.0,
    dropout: 2.0,
    line_gain: 4e-3 / 12.5,
    ripple_gain: 0.00031622776601683794,
    load_r: 12e-3 / 1.495,
    reference_load: 0.5,
    quiescent: 6e-3,
    peak_current: 2.4,
    short_current: 1.2,
    line_tau: 10e-3,
};
/// TI SNOSBQ7C, PDF p. 3, LM7915C, at 25 C. 5 mV line change over
/// -17.5..-30 V; 15 mV load change over 5 mA..1.5 A; 70 dB at 120 Hz;
/// 1.1 V dropout at 1 A; 2.2 A peak; 1.5 mA quiescent current.
/// No separate short-circuit current is printed: the peak limit is retained.
pub const LM7915: Regulator = Regulator {
    name: "REG7915",
    negative: true,
    dropout: 1.1,
    line_gain: 5e-3 / 12.5,
    load_r: 15e-3 / 1.495,
    quiescent: 1.5e-3,
    peak_current: 2.2,
    short_current: 2.2,
    ..LM7815
};
pub const REGULATORS: &[&Regulator] = &[&LM7815, &LM7915];
