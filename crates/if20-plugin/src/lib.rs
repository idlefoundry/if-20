//! IF-20: real-time Korg MS-20 REV 1 / REV 2 (`Calibration::REFERENCE_2026_11_23`)
//! polyphonic stereo synthesizer with 4K 3D Blender Cycles IDLE FOUNDRY UI,
//! post-VCA REV 1 / REV 2 level matching, CA-72-style 4-LFO modulation matrix,
//! native `arp-contour` arpeggiator, and `plugin-kit-stereo` Output Stage.

pub mod agent;
pub mod arp;
pub mod character;
mod clap_export;
pub mod clipboard;
pub mod editor;
pub mod engine;
pub mod expression;
pub mod hold_worker;
pub mod lfo;
pub mod macros;
pub mod midi_learn;
pub mod output_panel;
pub mod panel;
pub mod params;
pub mod presets;
pub mod settings;
pub mod settings_card;
pub mod skins;
pub mod sound;
/// The desktop application's audio and MIDI settings as plain data, for the editor's device
/// selector (the `standalone-production` feature only).
#[cfg(feature = "standalone-production")]
pub mod standalone_settings;
pub mod typed_entry;
pub mod user_presets;
pub mod whats_new;

use arp::{ArpInputEvent, ArpInputKind, ArpTransport, ArpWatch};
use editor::Ms20Editor;
use engine::{ControlFrame, ExpressionFrame, PolyEngine, TaperTable, MAX_TOTAL_VOICES};
use expression::{centred, ExpressionState, Expressions, Heard};
use hold_worker::HoldWorker;
use lfo::LfoScope;
use ms20::calibration::Calibration;
use ms20::hi::voice::warm_shared_tables;
use nih_plug::prelude::*;
use nih_plug::wrapper::state::ParamValue;
use params::{Ms20Params, NotePriority, ParamDefault, STATE_VERSION, WAVE5_DEFAULTS};
use plugin_kit_stereo::place::Placement;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

const CAL: Calibration = Calibration::REFERENCE_2026_11_23;
const PRECOMPUTED_TABLES: &[u8] = include_bytes!("../assets/ref_2026_11_23.bin");
const SCRATCH_CAP: usize = 8192;

fn ensure_precomputed() {
    static INSTALLED: OnceLock<()> = OnceLock::new();
    INSTALLED.get_or_init(|| {
        let _ = ms20::hi::precomputed::install(PRECOMPUTED_TABLES);
    });
}

fn ensure_warm_tables() {
    static WARMED: OnceLock<()> = OnceLock::new();
    WARMED.get_or_init(|| {
        let _ = warm_shared_tables(&CAL);
    });
}

/// Lock-free audio-to-UI & UI-to-audio shared state for the 4K 3D IF-20 hardware interface.
pub struct SharedUiState {
    pub meter: panel::wave4::Meter,
    pub mg_led: AtomicU32,
    pub eg_led: AtomicU32,
    pub peak_led: AtomicU32,
    pub esp_trig_led: AtomicU32,
    pub trig_button: AtomicBool,
    pub editor_width: AtomicU32,
    pub output_panel_open: AtomicBool,
    pub auto_gain_db: AtomicU32,
    /// Packed `(pan_u16 << 16) | brightness_u16` for up to 20 active voices (`WHERE THE VOICES SOUND`).
    pub voice_dots: [AtomicU32; MAX_TOTAL_VOICES],
    /// 60 FPS oscilloscope & playhead telemetry for all 4 CA-72-style LFOs.
    pub lfo_scope: Arc<LfoScope>,
    /// Lock-free arpeggiator playhead & active key set for the `ARP` contour tab.
    pub arp_watch: Arc<ArpWatch>,
    /// The editor's PITCH wheel, -1..1, and who wrote the shared pitch bend last: read once a
    /// block, taken as the shared pitch bend whenever an editor writes it (a MIDI bend after it
    /// wins, and a stale editor's spring or close cannot undo that).
    pub ui_bend: BendSlot,
    /// The editor's MOD wheel, 0..1 (f32 bits), taken as CC 1 whenever it moves.
    pub ui_mod: AtomicU32,
    /// Generation bumped by the editor whenever a factory/user/pasted preset is applied so the
    /// audio thread cleanly silences and resets voices, envelopes, and filter states.
    pub preset_reset_gen: AtomicU64,
}

impl SharedUiState {
    /// Signals the audio thread to silence and reset all voices, envelopes, and filters on the
    /// next audio block (lock-free, zero allocations).
    pub fn request_preset_reset(&self) {
        self.preset_reset_gen.fetch_add(1, Ordering::Release);
    }
}

impl Default for SharedUiState {
    fn default() -> Self {
        Self {
            meter: Default::default(),
            mg_led: AtomicU32::new(0.8f32.to_bits()),
            eg_led: AtomicU32::new(0.0f32.to_bits()),
            peak_led: AtomicU32::new(0.0f32.to_bits()),
            esp_trig_led: AtomicU32::new(0.0f32.to_bits()),
            trig_button: AtomicBool::new(false),
            editor_width: AtomicU32::new(editor::DEFAULT_LOGICAL_W),
            output_panel_open: AtomicBool::new(true),
            auto_gain_db: AtomicU32::new(0.0f32.to_bits()),
            voice_dots: std::array::from_fn(|_| AtomicU32::new(0)),
            lfo_scope: Arc::new(LfoScope::new()),
            arp_watch: Arc::new(ArpWatch::default()),
            ui_bend: BendSlot::default(),
            ui_mod: AtomicU32::new(0.0f32.to_bits()),
            preset_reset_gen: AtomicU64::new(0),
        }
    }
}

