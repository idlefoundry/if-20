//! Count allocations in the same CC handler that IF-20's process loop calls.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;

use if20_plugin::midi_learn::{control_change, learnable_index};
use if20_plugin::params::Ms20Params;
use if20_plugin::If20Test;
use nih_plug::context::process::TestProcessContext;
use nih_plug::prelude::{Param, ProcessMode};
use plugin_kit_learn::Cc;

struct Counting;

thread_local! {
    static BYTES: Cell<Option<usize>> = const { Cell::new(None) };
}

fn count_bytes(size: usize) {
    let _ = BYTES.try_with(|bytes| {
        if let Some(total) = bytes.get() {
            bytes.set(Some(total.saturating_add(size)));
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

#[test]
fn midi_learn_process_path_allocates_and_frees_zero_bytes() {
    let params = Arc::new(Ms20Params::default());
    let mut context =
        TestProcessContext::<If20Test>::new(params.clone(), 48_000.0, ProcessMode::Realtime);
    context.reported.reserve(2);
    let pw = learnable_index("pw").unwrap();
    let controller = Cc { channel: 3, cc: 20 };
    params.midi_map.arm(pw);

    BYTES.set(Some(0));
    let reserved = [1, 64, 123].map(|cc| control_change(&params, &mut context, 3, cc, 1.0, 0));
    let caught = control_change(
        &params,
        &mut context,
        controller.channel,
        controller.cc,
        0.0,
        4,
    );
    assert_eq!(BYTES.replace(None), Some(0));
    assert_eq!(reserved, [None; 3]);
    assert_eq!(caught, Some(false));
    assert!(context.reported.is_empty());
    assert_eq!(params.midi_map.assignment(pw), None);
    let assigned = params.midi_map.poll().unwrap();
    assert_eq!(assigned.param, pw);
    assert_eq!(assigned.cc, controller);

    BYTES.set(Some(0));
    let played = control_change(
        &params,
        &mut context,
        controller.channel,
        controller.cc,
        1.0,
        7,
    );
    let repeated = control_change(
        &params,
        &mut context,
        controller.channel,
        controller.cc,
        1.0,
        8,
    );
    assert_eq!(BYTES.replace(None), Some(0));
    assert_eq!(played, Some(true));
    assert_eq!(repeated, Some(false));
    assert_eq!(context.reported, [(params.pw.as_ptr(), 1.0, 7)]);
    assert_eq!(params.pw.unmodulated_normalized_value(), 1.0);
}
