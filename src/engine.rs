//! Real-time polyphonic + stereo MS-20 audio engine (`PolyEngine`) with:
//! - Up to 20 pre-cloned circuit voices (`10` primary + `10` DOUBLE twins, ~10 ms startup)
//! - MONO / POLY (`2..=10`) / UNISON (`2..=10`), `LOW`/`LAST`/`HIGH` note priority, `RETRIGGER`
//! - `ENTROPY` (`Character` thermal drift + per-voice pitch/cutoff spread + reseeded noise)
//! - Stereo `SCATTER` / `DOUBLE`, `EVEN` / `CENTER`, `WIDTH`, `INNER`, `DETUNE` via `plugin-kit-stereo`
//! - Post-VCA REV 1 / REV 2 level matching (`REV2_LEVEL_MATCH_GAIN`)
//! - Pre-filter `DRIVE` (`0..=24 dB`) + calibrated K-weighted `AUTO GAIN` + master `LEVEL`
//! - 4 CA-72-style LFOs (`LfoBank`) + native Ohr/Olifant `arp-contour` Arpeggiator (`ArpStage`)
//! - Persistent lock-free multi-thread voice pool for smooth 8–10 voice chords with zero allocations.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use ms20::calibration::Calibration;
use ms20::hi::eg2_events::PreparedHold;
use ms20::hi::patchbay::{InJack, PatchMatrix};
use ms20::hi::voice::Voice;
use ms20_circuit::controls::{AudioLaw, Control};
use ms20_circuit::panel::{Filter, Panel, WaveformOne, WaveformTwo};
use ms20_circuit::part::Taper;
use plugin_kit_stereo::auto_gain::Curve;
use plugin_kit_stereo::place::{
    glide_share, pair_at, pair_gains, unison_trim, voice_at, voice_gains, Placement, ALONE,
    DOUBLE_TRIM,
};

use crate::arp::{ArpInputEvent, ArpNoteEvent, ArpParamsValues, ArpStage, ArpTransport};
use crate::character::Character;
use crate::lfo::{
    apply_offset, LfoBank, LfoModTarget, LfoRouting, LfoScope, LfoSettings, LfoTransport, LFOS,
};
use crate::params::NotePriority;

pub const MAX_PRIMARY_VOICES: usize = 10;
pub const MAX_TOTAL_VOICES: usize = 20;
const OUT_GAIN: f64 = 0.75;
const CTRL_SUB_BLOCK: usize = 32;
const HELD_CAP: usize = 32;

/// Calibrated K-weighted auto-gain compensation curves for MS-20 REV 1 & REV 2 pre-filter DRIVE
/// (`0..=24 dB` in 4 steps of `6 dB`: derived from circuit drive saturation measurements).
const AUTO_GAIN_CURVE_REV1: Curve<4> = Curve([-4.20, -7.35, -8.80, -9.68]);
const AUTO_GAIN_CURVE_REV2: Curve<4> = Curve([-3.90, -6.85, -7.80, -8.36]);

/// Cached MS-20 hardware pot tapers for `cal.build` (zero allocs on audio thread).
#[derive(Clone, Copy)]
pub struct TaperTable {
    pub pulse_width: Taper,
    pub interval: Taper,
    pub master_tune: Taper,
    pub portamento: Taper,
    pub mixer_one: Taper,
    pub mixer_two: Taper,
    pub pitch_mg: Taper,
    pub pitch_eg: Taper,
    pub hp_cutoff: Taper,
    pub hp_peak: Taper,
    pub hp_mg: Taper,
    pub hp_eg: Taper,
    pub lp_cutoff: Taper,
    pub lp_peak: Taper,
    pub lp_mg: Taper,
    pub lp_eg: Taper,
    pub eg1_delay: Taper,
    pub eg1_attack: Taper,
    pub eg1_release: Taper,
    pub eg2_hold: Taper,
    pub eg2_attack: Taper,
    pub eg2_decay: Taper,
    pub eg2_sustain: Taper,
    pub eg2_release: Taper,
    pub mg_rate: Taper,
    pub mg_shape: Taper,
    pub volume: Taper,
    pub esp_gain: Taper,
    pub esp_low_cut: Taper,
    pub esp_high_cut: Taper,
    pub esp_cv: Taper,
    pub esp_thr: Taper,
}

impl TaperTable {
    pub fn new(cal: &Calibration) -> Self {
        let t = |c: Control| c.taper(cal.build).unwrap_or(Taper::B);
        Self {
            pulse_width: t(Control::PulseWidth),
            interval: t(Control::Interval),
            master_tune: t(Control::MasterTune),
            portamento: t(Control::Portamento),
            mixer_one: t(Control::MixerOne),
            mixer_two: t(Control::MixerTwo),
            pitch_mg: t(Control::PitchMg),
            pitch_eg: t(Control::PitchEg),
            hp_cutoff: t(Control::HpCutoff),
            hp_peak: t(Control::HpPeak),
            hp_mg: t(Control::HpMg),
            hp_eg: t(Control::HpEg),
            lp_cutoff: t(Control::LpCutoff),
            lp_peak: t(Control::LpPeak),
            lp_mg: t(Control::LpMg),
            lp_eg: t(Control::LpEg),
            eg1_delay: t(Control::Eg1Delay),
            eg1_attack: t(Control::Eg1Attack),
            eg1_release: t(Control::Eg1Release),
            eg2_hold: t(Control::Eg2Hold),
            eg2_attack: t(Control::Eg2Attack),
            eg2_decay: t(Control::Eg2Decay),
            eg2_sustain: t(Control::Eg2Sustain),
            eg2_release: t(Control::Eg2Release),
            mg_rate: t(Control::MgRate),
            mg_shape: t(Control::MgShape),
            volume: t(Control::Volume),
            esp_gain: t(Control::EspGain),
            esp_low_cut: t(Control::EspLowCut),
            esp_high_cut: t(Control::EspHighCut),
            esp_cv: t(Control::EspCvAdjust),
            esp_thr: t(Control::EspThreshold),
        }
    }