/// The editor's PITCH wheel and the shared pitch bend's last writer, in one atomic word: a
/// generation (high 32 bits) bumped by every write, editor or MIDI, and the value's f32 bits (low
/// 32). An editor holding the wheel writes unconditionally ([`claim`](Self::claim)); a released
/// wheel's spring and an editor's close write only while that editor's own write is still the
/// latest ([`write_if_latest`](Self::write_if_latest)), so they never undo a MIDI bend that came
/// after it, nor another editor's drag. Lock-free; nothing allocated on either side.
#[derive(Debug, Default)]
pub struct BendSlot(AtomicU64);

impl BendSlot {
    fn pack(generation: u32, bend: f32) -> u64 {
        (u64::from(generation) << 32) | u64::from(bend.to_bits())
    }

    /// The word as it is now (compare it with one seen before to learn whether anyone wrote).
    pub fn word(&self) -> u64 {
        self.0.load(Ordering::Acquire)
    }

    /// The value a word holds.
    pub fn bend_of(word: u64) -> f32 {
        f32::from_bits(word as u32)
    }

    /// The value now.
    pub fn bend(&self) -> f32 {
        Self::bend_of(self.word())
    }

    fn write(&self, bend: f32) -> u64 {
        let mut now = self.word();
        loop {
            let next = Self::pack(((now >> 32) as u32).wrapping_add(1), bend);
            match self
                .0
                .compare_exchange_weak(now, next, Ordering::AcqRel, Ordering::Acquire)
            {
                Ok(_) => return next,
                Err(seen) => now = seen,
            }
        }
    }

    /// An editor holding the wheel writes `bend`, whoever wrote last. Its token (the word
    /// written) is what a later [`write_if_latest`](Self::write_if_latest) needs.
    pub fn claim(&self, bend: f32) -> u64 {
        self.write(bend)
    }

    /// Writes `bend` only if `token` (this writer's last word) is still the latest: the new
    /// token, or `None` when someone (a MIDI bend, another editor) wrote since.
    pub fn write_if_latest(&self, token: u64, bend: f32) -> Option<u64> {
        let next = Self::pack(((token >> 32) as u32).wrapping_add(1), bend);
        self.0
            .compare_exchange(token, next, Ordering::AcqRel, Ordering::Acquire)
            .ok()
            .map(|_| next)
    }

    /// A MIDI pitch bend, controllers reset or the plug-in's `reset()` on the audio thread: it
    /// is now the latest writer. The word written, which the audio thread takes as already seen.
    pub fn midi(&self, bend: f32) -> u64 {
        self.write(bend)
    }
}

/// Samples in a control chunk: the parameters' smoothers, the MIDI expression and the engine's
/// panel are stepped this often (sample-accurate automation also splits the host's block where
/// each automation event lands).
pub const CONTROL_CHUNK: usize = 32;

/// The notes, sustain and panics one host block holds for the arpeggiator and voices (four
/// times 0.1.0's 256: a block of fifteen MPE member channels' notes; Gate B P1-6).
pub const ARP_EVENTS: usize = 1024;

/// The most a sample of the output may reach, ±32 (+30 dBFS): no ordinary patch comes near it.
/// Only a runaway (a circuit solve gone wrong) is held here; 0.1.0's ±1.0 clamp, which squared
/// off every loud patch, is gone (Wave 3). A non-finite sample is silenced.
pub const RUNAWAY_CEILING: f32 = 32.0;

/// How long the host's BYPASS takes to fade the output out or back in, s (the CA-72's
/// `POWER_FADE`): a straight line, never a step.
pub const BYPASS_FADE: f64 = 0.010;

/// The QUALITY a block renders at: what QUALITY and ULTRA ask, and ULTRA whenever the host
/// renders offline (a bounce or a freeze, where no deadline is kept: the CA-72 keeps ULTRA for
/// offline renders, decisions.md R48 there). Returns `(hi, ultra)`.
#[inline]
pub fn render_quality(quality_hi: bool, ultra: bool, offline: bool) -> (bool, bool) {
    let ultra = ultra || offline;
    (quality_hi || ultra, ultra)
}

/// A sample of the output: as it is, unless non-finite (0) or a runaway (held at the ceiling).
#[inline]
pub fn safe_sample(x: f32) -> f32 {
    if x.is_finite() {
        x.clamp(-RUNAWAY_CEILING, RUNAWAY_CEILING)
    } else {
        0.0
    }
}

fn warm() {
    ensure_precomputed();
    ensure_warm_tables();
}

