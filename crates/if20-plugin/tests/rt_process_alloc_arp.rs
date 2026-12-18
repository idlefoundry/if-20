//! The running arpeggiator neither allocates nor frees on the audio thread, while its
//! parameters are automated and its contours, rests and ties are redrawn from the editor.

#![allow(unsafe_code)]

// Only `drive_arp` of the shared harness runs here.
#[allow(dead_code)]
mod rt_alloc;

#[test]
fn a_running_arpeggiator_neither_allocates_nor_frees_on_the_audio_thread() {
    rt_alloc::drive_arp();
}
