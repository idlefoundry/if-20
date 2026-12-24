//! Real-time polyphonic + stereo MS-20 audio engine (`PolyEngine`) with:
//! - Up to 20 pre-cloned circuit voices (`10` primary + `10` DOUBLE twins, ~10 ms startup)
//! - MONO / POLY (`2..=10`) / UNISON (`2..=10`), `LOW`/`LAST`/`HIGH` note priority, `RETRIGGER`
//! - `ENTROPY` (`Character` thermal drift + per-voice pitch/cutoff spread + reseeded noise)
//! - Stereo `SCATTER` / `DOUBLE`, `EVEN` / `CENTER`, `WIDTH`, `INNER`, `DETUNE` via `plugin-kit-stereo`
//! - Post-VCA REV 1 / REV 2 level matching (`REV2_LEVEL_MATCH_GAIN`)
//! - Pre-filter `DRIVE` (`0..=24 dB`) + calibrated K-weighted `AUTO GAIN` + master `LEVEL`
//! - 4 CA-72-style LFOs (`LfoBank`) + native `arp-contour` Arpeggiator (`ArpStage`)
//! - plugin-kit-pool's voice workers (K-POOL, the CA-72's thread model): pairs of voices played
//!   on workers held only while more than one pair can sound, never allocating on the audio thread
//! - Each note's own MIDI expression (MPE, polyphonic aftertouch, velocity CURVE / FLOOR)

use ms20::calibration::Calibration;
use ms20::hi::eg2_events::PreparedHold;
use ms20::hi::patchbay::{InJack, PatchMatrix};
use ms20::hi::voice::Voice;
use ms20::VoiceQuality;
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
#[cfg(test)]
use crate::expression::Velocity;
use crate::expression::{farther, Expressions, NoteExpression, Routing};
use crate::lfo::{
    apply_offset, LfoBank, LfoModTarget, LfoRouting, LfoScope, LfoSettings, LfoTransport, LFOS,
};
use crate::params::NotePriority;
use plugin_kit_pool::{
    Ask, Crew, Deadlines, Helper, Play, Pool, Run, Shared, Threads, AUTO, BUDGET, SERVE,
};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, TryLockError};
use std::time::{Duration, Instant};

/// The share of a host block's period by which the voices' runs are due in real time (the
/// CA-72's `engine::DEADLINE`, decisions.md R11 there): past it a voice a worker has not played
/// is silent for its run rather than holding the host's thread; offline every voice is waited
/// for.
pub const DEADLINE: f64 = 0.75;

/// A test's stall: the next voice run one of plugin-kit-pool's workers takes first sleeps this
/// long (µs; 0, none), as a descheduled worker would (Gate B P1-5's stalled-helper check).
#[doc(hidden)]
pub static STALL_WORKER_US: AtomicU64 = AtomicU64::new(0);

pub const MAX_PRIMARY_VOICES: usize = 10;
pub const MAX_TOTAL_VOICES: usize = 20;
const OUT_GAIN: f64 = 0.75;
const CTRL_SUB_BLOCK: usize = 32;
const MAX_SUB_BLOCK: usize = 256;
const HELD_CAP: usize = 32;

fn plan_render_span(
    pos: usize,
    frames: usize,
    events: &[ArpNoteEvent],
    lfo_active: bool,
) -> (usize, usize) {
    // ArpStage emits events in offset order. Consume all events due at this
    // sample before rendering it, in the stage's order for simultaneous events.
    let due = events
        .iter()
        .take_while(|event| event.offset as usize <= pos)
        .count();
    let next_event = events
        .get(due)
        .map_or(frames, |event| event.offset as usize);
    // Keep the control grid anchored to the host block even when a note splits a cell.
    let next_tick = pos + (CTRL_SUB_BLOCK - pos % CTRL_SUB_BLOCK);
    let limit = if lfo_active {
        next_tick
    } else {
        next_tick + (MAX_SUB_BLOCK - CTRL_SUB_BLOCK)
    };
    (due, limit.min(frames).min(next_event))
}

fn lfo_transport_at(transport: ArpTransport, pos: usize, sample_rate: f64) -> LfoTransport {
    let bpm = transport.tempo();
    LfoTransport {
        bpm,
        beat_pos: transport
            .beat_pos
            .map(|beat| beat + pos as f64 * bpm / (60.0 * sample_rate)),
        playing: transport.playing,
    }
}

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
    pub quality_hi: bool,
    /// ULTRA (Wave 5): HI with its REV 1 filter path held at four times the host's rate
    /// (`ms20::Voice::set_ultra`). Implies HI.
    pub ultra: bool,
    /// The MACROs' pull on each knob (a share of its travel, [`crate::macros::add_offsets`]),
    /// added to the LFOs' wherever the knobs are read.
    pub macro_offs: [f32; LfoModTarget::COUNT],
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
        p.eg1.release = ev(
            tapers.eg1_release,
            self.eg1_release,
            LfoModTarget::Eg1Release,
        );
        p.eg2.hold = tapers.eval_norm(tapers.eg2_hold, f64::from(self.eg2_hold.clamp(0.0, 1.0)));
        p.eg2.attack = ev(tapers.eg2_attack, self.eg2_attack, LfoModTarget::Eg2Attack);
        p.eg2.decay = ev(tapers.eg2_decay, self.eg2_decay, LfoModTarget::Eg2Decay);
        p.eg2.sustain = ev(
            tapers.eg2_sustain,
            self.eg2_sustain,
            LfoModTarget::Eg2Sustain,
        );
        p.eg2.release = ev(
            tapers.eg2_release,
            self.eg2_release,
            LfoModTarget::Eg2Release,
        );
        p.volume = ev(tapers.volume, self.volume, LfoModTarget::Volume);
        p.esp_gain = tapers.eval_norm(tapers.esp_gain, f64::from(self.esp_level.clamp(0.0, 1.0)));
        p.esp_low_cut =
            tapers.eval_norm(tapers.esp_low_cut, f64::from(self.esp_low.clamp(0.0, 1.0)));
        p.esp_high_cut = tapers.eval_norm(
            tapers.esp_high_cut,
            f64::from(self.esp_high.clamp(0.0, 1.0)),
        );
        p.esp_cv_adjust = tapers.eval_norm(tapers.esp_cv, f64::from(self.esp_cv.clamp(0.0, 1.0)));
        p.esp_threshold = tapers.eval_norm(tapers.esp_thr, f64::from(self.esp_thr.clamp(0.0, 1.0)));
        p
    }
}

/// Voices a pair holds: a primary voice `k` and its DOUBLE twin `k + MAX_PRIMARY_VOICES`, played
/// by the same thread (plugin-kit-pool plays at most 16 voices in a run; IF-20 has 20).
pub const PAIRS: usize = MAX_PRIMARY_VOICES;

/// One voice's audio: the MS-20 voice and everything its rendering needs for a span, written by
/// the audio thread before the span is played (on it or on one of plugin-kit-pool's workers).
struct Voicing {
    voice: Voice,
    character: Character,
    /// Whether it renders this span.
    playing: bool,
    held: bool,
    active: bool,
    /// Voice 0 renders on idle so that the MG LED keeps pulsing.
    keep_awake: bool,
    env_bright: f32,
    /// The panel it is set to before the span, and its patchbay inputs from the LFOs.
    panel: Panel,
    cutoff_offsets: [f32; 2],
    ext_mask: u32,
    ext_volts: [f64; InJack::COUNT],
    /// DOUBLE's half detune, cents.
    dbl_cents: f64,
    /// The note's velocity on its level (1.0: ignored).
    level: f32,
    /// Pitch bend (semitones) and the MS-20 wheel's MIDI share (0..1) for the span.
    bend_st: f64,
    wheel: f64,
    /// Scratch mono output for one span (up to `MAX_SUB_BLOCK` samples).
    buf: [f32; MAX_SUB_BLOCK],
}

impl Voicing {
    fn new(voice: Voice, idx: usize) -> Self {
        let voice_offset = (idx as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let seed = 0x1F20_2026_0000_0001_u64.wrapping_add(voice_offset);
        let panel = *voice.panel();
        Self {
            voice,
            character: Character::new(seed),
            playing: false,
            held: false,
            active: false,
            keep_awake: idx == 0,
            env_bright: 0.0,
            panel,
            cutoff_offsets: [0.; 2],
            ext_mask: 0,
            ext_volts: [0.0; InJack::COUNT],
            dbl_cents: 0.0,
            level: 1.0,
            bend_st: 0.0,
            wheel: 0.0,
            buf: [0.0; MAX_SUB_BLOCK],
        }
    }

    /// Plays one span into `buf[..run.len]`.
    fn render(&mut self, run: &Span) {
        let _ = self.voice.set_panel_realtime(&self.panel);
        self.voice
            .set_external_inputs(self.ext_mask, self.ext_volts);
        self.voice.set_switches(run.sync, run.fm, run.ftype);
        self.voice.set_trig_sw(run.trig_sw);
        self.voice.set_drive_db(run.drive_db);
        self.voice.set_midi_controllers(self.bend_st, self.wheel);
        let len = run.len.min(MAX_SUB_BLOCK);
        // Keep drift updates and idle checks on the host block's control grid, with partial
        // chunks at note boundaries and at the end of the block.
        let mut off = 0usize;
        while off < len {
            let to_tick = CTRL_SUB_BLOCK - (run.pos + off) % CTRL_SUB_BLOCK;
            let chunk = (len - off).min(to_tick);
            let (ent_cents, ent_cutoff) =
                self.character
                    .advance(chunk as u32, run.entropy, run.sample_rate);
            self.voice
                .set_voice_detune_cents(ent_cents + self.dbl_cents);
            let _ = self.voice.set_voice_cutoff_offset(ent_cutoff);
            let stay_active = self.step_chunk(off, chunk, run);
            off += chunk;
            if !stay_active && !self.keep_awake {
                self.buf[off..len].fill(0.0);
                break;
            }
        }
    }

    #[inline]
    fn step_chunk(&mut self, offset: usize, chunk_len: usize, run: &Span) -> bool {
        let mut peak = 0.0_f64;
        let level = f64::from(self.level);
        for i in 0..chunk_len {
            let ext_v = f64::from(run.ext(offset + i)) * 2.0;
            let y = self.voice.step_with_ext(ext_v).unwrap_or(0.0);
            let yf = if y.is_finite() {
                (y * OUT_GAIN * level) as f32
            } else {
                0.0
            };
            self.buf[offset + i] = yf;
            if y.is_finite() {
                peak = peak.max(y.abs());
            }
        }
        let eg = self.voice.eg2_vca_now();
        let target_b = (eg / 5.0).max(peak * 0.45).clamp(0.0, 1.0) as f32;
        self.env_bright += (target_b - self.env_bright) * 0.35;
        if !self.held && !self.voice.is_audible() && self.env_bright < 0.005 {
            self.active = false;
            self.env_bright = 0.0;
            false
        } else {
            true
        }
    }
}

/// A primary voice and its DOUBLE twin, as plugin-kit-pool's workers play them.
pub struct Pair {
    v: [Voicing; 2],
}

impl std::fmt::Debug for Pair {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pair").finish_non_exhaustive()
    }
}

