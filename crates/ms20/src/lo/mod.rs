//! LO: the MS-20 voice's real-time-cheap path (`hi::voice::VoiceQuality::Lo`).
//!
//! LO keeps every HI block whose cost is already small and whose behaviour defines the
//! instrument's timing — the S-trigger, EG1, EG2 (events, HOLD), the MG, the noise source, the
//! mixer, the pitch path's keyboard, portamento, `TOTAL` bus and exponential converters, the
//! patchbay with its normals, Sample & Hold, Modulation VCA, Wheel and ESP — and replaces the two
//! costly parts: the VCO cores and waveshapers ([`osc`]) and the filter + VCA network
//! ([`filter`]), with models calibrated against HI ([`cal`]).

pub mod cal;
pub mod filter;
pub mod osc;
