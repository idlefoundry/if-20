//! Process-global voice worker pool shared by every IF-20 instance in the process.
//!
//! A DAW project with four IF-20 tracks used to start four per-instance pools (up to 6 workers
//! each, 24 threads spinning for one machine). This pool is one bounded set of workers,
//! `(available_parallelism() - 2).clamp(1, 16)` threads, which every instance's audio thread
//! dispatches to through [`GlobalVoicePool::execute`] / [`GlobalVoicePool::execute_indexed`].
//!
//! # How a dispatch runs
//!
//! - The caller describes its job on its own stack (an [`ErasedJob`]: a type-erased pointer to
//!   its items and closure, the item count, the chunk size, an atomic `next` claim index and an
//!   atomic `remaining` count) and publishes a pointer to it in one of [`MAX_CONCURRENT_JOBS`]
//!   static job slots. Each slot's state lives in a single atomic word holding
//!   `generation | refs | state`, so a worker takes a reference to a slot with one
//!   compare-and-swap that also checks the slot is still the same publication (no ABA).
//! - The caller wakes as many parked workers as the job can use, then claims chunks itself. It
//!   never waits for a worker to *start*: if every worker is busy on another instance's job,
//!   the caller simply runs all chunks on its own thread (single-thread fallback with no
//!   latency).
//! - When no chunk is left to claim, the caller closes the slot (no new references can be
//!   taken) and spins, then yields, until the slot's reference count is zero. Every claimed
//!   chunk is finished by the thread that claimed it before it drops its reference, so at that
//!   point every item is done and no other thread can touch the stack job or the caller's slice
//!   again: the borrow ends soundly when `execute` returns. This is done by an RAII guard, so it
//!   also holds when the caller's own closure panics.
//! - Chunking: `count <= 1` runs inline without touching any atomic; `count < 4` claims 1 item
//!   per steal; `count >= 4` claims 2 (CA-72's two-voices-per-thread sweet spot).
//! - A panic inside a worker's call is caught (the worker thread survives, the item counts as
//!   done) and re-raised on the caller's thread once the job is closed.
//! - Workers take the caller's floating-point control word (flush-to-zero / denormals-are-zero
//!   that nih-plug sets on the audio thread) before running a job's items, so denormal handling
//!   is identical whichever thread renders a voice.
//!
//! # Allocation and locking on the audio thread
//!
//! `execute` / `execute_indexed` never allocate, never lock and never block: atomics, a
//! `Thread::unpark` per woken worker (a futex/ulock wake, no allocation) and spin/yield while
//! the last in-flight chunks finish.
//!
//! # Worker lifecycle
//!
//! Workers belong to the process, but must not outlive the plug-in binary (a host may unload the
//! library once its last instance is gone). Each plug-in instance holds a [`PoolLease`]
//! (`global_pool().lease()`, taken off the audio thread, e.g. in `Plugin::initialize` or the
//! engine's constructor); the first lease starts the workers and dropping the last one stops
//! and joins them. Without a live lease `execute` still works: it runs everything on the
//! caller's thread.
//!
//! Idle workers spin for [`SPIN_WINDOW`] (~50 µs) after their last chunk so they stay hot across
//! consecutive 32-sample sub-blocks of one host buffer, then park (0% CPU between buffers).

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread::{self, JoinHandle, Thread};
use std::time::{Duration, Instant};

/// Most worker threads the pool ever runs.
pub const MAX_WORKERS: usize = 16;

/// Most jobs (concurrent `execute` calls from different audio threads) published at once. A
/// caller that finds every slot taken runs its job inline on its own thread.
pub const MAX_CONCURRENT_JOBS: usize = 32;

/// How long an idle worker keeps spinning for the next job before it parks.
pub const SPIN_WINDOW: Duration = Duration::from_micros(50);

/// `execute_indexed` validates index uniqueness with a stack bitset of this many bits; longer
/// item slices run sequentially (always sound).
const INDEX_BITSET_BITS: usize = 1024;

// Low bits of the wake state hold the live seat count. Each in-flight wake scan adds
// WAKE_READER to the high bits, keeping the published thread handles alive.
const WAKE_READER: usize = (MAX_WORKERS + 1).next_power_of_two();
const LIVE_MASK: usize = WAKE_READER - 1;

// ---------------------------------------------------------------------------------------------
// Slot word: bits 0..2 state, bits 2..18 references, bits 32..64 generation.
// ---------------------------------------------------------------------------------------------