impl Play for Pair {
    type Run = Span;

    fn play(&mut self, run: &Span) {
        if STALL_WORKER_US.load(Ordering::Relaxed) != 0
            && std::thread::current()
                .name()
                .is_some_and(|n| n.contains("-voices-"))
        {
            let us = STALL_WORKER_US.swap(0, Ordering::Relaxed);
            std::thread::sleep(Duration::from_micros(us));
        }
        for v in &mut self.v {
            if v.playing {
                v.render(run);
            }
        }
    }
}

/// What a span tells every voice: where it starts in the host block, how long it is, the
/// shared settings and the side chain's samples.
#[derive(Clone, Copy, Debug)]
pub struct Span {
    pos: usize,
    len: usize,
    entropy: f64,
    sample_rate: f64,
    drive_db: f64,
    sync: bool,
    fm: bool,
    ftype: bool,
    trig_sw: bool,
    ext_len: usize,
    ext: [f32; MAX_SUB_BLOCK],
}

impl Default for Span {
    fn default() -> Self {
        Self {
            pos: 0,
            len: 0,
            entropy: 0.0,
            sample_rate: 48_000.0,
            drive_db: 0.0,
            sync: false,
            fm: false,
            ftype: false,
            trig_sw: false,
            ext_len: 0,
            ext: [0.0; MAX_SUB_BLOCK],
        }
    }
}

impl Span {
    #[inline]
    fn ext(&self, i: usize) -> f32 {
        if i < self.ext_len {
            self.ext[i]
        } else {
            0.0
        }
    }
}

/// Words a span takes: six, and the side chain's samples two to a word.
const SPAN_HEAD: usize = 6;

impl Run for Span {
    const WORDS: usize = SPAN_HEAD + MAX_SUB_BLOCK / 2;

    fn put(&self, words: &mut [u64]) -> usize {
        let flags = u64::from(self.sync)
            | u64::from(self.fm) << 1
            | u64::from(self.ftype) << 2
            | u64::from(self.trig_sw) << 3;
        let ext_len = self.ext_len.min(MAX_SUB_BLOCK);
        words[0] = self.pos as u64 | (self.len as u64) << 32;
        words[1] = self.entropy.to_bits();
        words[2] = self.sample_rate.to_bits();
        words[3] = self.drive_db.to_bits();
        words[4] = flags;
        words[5] = ext_len as u64;
        let pairs = ext_len.div_ceil(2);
        for (k, w) in words[SPAN_HEAD..SPAN_HEAD + pairs].iter_mut().enumerate() {
            let a = self.ext[2 * k].to_bits();
            let b = self.ext.get(2 * k + 1).map_or(0, |x| x.to_bits());
            *w = u64::from(a) | u64::from(b) << 32;
        }
        SPAN_HEAD + pairs
    }

    fn get(&mut self, words: &[u64]) {
        let w = |i: usize| words.get(i).copied().unwrap_or(0);
        self.pos = (w(0) & 0xffff_ffff) as usize;
        self.len = (w(0) >> 32) as usize;
        self.entropy = f64::from_bits(w(1));
        self.sample_rate = f64::from_bits(w(2));
        self.drive_db = f64::from_bits(w(3));
        let flags = w(4);
        self.sync = flags & 1 != 0;
        self.fm = flags & 2 != 0;
        self.ftype = flags & 4 != 0;
        self.trig_sw = flags & 8 != 0;
        self.ext_len = (w(5) as usize).min(MAX_SUB_BLOCK);
        for k in 0..self.ext_len.div_ceil(2) {
            let x = w(SPAN_HEAD + k);
            self.ext[2 * k] = f32::from_bits(x as u32);
            if 2 * k + 1 < MAX_SUB_BLOCK {
                self.ext[2 * k + 1] = f32::from_bits((x >> 32) as u32);
            }
        }
    }
}

/// One voice slot's bookkeeping, the engine's own (0..10 primary, 10..20 DOUBLE twins).
#[derive(Clone, Copy, Debug)]
struct SlotMeta {
    held: bool,
    midi_note: u8,
    channel: u8,
    order: u64,
    released_order: u64,
    pan_l: f32,
    pan_r: f32,
    target_l: f32,
    target_r: f32,
    pan_pos: f32,
    target_pos: f32,
    /// The note's velocity through CURVE and FLOOR.
    vel: f32,
    /// Its note's own expression, glided ([`EXPRESSION_GLIDE`]).
    expr: NoteExpression,
}

impl Default for SlotMeta {
    fn default() -> Self {
        Self {
            held: false,
            midi_note: 60,
            channel: 0,
            order: 0,
            released_order: 0,
            pan_l: 1.0,
            pan_r: 1.0,
            target_l: 1.0,
            target_r: 1.0,
            pan_pos: 0.0,
            target_pos: 0.0,
            vel: 1.0,
            expr: NoteExpression::default(),
        }
    }
}

/// How long a voice's own expression takes to follow its note's, s (a controller's steps a few
/// milliseconds apart are not heard as steps; the CA-72's `EXPRESSION_GLIDE`).
pub const EXPRESSION_GLIDE: f64 = 0.004;

/// What the plug-in hands the engine of MIDI expression for a block: each note's own
/// ([`Expressions`]), the routing from the parameters, and the shared pitch bend (semitones),
/// wheel (0..1), pressure (0..1) and timbre (-1..1), smoothed.
#[derive(Clone, Copy, Debug)]
pub struct ExpressionFrame<'a> {
    pub notes: &'a Expressions,
    pub routing: Routing,
    pub bend_st: f64,
    pub wheel: f32,
    pub pressure: f32,
    pub timbre: f32,
}

/// Locks a pair (never contended outside a run; a pair a panicking worker left poisoned is
/// still used).
fn lock(p: &Shared<Pair>) -> std::sync::MutexGuard<'_, Pair> {
    p.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The pair if no worker holds it (one still playing a run past its deadline does), never
/// waiting: the audio thread's way to it during a span.
fn try_lock(p: &Shared<Pair>) -> Option<std::sync::MutexGuard<'_, Pair>> {
    match p.try_lock() {
        Ok(g) => Some(g),
        Err(TryLockError::Poisoned(e)) => Some(e.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

/// A note event for a voice whose pair a late worker held when it came: kept, in order, and
/// applied when the pair is free (before the voice plays again), never waited for.
#[derive(Clone, Copy, Debug)]
enum VoiceOp {
    Trigger {
        note: u8,
        level: f32,
        retrigger: bool,
        from_legato: bool,
    },
    Release,
    Reset,
}

/// Note events one voice may have waiting; a longer run keeps only its newest.
const VOICE_OPS: usize = 8;

impl VoiceOp {
    fn apply(self, v: &mut Voicing) {
        match self {
            VoiceOp::Trigger {
                note,
                level,
                retrigger,
                from_legato,
            } => {
                v.active = true;
                v.held = true;
                v.level = level;
                if from_legato && !retrigger {
                    v.voice.hold_midi_at(note);
                } else {
                    if retrigger && v.voice.key_held() {
                        v.voice.reset_for_note(true);
                    }
                    v.voice.note_on(note);
                }
            }
            VoiceOp::Release => {
                v.held = false;
                v.voice.note_off();
            }
            VoiceOp::Reset => {
                v.held = false;
                v.active = false;
                v.env_bright = 0.0;
                v.buf.fill(0.0);
                v.voice.silence_and_reset();
            }
        }
    }
}

/// Telemetry returned by `PolyEngine::process` for lock-free UI publication.
#[derive(Clone, Copy, Debug, Default)]
pub struct EngineTelemetry {
    pub mg_led: f32,
    pub cutoff_offsets: [f32; 2],
    pub eg_led: f32,
    pub eg1: f32,
    pub gate: bool,
    pub peak_led: f32,
    pub esp_trig_led: f32,
    pub auto_gain_db: f32,
    pub voice_dots: [(f32, f32); MAX_TOTAL_VOICES],
}

pub struct PolyEngine {
    pairs: Vec<Shared<Pair>>,
    meta: [SlotMeta; MAX_TOTAL_VOICES],
    // plugin-kit-pool's workers (K-POOL): the crew plans them for the pairs, the helper thread
    // starts and stops them, the audio thread asks and lets go (`Crew::follow`).
    helper: Option<Helper>,
    pool: Option<Pool<Pair>>,
    crew: Arc<Crew<Pair>>,
    ask: Ask,
    generation: u64,
    /// The present host block's deadline for the voices' runs (`None` offline: all waited
    /// for).
    deadline: Option<Instant>,
    /// What [`Self::telemetry`] showed last (kept for a voice a late worker holds).
    last_telemetry: EngineTelemetry,
    /// Pair runs not heard so far: a worker past the deadline, or the pair still held by one.
    late: u64,
    /// Each voice's note events waiting for its pair (a late worker held it when they came).
    ops: [[Option<VoiceOp>; VOICE_OPS]; MAX_TOTAL_VOICES],
    ops_len: [usize; MAX_TOTAL_VOICES],
    /// The patch cables, and each pair still to be given them (a late worker held it).
    patch: PatchMatrix,
    patch_due: [bool; PAIRS],
    tapers: TaperTable,
    sample_rate: f64,
    // Held key stack for MONO / UNISON note priority (and each key's channel)
    held_keys: [u8; HELD_CAP],
    held_ch: [u8; HELD_CAP],
    held_len: usize,
    current_mono_note: Option<(u8, u8)>,
    order_counter: u64,
    // Mode tracking to cleanly release extra voices on mode change
    last_poly: bool,
    last_unison: bool,
    last_doubled: bool,
    // Smoothed auto-gain multiplier & dB readout
    auto_gain_lin: f64,
    auto_gain_db_now: f32,
    // Built-in CA-72 4-LFO bank & arp-contour stage
    pub lfos: LfoBank,
    pub arp: ArpStage,
    arp_out_buf: Vec<ArpNoteEvent>,
    span: Span,
    quality: VoiceQuality,
    ultra: bool,
}

impl std::fmt::Debug for PolyEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PolyEngine")
            .field("sample_rate", &self.sample_rate)
            .finish_non_exhaustive()
    }
}

