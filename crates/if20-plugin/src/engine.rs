//! Real-time polyphonic + stereo MS-20 audio engine (`PolyEngine`) with:
//! - Up to 20 pre-cloned circuit voices (`10` primary + `10` DOUBLE twins, ~10 ms startup)
//! - MONO / POLY (`2..=10`) / UNISON (`2..=10`), `LOW`/`LAST`/`HIGH` note priority, `RETRIGGER`
//! - `ENTROPY` (`Character` thermal drift + per-voice pitch/cutoff spread + reseeded noise)
//! - Stereo `SCATTER` / `DOUBLE`, `EVEN` / `CENTER`, `WIDTH`, `INNER`, `DETUNE` via `plugin-kit-stereo`
//! - Post-VCA REV 1 / REV 2 level matching (`REV2_LEVEL_MATCH_GAIN`)
//! - Pre-filter `DRIVE` (`0..=24 dB`) + calibrated K-weighted `AUTO GAIN` + master `LEVEL`
//! - 4 CA-72-style LFOs (`LfoBank`) + native Ohr/Olifant `arp-contour` Arpeggiator (`ArpStage`)
//! - Persistent lock-free multi-thread voice pool for smooth 8–10 voice chords with zero allocations.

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
use crate::lfo::{
    apply_offset, LfoBank, LfoModTarget, LfoRouting, LfoScope, LfoSettings, LfoTransport, LFOS,
};
use crate::params::NotePriority;
use crate::pool::{global_pool, PoolLease};

pub const MAX_PRIMARY_VOICES: usize = 10;
pub const MAX_TOTAL_VOICES: usize = 20;
const OUT_GAIN: f64 = 0.75;
const CTRL_SUB_BLOCK: usize = 32;
const MAX_SUB_BLOCK: usize = 256;
const HELD_CAP: usize = 32;
const AFTERTOUCH_LP_LIFT: f32 = 0.15; // 1.5 divisions on the cutoff dial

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
    /// Scratch mono output buffer for one dispatched voice span (up to `MAX_SUB_BLOCK` samples).
    buf: [f32; MAX_SUB_BLOCK],
}

impl VoiceSlot {
    fn new(voice: Voice, idx: usize) -> Self {
        let voice_offset = (idx as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let seed = 0x1F20_2026_0000_0001_u64.wrapping_add(voice_offset);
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
            buf: [0.0; MAX_SUB_BLOCK],
        }
    }
}