const STATE_MASK: u64 = 0b11;
const FREE: u64 = 0;
const SETUP: u64 = 1;
const ACTIVE: u64 = 2;
/// `ACTIVE | 1`: closing is a single `fetch_or(1)` from `ACTIVE`.
const CLOSING: u64 = 3;
const REF_SHIFT: u32 = 2;
const REF_ONE: u64 = 1 << REF_SHIFT;
const REF_MASK: u64 = 0xFFFF << REF_SHIFT;
const GEN_SHIFT: u32 = 32;
const GEN_MASK: u64 = !0u64 << GEN_SHIFT;

#[inline]
fn state_of(w: u64) -> u64 {
    w & STATE_MASK
}

#[inline]
fn refs_of(w: u64) -> u64 {
    (w & REF_MASK) >> REF_SHIFT
}

/// The type-erased description of one dispatch. Lives on the caller's stack for the duration of
/// `execute`; reachable from other threads only while they hold a reference on the slot that
/// publishes it.
struct ErasedJob {
    ctx: *const (),
    run: unsafe fn(*const (), usize),
    count: usize,
    chunk: usize,
    next: AtomicUsize,
    remaining: AtomicUsize,
    panicked: AtomicBool,
    fp_mode: fp::Mode,
}

impl ErasedJob {
    /// Claims and runs chunks until none is left. Returns how many items this thread ran.
    ///
    /// # Safety
    /// `self.ctx`/`self.run` must be valid for every index in `0..self.count`, and the caller
    /// must keep them valid (hold a slot reference, or be the job's owner) for the whole call.
    unsafe fn help(&self, catch_panics: bool) -> usize {
        let mut ran = 0;
        loop {
            let start = self.next.fetch_add(self.chunk, Ordering::Relaxed);
            if start >= self.count {
                break;
            }
            let end = (start + self.chunk).min(self.count);
            for k in start..end {
                if catch_panics {
                    // SAFETY: forwarded from this function's contract; each `k` is claimed by
                    // exactly one thread through `next`.
                    let r = catch_unwind(AssertUnwindSafe(|| unsafe { (self.run)(self.ctx, k) }));
                    if r.is_err() {
                        self.panicked.store(true, Ordering::Relaxed);
                    }
                } else {
                    // SAFETY: as above. A panic here unwinds the job owner, whose `SlotGuard`
                    // still waits for every other thread before the stack job is released.
                    unsafe { (self.run)(self.ctx, k) };
                }
            }
            self.remaining.fetch_sub(end - start, Ordering::Relaxed);
            ran += end - start;
        }
        ran
    }
}

/// One static job slot.
struct JobSlot {
    word: AtomicU64,
    job: AtomicPtr<ErasedJob>,
}

impl JobSlot {
    const fn new() -> Self {
        Self {
            word: AtomicU64::new(FREE),
            job: AtomicPtr::new(ptr::null_mut()),
        }
    }

    /// Caller side: take a free slot for publishing. Returns the generation-tagged word.
    fn try_reserve(&self) -> Option<u64> {
        let w = self.word.load(Ordering::Relaxed);
        if state_of(w) != FREE {
            return None;
        }
        let setup = (w & GEN_MASK) | SETUP;
        self.word
            .compare_exchange(w, setup, Ordering::Acquire, Ordering::Relaxed)
            .ok()
            .map(|_| setup)
    }

    /// Worker side: take a reference on an `ACTIVE` slot. Returns the job pointer, valid until
    /// the matching [`JobSlot::release`].
    fn try_acquire(&self) -> Option<*const ErasedJob> {
        let mut w = self.word.load(Ordering::Acquire);
        loop {
            if state_of(w) != ACTIVE || refs_of(w) == (REF_MASK >> REF_SHIFT) {
                return None;
            }
            match self.word.compare_exchange_weak(
                w,
                w + REF_ONE,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                // The CAS read the publishing store (or an RMW in its release sequence) with
                // Acquire, so the job pointer stored before publication is visible.
                Ok(_) => return Some(self.job.load(Ordering::Relaxed) as *const ErasedJob),
                Err(cur) => w = cur,
            }
        }
    }

    /// Worker side: drop a reference. Release so the caller's Acquire wait sees our item writes.
    fn release(&self) {
        self.word.fetch_sub(REF_ONE, Ordering::Release);
    }
}

/// Per-worker parking seat.
struct WorkerSeat {
    parked: AtomicBool,
    /// Owned by the lifecycle code. Dispatchers can dereference it during a pinned wake scan.
    thread: AtomicPtr<Thread>,
}

