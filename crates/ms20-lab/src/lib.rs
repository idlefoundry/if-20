//! The MS-20 circuit lab: netlists written from `ms20-circuit`'s transcription, ngspice runs
//! through `plugin-kit-spice`, the reference set and the checks against the service manual.

pub mod eg1_mg_hi;
pub mod eg2_hi;
pub mod filters;
pub mod models;
pub mod netlist;
pub mod power;

pub mod audio;
pub mod block_chain;
pub mod measurements;
pub mod note;
pub mod pitch;

#[path = "aux_blocks.rs"]
pub mod aux;
pub mod calibrate;
pub mod convergence;
pub mod esp;
pub mod isolate;
pub mod patches;
pub mod voice;

pub mod reference_2026_11_23;
pub mod reference_2026_11_23_round2;
pub mod vco2_pulse_study;
