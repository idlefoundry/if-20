//! Counts process() allocations and frees while a voice worker stalls for 20 ms per block.
//! Late pairs can miss spans, changing the timing between a voice's note events. A release
//! during EG2's pulse reset used to leave its comparator stuck, formatting an error for
//! every subsequent sample played on the audio thread.

#![allow(unsafe_code)]

mod rt_alloc;

#[test]
fn process_neither_allocates_nor_frees_with_a_late_worker() {
    rt_alloc::drive(20_000);
}