impl WorkerSeat {
    const fn new() -> Self {
        Self {
            parked: AtomicBool::new(false),
            thread: AtomicPtr::new(ptr::null_mut()),
        }
    }
}

struct Control {
    leases: usize,
    handles: Vec<JoinHandle<()>>,
}

/// The process-global voice worker pool. Get it with [`global_pool`] / [`GlobalVoicePool::shared`].
pub struct GlobalVoicePool {
    slots: [JobSlot; MAX_CONCURRENT_JOBS],
    seats: [WorkerSeat; MAX_WORKERS],
    target_workers: usize,
    /// Live seat count and in-flight wake scans in one word so admission and shutdown agree.
    wake_state: AtomicUsize,
    /// Bumped on every start and stop; a worker exits when it differs from its own.
    run_gen: AtomicU64,
    /// Workers currently spinning idle (a wake heuristic, never relied on for correctness).
    spinning: AtomicUsize,
    control: Mutex<Control>,
}

static POOL: OnceLock<GlobalVoicePool> = OnceLock::new();

/// The process-global pool (same as [`GlobalVoicePool::shared`]).
#[inline]
pub fn global_pool() -> &'static GlobalVoicePool {
    GlobalVoicePool::shared()
}

/// `(available_parallelism() - 2).clamp(1, MAX_WORKERS)`.
pub fn default_worker_count() -> usize {
    thread::available_parallelism()
        .map(|n| n.get().saturating_sub(2))
        .unwrap_or(2)
        .clamp(1, MAX_WORKERS)
}

/// Keeps the pool's workers running while held. One per plug-in instance; take it off the
/// audio thread. Dropping the last lease stops and joins the workers.
#[must_use = "the workers stop when the last lease is dropped"]
pub struct PoolLease {
    pool: &'static GlobalVoicePool,
}

impl std::fmt::Debug for PoolLease {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PoolLease")
            .field("live_workers", &self.pool.live_workers())
            .finish()
    }
}

impl Drop for PoolLease {
    fn drop(&mut self) {
        self.pool.drop_lease();
    }
}

impl std::fmt::Debug for GlobalVoicePool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GlobalVoicePool")
            .field("worker_count", &self.target_workers)
            .field("live_workers", &self.live_workers())
            .finish()
    }
}

/// Context the type-erased trampoline reads: the base of the caller's slice, an optional index
/// list, and the closure.
struct Ctx<T, F> {
    base: *mut T,
    indices: *const usize,
    f: *const F,
}

/// # Safety
/// `ctx` points to a live `Ctx<T, F>`; `k` is claimed by exactly one thread; `base`/`indices`
/// are valid for `k` and map distinct `k` to distinct items.
unsafe fn run_item<T, F: Fn(&mut T, usize)>(ctx: *const (), k: usize) {
    // SAFETY: see function contract.
    unsafe {
        let ctx = &*(ctx as *const Ctx<T, F>);
        let i = if ctx.indices.is_null() {
            k
        } else {
            *ctx.indices.add(k)
        };
        let item = &mut *ctx.base.add(i);
        (*ctx.f)(item, i);
    }
}

/// Closes a published slot and waits until no other thread references it. Runs on drop, so the
/// stack job and the caller's borrows stay alive until every worker is out, even on unwind.
struct SlotGuard<'a> {
    slot: &'a JobSlot,
    job: &'a ErasedJob,
}

impl Drop for SlotGuard<'_> {
    fn drop(&mut self) {
        // Stop further claims (matters only when unwinding with chunks left).
        self.job.next.store(self.job.count, Ordering::Relaxed);
        // ACTIVE -> CLOSING: no new references from here on.
        self.slot.word.fetch_or(CLOSING, Ordering::AcqRel);
        let mut spins = 0u32;
        loop {
            let w = self.slot.word.load(Ordering::Acquire);
            if refs_of(w) == 0 {
                // Acquire synchronized with every worker's Release `fetch_sub`: all their item
                // writes are visible, and none of them can reach the job again.
                let next_gen = (w & GEN_MASK).wrapping_add(1 << GEN_SHIFT);
                self.slot.job.store(ptr::null_mut(), Ordering::Relaxed);
                self.slot.word.store(next_gen | FREE, Ordering::Release);
                return;
            }
            backoff(&mut spins);
        }
    }
}

#[inline]
fn backoff(spins: &mut u32) {
    if *spins < 2048 {
        *spins += 1;
        std::hint::spin_loop();
    } else {
        thread::yield_now();
    }
}

