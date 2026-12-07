//! The whole plug-in neither allocates nor frees on the audio thread while the host renders
//! offline (a bounce): every block at ULTRA (HI's REV 1 path at four times the host's rate, no
//! voice deadline), with the same notes, expression, automation, MACROs, BYPASS and cables as
//! `rt_process_alloc`. Counted by a global allocator on the calling thread only.

#![allow(unsafe_code)]

#[allow(dead_code)]
mod rt_alloc;

use nih_plug::prelude::ProcessMode;

#[test]
fn an_offline_render_neither_allocates_nor_frees_on_the_audio_thread() {
    rt_alloc::drive_in(0, ProcessMode::Offline);
}