pub struct If20 {
    params: Arc<Ms20Params>,
    ui: Arc<SharedUiState>,
    tapers: TaperTable,
    sample_rate: f64,
    engine: Option<Box<PolyEngine>>,
    hold: HoldWorker,
    pending_hold: f64,
    cables_gen: u64,
    /// The shared pitch bend, -1..1 (outside MPE's member channels).
    shared_bend: f32,
    /// The editor's MOD wheel as last taken (`SharedUiState::ui_mod`; index 1).
    ui_wheels: [f32; 2],
    /// The PITCH wheel's word as last seen (`SharedUiState::ui_bend`): an editor wrote when it
    /// differs.
    ui_bend_seen: u64,
    expression: ExpressionState,
    notes: Expressions,
    trig_was_down: bool,
    // Pre-allocated audio-thread scratch buffers (zero allocs in `process`)
    arp_in_buf: Vec<ArpInputEvent>,
    ext_buf: Vec<f32>,
    out_l: Vec<f32>,
    out_r: Vec<f32>,
    /// The host's BYPASS fade: the output's gain, 1 playing, 0 bypassed ([`BYPASS_FADE`]).
    bypass_gain: f32,
    /// Whether the last block was rendered offline (ULTRA forced).
    offline: bool,
    /// Last seen [`SharedUiState::preset_reset_gen`] generation.
    preset_reset_gen: u64,
    /// Last output stereo sample, used for a short click-free fade-out on preset switches.
    last_out_l: f32,
    last_out_r: f32,
    declick_l: f32,
    declick_r: f32,
    declick_rem: usize,
    declick_len: usize,
}

impl Default for If20 {
    fn default() -> Self {
        let params = Arc::new(Ms20Params::default());
        let ui = Arc::new(SharedUiState::default());
        let tapers = TaperTable::new(&CAL);
        Self {
            params,
            ui,
            tapers,
            sample_rate: 48_000.0,
            engine: None,
            hold: HoldWorker::spawn(CAL, warm),
            pending_hold: 0.0,
            cables_gen: 0,
            shared_bend: 0.0,
            ui_wheels: [0.0; 2],
            ui_bend_seen: 0,
            expression: ExpressionState::new(48_000.0),
            notes: Expressions::default(),
            trig_was_down: false,
            // (Room for a dense MPE block's events: past it, events are dropped, never
            // allocated for.)
            arp_in_buf: Vec::with_capacity(ARP_EVENTS),
            ext_buf: vec![0.0; SCRATCH_CAP],
            out_l: vec![0.0; SCRATCH_CAP],
            out_r: vec![0.0; SCRATCH_CAP],
            bypass_gain: 1.0,
            offline: false,
            preset_reset_gen: 0,
            last_out_l: 0.0,
            last_out_r: 0.0,
            declick_l: 0.0,
            declick_r: 0.0,
            declick_rem: 0,
            declick_len: 72,
        }
    }
}

impl If20 {
    /// The parameters, for tests and the standalone.
    pub fn ms20_params(&self) -> &Arc<Ms20Params> {
        &self.params
    }

    /// EG2 HOLD's prepared tables swapped in so far (the worker's round trips).
    pub fn hold_swaps(&self) -> u64 {
        self.hold.swaps()
    }

    /// Whether EG2 HOLD's worker has tables waiting to be swapped in at the next block.
    pub fn hold_ready(&self) -> bool {
        self.hold.ready()
    }

    /// Stale EG2 HOLD sets (asked for before `initialize` or `reset`) handed back unswapped.
    pub fn hold_stale(&self) -> u64 {
        self.hold.stale()
    }

    /// The HOLD (0..1) every voice's EG2 tables were prepared for (`None` before `initialize`).
    pub fn table_holds(&self) -> Option<Vec<f64>> {
        let e = self.engine.as_ref()?;
        Some((0..MAX_TOTAL_VOICES).map(|i| e.table_hold(i)).collect())
    }

    /// Voice pair runs not heard so far (a worker past a block's deadline, or still holding
    /// the pair).
    pub fn late_runs(&self) -> u64 {
        self.engine.as_ref().map_or(0, |e| e.late_runs())
    }

    /// Note events and patch-cable changes still waiting for voice pairs a late worker held.
    pub fn pending_voice_events(&self) -> usize {
        self.engine.as_ref().map_or(0, |e| e.pending())
    }

    /// Voices whose circuit holds its key (waits for each pair: for tests, not the audio
    /// thread).
    pub fn keys_held(&self) -> usize {
        self.engine.as_ref().map_or(0, |e| {
            (0..MAX_TOTAL_VOICES).filter(|&i| e.key_held(i)).count()
        })
    }

    /// Number of currently active voices (`active == true`, waits for each pair: for tests, not
    /// the audio thread).
    pub fn active_voices(&self) -> usize {
        self.engine.as_deref().map_or(0, PolyEngine::active_voices)
    }

    /// Each note's own MIDI expression, as received.
    pub fn expressions(&self) -> &Expressions {
        &self.notes
    }

    /// Whether the last block played offline, so at ULTRA ([`render_quality`]).
    pub fn rendered_offline(&self) -> bool {
        self.offline
    }

    /// Whether every voice has taken ULTRA (`None` before `initialize`).
    pub fn engine_ultra(&self) -> Option<bool> {
        self.engine.as_deref().map(PolyEngine::ultra)
    }

    /// Whether every voice renders HI or ULTRA rather than LO (`None` before `initialize`).
    pub fn engine_quality_hi(&self) -> Option<bool> {
        self.engine.as_deref().map(PolyEngine::quality_hi)
    }