impl GlobalVoicePool {
    /// The process-global pool. Creating it allocates nothing on the audio thread beyond the
    /// static itself; workers are only started by [`GlobalVoicePool::lease`].
    pub fn shared() -> &'static GlobalVoicePool {
        POOL.get_or_init(|| Self::new(default_worker_count()))
    }

    fn new(target_workers: usize) -> Self {
        Self {
            slots: [const { JobSlot::new() }; MAX_CONCURRENT_JOBS],
            seats: [const { WorkerSeat::new() }; MAX_WORKERS],
            target_workers,
            wake_state: AtomicUsize::new(0),
            run_gen: AtomicU64::new(0),
            spinning: AtomicUsize::new(0),
            control: Mutex::new(Control {
                leases: 0,
                handles: Vec::with_capacity(MAX_WORKERS),
            }),
        }
    }

    /// How many workers the pool runs while leased.
    #[inline]
    pub fn worker_count(&self) -> usize {
        self.target_workers
    }

    /// How many workers are running right now (0 without a lease).
    #[inline]
    pub fn live_workers(&self) -> usize {
        self.wake_state.load(Ordering::Acquire) & LIVE_MASK
    }

    /// Takes a lease, starting the workers if this is the first. Call off the audio thread
    /// (spawns threads).
    pub fn lease(&'static self) -> PoolLease {
        let mut c = self.control.lock().unwrap_or_else(PoisonError::into_inner);
        c.leases += 1;
        if c.leases == 1 {
            self.start_workers(&mut c);
        }
        PoolLease { pool: self }
    }

    fn start_workers(&'static self, c: &mut Control) {
        let my_gen = self.run_gen.fetch_add(1, Ordering::AcqRel) + 1;
        for w in 0..self.target_workers {
            self.seats[w].parked.store(false, Ordering::Relaxed);
            let spawned = thread::Builder::new()
                .name(format!("if20-voice-{w}"))
                .stack_size(512 * 1024)
                .spawn(move || worker_main(self, w, my_gen));
            match spawned {
                Ok(h) => {
                    let t = Box::into_raw(Box::new(h.thread().clone()));
                    self.seats[w].thread.store(t, Ordering::Relaxed);
                    c.handles.push(h);
                }
                Err(_) => break,
            }
        }
        self.wake_state.store(c.handles.len(), Ordering::Release);
    }

    fn drop_lease(&self) {
        let mut c = self.control.lock().unwrap_or_else(PoisonError::into_inner);
        c.leases = c.leases.saturating_sub(1);
        if c.leases > 0 {
            return;
        }
        self.wake_state.fetch_and(!LIVE_MASK, Ordering::AcqRel);
        self.run_gen.fetch_add(1, Ordering::AcqRel);
        for h in &c.handles {
            h.thread().unpark();
        }
        for h in c.handles.drain(..) {
            let _ = h.join();
        }

        // Dispatch is allowed without a lease. Wait for any scan admitted before the live count
        // was cleared. The lifecycle mutex keeps the next start out until reclamation is done.
        let mut spins = 0;
        while self.wake_state.load(Ordering::Acquire) != 0 {
            backoff(&mut spins);
        }
        for seat in &self.seats {
            let t = seat.thread.swap(ptr::null_mut(), Ordering::Relaxed);
            if !t.is_null() {
                // SAFETY: start_workers installed one Box per occupied seat. Workers are joined
                // and every admitted wake scan has released its pin.
                unsafe { drop(Box::from_raw(t)) };
            }
        }
    }

    /// Runs `f(&mut items[i], i)` for every `i`, spread over the pool and the calling thread.
    /// Returns when every call has returned. Zero allocations, no locks.
    ///
    /// Results are identical to `for (i, it) in items.iter_mut().enumerate() { f(it, i) }` as
    /// long as each call only touches its own item (the closure gets no other `&mut`).
    pub fn execute<T: Send, F: Fn(&mut T, usize) + Sync>(&self, items: &mut [T], f: F) {
        let count = items.len();
        if count <= 1 || self.live_workers() == 0 {
            for (i, it) in items.iter_mut().enumerate() {
                f(it, i);
            }
            return;
        }
        let ctx = Ctx::<T, F> {
            base: items.as_mut_ptr(),
            indices: ptr::null(),
            f: &f,
        };
        // SAFETY: `ctx` covers `0..count` with distinct items of a slice we borrow mutably for
        // this whole call; `dispatch` returns only after every other thread is done with it.
        unsafe {
            self.dispatch(
                &ctx as *const Ctx<T, F> as *const (),
                run_item::<T, F>,
                count,
            )
        };
    }

    /// Runs `f(&mut items[i], i)` for every `i` in `indices` (the engine's active voice list),
    /// spread over the pool and the calling thread. Zero allocations, no locks.
    ///
    /// Panics if an index is out of bounds (as slice indexing would). Duplicate indices, or an
    /// `items` slice longer than 1024, fall back to sequential execution on the calling thread
    /// in `indices` order (always sound).
    pub fn execute_indexed<T: Send, F: Fn(&mut T, usize) + Sync>(
        &self,
        indices: &[usize],
        items: &mut [T],
        f: F,
    ) {
        let count = indices.len();
        let len = items.len();
        let parallel_ok =
            count > 1 && self.live_workers() > 0 && indices_unique_in_bounds(indices, len);
        if !parallel_ok {
            for &i in indices {
                f(&mut items[i], i);
            }
            return;
        }
        let ctx = Ctx::<T, F> {
            base: items.as_mut_ptr(),
            indices: indices.as_ptr(),
            f: &f,
        };
        // SAFETY: every `indices[k]` is `< items.len()` and distinct (checked above), so each
        // claimed `k` maps to its own item; the borrows outlive `dispatch`.
        unsafe {
            self.dispatch(
                &ctx as *const Ctx<T, F> as *const (),
                run_item::<T, F>,
                count,
            )
        };
    }

    /// # Safety
    /// `run(ctx, k)` must be sound to call concurrently for distinct `k` in `0..count`, and
    /// `ctx` must stay valid until this function returns (it does not return before every other
    /// thread has finished with it).
    unsafe fn dispatch(&self, ctx: *const (), run: unsafe fn(*const (), usize), count: usize) {
        let chunk = if count >= 4 { 2 } else { 1 };
        let job = ErasedJob {
            ctx,
            run,
            count,
            chunk,
            next: AtomicUsize::new(0),
            remaining: AtomicUsize::new(count),
            panicked: AtomicBool::new(false),
            fp_mode: fp::get(),
        };

        let Some((slot, setup_word)) = self
            .slots
            .iter()
            .find_map(|s| s.try_reserve().map(|w| (s, w)))
        else {
            // Every slot busy (32+ concurrent dispatchers): run here.
            // SAFETY: forwarded contract; this thread is the job's only runner.
            unsafe { job.help(false) };
            return;
        };

        slot.job.store(
            &job as *const ErasedJob as *mut ErasedJob,
            Ordering::Relaxed,
        );
        // SETUP -> ACTIVE (refs are 0 outside ACTIVE/CLOSING). SeqCst pairs with the workers'
        // SeqCst `parked` store + slot load (no lost wakeup).
        slot.word
            .store((setup_word & GEN_MASK) | ACTIVE, Ordering::SeqCst);
        let guard = SlotGuard { slot, job: &job };

        let tasks = count.div_ceil(chunk);
        let spinning = self.spinning.load(Ordering::Relaxed);
        self.wake_workers(tasks.saturating_sub(1).saturating_sub(spinning));

        // SAFETY: forwarded contract; we are the job's owner.
        unsafe { job.help(false) };
        drop(guard);

        debug_assert_eq!(job.remaining.load(Ordering::Relaxed), 0);
        if job.panicked.load(Ordering::Relaxed) {
            panic!("if20 voice pool: a worker's call panicked");
        }
    }

    fn wake_workers(&self, mut want: usize) {
        if want == 0 {
            return;
        }
        let state = self.wake_state.load(Ordering::Relaxed);
        let live = state & LIVE_MASK;
        let Some(pinned) = state.checked_add(WAKE_READER) else {
            return;
        };
        // Waking is optional. One CAS keeps the scan bounded if dispatch or shutdown races it.
        if live == 0
            || self
                .wake_state
                .compare_exchange(state, pinned, Ordering::Acquire, Ordering::Relaxed)
                .is_err()
        {
            return;
        }
        for seat in &self.seats[..live] {
            if want == 0 {
                break;
            }
            if seat.parked.load(Ordering::SeqCst) && seat.parked.swap(false, Ordering::SeqCst) {
                let t = seat.thread.load(Ordering::Relaxed);
                // SAFETY: the acquire CAS sees publication of these seats. The scan holds a
                // reader pin through unpark, and shutdown waits for all pins before freeing.
                unsafe { (*t).unpark() };
                want -= 1;
            }
        }
        self.wake_state.fetch_sub(WAKE_READER, Ordering::Release);
    }

    /// Worker side: help one active job, starting the scan at `start`. Returns items run.
    fn help_any(&self, start: usize, cur_fp: &mut fp::Mode) -> usize {
        for k in 0..MAX_CONCURRENT_JOBS {
            let slot = &self.slots[(start + k) % MAX_CONCURRENT_JOBS];
            if let Some(job) = slot.try_acquire() {
                // SAFETY: we hold a reference on the slot, so the owner's `SlotGuard` keeps the
                // stack job and its borrows alive until our `release`.
                let ran = unsafe {
                    let job = &*job;
                    if job.fp_mode != *cur_fp {
                        fp::set(job.fp_mode);
                        *cur_fp = job.fp_mode;
                    }
                    job.help(true)
                };
                slot.release();
                if ran > 0 {
                    return ran;
                }
            }
        }
        0
    }

    fn any_active(&self) -> bool {
        self.slots
            .iter()
            .any(|s| state_of(s.word.load(Ordering::SeqCst)) == ACTIVE)
    }
}

