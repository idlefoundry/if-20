//! EG2 HOLD's prepared tables, rebuilt off the audio thread and swapped in without the audio
//! thread allocating or freeing anything.
//!
//! Wave 1's audit found `process()` boxing a [`Panel`] and sending it down an `mpsc` channel
//! whenever EG2 HOLD moved (the box allocated; the channel allocated a block every few sends and
//! the receiver freed them; the swapped-out tables and their `Vec` were dropped on the audio
//! thread). Now three mailboxes pass everything by value, each a `Mutex<Option<_>>` the audio
//! thread only ever `try_lock`s (no waiting) and the worker locks:
//!
//! - **request**: the latest panel to prepare a hold for (a `Copy` value; a newer one replaces
//!   an older one not yet taken). If the worker holds the lock, the audio thread keeps the panel
//!   and tries again at its next block.
//! - **ready**: the prepared tables, one per voice, in a `Vec<Option<PreparedHold>>` the worker
//!   allocated. The audio thread swaps each table into its voice in place once every pair
//!   is available: the slot is left holding the voice's old table. While a late pair is
//!   busy, the set stays ready and a newer set can supersede it.
//! - **spent**: that same `Vec`, now of old tables, handed back for the worker to drop. If the
//!   worker holds the lock or has not yet emptied the last one, the audio thread keeps it and
//!   tries again at its next block.
//!
//! Every request and every prepared set carries the **generation** it was asked in, a number
//! [`HoldWorker::renew`] moves on when `initialize` or `reset` makes the engine anew: a set
//! asked for before then (for a HOLD the engine no longer has) is stale. It is never swapped
//! in; it goes back to the worker through **spent**, like old tables, so nothing is dropped on
//! the audio thread.
//!
//! The worker is woken with `Thread::unpark` (a futex or ulock wake, no allocation). On macOS the
//! standard library makes a mutex's lock on its first use: every mailbox is locked once when it
//! is made, off the audio thread.

use crate::engine::{PolyEngine, MAX_TOTAL_VOICES};
use ms20::calibration::Calibration;
use ms20::hi::eg2_events::PreparedHold;
use ms20::hi::voice::Voice;
use ms20_circuit::panel::Panel;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle, Thread};

/// A set of prepared tables, one per voice, the HOLD they were prepared for and the generation
/// they were asked in.
pub type Prepared = (Vec<Option<PreparedHold>>, f64, u64);

#[derive(Default)]
struct Mailboxes {
    request: Mutex<Option<(Panel, u64)>>,
    ready: Mutex<Option<Prepared>>,
    spent: Mutex<Option<Vec<Option<PreparedHold>>>>,
    /// Engines replaced by `initialize` (not the audio thread), dropped by the worker.
    engines: Mutex<Vec<Box<PolyEngine>>>,
    quit: AtomicBool,
}

impl Mailboxes {
    fn touch(&self) {
        drop(self.request.lock());
        drop(self.ready.lock());
        drop(self.spent.lock());
        drop(self.engines.lock());
    }
}

/// The worker thread and the audio thread's side of its mailboxes.
pub struct HoldWorker {
    boxes: Arc<Mailboxes>,
    thread: Option<JoinHandle<()>>,
    waker: Option<Thread>,
    /// A request the worker's lock kept from being posted (tried again at the next block).
    unsent: Option<Panel>,
    /// Old tables the worker's lock kept from being handed back.
    unspent: Option<Vec<Option<PreparedHold>>>,
    /// Prepared sets swapped into an engine so far.
    swaps: u64,
    /// The engine's generation (moved on by [`HoldWorker::renew`]).
    generation: u64,
    /// Stale prepared sets handed back unswapped so far.
    stale: u64,
}

impl std::fmt::Debug for HoldWorker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HoldWorker")
            .field("running", &self.thread.is_some())
            .finish_non_exhaustive()
    }
}

