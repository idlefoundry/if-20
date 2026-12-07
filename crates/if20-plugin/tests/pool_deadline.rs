//! A stalled voice worker no longer holds the host's thread (Gate B P1-5): with every voice
//! waited for (`Deadlines::NONE`), a worker descheduled for 30 ms held `process` for 30 ms.
//! Now a block's voices are due a share of its period from its start (the CA-72's deadline), and
//! a pair a late worker still holds is silent for its run, never waited for.

#![allow(clippy::unwrap_used)]

use if20_plugin::engine::STALL_WORKER_US;
use if20_plugin::If20Test;
use nih_plug::context::process::TestProcessContext;
use nih_plug::prelude::*;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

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
/// The worker's stall, µs: six blocks' periods.
const STALL_US: u64 = 30_000;

/// One block through `process`; how long it took.
fn block(p: &mut If20Test, c: &mut TestProcessContext<If20Test>) -> Duration {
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
    let t = Instant::now();
    p.process(&mut buffer, &mut aux, c);
    let took = t.elapsed();
    drop(buffer);
    assert!(l.iter().chain(&r).all(|x| x.is_finite()));
    took
}

#[test]
fn a_stalled_worker_does_not_hold_the_host_thread() {
    let mut p = If20Test::default();
    let params = p.params();
    let mut c: TestProcessContext<If20Test> =
        TestProcessContext::new(params.clone(), RATE, ProcessMode::Realtime);
    for (id, ptr, _) in params.param_map() {
        // SAFETY: `ptr` is one of `params`', alive here.
        let v = unsafe { ptr.unmodulated_normalized_value() };
        assert!(c.automate(ptr, v), "{id}");
    }
    // POLY (the default) at ten voices.
    let voices = params
        .param_map()
        .into_iter()
        .find(|(id, _, _)| id == "voices")
        .map(|(_, p, _)| p)
        .unwrap();
    assert!(c.automate(voices, 1.0));
    let config = BufferConfig {
        sample_rate: RATE,
        min_buffer_size: None,
        max_buffer_size: BLOCK as u32,
        process_mode: ProcessMode::Realtime,
    };
    assert!(p.initialize(&If20Test::AUDIO_IO_LAYOUTS[0], &config, &mut Init));
    p.reset();
    for (k, note) in [36u8, 40, 43, 47, 50, 53, 57, 60, 64, 67]
        .into_iter()
        .enumerate()
    {
        c.push_event(NoteEvent::NoteOn {
            timing: k as u32,
            voice_id: None,
            channel: 0,
            note,
            velocity: 1.0,
        });
    }
    // The workers started (the helper thread starts them a little after POLY sounds).
    for _ in 0..40 {
        block(&mut p, &mut c);
        std::thread::sleep(Duration::from_millis(2));
    }

    let period = Duration::from_secs_f64(BLOCK as f64 / f64::from(RATE));
    let late_before = p.late_runs();
    // A worker takes a run and stalls in it; until one has, the stall waits (this thread may
    // play every pair itself in a block).
    STALL_WORKER_US.store(STALL_US, Ordering::Relaxed);
    let since = Instant::now();
    let mut worst = Duration::ZERO;
    let mut stalled_at = None;
    let mut b = 0;
    while stalled_at.is_none_or(|at| b < at + 8) {
        assert!(
            since.elapsed() < Duration::from_secs(20),
            "no worker ever took a run"
        );
        let took = block(&mut p, &mut c);
        if stalled_at.is_none() && STALL_WORKER_US.load(Ordering::Relaxed) == 0 {
            stalled_at = Some(b);
        }
        if stalled_at.is_some() {
            worst = worst.max(took);
        }
        b += 1;
        // (The host's pace: a block a period, roughly.)
        std::thread::sleep(period / 2);
    }
    let late = p.late_runs() - late_before;
    eprintln!(
        "stalled worker: worst block {:.2} ms (period {:.2} ms), {late} pair runs late",
        worst.as_secs_f64() * 1e3,
        period.as_secs_f64() * 1e3
    );
    assert!(late > 0, "the stalled worker's pair was never late");
    // Due at 0.75 of the period, shared until its end: never the stall's 30 ms. (A margin over
    // the period for a loaded test machine; the stall is more than five periods.)
    assert!(
        worst < 2 * period + Duration::from_millis(4),
        "a block took {:.2} ms while a worker stalled for {} ms",
        worst.as_secs_f64() * 1e3,
        STALL_US / 1000
    );
}
