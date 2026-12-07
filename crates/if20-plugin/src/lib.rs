//! IF-20: real-time Korg MS-20 REV 1 / REV 2 (`Calibration::REFERENCE_2026_11_23`)
//! polyphonic stereo synthesizer with 4K 3D Blender Cycles IDLE FOUNDRY UI,
//! post-VCA REV 1 / REV 2 level matching, CA-72-style 4-LFO modulation matrix,
//! Ohr/Olifant native `arp-contour` arpeggiator, and `plugin-kit-stereo` Output Stage.

pub mod arp;
pub mod character;
mod clap_export;
pub mod editor;
pub mod engine;
pub mod expression;
pub mod lfo;
pub mod midi_learn;
pub mod output_panel;
pub mod panel;
pub mod params;
pub mod pool;
pub mod presets;
pub mod user_presets;

use arp::{ArpInputEvent, ArpInputKind, ArpTransport, ArpWatch};
use editor::Ms20Editor;
use engine::{ControlFrame, PolyEngine, TaperTable, MAX_TOTAL_VOICES};
use expression::ExpressionState;
use lfo::LfoScope;
use midi_learn::apply_learned;
use ms20::calibration::Calibration;
use ms20::hi::eg2_events::PreparedHold;
use ms20::hi::patchbay::PatchMatrix;
use ms20::hi::voice::{warm_shared_tables, Voice};
use ms20_circuit::panel::Panel;
use nih_plug::prelude::*;
use params::{Ms20Params, NotePriority};
use plugin_kit_stereo::place::Placement;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, OnceLock};
use std::thread::{self, JoinHandle};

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
}

impl Default for SharedUiState {
    fn default() -> Self {
        Self {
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
        }
    }
}

enum WorkerReq {
    RebuildHold { panel: Box<Panel> },
    DropEngine(Box<PolyEngine>),
    Shutdown,
}

enum WorkerResp {
    Hold(Vec<PreparedHold>, f64),
}

struct Worker {
    tx: Sender<WorkerReq>,
    rx: Receiver<WorkerResp>,
    handle: Option<JoinHandle<()>>,
}

