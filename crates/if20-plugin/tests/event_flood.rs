//! A flood of MIDI events in one control chunk never costs a release (Gate B P1-6): the event
//! scratch holds 1,024, note-ons stop a quarter short of it and the pedal an eighth, a pedal moved
//! again at the same instant replaces its last move, and a release arriving at a full scratch
//! displaces an earlier note-on or pedal. All of it in `process`, allocating and freeing nothing.

#![allow(unsafe_code, clippy::unwrap_used)]

use if20_plugin::If20Test;
use nih_plug::context::process::TestProcessContext;
use nih_plug::prelude::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counting;

thread_local! {
    static BYTES: Cell<Option<usize>> = const { Cell::new(None) };
}

fn count_bytes(size: usize) {
    let _ = BYTES.try_with(|bytes| {
        if let Some(total) = bytes.get() {
            bytes.set(Some(total.saturating_add(size.max(1))));
        }
    });
}

// SAFETY: The caller's allocator contract is forwarded unchanged to System.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count_bytes(layout.size());
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count_bytes(layout.size());
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count_bytes(new_size);
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        count_bytes(layout.size());
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

struct Init;
impl InitContext<If20Test> for Init {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Clap
    }
    fn execute(&self, _: ()) {}
    fn set_latency_samples(&self, _: u32) {}
    fn set_current_voice_capacity(&self, _: u32) {}
}

const RATE: f32 = 48_000.0;
const BLOCK: usize = 256;
/// More events than the scratch holds.
const FLOOD: usize = 1_100;

/// A plug-in (MONO) holding key 60, its workers settled.
fn holding() -> (If20Test, TestProcessContext<If20Test>) {
    let mut p = If20Test::default();
    let params = p.params();
    let c = TestProcessContext::new(params.clone(), RATE, ProcessMode::Realtime);
    let poly = params
        .param_map()
        .into_iter()
        .find(|(id, _, _)| id == "poly")
        .map(|(_, p, _)| p)
        .unwrap();
    assert!(c.automate(poly, 0.0));
    let config = BufferConfig {
        sample_rate: RATE,
        min_buffer_size: None,
        max_buffer_size: BLOCK as u32,
        process_mode: ProcessMode::Realtime,
    };
    assert!(p.initialize(&If20Test::AUDIO_IO_LAYOUTS[0], &config, &mut Init));
    p.reset();
    let mut rig = (p, c);
    rig.1.push_event(NoteEvent::NoteOn {
        timing: 0,
        voice_id: None,
        channel: 0,
        note: 60,
        velocity: 1.0,
    });
    for _ in 0..8 {
        block(&mut rig.0, &mut rig.1);
    }
    assert_eq!(rig.0.keys_held(), 1, "the key is down");
    rig
}

/// One block through `process`; bytes the audio thread allocated or freed in it.
fn block(p: &mut If20Test, c: &mut TestProcessContext<If20Test>) -> usize {
    let (mut l, mut r) = (vec![0.0f32; BLOCK], vec![0.0f32; BLOCK]);
    let mut buffer = Buffer::default();
    // SAFETY: both slices are BLOCK long and outlive `process`.
    unsafe {
        buffer.set_slices(BLOCK, |s| {
            s.clear();
            s.push(&mut l);
            s.push(&mut r);
        });
    }
    let mut aux = AuxiliaryBuffers {
        inputs: &mut [],
        outputs: &mut [],
    };
    BYTES.set(Some(0));
    p.process(&mut buffer, &mut aux, c);
    let bytes = BYTES.replace(None).unwrap();
    drop(buffer);
    assert!(l.iter().chain(&r).all(|x| x.is_finite()));
    bytes
}

fn pedal(timing: u32, down: bool) -> NoteEvent<()> {
    NoteEvent::MidiCC {
        timing,
        channel: 0,
        cc: 64,
        value: if down { 1.0 } else { 0.0 },
    }
}

fn note_off(timing: u32) -> NoteEvent<()> {
    NoteEvent::NoteOff {
        timing,
        voice_id: None,
        channel: 0,
        note: 60,
        velocity: 0.0,
    }
}