    #[inline]
    pub fn eval_norm(&self, taper: Taper, norm_0_to_1: f64) -> f64 {
        let d = (norm_0_to_1 * 10.0).clamp(0.0, 10.0);
        let frac = match taper {
            Taper::A => AudioLaw::GenericTwoDecades.fraction(d).unwrap_or(d / 10.0),
            Taper::B => d / 10.0,
            Taper::C => AudioLaw::GenericTwoDecades
                .reverse_fraction(d)
                .unwrap_or(d / 10.0),
            Taper::Measured(m) => m.fraction(d).unwrap_or(d / 10.0),
        };
        frac.clamp(0.0, 1.0)
    }
}

/// Normalized base control snapshot for one control sub-block (before LFO modulation).
#[derive(Clone, Copy, Debug)]
pub struct ControlFrame {
    pub wave1: i32,
    pub pw: f32,
    pub scale1: i32,
    pub porta: f32,
    pub wave2: i32,
    pub pitch: f32,
    pub scale2: i32,
    pub tune: f32,
    pub lvl1: f32,
    pub lvl2: f32,
    pub fm_mg: f32,
    pub fm_eg1: f32,
    pub hp_cut: f32,
    pub hp_peak: f32,
    pub hp_mg: f32,
    pub hp_eg2: f32,
    pub lp_cut: f32,
    pub lp_peak: f32,
    pub lp_mg: f32,
    pub lp_eg2: f32,
    pub mg_wave: f32,
    pub mg_freq: f32,
    pub eg1_delay: f32,
    pub eg1_attack: f32,
    pub eg1_release: f32,
    pub eg2_hold: f32,
    pub eg2_attack: f32,
    pub eg2_decay: f32,
    pub eg2_sustain: f32,
    pub eg2_release: f32,
    pub volume: f32,
    pub esp_level: f32,
    pub esp_low: f32,
    pub esp_high: f32,
    pub esp_cv: f32,
    pub esp_thr: f32,
    pub sync: bool,
    pub fm: bool,
    pub ftype: bool,
    pub trig_sw: bool,
    // Output / Voices / Stereo controls
    pub poly: bool,
    pub unison: bool,
    pub voices: usize,
    pub entropy: f32,
    pub priority: NotePriority,
    pub retrigger: bool,
    pub doubled: bool,
    pub placement: Placement,
    pub spread: f32,
    pub inner: f32,
    pub double_cents: f32,
    pub drive_db: f32,
    pub auto_gain: bool,
    pub level_db: f32,
}