impl Drop for PolyEngine {
    fn drop(&mut self) {
        // The helper first (it may be starting a pool), then the pool's workers, then the plan.
        drop(self.helper.take());
        drop(self.pool.take());
        self.crew.clear();
    }
}

impl PolyEngine {
    /// The engine at `sample_rate` for host blocks of up to `max_block` samples (its workers
    /// are made audio threads for blocks of that period). Not on the audio thread.
    pub fn new(
        initial_panel: &Panel,
        cal: &Calibration,
        sample_rate: f64,
        max_block: usize,
    ) -> Result<Self, String> {
        let mut base = Voice::new_poly(initial_panel, cal, sample_rate)?;
        base.set_quality(VoiceQuality::Lo);
        base.set_rev2_level_match(true);

        let mut voicings: Vec<Voicing> = (0..MAX_TOTAL_VOICES)
            .map(|i| {
                let mut v = base.clone();
                let seed = 0x517C_C1B7_2722_0A95_u64.wrapping_mul(i as u64 + 1);
                v.reseed_noise(seed);
                Voicing::new(v, i)
            })
            .collect();
        // Keep Voice 0 awake briefly so initial MG LED pulses immediately on idle
        voicings[0].active = true;
        let twins = voicings.split_off(MAX_PRIMARY_VOICES);
        let pairs: Vec<Shared<Pair>> = voicings
            .into_iter()
            .zip(twins)
            .map(|(a, b)| Arc::new(Mutex::new(Pair { v: [a, b] })))
            .collect();

        let crew = Arc::new(Crew::new(&BUDGET, "if20"));
        let period = Duration::from_secs_f64(max_block.max(1) as f64 / sample_rate.max(1.0));
        let generation = crew.plan(&pairs, AUTO, Threads::Audio(period));
        let c = Arc::clone(&crew);
        let helper = Helper::start("if20-helper", &BUDGET, move |asks, stopping| {
            if asks & SERVE != 0 && !stopping.now() {
                c.serve();
            }
        })
        .ok();

        Ok(Self {
            pairs,
            meta: [SlotMeta::default(); MAX_TOTAL_VOICES],
            helper,
            pool: None,
            crew,
            ask: Ask::Not,
            generation,
            deadline: None,
            last_telemetry: EngineTelemetry::default(),
            late: 0,
            ops: [[None; VOICE_OPS]; MAX_TOTAL_VOICES],
            ops_len: [0; MAX_TOTAL_VOICES],
            patch: PatchMatrix::default(),
            patch_due: [false; PAIRS],
            tapers: TaperTable::new(cal),
            sample_rate,
            held_keys: [0; HELD_CAP],
            held_ch: [0; HELD_CAP],
            held_len: 0,
            current_mono_note: None,
            order_counter: 1,
            last_poly: true,
            last_unison: false,
            last_doubled: false,
            auto_gain_lin: 1.0,
            auto_gain_db_now: 0.0,
            lfos: LfoBank::new(sample_rate),
            arp: ArpStage::new(sample_rate as f32),
            arp_out_buf: Vec::with_capacity(1024),
            span: Span::default(),
            quality: VoiceQuality::Lo,
            ultra: false,
        })
    }

    /// Runs `f` on voice `idx` (0..20).
    fn with_voice<R>(&self, idx: usize, f: impl FnOnce(&mut Voicing) -> R) -> R {
        let mut p = lock(&self.pairs[idx % PAIRS]);
        f(&mut p.v[idx / PAIRS])
    }

    /// The patch cables for every voice: a pair a late worker holds takes them as soon as it is
    /// free, before it plays again (never waited for).
    pub fn set_patch(&mut self, patch: PatchMatrix) {
        self.patch = patch;
        self.patch_due = [true; PAIRS];
        self.settle_pending();
    }

    /// Note events and patch cables kept for pairs a late worker held, applied to each pair
    /// now free. Allocates nothing; never waits.
    fn settle_pending(&mut self) {
        for k in 0..PAIRS {
            let due = self.patch_due[k] || self.ops_len[k] > 0 || self.ops_len[k + PAIRS] > 0;
            if !due {
                continue;
            }
            let Some(mut p) = try_lock(&self.pairs[k]) else {
                continue;
            };
            if self.patch_due[k] {
                for v in &mut p.v {
                    v.voice.set_patch(self.patch);
                }
                self.patch_due[k] = false;
            }
            for half in 0..2 {
                let idx = k + half * PAIRS;
                for op in self.ops[idx][..self.ops_len[idx]].iter_mut() {
                    if let Some(op) = op.take() {
                        op.apply(&mut p.v[half]);
                    }
                }
                self.ops_len[idx] = 0;
            }
        }
    }

    /// Applies `op` to voice `idx` now if its pair is free (after any it already has waiting),
    /// or keeps it for when it is.
    fn voice_op(&mut self, idx: usize, op: VoiceOp) {
        let k = idx % PAIRS;
        if let Some(mut p) = try_lock(&self.pairs[k]) {
            let v = &mut p.v[idx / PAIRS];
            for waiting in self.ops[idx][..self.ops_len[idx]].iter_mut() {
                if let Some(w) = waiting.take() {
                    w.apply(v);
                }
            }
            self.ops_len[idx] = 0;
            op.apply(v);
            return;
        }
        let n = self.ops_len[idx];
        if n == VOICE_OPS {
            // (A run of note events longer than a late worker's hold: the newest decides.)
            self.ops[idx] = [None; VOICE_OPS];
            self.ops[idx][0] = Some(op);
            self.ops_len[idx] = 1;
        } else {
            self.ops[idx][n] = Some(op);
            self.ops_len[idx] = n + 1;
        }
    }

    /// Swaps one prepared EG2 HOLD set when all voice pairs are free. A late worker can
    /// hold a pair past the deadline, so leave the set ready for another block in that case.
    /// Each swapped slot holds its old table for the worker to drop.
    pub fn try_swap_eg2_hold(&mut self, preps: &mut [Option<PreparedHold>], hold: f64) -> bool {
        let mut pairs: [_; PAIRS] = std::array::from_fn(|k| try_lock(&self.pairs[k]));
        if pairs.iter().any(Option::is_none) {
            return false;
        }
        for (idx, slot) in preps.iter_mut().enumerate().take(MAX_TOTAL_VOICES) {
            if let Some(prep) = slot.take() {
                let pair = pairs[idx % PAIRS].as_mut().expect("all pairs are locked");
                *slot = Some(match pair.v[idx / PAIRS].voice.swap_eg2_hold(prep, hold) {
                    Ok(old) => old,
                    Err((unused, _)) => unused,
                });
            }
        }
        true
    }

    /// The HOLD (0..1) voice `idx`'s EG2 tables were prepared for.
    pub fn table_hold(&self, idx: usize) -> f64 {
        self.with_voice(idx, |v| v.voice.eg2_table_hold())
    }

    pub fn tapers(&self) -> &TaperTable {
        &self.tapers
    }

    pub fn all_notes_off(&mut self) {
        self.held_len = 0;
        self.current_mono_note = None;
        for idx in 0..MAX_TOTAL_VOICES {
            self.meta[idx].held = false;
            self.voice_op(idx, VoiceOp::Release);
        }
    }

    /// Immediately silences and resets all voices, envelopes, filter states, and arpeggiator
    /// state (real-time safe, zero allocations). Used on preset switches and host resets.
    pub fn silence_and_reset(&mut self) {
        self.held_len = 0;
        self.current_mono_note = None;
        self.arp.reset();
        for idx in 0..MAX_TOTAL_VOICES {
            self.meta[idx].held = false;
            self.ops[idx] = [None; VOICE_OPS];
            self.ops_len[idx] = 0;
            self.voice_op(idx, VoiceOp::Reset);
        }
    }

    /// Whether voice `idx` is currently active (waits for its pair: for tests, not the audio
    /// thread).
    pub fn voice_active(&self, idx: usize) -> bool {
        self.with_voice(idx, |v| v.active)
    }

    /// Number of voices currently active (`active == true`), for tests.
    pub fn active_voices(&self) -> usize {
        (0..MAX_TOTAL_VOICES)
            .filter(|&i| self.voice_active(i))
            .count()
    }

    /// Whether voice `idx` holds its key (its circuit's gate), for tests and the editor.
    pub fn key_held(&self, idx: usize) -> bool {
        self.with_voice(idx, |v| v.voice.key_held())
    }

    fn next_order(&mut self) -> u64 {
        self.order_counter += 1;
        self.order_counter
    }

