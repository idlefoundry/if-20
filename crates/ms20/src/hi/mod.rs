//! The HI models, one per block (D108), each held to ngspice by its own tests; their acceptance
//! is recorded in `docs/decisions.md` (the REV 1 filters, D109; EG2, D111).

#[path = "aux_blocks.rs"]
pub mod aux;
pub mod eg1;
pub mod eg2;
pub mod eg2_events;
pub mod eg2_hybrid;
pub mod eg2_logic;
pub mod esp;
pub mod exp;
pub mod expm;
pub mod filter;
pub mod keyboard;
pub mod keyboard_deck;
pub mod lin;
pub mod mg;
pub mod mg_prep;
pub mod mixer;
pub mod neural;
pub mod neural_weights;
pub mod noise;
pub mod patchbay;
pub mod pitch;
pub mod precomputed;
pub mod pw;
pub mod rev1;
pub mod rev2;
pub mod ring;
pub mod rt_net;
pub mod shapers;
pub mod total;
pub mod trigger;
pub mod up;
pub mod vco_core;
pub mod vco_expo;
pub mod vco_prep;
pub mod vco_reset;
pub mod voice;

// EG1 and EG2 support intervals up to 1 ms; the ESP sets the upper host rate.
const MIN_SAMPLE_RATE: f64 = 1_000.0;
const MAX_SAMPLE_RATE: f64 = 1_536_000.0;