impl ControlFrame {
    #[allow(clippy::field_reassign_with_default)]
    pub fn to_panel(&self, tapers: &TaperTable, offs: &[f32; LfoModTarget::COUNT]) -> Panel {
        let ev = |t: Taper, base: f32, target: LfoModTarget| {
            let norm = apply_offset(base, offs[target.index()]);
            tapers.eval_norm(t, f64::from(norm))
        };
        let mut p = Panel::default();
        p.waveform_one = match self.wave1 {
            0 => WaveformOne::Triangle,
            1 => WaveformOne::Saw,
            2 => WaveformOne::Pulse,
            _ => WaveformOne::Noise,
        };
        p.pulse_width = ev(tapers.pulse_width, self.pw, LfoModTarget::Pw);
        p.range_one = match self.scale1 {
            0 => 8,
            1 => 4,
            2 => 2,
            _ => 1,
        };
        p.waveform_two = match self.wave2 {
            0 => WaveformTwo::Saw,
            1 => WaveformTwo::Square,
            2 => WaveformTwo::Pulse,
            _ => WaveformTwo::Ring,
        };
        p.interval = ev(tapers.interval, self.pitch, LfoModTarget::Pitch);
        p.range_two = match self.scale2 {
            0 => 8,
            1 => 4,
            2 => 2,
            _ => 1,
        };
        p.master_tune = ev(tapers.master_tune, self.tune, LfoModTarget::Tune);
        p.portamento = tapers.eval_norm(tapers.portamento, f64::from(self.porta.clamp(0.0, 1.0)));
        p.mixer_one = ev(tapers.mixer_one, self.lvl1, LfoModTarget::Lvl1);
        p.mixer_two = ev(tapers.mixer_two, self.lvl2, LfoModTarget::Lvl2);
        p.high_pass = Filter {
            cutoff: ev(tapers.hp_cutoff, self.hp_cut, LfoModTarget::HpCut),
            peak: ev(tapers.hp_peak, self.hp_peak, LfoModTarget::HpPeak),
            modulation_depth: ev(tapers.hp_mg, self.hp_mg, LfoModTarget::HpMg),
            eg_depth: ev(tapers.hp_eg, self.hp_eg2, LfoModTarget::HpEg2),
        };
        p.low_pass = Filter {
            cutoff: ev(tapers.lp_cutoff, self.lp_cut, LfoModTarget::LpCut),
            peak: ev(tapers.lp_peak, self.lp_peak, LfoModTarget::LpPeak),
            modulation_depth: ev(tapers.lp_mg, self.lp_mg, LfoModTarget::LpMg),
            eg_depth: ev(tapers.lp_eg, self.lp_eg2, LfoModTarget::LpEg2),
        };
        p.pitch_mg_depth = ev(tapers.pitch_mg, self.fm_mg, LfoModTarget::FmMg);
        p.pitch_eg_depth = ev(tapers.pitch_eg, self.fm_eg1, LfoModTarget::FmEg1);
        p.mg_shape = ev(tapers.mg_shape, self.mg_wave, LfoModTarget::MgWave);
        p.mg_rate = ev(tapers.mg_rate, self.mg_freq, LfoModTarget::MgFreq);
        p.eg1.delay = ev(tapers.eg1_delay, self.eg1_delay, LfoModTarget::Eg1Delay);
        p.eg1.attack = ev(tapers.eg1_attack, self.eg1_attack, LfoModTarget::Eg1Attack);
        p.eg1.release = ev(tapers.eg1_release, self.eg1_release, LfoModTarget::Eg1Release);
        p.eg2.hold = tapers.eval_norm(tapers.eg2_hold, f64::from(self.eg2_hold.clamp(0.0, 1.0)));
        p.eg2.attack = ev(tapers.eg2_attack, self.eg2_attack, LfoModTarget::Eg2Attack);
        p.eg2.decay = ev(tapers.eg2_decay, self.eg2_decay, LfoModTarget::Eg2Decay);
        p.eg2.sustain = ev(tapers.eg2_sustain, self.eg2_sustain, LfoModTarget::Eg2Sustain);
        p.eg2.release = ev(tapers.eg2_release, self.eg2_release, LfoModTarget::Eg2Release);
        p.volume = ev(tapers.volume, self.volume, LfoModTarget::Volume);
        p.esp_gain = tapers.eval_norm(tapers.esp_gain, f64::from(self.esp_level.clamp(0.0, 1.0)));
        p.esp_low_cut = tapers.eval_norm(tapers.esp_low_cut, f64::from(self.esp_low.clamp(0.0, 1.0)));
        p.esp_high_cut = tapers.eval_norm(tapers.esp_high_cut, f64::from(self.esp_high.clamp(0.0, 1.0)));
        p.esp_cv_adjust = tapers.eval_norm(tapers.esp_cv, f64::from(self.esp_cv.clamp(0.0, 1.0)));
        p.esp_threshold = tapers.eval_norm(tapers.esp_thr, f64::from(self.esp_thr.clamp(0.0, 1.0)));
        p
    }
}

/// One hardware voice slot (0..10 primary, 10..20 DOUBLE twins).
struct VoiceSlot {
    voice: Voice,
    character: Character,
    held: bool,
    active: bool,
    midi_note: u8,
    order: u64,
    released_order: u64,
    pan_l: f32,
    pan_r: f32,
    target_l: f32,
    target_r: f32,
    pan_pos: f32,
    target_pos: f32,
    env_bright: f32,
    /// Scratch mono output buffer for one sub-block (`CTRL_SUB_BLOCK` samples).
    buf: [f32; CTRL_SUB_BLOCK],
}

impl VoiceSlot {
    fn new(voice: Voice, idx: usize) -> Self {
        let seed = 0x1F20_2026_0000_0001_u64.wrapping_add((idx as u64 + 1) * 0x9E37_79B9_7F4A_7C15);
        Self {
            voice,
            character: Character::new(seed),
            held: false,
            active: false,
            midi_note: 60,
            order: 0,
            released_order: 0,
            pan_l: 1.0,
            pan_r: 1.0,
            target_l: 1.0,
            target_r: 1.0,
            pan_pos: 0.0,
            target_pos: 0.0,
            env_bright: 0.0,
            buf: [0.0; CTRL_SUB_BLOCK],
        }
    }
}

/// Lightweight persistent worker pool for stepping multiple MS-20 voices in parallel
/// with zero heap allocations on the audio thread.
struct VoicePool {
    shared: Arc<PoolShared>,
    handles: Vec<JoinHandle<()>>,
}

struct PoolShared {
    epoch: AtomicUsize,
    next_task: AtomicUsize,
    done_count: AtomicUsize,
    task_count: AtomicUsize,
    shutdown: AtomicBool,
    // Raw pointer to active slice of VoiceSlot + sub-block len + ext audio slice, valid strictly
    // during one `run()` call while the audio thread waits for `done_count == task_count`.
    slots_ptr: AtomicUsize,
    active_indices: [AtomicUsize; MAX_TOTAL_VOICES],
    sub_len: AtomicUsize,
    ext_ptr: AtomicUsize,
}