    fn pick_priority(&self, prio: NotePriority) -> Option<(u8, u8)> {
        if self.held_len == 0 {
            return None;
        }
        let keys = &self.held_keys[..self.held_len];
        let at = match prio {
            NotePriority::Low => (0..self.held_len).min_by_key(|&i| keys[i]),
            NotePriority::High => (0..self.held_len).max_by_key(|&i| keys[i]),
            NotePriority::Last => Some(self.held_len - 1),
        }?;
        Some((self.held_keys[at], self.held_ch[at]))
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_slot(
        &mut self,
        idx: usize,
        note: u8,
        channel: u8,
        vel: Option<f32>,
        retrigger: bool,
        from_legato: bool,
        expr: &ExpressionFrame<'_>,
    ) {
        let ord = self.next_order();
        let m = &mut self.meta[idx];
        m.held = true;
        m.midi_note = note;
        m.channel = channel;
        m.order = ord;
        if let Some(vel) = vel {
            m.vel = expr.routing.velocity.at(vel);
        }
        // A new note's own expression from where its note is now (MPE sends it before the
        // note): no glide from the last note's.
        m.expr = expr.notes.of(channel, note);
        let level = expr.routing.level(m.vel);
        self.voice_op(
            idx,
            VoiceOp::Trigger {
                note,
                level,
                retrigger,
                from_legato,
            },
        );
    }

    fn release_slot(&mut self, idx: usize) {
        let ord = self.next_order();
        let m = &mut self.meta[idx];
        m.held = false;
        m.released_order = ord;
        self.voice_op(idx, VoiceOp::Release);
    }

    /// Whether voice `idx` sounds. One a late worker still holds, or with note events waiting,
    /// counts as sounding (never waited for, never taken as idle).
    fn slot_active(&self, idx: usize) -> bool {
        self.ops_len[idx] > 0
            || try_lock(&self.pairs[idx % PAIRS]).is_none_or(|p| p.v[idx / PAIRS].active)
    }

    /// Note events and patch-cable changes still waiting for pairs a late worker held.
    pub fn pending(&self) -> usize {
        self.ops_len.iter().sum::<usize>() + self.patch_due.iter().filter(|&&d| d).count()
    }

    /// Pair runs not heard so far (a worker past the block's deadline, or still holding the
    /// pair).
    pub fn late_runs(&self) -> u64 {
        self.late
    }

    fn handle_note_on(
        &mut self,
        ev: &ArpNoteEvent,
        cf: &ControlFrame,
        lfo_settings: &[LfoSettings; LFOS],
        expr: &ExpressionFrame<'_>,
    ) {
        let (note, channel, vel) = (ev.note, ev.channel, ev.velocity);
        let is_unison = cf.unison;
        let is_poly = cf.poly && !cf.unison;
        let n_voices = cf.voices.clamp(2, MAX_PRIMARY_VOICES);
        let any_held_before = self.meta[..MAX_PRIMARY_VOICES].iter().any(|s| s.held);

        if !is_poly {
            // MONO or UNISON
            self.forget_key(note, channel);
            if self.held_len < HELD_CAP {
                self.held_keys[self.held_len] = note;
                self.held_ch[self.held_len] = channel;
                self.held_len += 1;
            } else {
                self.held_keys[HELD_CAP - 1] = note;
                self.held_ch[HELD_CAP - 1] = channel;
            }
            let (target, target_ch) = self.pick_priority(cf.priority).unwrap_or((note, channel));
            let was_sounding = self.current_mono_note.is_some();
            let note_changed = self.current_mono_note != Some((target, target_ch));
            self.current_mono_note = Some((target, target_ch));
            let vel = (target == note && target_ch == channel).then_some(vel);

            if !was_sounding || note_changed || cf.retrigger {
                let count = if is_unison { n_voices } else { 1 };
                let restart_shared = !was_sounding || cf.retrigger;
                for k in 0..count {
                    self.trigger_slot(k, target, target_ch, vel, cf.retrigger, was_sounding, expr);
                    self.lfos
                        .note_on(Some(k), lfo_settings, k == 0 && restart_shared);
                    if cf.doubled {
                        self.trigger_slot(
                            MAX_PRIMARY_VOICES + k,
                            target,
                            target_ch,
                            vel,
                            cf.retrigger,
                            was_sounding,
                            expr,
                        );
                        self.lfos
                            .note_on(Some(MAX_PRIMARY_VOICES + k), lfo_settings, false);
                    }
                }
            }
            return;
        }

        // POLY mode: pick voice slot in 0..n_voices
        // 1. Reuse voice already on this note if free/releasing
        let chosen = (0..n_voices)
            .find(|&i| self.meta[i].midi_note == note && !self.meta[i].held)
            // 2. Otherwise pick completely idle voice
            .or_else(|| (0..n_voices).find(|&i| !self.meta[i].held && !self.slot_active(i)))
            // 3. Otherwise steal the oldest released voice
            .or_else(|| {
                (0..n_voices)
                    .filter(|&i| !self.meta[i].held)
                    .min_by_key(|&i| self.meta[i].released_order)
            })
            // 4. Otherwise steal the oldest held voice
            .unwrap_or_else(|| {
                (0..n_voices)
                    .min_by_key(|&i| self.meta[i].order)
                    .unwrap_or(0)
            });

        let restart_shared = !any_held_before || cf.retrigger;
        self.trigger_slot(chosen, note, channel, Some(vel), true, false, expr);
        self.lfos
            .note_on(Some(chosen), lfo_settings, restart_shared);
        if cf.doubled {
            let twin = MAX_PRIMARY_VOICES + chosen;
            self.trigger_slot(twin, note, channel, Some(vel), true, false, expr);
            self.lfos.note_on(Some(twin), lfo_settings, false);
        }
    }

    /// Takes `(note, channel)` off the held-key stack (MONO and UNISON): a key is its note on
    /// its channel, so two MPE member channels on one pitch are two keys.
    fn forget_key(&mut self, note: u8, channel: u8) {
        let held = self.held_len;
        if let Some(pos) =
            (0..held).find(|&i| self.held_keys[i] == note && self.held_ch[i] == channel)
        {
            self.held_keys.copy_within(pos + 1..held, pos);
            self.held_ch.copy_within(pos + 1..held, pos);
            self.held_len -= 1;
        }
    }

    fn handle_note_off(
        &mut self,
        note: u8,
        channel: u8,
        cf: &ControlFrame,
        expr: &ExpressionFrame<'_>,
    ) {
        let is_unison = cf.unison;
        let is_poly = cf.poly && !cf.unison;
        let n_voices = cf.voices.clamp(2, MAX_PRIMARY_VOICES);

        if !is_poly {
            self.forget_key(note, channel);
            let count = if is_unison { n_voices } else { 1 };
            if let Some((next_note, next_ch)) = self.pick_priority(cf.priority) {
                if self.current_mono_note != Some((next_note, next_ch)) {
                    self.current_mono_note = Some((next_note, next_ch));
                    for k in 0..count {
                        self.trigger_slot(k, next_note, next_ch, None, false, true, expr);
                        if cf.doubled {
                            self.trigger_slot(
                                MAX_PRIMARY_VOICES + k,
                                next_note,
                                next_ch,
                                None,
                                false,
                                true,
                                expr,
                            );
                        }
                    }
                }
            } else {
                self.current_mono_note = None;
                for k in 0..MAX_PRIMARY_VOICES {
                    if self.meta[k].held {
                        self.release_slot(k);
                    }
                    if self.meta[MAX_PRIMARY_VOICES + k].held {
                        self.release_slot(MAX_PRIMARY_VOICES + k);
                    }
                }
            }
            return;
        }

        // POLY mode: release the held slot(s) of this note on this channel only (another MPE
        // member channel on the same pitch keeps sounding).
        for k in 0..MAX_PRIMARY_VOICES {
            let m = &self.meta[k];
            if m.held && m.midi_note == note && m.channel == channel {
                self.release_slot(k);
                if self.meta[MAX_PRIMARY_VOICES + k].held {
                    self.release_slot(MAX_PRIMARY_VOICES + k);
                }
            }
        }
    }

    /// Processes a full audio block through:
    /// 1. Native `arp-contour` Arpeggiator (`ArpStage`),
    /// 2. CA-72 4-LFO bank (`LfoBank`),
    /// 3. Up to 20 MS-20 circuit voices with `ENTROPY` + `DRIVE` + post-VCA REV 1/2 level match
    ///    and each note's own MIDI expression (MPE, polyphonic aftertouch, velocity),
    /// 4. `plugin-kit-stereo` constant-power `SCATTER`/`DOUBLE` panning with 10 ms glide,
    /// 5. Calibrated `AUTO GAIN` + master `LEVEL`.
    ///
    /// The voices of a span are played on plugin-kit-pool's workers when the pool has started
    /// them (more than one pair sounding), else on this thread; here every voice is waited for
    /// (no deadline: the plug-in's own blocks have one in real time).
    ///
    /// One host block in one call: [`Self::begin_block`], [`Self::process_chunk`],
    /// [`Self::end_block`] and [`Self::telemetry`]. The plug-in calls those itself, a chunk per
    /// control period, for sample-accurate automation.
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
        expr: &ExpressionFrame<'_>,
        ext_in: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> EngineTelemetry {
        self.begin_block(cf.poly || cf.unison || cf.doubled, None);
        self.process_chunk(
            cf,
            arp_params,
            arp_in,
            transport,
            lfo_settings,
            lfo_routing,
            lfo_scope,
            expr,
            ext_in,
            out_l,
            out_r,
        );
        self.end_block();
        self.telemetry()
    }

    /// A host block begins: plugin-kit-pool's workers are asked for while more than one pair
    /// can sound (K-POOL), and let go when not (the helper thread starts and stops them).
    /// `wide`: POLY, UNISON or DOUBLE on. `deadline`: when the voices' runs are due, a share
    /// ([`DEADLINE`]) of the block's period from its start (the CA-72's); runs past it are
    /// still shared until the period's end (the pool's grace), then played here or, a worker
    /// still holding the pair, silent for the run. `None` (offline): every voice waited for.
    pub fn begin_block(&mut self, wide: bool, deadline: Option<Instant>) {
        let want = if wide { PAIRS - 1 } else { 0 };
        if self
            .crew
            .follow(want, self.generation, &mut self.pool, &mut self.ask)
        {
            if let Some(h) = &self.helper {
                h.ask(SERVE);
            }
        }
        self.deadline = deadline;
        if let Some(pool) = self.pool.as_mut() {
            let now = Instant::now();
            let grace = deadline.map(|d| now + d.saturating_duration_since(now).div_f64(DEADLINE));
            pool.block(grace);
        }
    }

    /// Whether every voice has taken ULTRA (`ControlFrame::ultra`).
    pub fn ultra(&self) -> bool {
        self.ultra
    }

    /// Whether every voice renders HI (or ULTRA) rather than LO.
    pub fn quality_hi(&self) -> bool {
        self.quality == VoiceQuality::Hi
    }

    /// The host block is over: the workers park as they finish.
    pub fn end_block(&mut self) {
        if let Some(pool) = self.pool.as_ref() {
            pool.rest();
        }
    }

    /// Renders `out_l.len()` samples (a control chunk of the host block, between
    /// [`Self::begin_block`] and [`Self::end_block`]), `arp_in`'s offsets from its start.
    #[allow(clippy::too_many_arguments)]
    pub fn process_chunk(
        &mut self,
        cf: &ControlFrame,
        arp_params: &ArpParamsValues,
        arp_in: &[ArpInputEvent],
        transport: ArpTransport,
        lfo_settings: &[LfoSettings; LFOS],
        lfo_routing: &LfoRouting,
        lfo_scope: &LfoScope,
        expr: &ExpressionFrame<'_>,
        ext_in: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let frames = out_l.len().min(out_r.len());
        let target_quality = if cf.quality_hi || cf.ultra {
            VoiceQuality::Hi
        } else {
            VoiceQuality::Lo
        };
        if target_quality != self.quality || cf.ultra != self.ultra {
            // (A pair a late worker still holds is switched at a later chunk.)
            let mut every = true;
            for p in &self.pairs {
                match try_lock(p) {
                    Some(mut p) => {
                        for v in &mut p.v {
                            v.voice.set_quality(target_quality);
                            v.voice.set_ultra(cf.ultra);
                        }
                    }
                    None => every = false,
                }
            }
            if every {
                self.quality = target_quality;
                self.ultra = cf.ultra;
            }
        }

        // Handle mode switches cleanly so no orphaned voices linger
        if cf.poly != self.last_poly
            || cf.unison != self.last_unison
            || cf.doubled != self.last_doubled
        {
            if !cf.doubled && self.last_doubled {
                for k in MAX_PRIMARY_VOICES..MAX_TOTAL_VOICES {
                    if self.meta[k].held {
                        self.release_slot(k);
                    }
                }
            }
            if !cf.poly && !cf.unison && (self.last_poly || self.last_unison) {
                for k in 1..MAX_PRIMARY_VOICES {
                    if self.meta[k].held {
                        self.release_slot(k);
                    }
                    if self.meta[MAX_PRIMARY_VOICES + k].held {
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
        let lfo_active = lfo_routing.any();
        let glide_k = glide_share(self.sample_rate) as f32;
        let ag_alpha = 1.0 - (-1.0 / (0.020 * self.sample_rate)).exp();
        let routing = expr.routing;

        let mut pos = 0usize;
        let mut active_list = [0usize; MAX_TOTAL_VOICES];
        let mut pair_list = [0usize; PAIRS];

        while pos < frames {
            let (due, sub_end) =
                plan_render_span(pos, frames, &self.arp_out_buf[ev_idx..], lfo_active);
            for i in ev_idx..ev_idx + due {
                let ev = self.arp_out_buf[i];
                if ev.on {
                    self.handle_note_on(&ev, cf, lfo_settings, expr);
                } else {
                    self.handle_note_off(ev.note, ev.channel, cf, expr);
                }
            }
            ev_idx += due;
            let sub_len = sub_end - pos;
            // What waited for a pair a late worker held, now that it may be free.
            self.settle_pending();

            // Advance 4-LFO bank & publish 60 FPS oscilloscope scope
            let lfo_tr = lfo_transport_at(transport, pos, self.sample_rate);
            self.lfos
                .process(lfo_settings, lfo_tr, sub_len, Some(lfo_scope));

            // Shared LFO offsets (used for output-panel knobs and shared-mode LFOs)
            // (The MACROs' pull first: every knob read below hears it.)
            let mut shared_offs = cf.macro_offs;
            if lfo_active {
                self.lfos
                    .add_target_offsets(lfo_routing, lfo_settings, None, &mut shared_offs);
            }

            let eff_entropy = f64::from(apply_offset(
                cf.entropy,
                shared_offs[LfoModTarget::Entropy.index()],
            ));
            let eff_spread = f64::from(apply_offset(
                cf.spread,
                shared_offs[LfoModTarget::Spread.index()],
            ));
            let eff_inner = f64::from(apply_offset(
                cf.inner,
                shared_offs[LfoModTarget::Inner.index()],
            ));
            let eff_double_cents = f64::from(apply_offset(
                cf.double_cents / 100.0,
                shared_offs[LfoModTarget::Double.index()],
            )) * 100.0;
            let eff_drive_db = f64::from(apply_offset(
                cf.drive_db / 24.0,
                shared_offs[LfoModTarget::Drive.index()],
            )) * 24.0;
            let eff_level_db = f64::from(apply_offset(
                (cf.level_db + 30.0) / 42.0,
                shared_offs[LfoModTarget::Level.index()],
            )) * 42.0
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
                // (Never waiting for a pair a late worker holds: its voices sit this span out.
                // Counting them would let an idle voice of it play.)
                if i == 0
                    || self.meta[i].held
                    || try_lock(&self.pairs[i % PAIRS]).is_some_and(|p| p.v[i / PAIRS].active)
                {
                    active_list[active_count] = i;
                    active_count += 1;
                }
            }

            // The shared expression: every voice's when no note has its own.
            let shared_applied = routing.apply(expr.wheel, expr.pressure, expr.timbre, 0.5);
            shared_offs[LfoModTarget::LpCut.index()] += shared_applied.cutoff;
            let shared_panel = cf.to_panel(&self.tapers, &shared_offs);
            let glide_a = 1.0 - (-(sub_len as f64) / (EXPRESSION_GLIDE * self.sample_rate)).exp();

            // Each voice made ready for the span on this thread (its panel, patchbay inputs,
            // pan, detune and expression); then the voices play.
            for &idx in &active_list[..active_count] {
                let is_twin = idx >= MAX_PRIMARY_VOICES;
                let k = if is_twin {
                    idx - MAX_PRIMARY_VOICES
                } else {
                    idx
                };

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

                // The note's own expression, glided towards where its note is now.
                let m = &mut self.meta[idx];
                m.target_l = tl;
                m.target_r = tr;
                m.target_pos = tpos;
                m.pan_pos += (m.target_pos - m.pan_pos) * 0.25;
                // (A voice let go keeps what its note had.)
                if m.held {
                    let now = expr.notes.of(m.channel, m.midi_note);
                    let a = glide_a as f32;
                    m.expr.pressure += (now.pressure - m.expr.pressure) * a;
                    m.expr.timbre += (now.timbre - m.expr.timbre) * a;
                    m.expr.bend += (now.bend - m.expr.bend) * a;
                }
                let pressure = expr.pressure.max(m.expr.pressure);
                let timbre = farther(m.expr.timbre, expr.timbre);
                let applied = routing.apply(expr.wheel, pressure, timbre, m.vel);
                // (A note in an MPE zone hears its zone's master bend, not the shared wheel's.)
                let shared_bend = expr.notes.zone_bend(m.channel).map_or(expr.bend_st, |b| {
                    f64::from(b) * f64::from(routing.bend_range)
                });
                let bend_st = shared_bend + f64::from(m.expr.bend);
                let own_cutoff = applied.cutoff != shared_applied.cutoff;

                let cutoff_offsets = |o: &[f32; LfoModTarget::COUNT]| {
                    [
                        apply_offset(cf.hp_cut, o[LfoModTarget::HpCut.index()]) - cf.hp_cut,
                        apply_offset(cf.lp_cut, o[LfoModTarget::LpCut.index()]) - cf.lp_cut,
                    ]
                };
                let (panel, offsets) = if lfo_active || own_cutoff {
                    let mut v_offs = cf.macro_offs;
                    if lfo_active {
                        self.lfos.add_target_offsets(
                            lfo_routing,
                            lfo_settings,
                            Some(idx),
                            &mut v_offs,
                        );
                    }
                    v_offs[LfoModTarget::LpCut.index()] += applied.cutoff;
                    (cf.to_panel(&self.tapers, &v_offs), cutoff_offsets(&v_offs))
                } else {
                    (shared_panel, cutoff_offsets(&shared_offs))
                };
                let (ext_mask, ext_volts) = if lfo_active {
                    self.lfos
                        .external_jack_inputs(lfo_routing, lfo_settings, Some(idx))
                } else {
                    (0, [0.0; InJack::COUNT])
                };
                let dbl_cents = if cf.doubled {
                    if is_twin {
                        0.5 * eff_double_cents
                    } else {
                        -0.5 * eff_double_cents
                    }
                } else {
                    0.0
                };
                let held = m.held;
                // (A pair a late worker still holds is left as it is: silent for the span.)
                // Only a sounding voice plays (voice 0 always): an idle one stays as it stopped.
                if let Some(mut p) = try_lock(&self.pairs[idx % PAIRS]) {
                    let v = &mut p.v[idx / PAIRS];
                    if idx != 0 && !v.active {
                        continue;
                    }
                    v.playing = true;
                    v.held = held;
                    v.panel = panel;
                    v.cutoff_offsets = offsets;
                    v.ext_mask = ext_mask;
                    v.ext_volts = ext_volts;
                    v.dbl_cents = dbl_cents;
                    v.bend_st = bend_st;
                    v.wheel = f64::from(applied.wheel);
                }
            }

            // The span's shared settings and side chain, then the pairs with a voice to play.
            self.span.pos = pos;
            self.span.len = sub_len;
            self.span.entropy = eff_entropy;
            self.span.sample_rate = self.sample_rate;
            self.span.drive_db = eff_drive_db;
            self.span.sync = cf.sync;
            self.span.fm = cf.fm;
            self.span.ftype = cf.ftype;
            self.span.trig_sw = cf.trig_sw;
            if ext_in.len() >= sub_end {
                self.span.ext[..sub_len].copy_from_slice(&ext_in[pos..sub_end]);
                self.span.ext_len = sub_len;
            } else {
                self.span.ext_len = 0;
            }
            let mut pair_count = 0usize;
            for (k, p) in self.pairs.iter().enumerate() {
                match try_lock(p) {
                    Some(p) if p.v.iter().any(|v| v.playing) => {
                        pair_list[pair_count] = k;
                        pair_count += 1;
                    }
                    Some(_) => {}
                    None => self.late += 1,
                }
            }
            let played = match self.pool.as_mut() {
                Some(pool) => pool.play(
                    &pair_list[..pair_count],
                    &self.span,
                    Deadlines::at(self.deadline),
                ),
                None => {
                    let mut played = [false; plugin_kit_pool::MAX];
                    for (ok, &k) in played.iter_mut().zip(&pair_list[..pair_count]) {
                        lock(&self.pairs[k]).play(&self.span);
                        *ok = true;
                    }
                    played
                }
            };

            // Mix active voices into stereo output with smooth 10 ms pan glide & auto-gain/level.
            // (A pair a failed or late worker left unplayed is silent for the span.)
            for s in out_l[pos..sub_end].iter_mut() {
                *s = 0.0;
            }
            for s in out_r[pos..sub_end].iter_mut() {
                *s = 0.0;
            }
            let ag_start = self.auto_gain_lin;
            let mut gains = [0.0f32; MAX_SUB_BLOCK];
            {
                let mut ag = ag_start;
                for g in gains[..sub_len].iter_mut() {
                    ag += (target_ag_lin - ag) * ag_alpha;
                    *g = (ag * master_level_lin * mode_trim) as f32;
                }
                self.auto_gain_lin = ag;
            }
            for (place, &k) in pair_list[..pair_count].iter().enumerate() {
                if !played[place] {
                    self.late += 1;
                }
                let Some(mut p) = try_lock(&self.pairs[k]) else {
                    continue;
                };
                for (half, v) in p.v.iter_mut().enumerate() {
                    if !v.playing {
                        continue;
                    }
                    v.playing = false;
                    let idx = k + half * PAIRS;
                    let m = &mut self.meta[idx];
                    let sounded = played[place];
                    for s_i in 0..sub_len {
                        m.pan_l += (m.target_l - m.pan_l) * glide_k;
                        m.pan_r += (m.target_r - m.pan_r) * glide_k;
                        if sounded {
                            let y = v.buf[s_i] * gains[s_i];
                            out_l[pos + s_i] += y * m.pan_l;
                            out_r[pos + s_i] += y * m.pan_r;
                        }
                    }
                }
            }

            pos = sub_end;
        }
    }

    /// The LEDs and the 20 stereo voice dots, now. (A voice a late worker still holds keeps
    /// what it showed last: never waited for.)
    pub fn telemetry(&mut self) -> EngineTelemetry {
        let last = self.last_telemetry;
        let (mg_led, peak_led, esp_trig_led) = match try_lock(&self.pairs[0]) {
            Some(p) => {
                let v = &p.v[0].voice;
                let (mg, esp) = (v.mg_output(), v.esp_output());
                (
                    ((mg.inverted as f32 + 15.0 - 1.8) / 26.7).clamp(0.0, 1.0),
                    esp.peak_led as f32,
                    esp.trig_led as f32,
                )
            }
            None => (last.mg_led, last.peak_led, last.esp_trig_led),
        };
        // Sample one voice already borrowed for the meters. Prefer the first
        // active voice, falling back to the always-running MG on voice zero.
        let mut chosen = false;
        let mut cutoff_offsets = last.cutoff_offsets;
        let mut max_eg = 0.0_f64;
        let mut eg1 = 0.0_f32;
        let mut dots = [(0.0f32, 0.0f32); MAX_TOTAL_VOICES];
        for (i, d) in dots.iter_mut().enumerate() {
            let Some(p) = try_lock(&self.pairs[i % PAIRS]) else {
                *d = last.voice_dots[i];
                continue;
            };
            let v = &p.v[i / PAIRS];
            if !chosen && (i == 0 || v.active) {
                let cv = v.voice.filter_meter_offsets();
                cutoff_offsets = std::array::from_fn(|k| v.cutoff_offsets[k] + cv[k]);
                chosen = v.active;
            }
            if v.active {
                max_eg = max_eg.max(v.voice.eg2_vca_now());
                eg1 = eg1.max(v.voice.eg1_activity());
                if v.env_bright > 0.01 {
                    *d = (self.meta[i].pan_pos, v.env_bright);
                }
            }
        }
        let t = EngineTelemetry {
            mg_led,
            cutoff_offsets,
            eg1,
            gate: self.meta.iter().any(|slot| slot.held),
            eg_led: (max_eg / 5.0).clamp(0.0, 1.0) as f32,
            peak_led,
            esp_trig_led,
            auto_gain_db: self.auto_gain_db_now,
            voice_dots: dots,
        };
        self.last_telemetry = t;
        t
    }
}

#[cfg(test)]
mod timing_tests {
    use super::*;
    use crate::lfo::LfoWave;

    const SAMPLE_RATE: f64 = 48_000.0;

    fn dispatch_schedule(
        events: &[ArpNoteEvent],
        frames: usize,
        lfo_active: bool,
    ) -> Vec<(usize, bool, u8)> {
        let mut dispatched = Vec::new();
        let mut remaining = events;
        let mut pos = 0;
        while pos < frames {
            let (due, end) = plan_render_span(pos, frames, remaining, lfo_active);
            assert!(end > pos && end <= frames && end - pos <= MAX_SUB_BLOCK);
            dispatched.extend(
                remaining[..due]
                    .iter()
                    .map(|event| (pos, event.on, event.note)),
            );
            remaining = &remaining[due..];
            pos = end;
        }
        assert!(remaining.is_empty());
        dispatched
    }

    #[test]
    fn bypassed_midi_dispatches_at_its_sample_in_stage_order() {
        let mut arp = ArpStage::new(SAMPLE_RATE as f32);
        arp.note_on(271, 60, 1.0, 0);
        arp.note_off(300, 60, 0);
        arp.note_on(300, 62, 1.0, 0);
        arp.note_off(320, 62, 0);
        let mut events = Vec::with_capacity(1024);
        arp.process_block(
            SAMPLE_RATE as f32,
            ArpTransport::default(),
            321,
            &ArpParamsValues::default(),
            &[],
            &mut events,
        );
        for lfo_active in [false, true] {
            assert_eq!(
                dispatch_schedule(&events, 321, lfo_active),
                [
                    (271, true, 60),
                    (300, false, 60),
                    (300, true, 62),
                    (320, false, 62)
                ]
            );
        }
    }

    #[test]
    fn generated_arp_gate_dispatches_at_its_sample() {
        let mut arp = ArpStage::new(SAMPLE_RATE as f32);
        arp.note_on(271, 60, 1.0, 0);
        let mut events = Vec::with_capacity(1024);
        let params = ArpParamsValues {
            on: true,
            shape: arp_contour::Shape::Up as usize,
            rate: 5, // Sixteenth notes.
            gate: 50.0,
            ..ArpParamsValues::default()
        };
        arp.process_block(
            SAMPLE_RATE as f32,
            ArpTransport::default(),
            3300,
            &params,
            &[],
            &mut events,
        );
        for lfo_active in [false, true] {
            assert_eq!(
                dispatch_schedule(&events, 3300, lfo_active),
                [(271, true, 60), (3271, false, 60)]
            );
        }
    }

    #[test]
    fn event_splits_preserve_control_grid_and_coalescing() {
        let event = ArpNoteEvent {
            offset: 271,
            on: true,
            note: 60,
            velocity: 1.0,
            channel: 0,
        };
        let events = &[event];
        assert_eq!(plan_render_span(0, 600, events, false), (0, 256));
        assert_eq!(plan_render_span(256, 600, events, false), (0, 271));
        assert_eq!(plan_render_span(271, 600, events, false), (1, 512));
        assert_eq!(plan_render_span(256, 600, events, true), (0, 271));
        assert_eq!(plan_render_span(271, 600, events, true), (1, 288));
        assert_eq!(plan_render_span(288, 600, &[], true), (0, 320));
    }

    #[test]
    fn free_sync_lfo_uses_the_beat_at_each_span_start() {
        let settings = [LfoSettings {
            timed: true,
            wave: LfoWave::Sawtooth,
            ..LfoSettings::default()
        }; LFOS];
        let transport = ArpTransport {
            bpm: Some(120.0),
            beat_pos: Some(8.25),
            playing: true,
        };
        let mut lfos = LfoBank::new(SAMPLE_RATE);
        for (pos, len) in [(0, 17), (17, 15), (32, 32), (64, 32)] {
            lfos.process(
                &settings,
                lfo_transport_at(transport, pos, SAMPLE_RATE),
                len,
                None,
            );
            let expected = -0.5 + pos as f32 / 12_000.0;
            assert!((lfos.shared_value(0) - expected).abs() < 1e-6);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ms20_circuit::{circuit::Filters, part::MeasuredLaw};

    fn assert_fraction(actual: f64, expected: f64, label: impl std::fmt::Debug) {
        assert!(
            (actual - expected).abs() < 1e-12,
            "{label:?}: expected {expected}, got {actual}"
        );
    }

    #[test]
    fn taper_table_caches_the_controls_for_each_build() {
        let reference = Calibration::REFERENCE_2026_11_23;
        for cal in [
            Calibration::DRAWING,
            reference,
            reference.with_filters(Filters::Klm307),
        ] {
            let table = TaperTable::new(&cal);
            for (control, cached) in [
                (Control::PulseWidth, table.pulse_width),
                (Control::Interval, table.interval),
                (Control::MasterTune, table.master_tune),
                (Control::Portamento, table.portamento),
                (Control::MixerOne, table.mixer_one),
                (Control::MixerTwo, table.mixer_two),
                (Control::PitchMg, table.pitch_mg),
                (Control::PitchEg, table.pitch_eg),
                (Control::HpCutoff, table.hp_cutoff),
                (Control::HpPeak, table.hp_peak),
                (Control::HpMg, table.hp_mg),
                (Control::HpEg, table.hp_eg),
                (Control::LpCutoff, table.lp_cutoff),
                (Control::LpPeak, table.lp_peak),
                (Control::LpMg, table.lp_mg),
                (Control::LpEg, table.lp_eg),
                (Control::Eg1Delay, table.eg1_delay),
                (Control::Eg1Attack, table.eg1_attack),
                (Control::Eg1Release, table.eg1_release),
                (Control::Eg2Hold, table.eg2_hold),
                (Control::Eg2Attack, table.eg2_attack),
                (Control::Eg2Decay, table.eg2_decay),
                (Control::Eg2Sustain, table.eg2_sustain),
                (Control::Eg2Release, table.eg2_release),
                (Control::MgRate, table.mg_rate),
                (Control::MgShape, table.mg_shape),
                (Control::Volume, table.volume),
                (Control::EspGain, table.esp_gain),
                (Control::EspLowCut, table.esp_low_cut),
                (Control::EspHighCut, table.esp_high_cut),
                (Control::EspCvAdjust, table.esp_cv),
                (Control::EspThreshold, table.esp_thr),
            ] {
                let expected = control.taper(cal.build).expect("panel control has a taper");
                assert_eq!(cached, expected, "{control:?} in {:?}", cal.build);
            }
        }
    }

    #[test]
    fn taper_table_evaluates_generic_curves_and_clamps_travel() {
        let table = TaperTable::new(&Calibration::DRAWING);
        for (taper, midpoint) in [
            (Taper::A, 1.0 / 11.0),
            (Taper::B, 0.5),
            (Taper::C, 10.0 / 11.0),
        ] {
            for (travel, expected) in [(-0.25, 0.0), (0.5, midpoint), (1.25, 1.0)] {
                assert_fraction(table.eval_norm(taper, travel), expected, (taper, travel));
            }
        }
        assert_fraction(table.eval_norm(Taper::B, 0.25), 0.25, Taper::B);
    }

    #[test]
    fn taper_table_interpolates_measured_marks_and_preserves_track_ends() {
        let table = TaperTable::new(&Calibration::REFERENCE_2026_11_23);
        // This measured track starts above zero, so clamping travel must precede evaluation.
        let law = MeasuredLaw::PulseWidth;
        let taper = Taper::Measured(law);
        let marks = law.marks();
        for (travel, expected) in [
            (-0.25, marks[0]),
            (0.5, marks[5]),
            (0.55, (marks[5] + marks[6]) * 0.5),
            (1.25, marks[10]),
        ] {
            assert_fraction(table.eval_norm(taper, travel), expected, (taper, travel));
        }
    }

    fn control_frame() -> ControlFrame {
        ControlFrame {
            wave1: 0,
            pw: 0.25,
            scale1: 0,
            porta: 1.25,
            wave2: 0,
            pitch: 0.5,
            scale2: 0,
            tune: 0.625,
            lvl1: 0.125,
            lvl2: 0.375,
            fm_mg: 0.6875,
            fm_eg1: 0.8125,
            hp_cut: 0.1875,
            hp_peak: 0.21875,
            hp_mg: 0.28125,
            hp_eg2: 0.3125,
            lp_cut: 0.4375,
            lp_peak: 0.46875,
            lp_mg: 0.53125,
            lp_eg2: 0.5625,
            mg_wave: 0.59375,
            mg_freq: 0.65625,
            eg1_delay: 0.40625,
            eg1_attack: 0.34375,
            eg1_release: 0.71875,
            eg2_hold: 0.15625,
            eg2_attack: 0.75,
            eg2_decay: 0.78125,
            eg2_sustain: 0.84375,
            eg2_release: 0.875,
            volume: 0.90625,
            esp_level: -0.25,
            esp_low: 0.0625,
            esp_high: 0.09375,
            esp_cv: 0.96875,
            esp_thr: 0.03125,
            sync: false,
            fm: false,
            ftype: false,
            quality_hi: false,
            ultra: false,
            macro_offs: [0.0; LfoModTarget::COUNT],
            trig_sw: false,
            poly: true,
            unison: false,
            voices: 4,
            entropy: 0.0,
            priority: NotePriority::Last,
            retrigger: false,
            doubled: false,
            placement: Placement::Centre,
            spread: 0.0,
            inner: 0.0,
            double_cents: 0.0,
            drive_db: 0.0,
            auto_gain: false,
            level_db: 0.0,
        }
    }

    #[test]
    fn control_frame_maps_waveforms_and_range_detents() {
        let tapers = TaperTable::new(&Calibration::DRAWING);
        let mut frame = control_frame();
        for (index, wave1, wave2, range) in [
            (0, WaveformOne::Triangle, WaveformTwo::Saw, 8),
            (1, WaveformOne::Saw, WaveformTwo::Square, 4),
            (2, WaveformOne::Pulse, WaveformTwo::Pulse, 2),
            (3, WaveformOne::Noise, WaveformTwo::Ring, 1),
            (-1, WaveformOne::Noise, WaveformTwo::Ring, 1),
            (4, WaveformOne::Noise, WaveformTwo::Ring, 1),
        ] {
            frame.wave1 = index;
            frame.scale1 = index;
            // Exercise the other oscillator in a separate conversion to catch crossed selectors.
            let panel = frame.to_panel(&tapers, &[0.0; LfoModTarget::COUNT]);
            assert_eq!((panel.waveform_one, panel.range_one), (wave1, range));
            assert_eq!((panel.waveform_two, panel.range_two), (WaveformTwo::Saw, 8));

            let panel = ControlFrame {
                wave1: 0,
                scale1: 0,
                wave2: index,
                scale2: index,
                ..frame
            }
            .to_panel(&tapers, &[0.0; LfoModTarget::COUNT]);
            assert_eq!(
                (panel.waveform_one, panel.range_one),
                (WaveformOne::Triangle, 8)
            );
            assert_eq!((panel.waveform_two, panel.range_two), (wave2, range));
        }
    }

    #[test]
    fn control_frame_applies_lfo_offsets_before_evaluating_tapers() {
        use LfoModTarget as Target;

        let cal = Calibration::REFERENCE_2026_11_23;
        let tapers = TaperTable::new(&cal);
        let frame = control_frame();
        let routed = [
            (Control::PulseWidth, Target::Pw, frame.pw),
            (Control::Interval, Target::Pitch, frame.pitch),
            (Control::MasterTune, Target::Tune, frame.tune),
            (Control::MixerOne, Target::Lvl1, frame.lvl1),
            (Control::MixerTwo, Target::Lvl2, frame.lvl2),
            (Control::PitchMg, Target::FmMg, frame.fm_mg),
            (Control::PitchEg, Target::FmEg1, frame.fm_eg1),
            (Control::HpCutoff, Target::HpCut, frame.hp_cut),
            (Control::HpPeak, Target::HpPeak, frame.hp_peak),
            (Control::HpMg, Target::HpMg, frame.hp_mg),
            (Control::HpEg, Target::HpEg2, frame.hp_eg2),
            (Control::LpCutoff, Target::LpCut, frame.lp_cut),
            (Control::LpPeak, Target::LpPeak, frame.lp_peak),
            (Control::LpMg, Target::LpMg, frame.lp_mg),
            (Control::LpEg, Target::LpEg2, frame.lp_eg2),
            (Control::MgShape, Target::MgWave, frame.mg_wave),
            (Control::MgRate, Target::MgFreq, frame.mg_freq),
            (Control::Eg1Delay, Target::Eg1Delay, frame.eg1_delay),
            (Control::Eg1Attack, Target::Eg1Attack, frame.eg1_attack),
            (Control::Eg1Release, Target::Eg1Release, frame.eg1_release),
            (Control::Eg2Attack, Target::Eg2Attack, frame.eg2_attack),
            (Control::Eg2Decay, Target::Eg2Decay, frame.eg2_decay),
            (Control::Eg2Sustain, Target::Eg2Sustain, frame.eg2_sustain),
            (Control::Eg2Release, Target::Eg2Release, frame.eg2_release),
            (Control::Volume, Target::Volume, frame.volume),
        ];
        let expected = |control: Control, travel: f64| {
            let mark = travel * 10.0;
            let position = match control {
                Control::MasterTune | Control::Interval => mark - 5.0,
                _ => mark,
            };
            control
                .electrical_with(position, AudioLaw::GenericTwoDecades, cal.build)
                .expect("valid dial mark")
        };

        let mut offsets = [0.0; Target::COUNT];
        let unmodulated = frame.to_panel(&tapers, &offsets);
        for (control, target, base) in routed {
            assert_fraction(
                control.get(&unmodulated),
                expected(control, f64::from(base)),
                control,
            );

            // Move one LFO destination at a time so an offset sent to the wrong control fails.
            offsets[target.index()] = if base > 0.5 { -0.125 } else { 0.125 };
            let modulated = frame.to_panel(&tapers, &offsets);
            let travel = f64::from(base) + f64::from(offsets[target.index()]);
            assert_fraction(control.get(&modulated), expected(control, travel), control);
            for (other, _, _) in routed {
                if other != control {
                    assert_eq!(other.get(&modulated), other.get(&unmodulated), "{other:?}");
                }
            }
            offsets[target.index()] = 0.0;
        }

        offsets[Target::Pw.index()] = -0.5;
        offsets[Target::Pitch.index()] = 0.75;
        let modulated = frame.to_panel(&tapers, &offsets);
        assert_fraction(
            modulated.pulse_width,
            expected(Control::PulseWidth, 0.0),
            "PW lower bound",
        );
        assert_fraction(
            modulated.interval,
            expected(Control::Interval, 1.0),
            "PITCH upper bound",
        );

        for (control, travel) in [
            (Control::Portamento, 1.0),
            (Control::Eg2Hold, f64::from(frame.eg2_hold)),
            (Control::EspGain, 0.0),
            (Control::EspLowCut, f64::from(frame.esp_low)),
            (Control::EspHighCut, f64::from(frame.esp_high)),
            (Control::EspCvAdjust, f64::from(frame.esp_cv)),
            (Control::EspThreshold, f64::from(frame.esp_thr)),
        ] {
            assert_fraction(
                control.get(&unmodulated),
                expected(control, travel),
                control,
            );
            assert_eq!(
                control.get(&modulated),
                control.get(&unmodulated),
                "{control:?}"
            );
        }
    }
}

#[cfg(test)]
mod poly_engine_tests {
    use super::*;
    use crate::arp::ArpInputKind;
    use std::sync::Once;

    fn controls() -> ControlFrame {
        ControlFrame {
            wave1: 1,
            pw: 0.5,
            scale1: 2,
            porta: 0.0,
            wave2: 0,
            pitch: 0.5,
            scale2: 1,
            tune: 0.5,
            lvl1: 0.7,
            lvl2: 0.0,
            fm_mg: 0.0,
            fm_eg1: 0.0,
            hp_cut: 0.0,
            hp_peak: 0.0,
            hp_mg: 0.0,
            hp_eg2: 0.0,
            lp_cut: 0.7,
            lp_peak: 0.0,
            lp_mg: 0.0,
            lp_eg2: 0.0,
            mg_wave: 0.5,
            mg_freq: 0.5,
            eg1_delay: 0.0,
            eg1_attack: 0.0,
            eg1_release: 0.0,
            eg2_hold: 0.0,
            eg2_attack: 0.0,
            eg2_decay: 0.0,
            eg2_sustain: 1.0,
            eg2_release: 0.25,
            volume: 0.7,
            esp_level: 0.5,
            esp_low: 0.1,
            esp_high: 0.9,
            esp_cv: 0.5,
            esp_thr: 0.5,
            sync: false,
            fm: false,
            ftype: false,
            quality_hi: false,
            ultra: false,
            macro_offs: [0.0; LfoModTarget::COUNT],
            trig_sw: false,
            poly: true,
            unison: false,
            voices: 2,
            entropy: 0.0,
            priority: NotePriority::Last,
            retrigger: true,
            doubled: false,
            placement: Placement::from_index(0),
            spread: 0.0,
            inner: 0.0,
            double_cents: 0.0,
            drive_db: 0.0,
            auto_gain: false,
            level_db: 0.0,
        }
    }

    fn engine(cf: &ControlFrame) -> PolyEngine {
        const SAMPLE_RATE: f64 = 48_000.0;
        static WARM: Once = Once::new();
        WARM.call_once(|| {
            crate::ensure_precomputed();
            ms20::hi::voice::warm_voice_template(&crate::CAL, SAMPLE_RATE)
                .expect("prepare the voice template");
        });
        let panel = cf.to_panel(&TaperTable::new(&crate::CAL), &[0.0; LfoModTarget::COUNT]);
        PolyEngine::new(&panel, &crate::CAL, SAMPLE_RATE, 1024)
            .expect("construct the polyphonic engine")
    }

    fn frame(notes: &Expressions) -> ExpressionFrame<'_> {
        ExpressionFrame {
            notes,
            routing: Routing::default(),
            bend_st: 0.0,
            wheel: 0.0,
            pressure: 0.0,
            timbre: 0.0,
        }
    }

    fn render_with<const N: usize>(
        engine: &mut PolyEngine,
        cf: &ControlFrame,
        events: &[ArpInputEvent],
        expr: &ExpressionFrame<'_>,
    ) -> [[f32; N]; 2] {
        let mut left = [f32::NAN; N];
        let mut right = [f32::NAN; N];
        engine.process_block(
            cf,
            &ArpParamsValues::default(),
            events,
            ArpTransport::default(),
            &[LfoSettings::default(); LFOS],
            &LfoRouting::default(),
            &LfoScope::new(),
            expr,
            &[],
            &mut left,
            &mut right,
        );
        assert!(
            left.iter().chain(&right).all(|sample| sample.is_finite()),
            "process_block must write finite audio to both channels"
        );
        [left, right]
    }

    fn render<const N: usize>(
        engine: &mut PolyEngine,
        cf: &ControlFrame,
        events: &[ArpInputEvent],
    ) -> [[f32; N]; 2] {
        let notes = Expressions::default();
        render_with(engine, cf, events, &frame(&notes))
    }

    fn held_notes(engine: &PolyEngine, slots: std::ops::Range<usize>) -> Vec<u8> {
        let mut notes: Vec<_> = engine.meta[slots]
            .iter()
            .filter(|slot| slot.held)
            .map(|slot| slot.midi_note)
            .collect();
        notes.sort_unstable();
        notes
    }

    fn note_on(note: u8) -> ArpInputEvent {
        ArpInputEvent {
            offset: 0,
            kind: ArpInputKind::NoteOn {
                note,
                velocity: 1.0,
                channel: 0,
            },
        }
    }

    fn note_off(note: u8) -> ArpInputEvent {
        ArpInputEvent {
            offset: 0,
            kind: ArpInputKind::NoteOff { note, channel: 0 },
        }
    }

    fn key(note: u8, velocity: f32) -> ArpNoteEvent {
        ArpNoteEvent {
            offset: 0,
            on: true,
            note,
            velocity,
            channel: 0,
        }
    }

    fn rms(stereo: &[[f32; 4096]; 2]) -> f64 {
        let sum: f64 = stereo[0][2048..]
            .iter()
            .map(|&x| f64::from(x) * f64::from(x))
            .sum();
        (sum / 2048.0).sqrt()
    }

    #[test]
    fn process_block_gates_and_releases_each_polyphonic_note() {
        let cf = controls();
        let mut engine = engine(&cf);

        let stereo = render::<1024>(&mut engine, &cf, &[note_on(60), note_on(64)]);
        assert_eq!(held_notes(&engine, 0..MAX_TOTAL_VOICES), [60, 64]);
        for idx in 0..MAX_TOTAL_VOICES {
            if engine.meta[idx].held {
                assert!(engine.slot_active(idx) && engine.key_held(idx));
            }
        }
        for channel in stereo {
            assert!(channel.iter().any(|sample| sample.abs() > 0.01));
        }

        render::<32>(&mut engine, &cf, &[note_off(60)]);
        assert_eq!(held_notes(&engine, 0..MAX_TOTAL_VOICES), [64]);
        for idx in 0..MAX_TOTAL_VOICES {
            assert_eq!(engine.key_held(idx), engine.meta[idx].held);
        }

        render::<32>(&mut engine, &cf, &[note_off(64)]);
        assert!(held_notes(&engine, 0..MAX_TOTAL_VOICES).is_empty());
        assert!((0..MAX_TOTAL_VOICES).all(|idx| !engine.key_held(idx)));
    }

    #[test]
    fn doubled_polyphony_caps_at_ten_pairs_and_steals_the_oldest() {
        let cf = ControlFrame {
            voices: MAX_TOTAL_VOICES,
            doubled: true,
            ..controls()
        };
        let mut engine = engine(&cf);
        let lfos = [LfoSettings::default(); LFOS];
        let notes = Expressions::default();
        let expr = frame(&notes);

        for note in 48..58 {
            engine.handle_note_on(&key(note, 1.0), &cf, &lfos, &expr);
        }
        assert_eq!(
            held_notes(&engine, 0..MAX_PRIMARY_VOICES),
            (48..58).collect::<Vec<_>>()
        );
        for note in 58..60 {
            engine.handle_note_on(&key(note, 1.0), &cf, &lfos, &expr);
            assert_eq!(
                held_notes(&engine, 0..MAX_PRIMARY_VOICES),
                (note - 9..=note).collect::<Vec<_>>()
            );
            for k in 0..MAX_PRIMARY_VOICES {
                let (slot, twin) = (engine.meta[k], engine.meta[MAX_PRIMARY_VOICES + k]);
                assert!(slot.held && twin.held);
                assert_eq!(slot.midi_note, twin.midi_note);
            }
        }
    }

    #[test]
    fn process_block_stays_at_idle_leakage_floor_without_notes() {
        let cf = controls();
        let mut engine = engine(&cf);

        let stereo = render::<513>(&mut engine, &cf, &[]);
        // Closed-gate LO VCA must stay below -100 dBFS (peak < 1e-5) with no notes held.
        for channel in stereo {
            let peak = channel
                .iter()
                .map(|sample| sample.abs())
                .fold(0.0, f32::max);
            assert!(peak < 1e-5, "idle peak amplitude was {peak}");
        }
    }

    /// The default routing ignores velocity (the 0.1.0 sound); VELOCITY LEVEL makes a soft key
    /// quieter, through CURVE and FLOOR.
    #[test]
    fn velocity_reaches_the_level_only_when_routed() {
        let cf = controls();
        let soft = |routing: Routing| {
            let mut engine = engine(&cf);
            let notes = Expressions::default();
            let expr = ExpressionFrame {
                routing,
                ..frame(&notes)
            };
            let ev = ArpInputEvent {
                offset: 0,
                kind: ArpInputKind::NoteOn {
                    note: 60,
                    velocity: 0.25,
                    channel: 0,
                },
            };
            rms(&render_with::<4096>(&mut engine, &cf, &[ev], &expr))
        };
        let plain = soft(Routing::default());
        let loud = {
            let mut engine = engine(&cf);
            rms(&render::<4096>(&mut engine, &cf, &[note_on(60)]))
        };
        assert!(
            (plain / loud - 1.0).abs() < 1e-6,
            "the default routing must ignore velocity: {plain} vs {loud}"
        );
        let routed = soft(Routing {
            velocity_level: 1.0,
            ..Routing::default()
        });
        assert!(
            routed < 0.5 * plain,
            "VELOCITY LEVEL must make a soft key quieter: {routed} vs {plain}"
        );
        let floored = soft(Routing {
            velocity_level: 1.0,
            velocity: Velocity {
                curve: 0.0,
                floor: 1.0,
            },
            ..Routing::default()
        });
        assert!(
            (floored / plain - 1.0).abs() < 1e-6,
            "FLOOR 100 % must make every key full level: {floored} vs {plain}"
        );
    }

    /// An MPE member channel's own pitch bend reaches only its note's voice.
    #[test]
    fn a_member_channel_bends_only_its_own_note() {
        use crate::expression::Heard;
        let cf = controls();
        let mut engine = engine(&cf);
        let mut notes = Expressions::default();
        // MPE configuration: lower zone, 15 members (RPN 6 on channel 1).
        for (cc, v) in [(101u8, 0.0f32), (100, 6.0 / 127.0), (6, 15.0 / 127.0)] {
            notes.cc(0, cc, v);
        }
        assert!(notes.is_member(1) && notes.is_member(2));
        notes.note_on(1, 60);
        notes.note_on(2, 67);
        let on = |note, channel| ArpInputEvent {
            offset: 0,
            kind: ArpInputKind::NoteOn {
                note,
                velocity: 1.0,
                channel,
            },
        };
        render_with::<64>(&mut engine, &cf, &[on(60, 1), on(67, 2)], &frame(&notes));
        // Channel 2 bends up 2 semitones of its 48.
        let up = 0.5 + 2.0 / (2.0 * 48.0);
        assert_eq!(notes.pitch_bend(2, up), Heard::Own);
        for _ in 0..40 {
            render_with::<256>(&mut engine, &cf, &[], &frame(&notes));
        }
        let bend_of = |engine: &PolyEngine, note: u8| {
            let idx = (0..MAX_PRIMARY_VOICES)
                .find(|&i| engine.meta[i].held && engine.meta[i].midi_note == note)
                .expect("the note's voice");
            engine.meta[idx].expr.bend
        };
        assert!(bend_of(&engine, 60).abs() < 1e-6);
        assert!((bend_of(&engine, 67) - 2.0).abs() < 0.01);
    }

    /// Two MPE member channels on one pitch are two keys: releasing one leaves the other
    /// sounding, on its own channel, in POLY, MONO and UNISON (Gate B P0-2).
    #[test]
    fn releasing_one_member_channel_keeps_the_other_on_the_same_pitch() {
        let mut notes = Expressions::default();
        for (cc, v) in [(101u8, 0.0f32), (100, 6.0 / 127.0), (6, 15.0 / 127.0)] {
            notes.cc(0, cc, v);
        }
        let (a, b) = (1u8, 2u8);
        assert!(notes.is_member(a) && notes.is_member(b));
        let on = |channel| ArpInputEvent {
            offset: 0,
            kind: ArpInputKind::NoteOn {
                note: 60,
                velocity: 1.0,
                channel,
            },
        };
        let off = |channel| ArpInputEvent {
            offset: 0,
            kind: ArpInputKind::NoteOff { note: 60, channel },
        };
        let held = |engine: &PolyEngine| -> Vec<u8> {
            let mut ch: Vec<_> = engine.meta[..MAX_PRIMARY_VOICES]
                .iter()
                .filter(|m| m.held)
                .map(|m| m.channel)
                .collect();
            ch.dedup();
            ch
        };
        let modes = [
            ("POLY", controls()),
            (
                "MONO",
                ControlFrame {
                    poly: false,
                    ..controls()
                },
            ),
            (
                "UNISON",
                ControlFrame {
                    unison: true,
                    ..controls()
                },
            ),
        ];
        for (name, cf) in modes {
            // Either release order: the later key first, then the earlier one.
            for (first, second) in [(b, a), (a, b)] {
                let mut engine = engine(&cf);
                let expr = frame(&notes);
                render_with::<64>(&mut engine, &cf, &[on(a), on(b)], &expr);
                let both = held(&engine);
                assert!(both.contains(&b), "{name}: channel {b} sounds: {both:?}");
                render_with::<64>(&mut engine, &cf, &[off(first)], &expr);
                assert_eq!(
                    held(&engine),
                    [second],
                    "{name}: releasing ({first}, 60) must keep only ({second}, 60) held"
                );
                render_with::<64>(&mut engine, &cf, &[off(second)], &expr);
                assert!(held(&engine).is_empty(), "{name}: all released");
            }
        }
    }
}
