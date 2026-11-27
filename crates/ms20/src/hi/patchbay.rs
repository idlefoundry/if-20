//! Zero-allocation live 37-jack MS-20 / K-2 MK II patchbay routing matrix.
//!
//! Maps every physical output jack and input jack on the front panel (`vst-pack/manifest.json`)
//! to a fixed-size O(1) lookup table (`inputs: [Option<OutJack>; InJack::COUNT]`) with exact
//! normalled break-jack semantics, feedback-safe 1-sample state for audio/mod loops, and zero
//! audio-thread allocations.

/// Physical output jacks on the MS-20 / K-2 MK II patchbay (voltages in V).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum OutJack {
    SigOut = 0,
    Phones = 1,
    MgTri = 2,
    Eg1Out = 3,
    Eg2Out = 4,
    Eg2Rev = 5,
    KbdCv = 6,
    MgSq = 7,
    Eg1Rev = 8,
    TrigOut = 9,
    ShOut = 10,
    VcaOut = 11,
    Pink = 12,
    White = 13,
    TrigSwOut = 14,
    EspAmp = 15,
    EspBpf = 16,
    EspCvOut = 17,
    EspEnv = 18,
    EspTrig = 19,
    Wheel = 20,
}

impl OutJack {
    pub const COUNT: usize = 21;

    pub fn from_id(id: &str) -> Option<Self> {
        Some(match id {
            "sig_out" => Self::SigOut,
            "phones" => Self::Phones,
            "mg_tri" => Self::MgTri,
            "eg1_out" => Self::Eg1Out,
            "eg2_out" => Self::Eg2Out,
            "eg2_rev" => Self::Eg2Rev,
            "kbd_cv" => Self::KbdCv,
            "mg_sq" => Self::MgSq,
            "eg1_rev" => Self::Eg1Rev,
            "trig_out" => Self::TrigOut,
            "sh_out" => Self::ShOut,
            "vca_out" => Self::VcaOut,
            "pink" => Self::Pink,
            "white" => Self::White,
            "trigsw_out" => Self::TrigSwOut,
            "esp_amp" => Self::EspAmp,
            "esp_bpf" => Self::EspBpf,
            "esp_cvout" => Self::EspCvOut,
            "esp_env" => Self::EspEnv,
            "esp_trig" => Self::EspTrig,
            "wheel" | "mod_wheel" => Self::Wheel,
            _ => return None,
        })
    }
}

/// Physical input jacks on the MS-20 / K-2 MK II patchbay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum InJack {
    Total = 0,
    Freq = 1,
    ExtIn = 2,
    HpCv = 3,
    LpCv = 4,
    InitGain = 5,
    PwmIn = 6,
    VTrig = 7,
    HzvIn = 8,
    ShClock = 9,
    VcaCv = 10,
    Eg1Trig = 11,
    STrig = 12,
    VOctIn = 13,
    ShIn = 14,
    VcaIn = 15,
    EspIn = 16,
}

impl InJack {
    pub const COUNT: usize = 17;

    pub fn from_id(id: &str) -> Option<Self> {
        Some(match id {
            "total" => Self::Total,
            "freq" => Self::Freq,
            "ext_in" => Self::ExtIn,
            "hp_cv" => Self::HpCv,
            "lp_cv" => Self::LpCv,
            "init_gain" => Self::InitGain,
            "pwm_in" => Self::PwmIn,
            "vtrig" => Self::VTrig,
            "hzv_in" => Self::HzvIn,
            "sh_clock" => Self::ShClock,
            "vca_cv" => Self::VcaCv,
            "eg1_trig" => Self::Eg1Trig,
            "strig" => Self::STrig,
            "voct_in" => Self::VOctIn,
            "sh_in" => Self::ShIn,
            "vca_in" => Self::VcaIn,
            "esp_in" => Self::EspIn,
            _ => return None,
        })
    }
}

/// Live voltage snapshot of every patchbay output jack (V), updated every sample.
/// Audio-rate feedback paths (such as `sig_out -> ext_in`) naturally read the previous sample
/// for guaranteed single-sample delay stability and soft clamping to `±15 V` supply rails.
#[derive(Debug, Clone, Copy, Default)]
pub struct JackBus {
    v: [f64; OutJack::COUNT],
}

impl JackBus {
    #[inline]
    pub fn set(&mut self, jack: OutJack, volts: f64) {
        self.v[jack as usize] = if volts.is_finite() {
            volts.clamp(-15.0, 15.0)
        } else {
            0.0
        };
    }

    #[inline]
    pub fn get(&self, jack: OutJack) -> f64 {
        self.v[jack as usize]
    }
}

/// Fixed-size O(1) patchbay routing table (zero heap allocations).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PatchMatrix {
    inputs: [Option<OutJack>; InJack::COUNT],
    count: usize,
    out_mask: u32,
}

impl PatchMatrix {
    pub const fn new() -> Self {
        Self {
            inputs: [None; InJack::COUNT],
            count: 0,
            out_mask: 0,
        }
    }

    pub fn clear(&mut self) {
        self.inputs = [None; InJack::COUNT];
        self.count = 0;
        self.out_mask = 0;
    }

    fn rebuild_out_mask(&mut self) {
        let mut mask = 0u32;
        for src in self.inputs.iter().flatten() {
            mask |= 1u32 << (*src as u8);
        }
        self.out_mask = mask;
    }

    /// Connects an output jack to an input jack (replaces any prior cable on `to`).
    pub fn connect(&mut self, from: OutJack, to: InJack) {
        let slot = &mut self.inputs[to as usize];
        let had = slot.is_some();
        if !had {
            self.count += 1;
        }
        *slot = Some(from);
        if had {
            self.rebuild_out_mask();
        } else {
            self.out_mask |= 1u32 << (from as u8);
        }
    }

    /// Connects two jack IDs in either `(out, in)` or `(in, out)` order.
    pub fn connect_ids(&mut self, a: &str, b: &str) -> bool {
        if let (Some(out_j), Some(in_j)) = (OutJack::from_id(a), InJack::from_id(b)) {
            self.connect(out_j, in_j);
            return true;
        }
        if let (Some(out_j), Some(in_j)) = (OutJack::from_id(b), InJack::from_id(a)) {
            self.connect(out_j, in_j);
            return true;
        }
        false
    }

    pub fn disconnect(&mut self, to: InJack) {
        let slot = &mut self.inputs[to as usize];
        if slot.take().is_some() {
            self.count -= 1;
            self.rebuild_out_mask();
        }
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Returns whether any input jack is patched from output `jack` (O(1) bitmask check).
    #[inline]
    pub fn has_output(&self, jack: OutJack) -> bool {
        (self.out_mask & (1u32 << (jack as u8))) != 0
    }

    #[inline]
    pub fn is_plugged(&self, jack: InJack) -> bool {
        self.inputs[jack as usize].is_some()
    }

    #[inline]
    pub fn source(&self, jack: InJack) -> Option<OutJack> {
        self.inputs[jack as usize]
    }

    /// Reads the plugged cable's voltage from `bus`, or returns `normal` if unplugged
    /// (authentic MS-20 break-jack normalled behavior).
    #[inline]
    pub fn read_or(&self, jack: InJack, bus: &JackBus, normal: f64) -> f64 {
        match self.inputs[jack as usize] {
            Some(src) => bus.get(src),
            None => normal,
        }
    }

    /// Reads the plugged cable's voltage if connected, else `None`.
    #[inline]
    pub fn read(&self, jack: InJack, bus: &JackBus) -> Option<f64> {
        self.inputs[jack as usize].map(|src| bus.get(src))
    }
}