impl VoicePool {
    fn new() -> Self {
        let workers = thread::available_parallelism()
            .map(|n| n.get().saturating_sub(1).clamp(1, 6))
            .unwrap_or(3);
        let shared = Arc::new(PoolShared {
            epoch: AtomicUsize::new(0),
            next_task: AtomicUsize::new(0),
            done_count: AtomicUsize::new(0),
            task_count: AtomicUsize::new(0),
            shutdown: AtomicBool::new(false),
            slots_ptr: AtomicUsize::new(0),
            active_indices: std::array::from_fn(|_| AtomicUsize::new(0)),
            sub_len: AtomicUsize::new(0),
            ext_ptr: AtomicUsize::new(0),
        });
        let mut handles = Vec::with_capacity(workers);
        for w in 0..workers {
            let sh = Arc::clone(&shared);
            if let Ok(h) = thread::Builder::new()
                .name(format!("if20-voice-{w}"))
                .spawn(move || worker_loop(sh))
            {
                handles.push(h);
            }
        }
        Self { shared, handles }
    }

    fn run(
        &self,
        slots: &mut [VoiceSlot],
        active: &[usize],
        sub_len: usize,
        ext_in: &[f32],
    ) {
        let n = active.len();
        if n == 0 || sub_len == 0 {
            return;
        }
        // Single-voice fast path: execute directly on the audio thread with zero sync overhead!
        if n == 1 || self.handles.is_empty() {
            for &idx in active {
                step_slot(&mut slots[idx], sub_len, ext_in);
            }
            return;
        }

        for (i, &idx) in active.iter().enumerate() {
            self.shared.active_indices[i].store(idx, Ordering::Relaxed);
        }
        self.shared
            .slots_ptr
            .store(slots.as_mut_ptr() as usize, Ordering::Relaxed);
        self.shared
            .ext_ptr
            .store(ext_in.as_ptr() as usize, Ordering::Relaxed);
        self.shared.sub_len.store(sub_len, Ordering::Relaxed);
        self.shared.task_count.store(n, Ordering::Relaxed);
        self.shared.next_task.store(0, Ordering::Relaxed);
        self.shared.done_count.store(0, Ordering::Release);
        self.shared.epoch.fetch_add(1, Ordering::AcqRel);

        // Audio thread participates in stepping voices while workers help
        run_claimed_tasks(&self.shared);

        // Wait briefly for remaining workers to finish this sub-block (~15–40 µs)
        while self.shared.done_count.load(Ordering::Acquire) < n {
            std::hint::spin_loop();
        }
    }
}

impl Drop for VoicePool {
    fn drop(&mut self) {
        self.shared.shutdown.store(true, Ordering::Release);
        self.shared.epoch.fetch_add(1, Ordering::AcqRel);
        for h in self.handles.drain(..) {
            let _ = h.join();
        }
    }
}

#[inline]
fn step_slot(slot: &mut VoiceSlot, sub_len: usize, ext_in: &[f32]) {
    let mut peak = 0.0_f64;
    for i in 0..sub_len {
        let ext_v = f64::from(*ext_in.get(i).unwrap_or(&0.0)) * 2.0;
        let y = slot.voice.step_with_ext(ext_v).unwrap_or(0.0);
        let yf = if y.is_finite() {
            (y * OUT_GAIN) as f32
        } else {
            0.0
        };
        slot.buf[i] = yf;
        peak = peak.max(y.abs());
    }
    let eg = slot.voice.eg2_vca_now();
    let target_b = (eg / 5.0).max(peak * 0.45).clamp(0.0, 1.0) as f32;
    slot.env_bright += (target_b - slot.env_bright) * 0.35;
    if !slot.held && !slot.voice.is_audible() && slot.env_bright < 0.005 {
        slot.active = false;
        slot.env_bright = 0.0;
    }
}

#[inline]
fn run_claimed_tasks(sh: &PoolShared) {
    let total = sh.task_count.load(Ordering::Acquire);
    let slots_base = sh.slots_ptr.load(Ordering::Relaxed) as *mut VoiceSlot;
    let ext_base = sh.ext_ptr.load(Ordering::Relaxed) as *const f32;
    let sub_len = sh.sub_len.load(Ordering::Relaxed);
    loop {
        let t = sh.next_task.fetch_add(1, Ordering::AcqRel);
        if t >= total {
            break;
        }
        let slot_idx = sh.active_indices[t].load(Ordering::Relaxed);
        // SAFETY: each `slot_idx` in `active_indices[0..total]` is unique and `slots_base`
        // points to `PolyEngine::slots` which outlives the synchronous barrier in `VoicePool::run`.
        unsafe {
            let slot = &mut *slots_base.add(slot_idx);
            let ext = std::slice::from_raw_parts(ext_base, sub_len);
            step_slot(slot, sub_len, ext);
        }
        sh.done_count.fetch_add(1, Ordering::Release);
    }
}

fn worker_loop(sh: Arc<PoolShared>) {
    let mut seen_epoch = 0usize;
    let mut spins = 0u32;
    loop {
        let ep = sh.epoch.load(Ordering::Acquire);
        if ep != seen_epoch {
            if sh.shutdown.load(Ordering::Acquire) {
                break;
            }
            seen_epoch = ep;
            spins = 0;
            run_claimed_tasks(&sh);
            continue;
        }
        if sh.shutdown.load(Ordering::Acquire) {
            break;
        }
        if spins < 256 {
            spins += 1;
            std::hint::spin_loop();
        } else {
            thread::sleep(std::time::Duration::from_micros(150));
        }
    }
}