impl Worker {
    fn spawn() -> Self {
        let (req_tx, req_rx) = mpsc::channel::<WorkerReq>();
        let (resp_tx, resp_rx) = mpsc::channel::<WorkerResp>();
        let handle = thread::Builder::new()
            .name("if20-worker".into())
            .spawn(move || {
                ensure_precomputed();
                ensure_warm_tables();
                let _ = ms20::hi::voice::warm_voice_template(&CAL, 48_000.0);
                while let Ok(first) = req_rx.recv() {
                    let mut rebuild_hold: Option<Box<Panel>> = None;
                    let mut shutdown = false;
                    let mut handle_msg = |msg: WorkerReq| match msg {
                        WorkerReq::RebuildHold { panel } => rebuild_hold = Some(panel),
                        WorkerReq::DropEngine(e) => drop(e),
                        WorkerReq::Shutdown => shutdown = true,
                    };
                    handle_msg(first);
                    while let Ok(more) = req_rx.try_recv() {
                        handle_msg(more);
                    }
                    if shutdown {
                        break;
                    }
                    if let Some(panel) = rebuild_hold {
                        let mut preps = Vec::with_capacity(MAX_TOTAL_VOICES);
                        let mut ok = true;
                        for _ in 0..MAX_TOTAL_VOICES {
                            if let Ok(prep) = Voice::prepare_eg2_hold(&CAL, &panel) {
                                preps.push(prep);
                            } else {
                                ok = false;
                                break;
                            }
                        }
                        if ok {
                            let _ = resp_tx.send(WorkerResp::Hold(preps, panel.eg2.hold));
                        }
                    }
                }
            })
            .ok();
        Self {
            tx: req_tx,
            rx: resp_rx,
            handle,
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.tx.send(WorkerReq::Shutdown);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

pub struct If20Test {
    params: Arc<Ms20Params>,
    ui: Arc<SharedUiState>,
    tapers: TaperTable,
    sample_rate: f64,
    engine: Option<Box<PolyEngine>>,
    worker: Worker,
    pending_hold: f64,
    cables_gen: u64,
    pitch_bend_st: f64,
    expression: ExpressionState,
    trig_was_down: bool,
    // Pre-allocated audio-thread scratch buffers (zero allocs in `process`)
    arp_in_buf: Vec<ArpInputEvent>,
    ext_buf: Vec<f32>,
    out_l: Vec<f32>,
    out_r: Vec<f32>,
}

impl Default for If20Test {
    fn default() -> Self {
        let params = Arc::new(Ms20Params::default());
        let ui = Arc::new(SharedUiState::default());
        let tapers = TaperTable::new(&CAL);
        let worker = Worker::spawn();
        Self {
            params,
            ui,
            tapers,
            sample_rate: 48_000.0,
            engine: None,
            worker,
            pending_hold: 0.0,
            cables_gen: 0,
            pitch_bend_st: 0.0,
            expression: ExpressionState::new(48_000.0),
            trig_was_down: false,
            arp_in_buf: Vec::with_capacity(256),
            ext_buf: vec![0.0; SCRATCH_CAP],
            out_l: vec![0.0; SCRATCH_CAP],
            out_r: vec![0.0; SCRATCH_CAP],
        }
    }
}

impl If20Test {
    fn snapshot_controls(&self, step: u32, trig_sw: bool) -> ControlFrame {
        let p = &self.params;
        let sm = |fp: &FloatParam| (fp.smoothed.next_step(step) / 10.0).clamp(0.0, 1.0);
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
            quality_hi: p.quality_hi.value(),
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

    fn sync_cables(&mut self) {
        let gen = self.params.cables.generation();
        if gen == self.cables_gen {
            return;
        }
        let Some(eng) = self.engine.as_mut() else {
            return;
        };
        if let Some(saved) = self.params.cables.try_snapshot() {
            let mut matrix = PatchMatrix::new();
            for c in &saved {
                matrix.connect_ids(&c.from, &c.to);
            }
            eng.set_patch(matrix);
            self.cables_gen = gen;
        }
    }

    fn poll_worker(&mut self) {
        while let Ok(resp) = self.worker.rx.try_recv() {
            match resp {
                WorkerResp::Hold(prep, hold) => {
                    if let Some(eng) = self.engine.as_mut() {
                        eng.swap_eg2_hold(prep, hold);
                    }
                }
            }
        }
    }
}

impl Plugin for If20Test {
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
    const SAMPLE_ACCURATE_AUTOMATION: bool = false;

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

    fn initialize(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl InitContext<Self>,
    ) -> bool {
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

        match PolyEngine::new(&panel, &CAL, sample_rate) {
            Ok(mut eng) => {
                self.sample_rate = sample_rate;
                self.expression.set_sample_rate(buffer_config.sample_rate);
                self.pending_hold = panel.eg2.hold;
                // Share the engine's ArpWatch with the UI state lock-free
                let watch_ptr = eng.arp.watch();
                self.ui.arp_watch.publish(&watch_ptr.read());
                eng.arp.sync_records(&self.params.arp_records);
                if let Some(old) = self.engine.replace(Box::new(eng)) {
                    let _ = self.worker.tx.send(WorkerReq::DropEngine(old));
                }
                self.cables_gen = 0;
                self.sync_cables();
                true
            }
            Err(error) => {
                nih_warn!("IF-20 initialization failed at {sample_rate} Hz: {error}");
                false
            }
        }
    }

    fn reset(&mut self) {
        self.expression.reset();
        if let Some(eng) = self.engine.as_mut() {
            eng.all_notes_off();
            eng.arp.reset();
            eng.set_midi_controllers(self.pitch_bend_st, 0.0, 0.0);
        }
        self.trig_was_down = false;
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
        self.poll_worker();
        self.sync_cables();

        let trig_now = self.ui.trig_button.load(Ordering::Relaxed);

        // Collect all MIDI events for this block without allocating
        self.arp_in_buf.clear();
        if trig_now != self.trig_was_down {
            self.trig_was_down = trig_now;
            if self.arp_in_buf.len() < self.arp_in_buf.capacity() {
                self.arp_in_buf.push(ArpInputEvent {
                    offset: 0,
                    kind: if trig_now {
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
                    },
                });
            }
        }

        let mut next_event = context.next_event();
        while let Some(ev) = next_event {
            match ev {
                NoteEvent::NoteOn {
                    timing,
                    note,
                    velocity,
                    channel,
                    ..
                } => {
                    if self.arp_in_buf.len() < self.arp_in_buf.capacity() {
                        self.arp_in_buf.push(ArpInputEvent {
                            offset: timing.min(frames.saturating_sub(1) as u32),
                            kind: ArpInputKind::NoteOn {
                                note,
                                velocity,
                                channel,
                            },
                        });
                    }
                }
                NoteEvent::NoteOff {
                    timing,
                    note,
                    channel,
                    ..
                }
                | NoteEvent::Choke {
                    timing,
                    note,
                    channel,
                    ..
                } => {
                    if self.arp_in_buf.len() < self.arp_in_buf.capacity() {
                        self.arp_in_buf.push(ArpInputEvent {
                            offset: timing.min(frames.saturating_sub(1) as u32),
                            kind: ArpInputKind::NoteOff { note, channel },
                        });
                    }
                }
                NoteEvent::MidiPitchBend { value, .. } => {
                    self.pitch_bend_st = (f64::from(value) - 0.5) * 4.0;
                }
                NoteEvent::MidiCC {
                    channel,
                    cc,
                    value,
                    timing,
                } => {
                    if let Some((idx, norm)) =
                        self.params.midi_map.map.incoming_cc(channel, cc, value)
                    {
                        apply_learned(&self.params, context, idx, norm, timing);
                    }

                    let arp_event = match cc {
                        1 => {
                            self.expression.set_mod_wheel(value);
                            None
                        }
                        64 => Some(ArpInputKind::Sustain(value >= 0.5)),
                        123 => Some(ArpInputKind::AllNotesOff),
                        _ => None,
                    };
                    if let Some(kind) = arp_event {
                        if self.arp_in_buf.len() < self.arp_in_buf.capacity() {
                            self.arp_in_buf.push(ArpInputEvent {
                                offset: timing.min(frames.saturating_sub(1) as u32),
                                kind,
                            });
                        }
                    }
                }
                NoteEvent::MidiChannelPressure { pressure, .. } => {
                    self.expression.set_aftertouch(pressure);
                }
                _ => {}
            }
            next_event = context.next_event();
        }

        let cf = self.snapshot_controls(frames as u32, trig_now);

        // Request off-audio-thread EG2 Hold rebuild if `eg2_hold` changed
        let hold_val = self
            .tapers
            .eval_norm(self.tapers.eg2_hold, f64::from(cf.eg2_hold));
        if (hold_val - self.pending_hold).abs() > 1e-4 {
            self.pending_hold = hold_val;
            let zero_offs = [0.0f32; lfo::LfoModTarget::COUNT];
            let p = cf.to_panel(&self.tapers, &zero_offs);
            let _ = self
                .worker
                .tx
                .send(WorkerReq::RebuildHold { panel: Box::new(p) });
        }

        self.expression.advance(frames);

        // Gather optional sidechain ESP external audio input
        let n = frames.min(self.out_l.len());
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

        let tr = context.transport();
        let transport = ArpTransport {
            bpm: tr.tempo,
            playing: tr.playing,
            beat_pos: tr.pos_beats(),
        };
        let arp_params = self.params.arp_values();
        let lfo_settings = self.params.lfo_settings();
        let lfo_routing = self.params.lfo_patch.patch.routing();

        let mut block_peak = 0.0_f32;
        if let Some(eng) = self.engine.as_mut() {
            eng.arp.sync_records(&self.params.arp_records);
            eng.set_midi_controllers(
                self.pitch_bend_st,
                self.expression.mod_wheel_smoothed(),
                self.expression.aftertouch_smoothed(),
            );
            let tel = eng.process_block(
                &cf,
                &arp_params,
                &self.arp_in_buf,
                transport,
                &lfo_settings,
                &lfo_routing,
                &self.ui.lfo_scope,
                &self.ext_buf[..n],
                &mut self.out_l[..n],
                &mut self.out_r[..n],
            );

            // Publish latest Arp sequence lock-free to UI
            self.ui.arp_watch.publish(&eng.arp.sequence());

            // Write stereo output buffer cleanly
            let out_chs = buffer.as_slice();
            if let [ch_l, ch_r, ..] = out_chs {
                for ((dst_l, dst_r), (&sl, &sr)) in ch_l
                    .iter_mut()
                    .zip(ch_r.iter_mut())
                    .zip(self.out_l.iter().zip(self.out_r.iter()))
                    .take(n)
                {
                    let l = sl.clamp(-1.0, 1.0);
                    let r = sr.clamp(-1.0, 1.0);
                    *dst_l = l;
                    *dst_r = r;
                    block_peak = block_peak.max(l.abs()).max(r.abs());
                }
            } else if let Some(ch0) = out_chs.first_mut() {
                for i in 0..n {
                    let m = (0.5 * (self.out_l[i] + self.out_r[i])).clamp(-1.0, 1.0);
                    ch0[i] = m;
                    block_peak = block_peak.max(m.abs());
                }
            }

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
        }

        ProcessStatus::KeepAlive
    }
}

impl ClapPlugin for If20Test {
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

impl Vst3Plugin for If20Test {
    const VST3_CLASS_ID: [u8; 16] = *b"IdleFoundryIF20!";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Instrument, Vst3SubCategory::Synth];
}

pub use clap_export::clap_entry;
nih_export_vst3!(If20Test);