fn indices_unique_in_bounds(indices: &[usize], len: usize) -> bool {
    if indices.iter().any(|&i| i >= len) {
        // Let the sequential path panic with the usual slice message.
        return false;
    }
    if len > INDEX_BITSET_BITS {
        return false;
    }
    let mut seen = [0u64; INDEX_BITSET_BITS / 64];
    for &i in indices {
        let (w, b) = (i / 64, 1u64 << (i % 64));
        if seen[w] & b != 0 {
            return false;
        }
        seen[w] |= b;
    }
    true
}

fn worker_main(pool: &'static GlobalVoicePool, idx: usize, my_gen: u64) {
    rt::promote_worker();
    let seat = &pool.seats[idx];
    let mut cur_fp = fp::get();
    let start = (idx * 7) % MAX_CONCURRENT_JOBS;
    let mut idle_since = Instant::now();
    let mut counted_spinning = false;
    let stop_spinning = |counted: &mut bool| {
        if *counted {
            pool.spinning.fetch_sub(1, Ordering::Relaxed);
            *counted = false;
        }
    };
    loop {
        if pool.run_gen.load(Ordering::Acquire) != my_gen {
            break;
        }
        if pool.help_any(start, &mut cur_fp) > 0 {
            idle_since = Instant::now();
            continue;
        }
        if idle_since.elapsed() < SPIN_WINDOW {
            if !counted_spinning {
                pool.spinning.fetch_add(1, Ordering::Relaxed);
                counted_spinning = true;
            }
            for _ in 0..32 {
                std::hint::spin_loop();
            }
            continue;
        }
        stop_spinning(&mut counted_spinning);
        // Dekker with `dispatch`: our SeqCst store, then SeqCst loads of the slots; theirs, the
        // SeqCst publish, then a SeqCst load of `parked`. One of us sees the other.
        seat.parked.store(true, Ordering::SeqCst);
        if pool.run_gen.load(Ordering::SeqCst) != my_gen || pool.any_active() {
            seat.parked.store(false, Ordering::SeqCst);
            idle_since = Instant::now();
            continue;
        }
        thread::park();
        seat.parked.store(false, Ordering::SeqCst);
        idle_since = Instant::now();
    }
    stop_spinning(&mut counted_spinning);
}