/// Telemetry returned by `PolyEngine::process` for lock-free UI publication.
#[derive(Clone, Copy, Debug)]
pub struct EngineTelemetry {
    pub mg_led: f32,
    pub eg_led: f32,
    pub peak_led: f32,
    pub esp_trig_led: f32,
    pub auto_gain_db: f32,
    pub voice_dots: [(f32, f32); MAX_TOTAL_VOICES],
}

pub struct PolyEngine {
    slots: Vec<VoiceSlot>,
    pool: VoicePool,
    tapers: TaperTable,
    sample_rate: f64,
    // Held key stack for MONO / UNISON note priority
    held_keys: [u8; HELD_CAP],
    held_len: usize,
    current_mono_note: Option<u8>,
    order_counter: u64,
    // Mode tracking to cleanly release extra voices on mode change
    last_poly: bool,
    last_unison: bool,
    last_doubled: bool,
    // MIDI controllers
    pitch_bend_st: f64,
    mod_wheel: f64,
    // Smoothed auto-gain multiplier & dB readout
    auto_gain_lin: f64,
    auto_gain_db_now: f32,
    // Built-in CA-72 4-LFO bank & Ohr/Olifant arp-contour stage
    pub lfos: LfoBank,
    pub arp: ArpStage,
    arp_out_buf: Vec<ArpNoteEvent>,
}

impl PolyEngine {
    pub fn new(initial_panel: &Panel, cal: &Calibration, sample_rate: f64) -> Result<Self, String> {
        let mut base = Voice::new(initial_panel, cal, sample_rate)?;
        base.enable_rev2()?;
        base.set_rev2_level_match(true);

        let mut slots = Vec::with_capacity(MAX_TOTAL_VOICES);
        for i in 0..MAX_TOTAL_VOICES {
            let mut v = base.clone();
            let seed = 0x517C_C1B7_2722_0A95_u64.wrapping_mul(i as u64 + 1);
            v.reseed_noise(seed);
            v.set_rev2_level_match(true);
            slots.push(VoiceSlot::new(v, i));
        }
        // Keep Voice 0 awake briefly so initial MG LED pulses immediately on idle
        slots[0].active = true;

        Ok(Self {
            slots,
            pool: VoicePool::new(),
            tapers: TaperTable::new(cal),
            sample_rate,
            held_keys: [0; HELD_CAP],
            held_len: 0,
            current_mono_note: None,
            order_counter: 1,
            last_poly: true,
            last_unison: false,
            last_doubled: false,
            pitch_bend_st: 0.0,
            mod_wheel: 0.0,
            auto_gain_lin: 1.0,
            auto_gain_db_now: 0.0,
            lfos: LfoBank::new(sample_rate),
            arp: ArpStage::new(sample_rate as f32),
            arp_out_buf: Vec::with_capacity(1024),
        })
    }

    pub fn set_patch(&mut self, patch: PatchMatrix) {
        for s in &mut self.slots {
            s.voice.set_patch(patch);
        }
    }

    pub fn swap_eg2_hold(&mut self, preps: Vec<PreparedHold>, hold: f64) {
        for (s, prep) in self.slots.iter_mut().zip(preps) {
            let _ = s.voice.swap_eg2_hold(prep, hold);
        }
    }

    pub fn set_midi_controllers(&mut self, pitch_bend_st: f64, mod_wheel: f64) {
        self.pitch_bend_st = pitch_bend_st;
        self.mod_wheel = mod_wheel;
        for s in &mut self.slots {
            s.voice.set_midi_controllers(pitch_bend_st, mod_wheel);
        }
    }

    pub fn tapers(&self) -> &TaperTable { &self.tapers }

    pub fn all_notes_off(&mut self) {
        self.held_len = 0;
        self.current_mono_note = None;
        for s in &mut self.slots {
            s.held = false;
            s.voice.note_off();
        }
    }

    fn next_order(&mut self) -> u64 {
        self.order_counter += 1;
        self.order_counter
    }

    fn pick_priority_note(&self, prio: NotePriority) -> Option<u8> {
        if self.held_len == 0 {
            return None;
        }
        let slice = &self.held_keys[..self.held_len];
        match prio {
            NotePriority::Low => slice.iter().copied().min(),
            NotePriority::High => slice.iter().copied().max(),
            NotePriority::Last => slice.last().copied(),
        }
    }

    fn trigger_slot(&mut self, idx: usize, note: u8, retrigger: bool, from_legato: bool) {
        let ord = self.next_order();
        let s = &mut self.slots[idx];
        s.active = true;
        s.held = true;
        s.midi_note = note;
        s.order = ord;
        if from_legato && !retrigger {
            s.voice.hold_midi_at(note);
        } else {
            if retrigger && s.voice.key_held() {
                s.voice.reset_for_note(true);
            }
            s.voice.note_on(note);
        }
    }

    fn release_slot(&mut self, idx: usize) {
        let ord = self.next_order();
        let s = &mut self.slots[idx];
        s.held = false;
        s.released_order = ord;
        s.voice.note_off();
    }

