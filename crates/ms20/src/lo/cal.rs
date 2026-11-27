//! LO's calibration against HI on `Calibration::REFERENCE_2026_11_23`, measured by
//! `examples/lo_hi_measure.rs` (HI's filter + VCA paths, driven directly) and fitted by
//! `examples/lo_calibrate.rs` (the same measurements on LO). HI's own laws stay where they are:
//! LO takes each filter's control-voltage law from HI's model at the panel (so CUTOFF, the EG
//! and MG depths, the HPF/LPF CUTOFF FREQ jacks and the calibration's trims move LO exactly as
//! they move HI); these tables are what follows that voltage.

/// A filter's cutoff (Hz) against its control voltage: `ln Hz` a cubic in `u` over `[lo, hi]`,
/// continued by its end tangents.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Law {
    pub lo: f64,
    pub hi: f64,
    pub c: [f64; 4],
}

/// A piecewise-linear table over `x`, held flat at its ends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Table<const N: usize> {
    pub x: [f64; N],
    pub y: [f64; N],
}

impl<const N: usize> Table<N> {
    #[inline]
    pub fn at(&self, x: f64) -> f64 {
        let xs = &self.x;
        // NaN reads as the first point.
        if x.is_nan() || x <= xs[0] {
            return self.y[0];
        }
        if x >= xs[N - 1] {
            return self.y[N - 1];
        }
        // Few points: a linear scan beats a binary search.
        let mut i = 1;
        while xs[i] < x {
            i += 1;
        }
        let t = (x - xs[i - 1]) / (xs[i] - xs[i - 1]);
        self.y[i - 1] + t * (self.y[i] - self.y[i - 1])
    }
}

/// PEAK's knob positions the tables hold.
pub const PEAK_X: [f64; 21] = [
    0.0, 0.05, 0.1, 0.15, 0.2, 0.25, 0.3, 0.35, 0.4, 0.45, 0.5, 0.55, 0.6, 0.65, 0.7, 0.75, 0.8,
    0.85, 0.9, 0.95, 1.0,
];

/// The open path's fixed tone (HI with both filters open, PEAK 0): a coupling high-pass, a
/// low shelf (pole, zero) and a 2-pole top, fitted within +-0.5 dB from 20 Hz to 19 kHz.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToneParams {
    pub hp_hz: f64,
    pub shelf_pole_hz: f64,
    pub shelf_zero_hz: f64,
    pub top_hz: f64,
    pub top_q: f64,
}

/// One revision's LO parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RevParams {
    /// High-pass, low-pass cutoff laws.
    pub law: [Law; 2],
    /// PEAK to the loop gain K (REV 1, Korg35; self-oscillation from K = 2) or to the damping
    /// R (REV 2, state-variable; self-oscillation below R = 0), high-pass then low-pass.
    pub peak: [Table<21>; 2],
    /// Each filter's cutoff multiplier against PEAK (HI's resonance and oscillation settle a
    /// little away from the small-signal law as PEAK rises), high-pass then low-pass.
    pub tune: [Table<21>; 2],
    /// The clippers' levels (V) and offsets (V, the diodes' asymmetry), and REV 2's
    /// resonance-limiting coefficient (1/V^2).
    pub sat_v: [f64; 2],
    pub sat_asym: [f64; 2],
    pub vdp: [f64; 2],
    /// `mixed` to the filters' input, and the path's gain at VCA control 5.07 V, VOLUME 1.
    pub in_gain: f64,
    pub out_gain: f64,
    /// The input stage's soft clip (V, at the filters' input; REV 1's Korg35 input pair).
    pub in_sat: f64,
    pub tone: ToneParams,
}

/// A PEAK table that is 1 everywhere.
pub const FLAT: Table<21> = Table {
    x: PEAK_X,
    y: [1.0; 21],
};

/// EG2's VCA control (V) to the VCA's gain, relative to its gain at 5.07 V (EG2 at full
/// sustain); measured on HI, the same for both revisions (the KLM-307's VCA).
pub const VCA: Table<16> = Table {
    x: [
        0.0, 0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0, 4.5, 5.07, 6.0, 8.0, 10.0,
    ],
    y: [
        0.019_25, 0.005_03, 0.021_74, 0.079_78, 0.146_07, 0.276_76, 0.400_99, 0.517_72, 0.626_74,
        0.728_16, 0.822_21, 0.909_16, 1.0, 1.130_58, 1.346_66, 1.491_57,
    ],
};

/// VOLUME to the output's gain relative to VOLUME 1 (both revisions).
pub const VOLUME: Table<11> = Table {
    x: [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0],
    y: [
        0.000_02, 0.100_14, 0.163_76, 0.216_06, 0.266_67, 0.321_39, 0.385_63, 0.466_58, 0.575_92,
        0.736_33, 1.0,
    ],
};

