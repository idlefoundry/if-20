//! The whole plug-in neither allocates nor frees on the audio thread: `Plugin::process` driven as
//! a host drives it, block after block, with polyphonic notes, EG2 HOLD automated (its prepared
//! hold rebuilt off the audio thread and swapped in), the modulation wheel, sustain, pitch bend,
//! channel and polyphonic aftertouch, MPE (per-note pitch bend, CC 74 timbre and pressure on
//! member channels after the MPE Configuration Message), the velocity curve, the patch cables
//! changed from the editor's side, QUALITY switched between LO and HI, ULTRA on and off, the
//! MACROs swept and the host's BYPASS flipped (Wave 5). Counted by a global
//! allocator on the calling (audio) thread only; a failure names the first allocation's
//! backtrace.
//!
//! Wave 1's audit found `process()` boxing a `Panel` and sending it down an `mpsc` channel
//! whenever EG2 HOLD moved; this test fails on that and anything like it.

#![allow(unsafe_code)]

mod rt_alloc;

#[test]
fn process_neither_allocates_nor_frees_on_the_audio_thread() {
    rt_alloc::drive(0);
}