    fn handle_note_on(
        &mut self,
        note: u8,
        cf: &ControlFrame,
        lfo_settings: &[LfoSettings; LFOS],
    ) {
        let is_unison = cf.unison;
        let is_poly = cf.poly && !cf.unison;
        let n_voices = cf.voices.clamp(2, MAX_PRIMARY_VOICES);
        let any_held_before = self.slots[..MAX_PRIMARY_VOICES].iter().any(|s| s.held);

        if !is_poly {
            // MONO or UNISON
            if let Some(pos) = self.held_keys[..self.held_len].iter().position(|&k| k == note) {
                for j in pos + 1..self.held_len {
                    self.held_keys[j - 1] = self.held_keys[j];
                }
                self.held_len -= 1;
            }
            if self.held_len < HELD_CAP {
                self.held_keys[self.held_len] = note;
                self.held_len += 1;
            } else {
                self.held_keys[HELD_CAP - 1] = note;
            }
            let target = self.pick_priority_note(cf.priority).unwrap_or(note);
            let was_sounding = self.current_mono_note.is_some();
            let note_changed = self.current_mono_note != Some(target);
            self.current_mono_note = Some(target);

            if !was_sounding || note_changed || cf.retrigger {
                let count = if is_unison { n_voices } else { 1 };
                let restart_shared = !was_sounding || cf.retrigger;
                for k in 0..count {
                    self.trigger_slot(k, target, cf.retrigger, was_sounding);
                    self.lfos.note_on(Some(k), lfo_settings, k == 0 && restart_shared);
                    if cf.doubled {
                        self.trigger_slot(MAX_PRIMARY_VOICES + k, target, cf.retrigger, was_sounding);
                        self.lfos.note_on(Some(MAX_PRIMARY_VOICES + k), lfo_settings, false);
                    }
                }
            }
            return;
        }

        // POLY mode: pick voice slot in 0..n_voices
        // 1. Reuse voice already on this note if free/releasing
        let chosen = (0..n_voices)
            .find(|&i| self.slots[i].midi_note == note && !self.slots[i].held)
            // 2. Otherwise pick completely idle voice
            .or_else(|| (0..n_voices).find(|&i| !self.slots[i].held && !self.slots[i].active))
            // 3. Otherwise steal the oldest released voice
            .or_else(|| {
                (0..n_voices)
                    .filter(|&i| !self.slots[i].held)
                    .min_by_key(|&i| self.slots[i].released_order)
            })
            // 4. Otherwise steal the oldest held voice
            .unwrap_or_else(|| {
                (0..n_voices)
                    .min_by_key(|&i| self.slots[i].order)
                    .unwrap_or(0)
            });

        let restart_shared = !any_held_before || cf.retrigger;
        self.trigger_slot(chosen, note, true, false);
        self.lfos.note_on(Some(chosen), lfo_settings, restart_shared);
        if cf.doubled {
            let twin = MAX_PRIMARY_VOICES + chosen;
            self.trigger_slot(twin, note, true, false);
            self.lfos.note_on(Some(twin), lfo_settings, false);
        }
    }

    fn handle_note_off(&mut self, note: u8, cf: &ControlFrame) {
        let is_unison = cf.unison;
        let is_poly = cf.poly && !cf.unison;
        let n_voices = cf.voices.clamp(2, MAX_PRIMARY_VOICES);

        if !is_poly {
            if let Some(pos) = self.held_keys[..self.held_len].iter().position(|&k| k == note) {
                for j in pos + 1..self.held_len {
                    self.held_keys[j - 1] = self.held_keys[j];
                }
                self.held_len -= 1;
            }
            let count = if is_unison { n_voices } else { 1 };
            if let Some(next_note) = self.pick_priority_note(cf.priority) {
                if self.current_mono_note != Some(next_note) {
                    self.current_mono_note = Some(next_note);
                    for k in 0..count {
                        self.trigger_slot(k, next_note, false, true);
                        if cf.doubled {
                            self.trigger_slot(MAX_PRIMARY_VOICES + k, next_note, false, true);
                        }
                    }
                }
            } else {
                self.current_mono_note = None;
                for k in 0..MAX_PRIMARY_VOICES {
                    if self.slots[k].held {
                        self.release_slot(k);
                    }
                    if self.slots[MAX_PRIMARY_VOICES + k].held {
                        self.release_slot(MAX_PRIMARY_VOICES + k);
                    }
                }
            }
            return;
        }

        // POLY mode: release matching held slot(s)
        for k in 0..MAX_PRIMARY_VOICES {
            if self.slots[k].held && self.slots[k].midi_note == note {
                self.release_slot(k);
                if self.slots[MAX_PRIMARY_VOICES + k].held {
                    self.release_slot(MAX_PRIMARY_VOICES + k);
                }
            }
        }
    }