    /// The editor's PITCH and MOD wheels, when an editor wrote them since the last block (two
    /// atomic loads; nothing allocated).
    fn take_ui_wheels(&mut self) {
        let word = self.ui.ui_bend.word();
        let wheel = f32::from_bits(self.ui.ui_mod.load(Ordering::Relaxed));
        if word != self.ui_bend_seen {
            self.ui_bend_seen = word;
            let bend = BendSlot::bend_of(word);
            if bend.is_finite() {
                self.shared_bend = bend.clamp(-1.0, 1.0);
            }
        }
        if wheel.is_finite() && wheel != self.ui_wheels[1] {
            self.ui_wheels[1] = wheel;
            self.expression.set_mod_wheel(wheel);
        }
    }

    /// The state the editor shares with the audio thread (the tests').
    pub fn shared_ui(&self) -> &Arc<SharedUiState> {
        &self.ui
    }

    /// The shared pitch bend now, -1..1 (the tests').
    pub fn shared_bend(&self) -> f32 {
        self.shared_bend
    }

    /// The host BYPASS fade's gain now (1 playing, 0 bypassed).
    pub fn bypass_gain(&self) -> f32 {
        self.bypass_gain
    }

    /// The BYPASS fade's gain set to where BYPASS is, with no fade: at `initialize` and `reset`,
    /// which the wrappers also call after loading a state, so a session saved bypassed is
    /// silent from its first sample (and one saved playing does not fade in).
    fn sync_bypass(&mut self) {
        self.bypass_gain = if self.params.bypass.value() { 0.0 } else { 1.0 };
    }

    fn snapshot_controls(&self, step: u32, trig_sw: bool) -> ControlFrame {
        let p = &self.params;
        let sm = |fp: &FloatParam| (fp.smoothed.next_step(step) / 10.0).clamp(0.0, 1.0);
        let (quality_hi, ultra) =
            render_quality(p.quality_hi.value(), p.quality_ultra.value(), self.offline);
        let mut macro_offs = [0.0f32; lfo::LfoModTarget::COUNT];
        macros::add_offsets(
            &p.macro_patch.patch.routing(),
            &p.macro_values(step),
            &mut macro_offs,
        );
        ControlFrame {
            wave1: p.wave1.value(),
            pw: sm(&p.pw),
            scale1: p.scale1.value(),
            porta: sm(&p.porta),
            wave2: p.wave2.value(),
            pitch: sm(&p.pitch),
            scale2: p.scale2.value(),
            tune: sm(&p.tune),
            lvl1: sm(&p.lvl1),
            lvl2: sm(&p.lvl2),
            fm_mg: sm(&p.fm_mg),
            fm_eg1: sm(&p.fm_eg1),
            hp_cut: sm(&p.hp_cut),
            hp_peak: sm(&p.hp_peak),
            hp_mg: sm(&p.hp_mg),
            hp_eg2: sm(&p.hp_eg2),
            lp_cut: sm(&p.lp_cut),
            lp_peak: sm(&p.lp_peak),
            lp_mg: sm(&p.lp_mg),
            lp_eg2: sm(&p.lp_eg2),
            mg_wave: sm(&p.mg_wave),
            mg_freq: sm(&p.mg_freq),
            eg1_delay: sm(&p.eg1_delay),
            eg1_attack: sm(&p.eg1_attack),
            eg1_release: sm(&p.eg1_release),
            eg2_hold: (p.eg2_hold.value() / 10.0).clamp(0.0, 1.0),
            eg2_attack: sm(&p.eg2_attack),
            eg2_decay: sm(&p.eg2_decay),
            eg2_sustain: sm(&p.eg2_sustain),
            eg2_release: sm(&p.eg2_release),
            volume: sm(&p.volume),
            esp_level: sm(&p.esp_level),
            esp_low: sm(&p.esp_low),
            esp_high: sm(&p.esp_high),
            esp_cv: sm(&p.esp_cv),
            esp_thr: sm(&p.esp_thr),
            sync: p.sync.value(),
            fm: p.fm.value(),
            ftype: p.ftype.value(),
            quality_hi,
            ultra,
            macro_offs,
            trig_sw,
            poly: p.poly.value(),
            unison: p.unison.value(),
            voices: p.voices.value().clamp(2, 10) as usize,
            entropy: p.entropy.value().clamp(0.0, 1.0),
            priority: NotePriority::from_i32(p.note_priority.value()),
            retrigger: p.retrigger.value(),
            doubled: p.doubled.value(),
            placement: Placement::from_index(p.placement.value().max(0) as usize),
            spread: p.spread.smoothed.next_step(step).clamp(0.0, 1.0),
            inner: p.inner.smoothed.next_step(step).clamp(0.0, 1.0),
            double_cents: p.double.smoothed.next_step(step).clamp(0.0, 100.0),
            drive_db: p.drive.smoothed.next_step(step).clamp(0.0, 24.0),
            auto_gain: p.auto_gain.value(),
            level_db: p.level.smoothed.next_step(step).clamp(-30.0, 12.0),
        }
    }

    /// The patchbay's cables, if the editor changed them (the matrix precomputed off the audio
    /// thread: nothing cloned or allocated here).
    fn sync_cables(&mut self) {
        let gen = self.params.cables.generation();
        if gen == self.cables_gen {
            return;
        }
        let Some(eng) = self.engine.as_mut() else {
            return;
        };
        if let Some((matrix, gen)) = self.params.cables.try_matrix() {
            eng.set_patch(matrix);
            self.cables_gen = gen;
        }
    }

