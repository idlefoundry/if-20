//! The Korg MS-20's voice circuits (early production: KLM-127 OLD PRODUCTION with the Korg35
//! filters, KLM-128 and KLM-129), transcribed from the service manual as data, and the device
//! models written from data sheets. `docs/circuit/manifest.md` fixes the revision.

pub mod devices;

pub mod circuit;
pub mod controls;
pub mod panel;
pub mod part;
pub use panel::{Panel, Trims};