#[inline]
fn step_slot_chunk(slot: &mut VoiceSlot, offset: usize, chunk_len: usize, ext_in: &[f32]) -> bool {
    let mut peak = 0.0_f64;
    for i in 0..chunk_len {
        let ext_v = f64::from(*ext_in.get(offset + i).unwrap_or(&0.0)) * 2.0;
        let y = slot.voice.step_with_ext(ext_v).unwrap_or(0.0);
        let yf = if y.is_finite() {
            (y * OUT_GAIN) as f32
        } else {
            0.0
        };
        slot.buf[offset + i] = yf;
        peak = peak.max(y.abs());
    }
    let eg = slot.voice.eg2_vca_now();
    let target_b = (eg / 5.0).max(peak * 0.45).clamp(0.0, 1.0) as f32;
    slot.env_bright += (target_b - slot.env_bright) * 0.35;
    if !slot.held && !slot.voice.is_audible() && slot.env_bright < 0.005 {
        slot.active = false;
        slot.env_bright = 0.0;
        false
    } else {
        true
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
    _pool_lease: PoolLease,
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
    aftertouch: f32,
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
        let mut base = Voice::new_poly(initial_panel, cal, sample_rate)?;
        base.set_quality(VoiceQuality::Lo);
        base.set_rev2_level_match(true);

        let mut slots = Vec::with_capacity(MAX_TOTAL_VOICES);
        for i in 0..MAX_TOTAL_VOICES {
            let mut v = base.clone();
            let seed = 0x517C_C1B7_2722_0A95_u64.wrapping_mul(i as u64 + 1);
            v.reseed_noise(seed);
            slots.push(VoiceSlot::new(v, i));
        }
        // Keep Voice 0 awake briefly so initial MG LED pulses immediately on idle
        slots[0].active = true;

        Ok(Self {
            slots,
            _pool_lease: global_pool().lease(),
            tapers: TaperTable::new(cal),
            sample_rate,
            held_keys: [0; HELD_CAP],
            held_len: 0,
            current_mono_note: None,
            order_counter: 1,
            last_poly: true,
            last_unison: false,
            last_doubled: false,
            aftertouch: 0.0,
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

    pub fn set_midi_controllers(&mut self, pitch_bend_st: f64, mod_wheel: f32, aftertouch: f32) {
        self.aftertouch = aftertouch.clamp(0.0, 1.0);
        for slot in &mut self.slots {
            slot.voice
                .set_midi_controllers(pitch_bend_st, f64::from(mod_wheel));
        }
    }

    pub fn tapers(&self) -> &TaperTable {
        &self.tapers
    }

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

    fn handle_note_on(&mut self, note: u8, cf: &ControlFrame, lfo_settings: &[LfoSettings; LFOS]) {
        let is_unison = cf.unison;
        let is_poly = cf.poly && !cf.unison;
        let n_voices = cf.voices.clamp(2, MAX_PRIMARY_VOICES);
        let any_held_before = self.slots[..MAX_PRIMARY_VOICES].iter().any(|s| s.held);

        if !is_poly {
            // MONO or UNISON
            if let Some(pos) = self.held_keys[..self.held_len]
                .iter()
                .position(|&k| k == note)
            {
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
                    self.lfos
                        .note_on(Some(k), lfo_settings, k == 0 && restart_shared);
                    if cf.doubled {
                        self.trigger_slot(
                            MAX_PRIMARY_VOICES + k,
                            target,
                            cf.retrigger,
                            was_sounding,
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
        self.lfos
            .note_on(Some(chosen), lfo_settings, restart_shared);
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
            if let Some(pos) = self.held_keys[..self.held_len]
                .iter()
                .position(|&k| k == note)
            {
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
        let target_quality = if cf.quality_hi {
            VoiceQuality::Hi
        } else {
            VoiceQuality::Lo
        };
        for slot in &mut self.slots {
            slot.voice.set_quality(target_quality);
        }
        let cutoff_lift = self.aftertouch * AFTERTOUCH_LP_LIFT;

        // Handle mode switches cleanly so no orphaned voices linger
        if cf.poly != self.last_poly
            || cf.unison != self.last_unison
            || cf.doubled != self.last_doubled
        {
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
        let lfo_active = lfo_routing.any();
        let glide_k = glide_share(self.sample_rate) as f32;
        let ag_alpha = 1.0 - (-1.0 / (0.020 * self.sample_rate)).exp();

        let mut pos = 0usize;
        let mut active_list = [0usize; MAX_TOTAL_VOICES];

        while pos < frames {
            let (due, sub_end) =
                plan_render_span(pos, frames, &self.arp_out_buf[ev_idx..], lfo_active);
            for i in ev_idx..ev_idx + due {
                let ev = self.arp_out_buf[i];
                if ev.on {
                    self.handle_note_on(ev.note, cf, lfo_settings);
                } else {
                    self.handle_note_off(ev.note, cf);
                }
            }
            ev_idx += due;
            let sub_len = sub_end - pos;

            // Advance 4-LFO bank & publish 60 FPS oscilloscope scope
            let lfo_tr = lfo_transport_at(transport, pos, self.sample_rate);
            self.lfos
                .process(lfo_settings, lfo_tr, sub_len, Some(lfo_scope));

            // Shared LFO offsets (used for output-panel knobs and shared-mode LFOs)
            let mut shared_offs = [0.0f32; LfoModTarget::COUNT];
            if lfo_active {
                self.lfos
                    .target_offsets(lfo_routing, lfo_settings, None, &mut shared_offs);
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
                if i == 0 || self.slots[i].active || self.slots[i].held {
                    active_list[active_count] = i;
                    active_count += 1;
                }
            }

            // Prepare shared panel and run per-voice control application + audio rendering in
            // parallel across the global voice pool (inline for 1 voice, workers for >=2).
            shared_offs[LfoModTarget::LpCut.index()] += cutoff_lift;
            let shared_panel = cf.to_panel(&self.tapers, &shared_offs);
            let ext_slice = if ext_in.len() >= sub_end {
                &ext_in[pos..sub_end]
            } else {
                &[]
            };
            let lfos = &self.lfos;
            let tapers = &self.tapers;
            let sample_rate = self.sample_rate;
            global_pool().execute_indexed(
                &active_list[..active_count],
                &mut self.slots,
                |slot, idx| {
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
                        let (gl, gr) =
                            voice_gains(eff_spread, eff_inner, cf.placement, k, n_voices);
                        let at = voice_at(eff_spread, eff_inner, cf.placement, k, n_voices) as f32;
                        (gl, gr, at)
                    };

                    slot.target_l = tl;
                    slot.target_r = tr;
                    slot.target_pos = tpos;

                    // Per-voice LFO offsets (knobs + MS-20 patchbay input jacks)
                    if lfo_active {
                        let mut v_offs = [0.0f32; LfoModTarget::COUNT];
                        lfos.target_offsets(lfo_routing, lfo_settings, Some(idx), &mut v_offs);
                        v_offs[LfoModTarget::LpCut.index()] += cutoff_lift;
                        let vp = cf.to_panel(tapers, &v_offs);
                        let _ = slot.voice.set_panel_realtime(&vp);
                        let (ext_mask, ext_volts) =
                            lfos.external_jack_inputs(lfo_routing, lfo_settings, Some(idx));
                        slot.voice.set_external_inputs(ext_mask, ext_volts);
                    } else {
                        let _ = slot.voice.set_panel_realtime(&shared_panel);
                        slot.voice.set_external_inputs(0, [0.0; InJack::COUNT]);
                    }
                    slot.voice.set_switches(cf.sync, cf.fm, cf.ftype);
                    slot.voice.set_trig_sw(cf.trig_sw);
                    slot.voice.set_drive_db(eff_drive_db);

                    let dbl_cents = if cf.doubled {
                        if is_twin {
                            0.5 * eff_double_cents
                        } else {
                            -0.5 * eff_double_cents
                        }
                    } else {
                        0.0
                    };

                    // Keep drift updates and idle checks on the host block's control grid,
                    // with partial chunks at note boundaries and at the end of the block.
                    let mut off = 0usize;
                    while off < sub_len {
                        let to_tick = CTRL_SUB_BLOCK - (pos + off) % CTRL_SUB_BLOCK;
                        let chunk = (sub_len - off).min(to_tick);
                        let (ent_cents, ent_cutoff) =
                            slot.character
                                .advance(chunk as u32, eff_entropy, sample_rate);
                        slot.voice.set_voice_detune_cents(ent_cents + dbl_cents);
                        let _ = slot.voice.set_voice_cutoff_offset(ent_cutoff);
                        slot.pan_pos += (slot.target_pos - slot.pan_pos) * 0.25;
                        let stay_active = step_slot_chunk(slot, off, chunk, ext_slice);
                        off += chunk;
                        if !stay_active && idx != 0 {
                            slot.buf[off..sub_len].fill(0.0);
                            break;
                        }
                    }
                },
            );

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
        PolyEngine::new(&panel, &crate::CAL, SAMPLE_RATE).expect("construct the polyphonic engine")
    }

    fn render<const N: usize>(
        engine: &mut PolyEngine,
        cf: &ControlFrame,
        events: &[ArpInputEvent],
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

    fn held_notes(slots: &[VoiceSlot]) -> Vec<u8> {
        let mut notes: Vec<_> = slots
            .iter()
            .filter(|slot| slot.held)
            .map(|slot| slot.midi_note)
            .collect();
        notes.sort_unstable();
        notes
    }

    #[test]
    fn process_block_gates_and_releases_each_polyphonic_note() {
        let cf = controls();
        let mut engine = engine(&cf);
        let note_on = |note| ArpInputEvent {
            offset: 0,
            kind: ArpInputKind::NoteOn {
                note,
                velocity: 1.0,
                channel: 0,
            },
        };
        let note_off = |note| ArpInputEvent {
            offset: 0,
            kind: ArpInputKind::NoteOff { note, channel: 0 },
        };

        let stereo = render::<1024>(&mut engine, &cf, &[note_on(60), note_on(64)]);
        assert_eq!(held_notes(&engine.slots), [60, 64]);
        assert!(engine
            .slots
            .iter()
            .filter(|slot| slot.held)
            .all(|slot| slot.active && slot.voice.key_held()));
        for channel in stereo {
            assert!(channel.iter().any(|sample| sample.abs() > 0.01));
        }

        render::<32>(&mut engine, &cf, &[note_off(60)]);
        assert_eq!(held_notes(&engine.slots), [64]);
        for slot in &engine.slots {
            assert_eq!(slot.voice.key_held(), slot.held);
        }

        render::<32>(&mut engine, &cf, &[note_off(64)]);
        assert!(held_notes(&engine.slots).is_empty());
        assert!(engine.slots.iter().all(|slot| !slot.voice.key_held()));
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

        for note in 48..58 {
            engine.handle_note_on(note, &cf, &lfos);
        }
        assert_eq!(
            held_notes(&engine.slots[..MAX_PRIMARY_VOICES]),
            (48..58).collect::<Vec<_>>()
        );
        for note in 58..60 {
            engine.handle_note_on(note, &cf, &lfos);
            let (primary, twins) = engine.slots.split_at(MAX_PRIMARY_VOICES);
            assert_eq!(held_notes(primary), (note - 9..=note).collect::<Vec<_>>());
            assert_eq!(primary.len(), twins.len());
            for (slot, twin) in primary.iter().zip(twins) {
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
        // The calibrated LO VCA has nonzero closed-gate feedthrough.
        for channel in stereo {
            let peak = channel
                .iter()
                .map(|sample| sample.abs())
                .fold(0.0, f32::max);
            assert!(peak < 0.002, "idle peak amplitude was {peak}");
        }
    }
}