    fn push_arp(&mut self, offset: u32, kind: ArpInputKind) {
        // A pedal moved again at the same instant: only where it ends up counts.
        if matches!(kind, ArpInputKind::Sustain(_)) {
            if let Some(last) = self.arp_in_buf.last_mut() {
                if last.offset == offset && matches!(last.kind, ArpInputKind::Sustain(_)) {
                    last.kind = kind;
                    return;
                }
            }
        }
        // A key released again at the same instant, with no press of it since the earlier
        // release (or a panic) at that instant, changes nothing: it is dropped, so that a flood
        // of duplicates never fills the scratch ahead of a release that matters.
        if let ArpInputKind::NoteOff { note, channel } = kind {
            if self.redundant_release(offset, note, channel) {
                return;
            }
        }
        // (Note-ons stop a quarter short of the end and the pedal an eighth: the rest is kept
        // for note-offs and panics, so a flood never leaves a note hung. Nothing allocated.)
        let room = self.arp_in_buf.capacity() - self.arp_in_buf.len();
        let keep = match kind {
            ArpInputKind::NoteOn { .. } => ARP_EVENTS / 4,
            ArpInputKind::Sustain(_) => ARP_EVENTS / 8,
            ArpInputKind::NoteOff { .. } | ArpInputKind::AllNotesOff => 0,
        };
        if room > keep {
            self.arp_in_buf.push(ArpInputEvent { offset, kind });
            return;
        }
        // Full of releases and what came with them: a release is never lost, the latest
        // earlier note-on or pedal gives way (`remove` shifts in place).
        let release = |k: &ArpInputKind| {
            matches!(k, ArpInputKind::NoteOff { .. } | ArpInputKind::AllNotesOff)
        };
        if !release(&kind) {
            return;
        }
        if let Some(i) = self.arp_in_buf.iter().rposition(|e| !release(&e.kind)) {
            self.arp_in_buf.remove(i);
            self.arp_in_buf.push(ArpInputEvent { offset, kind });
            return;
        }
        // Nothing but releases: a panic releases every key, so it takes the place of the
        // latest single release before it (whatever that one released, it releases too).
        if matches!(kind, ArpInputKind::AllNotesOff) {
            if let Some(i) = self
                .arp_in_buf
                .iter()
                .rposition(|e| matches!(e.kind, ArpInputKind::NoteOff { .. }))
            {
                self.arp_in_buf.remove(i);
                self.arp_in_buf.push(ArpInputEvent { offset, kind });
            }
        }
    }

    /// Whether a release of `(channel, note)` at `offset` repeats one already buffered at that
    /// offset (a release of that key, or a panic) with no press of that key after it.
    fn redundant_release(&self, offset: u32, note: u8, channel: u8) -> bool {
        for e in self.arp_in_buf.iter().rev() {
            if e.offset != offset {
                return false;
            }
            match e.kind {
                ArpInputKind::NoteOn {
                    note: n,
                    channel: ch,
                    ..
                } if n == note && ch == channel => return false,
                ArpInputKind::NoteOff {
                    note: n,
                    channel: ch,
                } if n == note && ch == channel => return true,
                ArpInputKind::AllNotesOff => return true,
                _ => {}
            }
        }
        false
    }