/// REV 1 (Korg35).
pub const REV1: RevParams = RevParams {
    law: [
        Law {
            lo: -4.111099,
            hi: 3.822333,
            c: [
                6.712091975004862,
                0.7094513625856592,
                -0.0032946952778796375,
                -0.00238090550038439,
            ],
        },
        Law {
            lo: -3.911913,
            hi: 4.021524,
            c: [
                6.709274918630236,
                0.7109529591210372,
                -0.0040298283089834274,
                -0.0024497326836795687,
            ],
        },
    ],
    peak: [
        Table {
            x: PEAK_X,
            y: [
                0.0, 0.15563, 0.57421, 0.85205, 1.05172, 1.20379, 1.32504, 1.42555, 1.51179,
                1.58827, 1.6583, 1.7246, 1.78957, 1.85567, 1.92571, 2.0, 2.067, 2.11, 2.15, 2.195,
                2.25,
            ],
        },
        Table {
            x: PEAK_X,
            y: [
                0.0, 0.03402, 0.48054, 0.77687, 0.98979, 1.15191, 1.28115, 1.38825, 1.48014,
                1.5616, 1.6362, 1.7068, 1.776, 1.84639, 1.92105, 2.0, 2.05, 2.09, 2.13, 2.18, 2.25,
            ],
        },
    ],
    tune: [
        Table {
            x: PEAK_X,
            y: [
                0.99513, 0.99513, 0.99513, 0.99513, 0.99513, 0.99513, 0.99513, 0.99513, 0.99513,
                0.99513, 0.99563, 0.99608, 0.9965, 0.99688, 0.99709, 0.99811, 0.99809, 0.99572,
                0.98977, 0.97823, 0.9562,
            ],
        },
        Table {
            x: PEAK_X,
            y: [
                0.99798, 0.99798, 0.99798, 0.99798, 0.99798, 0.99798, 0.99798, 0.99798, 0.99798,
                0.99798, 0.99745, 0.99726, 0.99733, 0.99733, 0.99725, 0.99805, 0.99806, 0.99573,
                0.98985, 0.97848, 0.9569,
            ],
        },
    ],
    sat_v: [2.61, 3.48],
    sat_asym: [0.05, 0.05],
    vdp: [0.0, 0.0],
    in_gain: 1.0,
    out_gain: 0.745_3,
    in_sat: 1.859,
    tone: ToneParams {
        hp_hz: 47.715,
        shelf_pole_hz: 149.461,
        shelf_zero_hz: 329.331,
        top_hz: 11_462.7,
        top_q: 0.628_4,
    },
};

/// REV 2 (KLM-307).
pub const REV2: RevParams = RevParams {
    law: [
        Law {
            lo: -0.084093,
            hi: 0.081627,
            c: [
                6.276869407039049,
                36.59688156937644,
                17.714315640610515,
                -589.1496168428279,
            ],
        },
        Law {
            lo: -0.070968,
            hi: 0.081817,
            c: [
                6.3258128995187315,
                36.53647542443743,
                18.700677285451622,
                -542.201907707833,
            ],
        },
    ],
    peak: [
        Table {
            x: PEAK_X,
            y: [
                0.71472, 0.64085, 0.57342, 0.51161, 0.45471, 0.40211, 0.3533, 0.30781, 0.26526,
                0.22527, 0.18752, 0.15166, 0.11733, 0.08403, 0.05067, 0.00732, -0.0386, -0.0607,
                -0.0721, -0.0811, -0.09,
            ],
        },
        Table {
            x: PEAK_X,
            y: [
                1.0253, 0.92249, 0.82868, 0.7427, 0.66357, 0.59044, 0.5226, 0.4594, 0.40031,
                0.34483, 0.29252, 0.24293, 0.19566, 0.15021, 0.10595, 0.06156, 0.00121, -0.0398,
                -0.0535, -0.0621, -0.07,
            ],
        },
    ],
    tune: [
        Table {
            x: PEAK_X,
            y: [
                1.0082, 1.0082, 1.0082, 1.0082, 1.0082, 1.0082, 1.0082, 1.0082, 1.0082, 1.0082,
                1.01305, 1.01666, 1.01958, 1.02191, 1.02348, 1.02591, 0.99588, 0.97619, 0.96322,
                0.95097, 0.93804,
            ],
        },
        Table {
            x: PEAK_X,
            y: [
                0.9926, 0.9926, 0.9926, 0.9926, 0.9926, 0.9926, 0.9926, 0.9926, 0.9926, 0.9926,
                0.9886, 0.98653, 0.98491, 0.98418, 0.98411, 0.98345, 0.98277, 0.94915, 0.93326,
                0.92038, 0.90721,
            ],
        },
    ],
    sat_v: [1.681, 1.681],
    sat_asym: [0.0, 0.0],
    vdp: [0.1046, 0.0932],
    in_gain: 1.0,
    out_gain: 4.495_6,
    in_sat: 1.0e3,
    tone: ToneParams {
        hp_hz: 66.352,
        shelf_pole_hz: 119.699,
        shelf_zero_hz: 302.410,
        top_hz: 16_897.1,
        top_q: 0.594_5,
    },
};