    /// Processes a full audio block through:
    /// 1. Native `arp-contour` Arpeggiator (`ArpStage`),
    /// 2. CA-72 4-LFO bank (`LfoBank`),
    /// 3. Up to 20 MS-20 circuit voices with `ENTROPY` + `DRIVE` + post-VCA REV 1/2 level match,
    /// 4. `plugin-kit-stereo` constant-power `SCATTER`/`DOUBLE` panning with 10 ms glide,
    /// 5. Calibrated `AUTO GAIN` + master `LEVEL`.
    #[allow(clippy::too_many_arguments)]
    pub fn process_block(
        &mut self,
        cf: &ControlFrame,
        arp_params: &ArpParamsValues,
        arp_in: &[ArpInputEvent],
        transport: ArpTransport,
        lfo_settings: &[LfoSettings; LFOS],
        lfo_routing: &LfoRouting,
        lfo_scope: &LfoScope,
        ext_in: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> EngineTelemetry {
        let frames = out_l.len().min(out_r.len());

        // Handle mode switches cleanly so no orphaned voices linger
        if cf.poly != self.last_poly || cf.unison != self.last_unison || cf.doubled != self.last_doubled {
            if !cf.doubled && self.last_doubled {
                for k in MAX_PRIMARY_VOICES..MAX_TOTAL_VOICES {
                    if self.slots[k].held {
                        self.release_slot(k);
                    }
                }
            }
            if !cf.poly && !cf.unison && (self.last_poly || self.last_unison) {
                for k in 1..MAX_PRIMARY_VOICES {
                    if self.slots[k].held {
                        self.release_slot(k);
                    }
                    if self.slots[MAX_PRIMARY_VOICES + k].held {
                        self.release_slot(MAX_PRIMARY_VOICES + k);
                    }
                }
            }
            self.last_poly = cf.poly;
            self.last_unison = cf.unison;
            self.last_doubled = cf.doubled;
        }

        // 1. Run Arpeggiator stage (passes straight through when arp_params.on == false)
        self.arp_out_buf.clear();
        self.arp.process_block(
            self.sample_rate as f32,
            transport,
            frames,
            arp_params,
            arp_in,
            &mut self.arp_out_buf,
        );

        let mut ev_idx = 0usize;
        let ev_len = self.arp_out_buf.len();
        let lfo_active = lfo_routing.any();
        let glide_k = glide_share(self.sample_rate) as f32;
        let ag_alpha = 1.0 - (-1.0 / (0.020 * self.sample_rate)).exp();

        let mut pos = 0usize;
        let mut active_list = [0usize; MAX_TOTAL_VOICES];

        while pos < frames {
            let sub_end = (pos + CTRL_SUB_BLOCK).min(frames);
            let sub_len = sub_end - pos;

            // Dispatch any MIDI / Arp note events landing within this sub-block
            while ev_idx < ev_len && (self.arp_out_buf[ev_idx].offset as usize) < sub_end {
                let ev = self.arp_out_buf[ev_idx];
                ev_idx += 1;
                if ev.on {
                    self.handle_note_on(ev.note, cf, lfo_settings);
                } else {
                    self.handle_note_off(ev.note, cf);
                }
            }

            // Advance 4-LFO bank & publish 60 FPS oscilloscope scope
            let lfo_tr = LfoTransport {
                bpm: transport.tempo(),
                beat_pos: transport.beat_pos,
                playing: transport.playing,
            };
            self.lfos
                .process(lfo_settings, lfo_tr, sub_len, Some(lfo_scope));

            // Shared LFO offsets (used for output-panel knobs and shared-mode LFOs)
            let mut shared_offs = [0.0f32; LfoModTarget::COUNT];
            if lfo_active {
                self.lfos
                    .target_offsets(lfo_routing, lfo_settings, None, &mut shared_offs);
            }

            let eff_entropy = f64::from(apply_offset(cf.entropy, shared_offs[LfoModTarget::Entropy.index()]));
            let eff_spread = f64::from(apply_offset(cf.spread, shared_offs[LfoModTarget::Spread.index()]));
            let eff_inner = f64::from(apply_offset(cf.inner, shared_offs[LfoModTarget::Inner.index()]));
            let eff_double_cents =
                f64::from(apply_offset(cf.double_cents / 100.0, shared_offs[LfoModTarget::Double.index()]))
                    * 100.0;
            let eff_drive_db =
                f64::from(apply_offset(cf.drive_db / 24.0, shared_offs[LfoModTarget::Drive.index()])) * 24.0;
            let eff_level_db =
                f64::from(apply_offset((cf.level_db + 30.0) / 42.0, shared_offs[LfoModTarget::Level.index()]))
                    * 42.0
                    - 30.0;

            // Compute calibrated auto-gain compensation for DRIVE
            let ag_curve = if cf.ftype {
                &AUTO_GAIN_CURVE_REV2
            } else {
                &AUTO_GAIN_CURVE_REV1
            };
            let ag_db = if cf.auto_gain {
                ag_curve.at(eff_drive_db, 24.0)
            } else {
                0.0
            };
            self.auto_gain_db_now = ag_db as f32;
            let target_ag_lin = 10.0_f64.powf(ag_db / 20.0);
            let master_level_lin = 10.0_f64.powf(eff_level_db / 20.0);

            // Stereo trims (matching CA-72 / plugin-kit-stereo R25 & R28)
            let is_mono = !cf.poly && !cf.unison;
            let n_voices = cf.voices.clamp(2, MAX_PRIMARY_VOICES);
            let mode_trim = (if cf.unison {
                unison_trim(n_voices)
            } else {
                1.0
            }) * (if cf.doubled { DOUBLE_TRIM } else { 1.0 });

            // Collect active voices (always include Voice 0 so MG LED stays alive on idle)
            let mut active_count = 0usize;
            for i in 0..MAX_TOTAL_VOICES {
                if i == 0 || self.slots[i].active || self.slots[i].held {
                    active_list[active_count] = i;
                    active_count += 1;
                }
            }

            // Prepare per-voice controls, LFO modulation, ENTROPY drift, DRIVE, and stereo target pan
            let shared_panel = cf.to_panel(&self.tapers, &shared_offs);
            for &idx in &active_list[..active_count] {
                let is_twin = idx >= MAX_PRIMARY_VOICES;
                let k = if is_twin { idx - MAX_PRIMARY_VOICES } else { idx };

                // Update stereo target pan gains & display position
                let (tl, tr, tpos) = if cf.doubled {
                    let out = if is_mono {
                        ALONE
                    } else {
                        cf.placement.pair(k, n_voices)
                    };
                    let [g_main, g_twin] = pair_gains(eff_spread, eff_inner, out);
                    let at = pair_at(eff_spread, eff_inner, out) as f32;
                    if is_twin {
                        (g_twin.0, g_twin.1, -at)
                    } else {
                        (g_main.0, g_main.1, at)
                    }
                } else if is_mono {
                    (1.0, 1.0, 0.0)
                } else {
                    let (gl, gr) = voice_gains(eff_spread, eff_inner, cf.placement, k, n_voices);
                    let at = voice_at(eff_spread, eff_inner, cf.placement, k, n_voices) as f32;
                    (gl, gr, at)
                };

                let slot = &mut self.slots[idx];
                slot.target_l = tl;
                slot.target_r = tr;
                slot.target_pos = tpos;

                // Per-voice LFO offsets (knobs + MS-20 patchbay input jacks)
                if lfo_active {
                    let mut v_offs = [0.0f32; LfoModTarget::COUNT];
                    self.lfos
                        .target_offsets(lfo_routing, lfo_settings, Some(idx), &mut v_offs);
                    let vp = cf.to_panel(&self.tapers, &v_offs);
                    let _ = slot.voice.set_panel_realtime(&vp);
                    let (ext_mask, ext_volts) = self.lfos.external_jack_inputs(
                        lfo_routing,
                        lfo_settings,
                        Some(idx),
                    );
                    slot.voice.set_external_inputs(ext_mask, ext_volts);
                } else {
                    let _ = slot.voice.set_panel_realtime(&shared_panel);
                    slot.voice.set_external_inputs(0, [0.0; InJack::COUNT]);
                }
                slot.voice.set_switches(cf.sync, cf.fm, cf.ftype);
                slot.voice.set_trig_sw(cf.trig_sw);
                slot.voice.set_drive_db(eff_drive_db);

                // ENTROPY thermal drift + DOUBLE detune
                let (ent_cents, ent_cutoff) =
                    slot.character.advance(sub_len as u32, eff_entropy, self.sample_rate);
                let dbl_cents = if cf.doubled {
                    if is_twin {
                        0.5 * eff_double_cents
                    } else {
                        -0.5 * eff_double_cents
                    }
                } else {
                    0.0
                };
                slot.voice.set_voice_detune_cents(ent_cents + dbl_cents);
                let _ = slot.voice.set_voice_cutoff_offset(ent_cutoff);
            }

            // Step all active MS-20 voices (inline for 1 voice, parallel worker pool for >=2!)
            let ext_slice = if ext_in.len() >= sub_end {
                &ext_in[pos..sub_end]
            } else {
                &[]
            };
            self.pool
                .run(&mut self.slots, &active_list[..active_count], sub_len, ext_slice);

            // Mix active voices into stereo output with smooth 10 ms pan glide & auto-gain/level
            for s_i in 0..sub_len {
                self.auto_gain_lin += (target_ag_lin - self.auto_gain_lin) * ag_alpha;
                let total_gain = (self.auto_gain_lin * master_level_lin * mode_trim) as f32;
                let mut sum_l = 0.0_f32;
                let mut sum_r = 0.0_f32;
                for &idx in &active_list[..active_count] {
                    let slot = &mut self.slots[idx];
                    slot.pan_l += (slot.target_l - slot.pan_l) * glide_k;
                    slot.pan_r += (slot.target_r - slot.pan_r) * glide_k;
                    let y = slot.buf[s_i];
                    sum_l += y * slot.pan_l;
                    sum_r += y * slot.pan_r;
                }
                out_l[pos + s_i] = sum_l * total_gain;
                out_r[pos + s_i] = sum_r * total_gain;
            }

            for &idx in &active_list[..active_count] {
                let slot = &mut self.slots[idx];
                slot.pan_pos += (slot.target_pos - slot.pan_pos) * 0.25;
            }

            pos = sub_end;
        }

        // Publish telemetry from Voice 0 + all 20 stereo voice dots
        let mg = self.slots[0].voice.mg_output();
        let esp = self.slots[0].voice.esp_output();
        let max_eg = self
            .slots
            .iter()
            .filter(|s| s.active)
            .map(|s| s.voice.eg2_vca_now())
            .fold(0.0_f64, f64::max);
        let mut dots = [(0.0f32, 0.0f32); MAX_TOTAL_VOICES];
        for (i, s) in self.slots.iter().enumerate() {
            if s.active && s.env_bright > 0.01 {
                dots[i] = (s.pan_pos, s.env_bright);
            }
        }
        let mg_led = ((mg.inverted as f32 + 15.0 - 1.8) / 26.7).clamp(0.0, 1.0);
        EngineTelemetry {
            mg_led,
            eg_led: (max_eg / 5.0).clamp(0.0, 1.0) as f32,
            peak_led: esp.peak_led as f32,
            esp_trig_led: esp.trig_led as f32,
            auto_gain_db: self.auto_gain_db_now,
            voice_dots: dots,
        }
    }
}