impl HoldWorker {
    /// Starts the worker, which warms the calibration's shared tables (`warm`) before it waits
    /// for work. Not on the audio thread.
    pub fn spawn(cal: Calibration, warm: fn()) -> Self {
        let boxes = Arc::new(Mailboxes::default());
        boxes.touch();
        let b = Arc::clone(&boxes);
        let thread = thread::Builder::new()
            .name("if20-worker".into())
            .spawn(move || {
                warm();
                let _ = ms20::hi::voice::warm_voice_template(&cal, 48_000.0);
                while !b.quit.load(Ordering::Acquire) {
                    // Dropped here, not on the audio thread.
                    let spent = b.spent.lock().ok().and_then(|mut s| s.take());
                    drop(spent);
                    let engines = b
                        .engines
                        .lock()
                        .map(|mut e| std::mem::take(&mut *e))
                        .unwrap_or_default();
                    drop(engines);
                    let request = b.request.lock().ok().and_then(|mut r| r.take());
                    if let Some((panel, generation)) = request {
                        // The tables depend only on the panel and the calibration, the same for
                        // every voice: made once (the costly part, a solve of the envelope's
                        // circuit) and copied for the rest.
                        if let Ok(prep) = Voice::prepare_eg2_hold(&cal, &panel) {
                            let mut preps = Vec::with_capacity(MAX_TOTAL_VOICES);
                            preps.resize(MAX_TOTAL_VOICES - 1, Some(prep.clone()));
                            preps.push(Some(prep));
                            let old =
                                b.ready.lock().ok().and_then(|mut r| {
                                    r.replace((preps, panel.eg2.hold, generation))
                                });
                            // A set the audio thread had not taken yet is superseded.
                            drop(old);
                        }
                        continue;
                    }
                    thread::park();
                }
            })
            .ok();
        let waker = thread.as_ref().map(|t| t.thread().clone());
        Self {
            boxes,
            thread,
            waker,
            unsent: None,
            unspent: None,
            swaps: 0,
            generation: 0,
            stale: 0,
        }
    }

    fn wake(&self) {
        if let Some(t) = &self.waker {
            t.unpark();
        }
    }

    /// Asks for a hold prepared for `panel` (audio thread: allocates nothing, never waits).
    pub fn request(&mut self, panel: Panel) {
        self.unsent = Some(panel);
        self.flush();
    }

    /// A new engine (`initialize`) or one reset: every request and prepared set asked before
    /// now is stale, handed back to the worker unswapped (audio thread or not: allocates
    /// nothing, never waits).
    pub fn renew(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.unsent = None;
    }

    /// Posts what the worker's locks kept back at an earlier block (audio thread).
    pub fn flush(&mut self) {
        let mut woke = false;
        if let Some(panel) = self.unsent {
            if let Ok(mut r) = self.boxes.request.try_lock() {
                *r = Some((panel, self.generation));
                self.unsent = None;
                woke = true;
            }
        }
        if self.unspent.is_some() {
            if let Ok(mut s) = self.boxes.spent.try_lock() {
                if s.is_none() {
                    *s = self.unspent.take();
                    woke = true;
                }
            }
        }
        if woke {
            self.wake();
        }
    }

    /// Swaps a prepared set into `engine`'s voices if one is ready (audio thread: the old
    /// tables go back to the worker; nothing is allocated or freed here).
    pub fn poll(&mut self, engine: Option<&mut PolyEngine>) {
        // (One set at a time: until the last old tables are handed back, the next waits.)
        if self.unspent.is_some() {
            self.flush();
            if self.unspent.is_some() {
                return;
            }
        }
        let Some(engine) = engine else {
            return;
        };
        let Ok(mut ready) = self.boxes.ready.try_lock() else {
            return;
        };
        let Some((preps, hold, generation)) = ready.as_mut() else {
            return;
        };
        if *generation == self.generation {
            if !engine.try_swap_eg2_hold(preps, *hold) {
                return;
            }
            self.swaps += 1;
        } else {
            // Asked for an engine since made anew: back to the worker, never swapped in.
            self.stale += 1;
        }
        self.unspent = ready.take().map(|(preps, _, _)| preps);
        drop(ready);
        self.flush();
    }

    /// Whether a prepared set waits to be swapped in (or the worker holds its mailbox), for
    /// tests.
    pub fn ready(&self) -> bool {
        self.boxes.ready.try_lock().map_or(true, |r| r.is_some())
    }

    /// Prepared sets swapped into an engine so far.
    pub fn swaps(&self) -> u64 {
        self.swaps
    }

    /// Stale prepared sets handed back unswapped so far.
    pub fn stale(&self) -> u64 {
        self.stale
    }

    /// Hands an engine `initialize` replaced to the worker to drop (not the audio thread).
    pub fn retire(&self, engine: Box<PolyEngine>) {
        if let Ok(mut e) = self.boxes.engines.lock() {
            e.push(engine);
        }
        self.wake();
    }
}

impl Drop for HoldWorker {
    fn drop(&mut self) {
        self.boxes.quit.store(true, Ordering::Release);
        self.wake();
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
    }
}