/// Thread priority for workers.
mod rt {
    #[cfg(target_os = "macos")]
    pub fn promote_worker() {
        // SAFETY: plain libc call on the current thread.
        unsafe {
            libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE, 0);
        }
    }

    #[cfg(not(target_os = "macos"))]
    pub fn promote_worker() {}
}

/// Floating-point control word (FTZ/DAZ) capture and restore.
mod fp {
    #[cfg(target_arch = "x86_64")]
    pub type Mode = u32;
    #[cfg(target_arch = "aarch64")]
    pub type Mode = u64;
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    pub type Mode = ();

    #[cfg(target_arch = "x86_64")]
    #[inline]
    pub fn get() -> Mode {
        let mut v: u32 = 0;
        // SAFETY: `stmxcsr` stores MXCSR into the 4 bytes at the pointer.
        unsafe {
            std::arch::asm!("stmxcsr [{}]", in(reg) &mut v, options(nostack, preserves_flags));
        }
        // Drop the sticky exception flags (bits 0..6): only modes matter.
        v & !0x3F
    }

    #[cfg(target_arch = "x86_64")]
    #[inline]
    pub fn set(m: Mode) {
        // SAFETY: loads a MXCSR value obtained from `get` on another thread.
        unsafe {
            std::arch::asm!("ldmxcsr [{}]", in(reg) &m, options(nostack, preserves_flags, readonly));
        }
    }