#[test]
fn a_note_off_after_a_same_sample_pedal_flood_still_releases() {
    let (mut p, mut c) = holding();
    // 1,100 pedal moves at one sample, ending up, then the key's release at that sample.
    for k in 0..FLOOD {
        c.push_event(pedal(5, k % 2 == 0 && k + 1 < FLOOD));
    }
    c.push_event(note_off(5));
    assert_eq!(block(&mut p, &mut c), 0, "the flood allocated or freed");
    assert_eq!(
        p.keys_held(),
        0,
        "the note-off was lost behind the pedal flood"
    );
}

#[test]
fn a_note_off_reaching_a_full_scratch_displaces_a_pedal_move() {
    let (mut p, mut c) = holding();
    // Pedal releases interleaved with releases of a key never pressed, at one sample: the pedal
    // stops an eighth short, the releases fill the scratch to the last slot. The held key's
    // release then comes to a full scratch and must displace a pedal move. (Each release is of
    // a different key, on channels 1 to 15: repeats of one key at one sample are dropped.)
    for k in 0..FLOOD / 2 {
        c.push_event(pedal(7, false));
        c.push_event(NoteEvent::NoteOff {
            timing: 7,
            voice_id: None,
            channel: 1 + (k / 128) as u8,
            note: (k % 128) as u8,
            velocity: 0.0,
        });
    }
    c.push_event(note_off(7));
    assert_eq!(block(&mut p, &mut c), 0, "the flood allocated or freed");
    assert_eq!(p.keys_held(), 0, "the note-off was lost at a full scratch");
}

/// 1,201 releases of a key never pressed, all at one sample, then the held key's release.
fn duplicate_release_flood(c: &mut TestProcessContext<If20Test>, timing: u32) {
    for _ in 0..DUPLICATES {
        c.push_event(NoteEvent::NoteOff {
            timing,
            voice_id: None,
            channel: 0,
            note: 90,
            velocity: 0.0,
        });
    }
}

/// More same-sample duplicates than the scratch holds (1,024).
const DUPLICATES: usize = 1_201;

#[test]
fn a_note_off_after_a_same_sample_duplicate_release_flood_still_releases() {
    let (mut p, mut c) = holding();
    duplicate_release_flood(&mut c, 9);
    c.push_event(note_off(9));
    assert_eq!(block(&mut p, &mut c), 0, "the flood allocated or freed");
    assert_eq!(
        p.keys_held(),
        0,
        "the note-off was stranded behind 1,201 duplicate releases"
    );
}

#[test]
fn an_all_notes_off_after_a_same_sample_duplicate_release_flood_still_releases() {
    let (mut p, mut c) = holding();
    duplicate_release_flood(&mut c, 11);
    // CC 123, All Notes Off, at the same sample.
    c.push_event(NoteEvent::MidiCC {
        timing: 11,
        channel: 0,
        cc: 123,
        value: 0.0,
    });
    assert_eq!(block(&mut p, &mut c), 0, "the flood allocated or freed");
    assert_eq!(
        p.keys_held(),
        0,
        "the All Notes Off was stranded behind 1,201 duplicate releases"
    );
}

#[test]
fn an_all_notes_off_reaching_a_scratch_full_of_releases_is_kept() {
    let (mut p, mut c) = holding();
    // 1,100 releases of distinct keys never pressed (channels 1 to 15) fill the scratch with
    // releases only; the panic that follows takes the place of the latest of them.
    for k in 0..FLOOD {
        c.push_event(NoteEvent::NoteOff {
            timing: 13,
            voice_id: None,
            channel: 1 + (k / 128) as u8,
            note: (k % 128) as u8,
            velocity: 0.0,
        });
    }
    c.push_event(NoteEvent::MidiCC {
        timing: 13,
        channel: 0,
        cc: 123,
        value: 0.0,
    });
    assert_eq!(block(&mut p, &mut c), 0, "the flood allocated or freed");
    assert_eq!(
        p.keys_held(),
        0,
        "the All Notes Off was lost at a full scratch"
    );
}
