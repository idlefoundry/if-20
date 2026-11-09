//! Linux-only benchmark instrumentation. No unsafe code enters the model.
#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug)]
pub struct Allocator;
static ALLOCATIONS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        unsafe { System.realloc(ptr, layout, size) }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Stamp {
    pub ns: u64,
    pub switches: i64,
    pub allocations: u64,
}

#[cfg(target_os = "linux")]
pub fn stamp() -> Stamp {
    let mut time = std::mem::MaybeUninit::<libc::timespec>::uninit();
    let mut usage = std::mem::MaybeUninit::<libc::rusage>::uninit();
    // Both calls initialise the entire structures on success; thread scope excludes
    // other agents' CPU time. RUSAGE_THREAD is Linux-specific, so this is cfg guarded.
    unsafe {
        assert_eq!(
            libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, time.as_mut_ptr()),
            0
        );
        assert_eq!(libc::getrusage(libc::RUSAGE_THREAD, usage.as_mut_ptr()), 0);
        let (time, usage) = (time.assume_init(), usage.assume_init());
        Stamp {
            ns: time.tv_sec as u64 * 1_000_000_000 + time.tv_nsec as u64,
            switches: usage.ru_nvcsw + usage.ru_nivcsw,
            allocations: ALLOCATIONS.load(Ordering::Relaxed),
        }
    }
}

#[cfg(not(target_os = "linux"))]
pub fn stamp() -> Stamp {
    panic!("the EG2 CPU audit requires Linux thread clocks");
}