    #[cfg(target_arch = "aarch64")]
    #[inline]
    pub fn get() -> Mode {
        let v: u64;
        // SAFETY: reads FPCR.
        unsafe {
            std::arch::asm!("mrs {}, fpcr", out(reg) v, options(nomem, nostack, preserves_flags));
        }
        v
    }

    #[cfg(target_arch = "aarch64")]
    #[inline]
    pub fn set(m: Mode) {
        // SAFETY: writes an FPCR value read with `get` on another thread.
        unsafe {
            std::arch::asm!("msr fpcr, {}", in(reg) m, options(nomem, nostack, preserves_flags));
        }
    }

    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    #[inline]
    pub fn get() -> Mode {}

    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    #[inline]
    pub fn set(_m: Mode) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU32;
    use std::sync::Arc;

    fn work(x: &mut u64, i: usize) {
        // Deterministic, a little CPU per item.
        let mut v = *x ^ (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        for _ in 0..200 {
            v = v
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            v ^= v >> 29;
        }
        *x = v;
    }

    fn expected(n: usize, seed: u64) -> Vec<u64> {
        let mut v: Vec<u64> = (0..n as u64).map(|k| k.wrapping_add(seed)).collect();
        for (i, x) in v.iter_mut().enumerate() {
            work(x, i);
        }
        v
    }

    #[test]
    fn worker_count_is_bounded() {
        let p = global_pool();
        assert!((1..=MAX_WORKERS).contains(&p.worker_count()));
        assert!(std::ptr::eq(p, GlobalVoicePool::shared()));
    }

    #[test]
    fn single_instance_matches_sequential() {
        let _lease = global_pool().lease();
        for &n in &[0usize, 1, 2, 4, 10, 20] {
            for seed in 0..50u64 {
                let mut got: Vec<u64> = (0..n as u64).map(|k| k.wrapping_add(seed)).collect();
                global_pool().execute(&mut got, work);
                assert_eq!(got, expected(n, seed), "n={n} seed={seed}");
            }
        }
    }

    #[test]
    fn works_without_lease_inline() {
        // No lease of our own: other tests may hold one, either way results must match.
        let mut got: Vec<u64> = (0..10).collect();
        global_pool().execute(&mut got, work);
        assert_eq!(got, expected(10, 0));
    }

    #[test]
    fn every_item_runs_exactly_once() {
        let _lease = global_pool().lease();
        for &n in &[2usize, 3, 4, 5, 9, 16, 20] {
            let mut hits: Vec<AtomicU32> = (0..n).map(|_| AtomicU32::new(0)).collect();
            for _ in 0..200 {
                global_pool().execute(&mut hits, |h, _| {
                    h.fetch_add(1, Ordering::Relaxed);
                });
            }
            assert!(
                hits.iter().all(|h| h.load(Ordering::Relaxed) == 200),
                "n={n}"
            );
        }
    }

    #[test]
    fn work_really_spreads_over_threads() {
        let _lease = global_pool().lease();
        let mut ids: Vec<Option<thread::ThreadId>> = vec![None; 8];
        global_pool().execute(&mut ids, |slot, _| {
            thread::sleep(Duration::from_millis(3));
            *slot = Some(thread::current().id());
        });
        let distinct: std::collections::HashSet<_> = ids.iter().flatten().collect();
        assert_eq!(ids.iter().flatten().count(), 8);
        assert!(
            distinct.len() > 1,
            "expected workers to help, got {distinct:?}"
        );
    }

    #[test]
    fn indexed_matches_sequential_and_skips_inactive() {
        let _lease = global_pool().lease();
        let active = [0usize, 2, 3, 5, 7, 8, 9, 11, 13, 19];
        for seed in 0..100u64 {
            let mut got: Vec<u64> = (0..20u64).map(|k| k.wrapping_add(seed)).collect();
            let mut want = got.clone();
            for &i in &active {
                work(&mut want[i], i);
            }
            global_pool().execute_indexed(&active, &mut got, work);
            assert_eq!(got, want);
        }
    }

    #[test]
    fn indexed_duplicates_fall_back_to_sequential() {
        let _lease = global_pool().lease();
        let mut v = vec![0u32; 4];
        global_pool().execute_indexed(&[1, 1, 3, 1], &mut v, |x, _| *x += 1);
        assert_eq!(v, vec![0, 3, 0, 1]);
    }

    #[test]
    #[should_panic]
    fn indexed_out_of_bounds_panics() {
        let mut v = vec![0u32; 4];
        global_pool().execute_indexed(&[0, 4], &mut v, |x, _| *x += 1);
    }

    #[test]
    fn worker_panic_is_propagated_and_pool_survives() {
        let _lease = global_pool().lease();
        let r = std::panic::catch_unwind(|| {
            let mut v = vec![0u64; 20];
            global_pool().execute(&mut v, |_, i| {
                if i == 13 {
                    panic!("boom");
                }
            });
        });
        assert!(r.is_err());
        // Still works afterwards.
        let mut got: Vec<u64> = (0..20).collect();
        global_pool().execute(&mut got, work);
        assert_eq!(got, expected(20, 0));
    }

    #[test]
    fn multi_instance_concurrent_stress() {
        let _lease = global_pool().lease();
        let start = Arc::new(std::sync::Barrier::new(4));
        let handles: Vec<_> = (0..4u64)
            .map(|t| {
                let start = Arc::clone(&start);
                thread::spawn(move || {
                    // Each "instance" holds its own lease, as plug-in instances will.
                    let _lease = global_pool().lease();
                    start.wait();
                    for it in 0..400u64 {
                        let n = 10 + ((it + t) % 11) as usize; // 10..=20 items
                        let seed = t * 1_000_003 + it;
                        let mut got: Vec<u64> =
                            (0..n as u64).map(|k| k.wrapping_add(seed)).collect();
                        if it % 2 == 0 {
                            global_pool().execute(&mut got, work);
                        } else {
                            let idx: Vec<usize> = (0..n).collect();
                            global_pool().execute_indexed(&idx, &mut got, work);
                        }
                        assert_eq!(got, expected(n, seed), "thread {t} iter {it}");
                    }
                })
            })
            .collect();
        for h in handles {
            h.join().expect("stress thread panicked");
        }
    }

    #[test]
    fn parked_worker_wakes_and_its_handle_is_cleared_on_each_restart() {
        static POOL: OnceLock<GlobalVoicePool> = OnceLock::new();
        let pool = POOL.get_or_init(|| GlobalVoicePool::new(1));
        for _ in 0..8 {
            let lease = pool.lease();
            assert_eq!(pool.live_workers(), 1);
            let deadline = Instant::now() + Duration::from_secs(5);
            while !pool.seats[0].parked.load(Ordering::SeqCst) {
                assert!(
                    Instant::now() < deadline,
                    "worker did not advertise parking"
                );
                thread::yield_now();
            }

            let caller = thread::current().id();
            let worker_ran = AtomicBool::new(false);
            let deadline = Instant::now() + Duration::from_secs(5);
            pool.execute(&mut [0, 0], |_, _| {
                if thread::current().id() == caller {
                    while !worker_ran.load(Ordering::Acquire) && Instant::now() < deadline {
                        thread::yield_now();
                    }
                } else {
                    worker_ran.store(true, Ordering::Release);
                }
            });
            assert!(
                worker_ran.load(Ordering::Acquire),
                "parked worker missed the dispatch"
            );

            drop(lease);
            assert_eq!(pool.live_workers(), 0);
            assert!(pool.seats[0].thread.load(Ordering::Relaxed).is_null());

            pool.execute(&mut [0, 0], |_, _| {
                assert_eq!(thread::current().id(), caller)
            });
        }
    }

    #[test]
    fn dispatch_without_a_lease_survives_worker_restarts() {
        static POOL: OnceLock<GlobalVoicePool> = OnceLock::new();
        let pool = POOL.get_or_init(|| GlobalVoicePool::new(2));
        let start = std::sync::Barrier::new(2);
        thread::scope(|scope| {
            scope.spawn(|| {
                start.wait();
                for seed in 0..2_000 {
                    let mut got = std::array::from_fn::<_, 8, _>(|i| i as u64 + seed);
                    pool.execute(&mut got, work);
                    assert_eq!(got.as_slice(), expected(8, seed));
                }
            });
            start.wait();
            for _ in 0..32 {
                let lease = pool.lease();
                thread::yield_now();
                drop(lease);
            }
        });
    }

    #[test]
    fn lease_cycles_start_and_stop_workers() {
        // Hold one lease across cycles is not required: churn leases from a few threads.
        let hs: Vec<_> = (0..3)
            .map(|_| {
                thread::spawn(|| {
                    for _ in 0..20 {
                        let l = global_pool().lease();
                        let mut got: Vec<u64> = (0..8).collect();
                        global_pool().execute(&mut got, work);
                        assert_eq!(got, expected(8, 0));
                        drop(l);
                    }
                })
            })
            .collect();
        for h in hs {
            h.join().unwrap();
        }
    }
}