    /// One MIDI event at `offset` into the current chunk.
    fn handle_event(
        &mut self,
        ev: NoteEvent<()>,
        offset: u32,
        context: &mut impl ProcessContext<Self>,
    ) {
        match ev {
            NoteEvent::NoteOn {
                note,
                velocity,
                channel,
                ..
            } => {
                self.notes.note_on(channel, note);
                self.push_arp(
                    offset,
                    ArpInputKind::NoteOn {
                        note,
                        velocity,
                        channel,
                    },
                );
            }
            NoteEvent::NoteOff { note, channel, .. } | NoteEvent::Choke { note, channel, .. } => {
                self.notes.note_off(channel, note);
                self.push_arp(offset, ArpInputKind::NoteOff { note, channel });
            }
            NoteEvent::MidiPitchBend { channel, value, .. } => {
                if self.notes.pitch_bend(channel, value) == Heard::Shared {
                    self.shared_bend = if value.is_finite() {
                        (value * 2.0 - 1.0).clamp(-1.0, 1.0)
                    } else {
                        0.0
                    };
                    // The latest writer now: an editor's spring or close no longer undoes it.
                    self.ui_bend_seen = self.ui.ui_bend.midi(self.shared_bend);
                }
            }
            NoteEvent::MidiChannelPressure {
                channel, pressure, ..
            } => {
                if self.notes.channel_pressure(channel, pressure) == Heard::Shared {
                    self.expression.set_aftertouch(pressure);
                }
            }
            NoteEvent::PolyPressure {
                channel,
                note,
                pressure,
                ..
            } => self.notes.poly_pressure(channel, note, pressure),
            NoteEvent::MidiCC {
                channel,
                cc,
                value,
                timing,
            } => {
                // (An MPE member channel's CC 74 is its note's timbre, never a learned control:
                // fifteen channels of it would move the learned knob with every note.)
                if !(cc == expression::TIMBRE_CC && self.notes.is_member(channel)) {
                    midi_learn::control_change(&self.params, context, channel, cc, value, timing);
                }
                if self.notes.cc(channel, cc, value) == Heard::Own {
                    return;
                }
                match cc {
                    1 => self.expression.set_mod_wheel(value),
                    expression::TIMBRE_CC => self.expression.set_timbre(centred(value)),
                    64 => self.push_arp(offset, ArpInputKind::Sustain(value >= 0.5)),
                    121 => {
                        self.expression.reset_controllers();
                        self.shared_bend = 0.0;
                        self.ui_bend_seen = self.ui.ui_bend.midi(0.0);
                    }
                    // All Sound Off (120) releases every note as All Notes Off (123) does: the
                    // circuit's envelopes and filters decay as they would on the hardware rather
                    // than being cut mid-cycle.
                    120 | 123 => {
                        self.notes.release();
                        self.push_arp(offset, ArpInputKind::AllNotesOff);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

impl Plugin for If20 {
    const NAME: &'static str = "IF-20";
    const VENDOR: &'static str = "Idle Foundry";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: None,
        main_output_channels: NonZeroU32::new(2),
        aux_input_ports: &[new_nonzero_u32(2)],
        aux_output_ports: &[],
        names: PortNames {
            layout: Some("Stereo + ESP Ext In"),
            main_input: None,
            main_output: Some("Signal Out"),
            aux_inputs: &["ESP Signal In"],
            aux_outputs: &[],
        },
    }];

    const MIDI_INPUT: MidiConfig = MidiConfig::MidiCCs;
    const SAMPLE_ACCURATE_AUTOMATION: bool = true;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        Some(Box::new(Ms20Editor::new(
            Arc::clone(&self.params),
            Arc::clone(&self.ui),
        )))
    }

    /// A state saved by an earlier IF-20 (0.1.0 wrote no `state_version`), made this build's:
    /// the kit's MIDI map from the old bindings, and each parameter it did not have at the value
    /// that plays as 0.1.0 did (nih-plug leaves a parameter a state lacks where it was, so a
    /// session would otherwise inherit the instance's).
    fn filter_state(state: &mut PluginState) {
        midi_learn::filter_state(&mut state.fields);
        for (id, value) in params::EXPRESSION_DEFAULTS {
            state
                .params
                .entry(id.to_owned())
                .or_insert(ParamValue::F32(value));
        }
        for (id, value) in WAVE5_DEFAULTS {
            state.params.entry(id.to_owned()).or_insert(match value {
                ParamDefault::Bool(b) => ParamValue::Bool(b),
                ParamDefault::F32(v) => ParamValue::F32(v),
            });
        }
        state
            .fields
            .entry("macro_patch".to_owned())
            .or_insert_with(|| {
                serde_json::to_string(&macros::SavedMacroPatch::default()).unwrap_or_default()
            });
        state
            .fields
            .entry("mpe_mode".to_owned())
            .or_insert_with(|| u32::from(expression::Mode::Auto.code()).to_string());
        state
            .fields
            .insert("state_version".to_owned(), STATE_VERSION.to_string());
    }

    fn initialize(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        context: &mut impl InitContext<Self>,
    ) -> bool {
        // The voices' paths are aligned inside the engine (HI's change of rate and ULTRA keep
        // the output where it was): the host compensates nothing (the CA-72 reports its one
        // latency here too).
        context.set_latency_samples(0);
        self.offline = buffer_config.process_mode == ProcessMode::Offline;
        ensure_precomputed();
        ensure_warm_tables();
        let sample_rate = f64::from(buffer_config.sample_rate);

        let max_f = (buffer_config.max_buffer_size as usize).max(SCRATCH_CAP);
        if self.ext_buf.len() < max_f {
            self.ext_buf.resize(max_f, 0.0);
            self.out_l.resize(max_f, 0.0);
            self.out_r.resize(max_f, 0.0);
        }

        let cf = self.snapshot_controls(1, false);
        let zero_offs = [0.0f32; lfo::LfoModTarget::COUNT];
        let panel = cf.to_panel(&self.tapers, &zero_offs);
        let max_block = (buffer_config.max_buffer_size as usize).max(1);

        match PolyEngine::new(&panel, &CAL, sample_rate, max_block) {
            Ok(mut eng) => {
                self.sample_rate = sample_rate;
                self.expression.set_sample_rate(buffer_config.sample_rate);
                self.pending_hold = panel.eg2.hold;
                // (A hold asked for the old engine is not this one's.)
                self.hold.renew();
                // Share the engine's ArpWatch with the UI state lock-free
                let watch_ptr = eng.arp.watch();
                self.ui.arp_watch.publish(&watch_ptr.read());
                eng.arp.sync_records(&self.params.arp_records);
                if let Some(old) = self.engine.replace(Box::new(eng)) {
                    self.hold.retire(old);
                }
                self.cables_gen = 0;
                self.sync_cables();
                self.sync_bypass();
                self.preset_reset_gen = self.ui.preset_reset_gen.load(Ordering::Acquire);
                self.declick_len = ((0.0015 * sample_rate).round() as usize).clamp(32, 128);
                self.declick_rem = 0;
                self.last_out_l = 0.0;
                self.last_out_r = 0.0;
                true
            }
            Err(error) => {
                nih_warn!("IF-20 initialization failed at {sample_rate} Hz: {error}");
                false
            }
        }
    }

    fn reset(&mut self) {
        // A hold in flight is discarded, and the present HOLD asked for again at the next block
        // (no HOLD is below 0).
        self.hold.renew();
        self.pending_hold = -1.0;
        self.expression.reset();
        self.notes.release();
        self.notes.reset_controllers();
        self.shared_bend = 0.0;
        // The latest writer now, as CC 121 is: a released wheel's stale spring cannot undo it.
        self.ui_bend_seen = self.ui.ui_bend.midi(0.0);
        if let Some(eng) = self.engine.as_mut() {
            eng.silence_and_reset();
        }
        self.trig_was_down = false;
        self.preset_reset_gen = self.ui.preset_reset_gen.load(Ordering::Acquire);
        self.declick_rem = 0;
        self.last_out_l = 0.0;
        self.last_out_r = 0.0;
        self.sync_bypass();
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let frames = buffer.samples();
        if frames == 0 {
            return ProcessStatus::KeepAlive;
        }
        let n = frames.min(self.out_l.len());
        // An offline render (a bounce) plays ULTRA ([`render_quality`]); the switch is the
        // voices' own, never a step.
        self.offline = context.process_mode() == ProcessMode::Offline;
        self.hold.poll(self.engine.as_deref_mut());
        self.sync_cables();
        self.notes.mode = self.params.mpe_mode();
        self.take_ui_wheels();

        // Gather optional sidechain ESP external audio input
        if let Some(aux_in) = aux.inputs.first() {
            let chs = aux_in.as_slice_immutable();
            if !chs.is_empty() {
                let inv = 1.0 / chs.len() as f32;
                for i in 0..n {
                    let mut sum = 0.0f32;
                    for ch in chs {
                        if i < ch.len() {
                            sum += ch[i];
                        }
                    }
                    self.ext_buf[i] = sum * inv;
                }
            } else {
                self.ext_buf[..n].fill(0.0);
            }
        } else {
            self.ext_buf[..n].fill(0.0);
        }

        let trig_now = self.ui.trig_button.load(Ordering::Relaxed);
        let tr = context.transport();
        let transport = ArpTransport {
            bpm: tr.tempo,
            playing: tr.playing,
            beat_pos: tr.pos_beats(),
        };
        let arp_params = self.params.arp_values();
        let lfo_settings = self.params.lfo_settings();
        let lfo_routing = self.params.lfo_patch.patch.routing();

        let Some(mut eng) = self.engine.take() else {
            // Not initialized: drain the events and give silence.
            while context.next_event().is_some() {}
            for ch in buffer.as_slice() {
                ch.fill(0.0);
            }
            return ProcessStatus::KeepAlive;
        };
        let reset_gen = self.ui.preset_reset_gen.load(Ordering::Acquire);
        if reset_gen != self.preset_reset_gen {
            self.preset_reset_gen = reset_gen;
            self.notes.release();
            eng.silence_and_reset();
            if self.last_out_l.abs().max(self.last_out_r.abs()) > 1e-6 {
                self.declick_l = self.last_out_l;
                self.declick_r = self.last_out_r;
                self.declick_rem = self.declick_len;
            } else {
                self.declick_rem = 0;
            }
        }
        eng.arp.sync_records(&self.params.arp_records);
        let p = &self.params;
        // The voices' deadline: a share of the block's period from now (the CA-72's, decisions.md
        // R11 there); none offline, where every voice is waited for. (A stalled worker held the
        // host's thread for its whole stall while every voice was waited for: Gate B P1-5.)
        let deadline = (context.process_mode() != ProcessMode::Offline).then(|| {
            std::time::Instant::now()
                + std::time::Duration::from_secs_f64(
                    n as f64 / self.sample_rate.max(1.0) * engine::DEADLINE,
                )
        });
        eng.begin_block(
            p.poly.value() || p.unison.value() || p.doubled.value(),
            deadline,
        );

        // The block in control chunks: each chunk's MIDI at its offset, the smoothers stepped,
        // the engine's panel and expression set, and its samples rendered.
        let mut next_event = context.next_event();
        let mut start = 0usize;
        while start < n {
            let len = CONTROL_CHUNK.min(n - start);
            let end = start + len;
            self.arp_in_buf.clear();
            if start == 0 && trig_now != self.trig_was_down {
                self.trig_was_down = trig_now;
                let kind = if trig_now {
                    ArpInputKind::NoteOn {
                        note: 60,
                        velocity: 1.0,
                        channel: 0,
                    }
                } else {
                    ArpInputKind::NoteOff {
                        note: 60,
                        channel: 0,
                    }
                };
                self.push_arp(0, kind);
            }
            while let Some(ev) = next_event {
                let at = ev.timing() as usize;
                // (An event past the block's end is taken in its last chunk.)
                if at >= end && end < n {
                    break;
                }
                let offset = at.saturating_sub(start).min(len - 1) as u32;
                self.handle_event(ev, offset, context);
                next_event = context.next_event();
            }

            let cf = self.snapshot_controls(len as u32, trig_now);
            // EG2 HOLD's tables rebuilt off the audio thread when it moves.
            let hold_val = self
                .tapers
                .eval_norm(self.tapers.eg2_hold, f64::from(cf.eg2_hold));
            if (hold_val - self.pending_hold).abs() > 1e-4 {
                self.pending_hold = hold_val;
                let zero_offs = [0.0f32; lfo::LfoModTarget::COUNT];
                self.hold.request(cf.to_panel(&self.tapers, &zero_offs));
            }

            self.expression.advance(len);
            let routing = self.params.routing(len as u32);
            let frame = ExpressionFrame {
                notes: &self.notes,
                routing,
                bend_st: f64::from(self.shared_bend * routing.bend_range),
                wheel: self.expression.mod_wheel_smoothed(),
                pressure: self.expression.aftertouch_smoothed(),
                timbre: self.expression.timbre_smoothed(),
            };
            let bpm = transport.tempo();
            let at_chunk = ArpTransport {
                beat_pos: transport
                    .beat_pos
                    .map(|b| b + start as f64 * bpm / (60.0 * self.sample_rate)),
                ..transport
            };
            eng.process_chunk(
                &cf,
                &arp_params,
                &self.arp_in_buf,
                at_chunk,
                &lfo_settings,
                &lfo_routing,
                &self.ui.lfo_scope,
                &frame,
                &self.ext_buf[start..end],
                &mut self.out_l[start..end],
                &mut self.out_r[start..end],
            );
            start = end;
        }
        // Events past the scratch buffer's end (never with the host's block size honoured).
        while let Some(ev) = next_event {
            self.handle_event(ev, 0, context);
            next_event = context.next_event();
        }
        eng.end_block();
        self.hold.flush();
        let tel = eng.telemetry();

        // Publish latest Arp sequence lock-free to UI
        self.ui.arp_watch.publish(&eng.arp.sequence());
        self.engine = Some(eng);

        // Click-free short linear fade-out of the previous output sample on preset switch.
        if self.declick_rem > 0 {
            let inv = 1.0 / self.declick_len.max(1) as f32;
            let take = self.declick_rem.min(n);
            for i in 0..take {
                self.declick_rem -= 1;
                let fade = self.declick_rem as f32 * inv;
                self.out_l[i] += self.declick_l * fade;
                self.out_r[i] += self.declick_r * fade;
            }
        }

        // The host's BYPASS: the output faded out (and back in) along a straight line.
        let bypass_to = if self.params.bypass.value() { 0.0 } else { 1.0 };
        let bypass_step = (1.0 / (BYPASS_FADE * self.sample_rate.max(1.0))) as f32;
        let mut gain = self.bypass_gain;
        if gain != bypass_to || gain != 1.0 {
            for (l, r) in self.out_l[..n].iter_mut().zip(self.out_r[..n].iter_mut()) {
                gain = if gain < bypass_to {
                    (gain + bypass_step).min(bypass_to)
                } else {
                    (gain - bypass_step).max(bypass_to)
                };
                *l *= gain;
                *r *= gain;
            }
        }
        self.bypass_gain = gain;
        self.last_out_l = safe_sample(self.out_l[n - 1]);
        self.last_out_r = safe_sample(self.out_r[n - 1]);

        // Write the stereo output: as rendered, only non-finite samples and runaways held.
        let mut block_peak = 0.0_f32;
        let out_chs = buffer.as_slice();
        if let [ch_l, ch_r, ..] = out_chs {
            for ((dst_l, dst_r), (&sl, &sr)) in ch_l
                .iter_mut()
                .zip(ch_r.iter_mut())
                .zip(self.out_l.iter().zip(self.out_r.iter()))
                .take(n)
            {
                let l = safe_sample(sl);
                let r = safe_sample(sr);
                *dst_l = l;
                *dst_r = r;
                block_peak = block_peak.max(l.abs()).max(r.abs());
            }
        } else if let Some(ch0) = out_chs.first_mut() {
            for i in 0..n {
                let m = safe_sample(0.5 * (self.out_l[i] + self.out_r[i]));
                ch0[i] = m;
                block_peak = block_peak.max(m.abs());
            }
        }

        self.ui.meter.publish(
            tel.gate,
            tel.eg1,
            tel.cutoff_offsets,
            &self.out_l[..n],
            &self.out_r[..n],
        );

        // Publish telemetry lock-free to 4K UI
        self.ui
            .mg_led
            .store(tel.mg_led.to_bits(), Ordering::Relaxed);
        self.ui
            .eg_led
            .store(tel.eg_led.to_bits(), Ordering::Relaxed);
        let prev_peak = f32::from_bits(self.ui.peak_led.load(Ordering::Relaxed));
        let next_peak = (block_peak * 1.4)
            .max(tel.peak_led)
            .min(1.0)
            .max(prev_peak * 0.85);
        self.ui
            .peak_led
            .store(next_peak.to_bits(), Ordering::Relaxed);
        self.ui.esp_trig_led.store(
            tel.esp_trig_led.clamp(0.0, 1.0).to_bits(),
            Ordering::Relaxed,
        );
        self.ui
            .auto_gain_db
            .store(tel.auto_gain_db.to_bits(), Ordering::Relaxed);
        for (slot, &(pan, br)) in self.ui.voice_dots.iter().zip(tel.voice_dots.iter()) {
            let pan_u = ((pan.clamp(-1.0, 1.0) * 0.5 + 0.5) * 65535.0).round() as u32;
            let br_u = (br.clamp(0.0, 1.0) * 65535.0).round() as u32;
            slot.store((pan_u << 16) | br_u, Ordering::Relaxed);
        }

        ProcessStatus::KeepAlive
    }
}

impl ClapPlugin for If20 {
    const CLAP_ID: &'static str = "com.idlefoundry.if-20";
    const CLAP_DESCRIPTION: Option<&'static str> = Some(
        "Korg MS-20 (REV 1 / REV 2, 2026-11-23 reference hardware) polyphonic stereo synthesizer",
    );
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::Instrument,
        ClapFeature::Synthesizer,
        ClapFeature::Stereo,
    ];
}

pub use clap_export::clap_entry;
