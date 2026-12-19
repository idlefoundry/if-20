//! The MS-20's voice in real time (`docs/brief-realtime.md`): the transcription's typed parts
//! (`ms20-circuit`) run on plugin-kit's shared circuit engine (`plugin-kit-circuit`, D102), held
//! to the lab's ngspice reference.

pub mod adapt;
pub mod calibration;
pub mod hi;
pub mod lm13600;
pub mod lo;
pub mod standalone;

pub use hi::voice::{Voice, VoiceQuality};
