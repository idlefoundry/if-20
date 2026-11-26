//! IF-20 test: mono CLAP synthesizer playing the real-time Korg MS-20 REV 1
//! (`Calibration::REFERENCE_2026_11_23`, Korg35 filters + KLM-307 VCA) with the
//! 4K 3D Blender Cycles IDLE FOUNDRY front-panel UI (`editor.rs` + `panel.rs`),
//! embedded precomputed voice tables, and off-audio-thread filter/VCA & EG2 Hold updates.

pub mod editor;
pub mod panel;
pub mod params;
pub mod presets;

use editor::Ms20Editor;
use ms20::calibration::Calibration;
use ms20::hi::eg2_events::PreparedHold;
use ms20::hi::patchbay::PatchMatrix;
use ms20::hi::{rev1, rev2};
use ms20::hi::voice::{warm_shared_tables, Voice};
use ms20_circuit::controls::{AudioLaw, Control};
use ms20_circuit::panel::{Filter, Panel, WaveformOne, WaveformTwo};
use ms20_circuit::part::Taper;
use nih_plug::prelude::*;
use params::Ms20Params;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, OnceLock};
use std::thread::{self, JoinHandle};

const CAL: Calibration = Calibration::REFERENCE_2026_11_23;
const PRECOMPUTED_TABLES: &[u8] = include_bytes!("../assets/ref_2026_11_23.bin");
/// Maps SIGNAL OUT volts to DAW float (`~1.33 V` peak = `0 dBFS`).
const OUT_GAIN: f64 = 0.75;
const HELD_CAP: usize = 32;
/// Sub-block size for continuous smoothed parameter updates (~0.67 ms at 48 kHz).
const CTRL_SUB_BLOCK: usize = 32;

fn ensure_precomputed() {
    static INSTALLED: OnceLock<()> = OnceLock::new();
    INSTALLED.get_or_init(|| {
        let _ = ms20::hi::precomputed::install(PRECOMPUTED_TABLES);
    });
}

/// Lock-free audio-to-UI & UI-to-audio shared state for the 3D MS-20 front panel.
pub struct SharedUiState {
    pub mg_led: AtomicU32,
    pub eg_led: AtomicU32,
    pub peak_led: AtomicU32,
    pub esp_trig_led: AtomicU32,
    pub trig_button: AtomicBool,
    pub editor_width: AtomicU32,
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
        }
    }
}

/// Cached tapers for `CAL.build` so converting host parameters to `Panel` allocates nothing.
struct TaperTable {
    pulse_width: Taper,
    interval: Taper,
    master_tune: Taper,
    portamento: Taper,
    mixer_one: Taper,
    mixer_two: Taper,
    pitch_mg: Taper,
    pitch_eg: Taper,
    hp_cutoff: Taper,
    hp_peak: Taper,
    hp_mg: Taper,
    hp_eg: Taper,
    lp_cutoff: Taper,
    lp_peak: Taper,
    lp_mg: Taper,
    lp_eg: Taper,
    eg1_delay: Taper,
    eg1_attack: Taper,
    eg1_release: Taper,
    eg2_hold: Taper,
    eg2_attack: Taper,
    eg2_decay: Taper,
    eg2_sustain: Taper,
    eg2_release: Taper,
    mg_rate: Taper,
    mg_shape: Taper,
    volume: Taper,
    esp_gain: Taper,
    esp_low_cut: Taper,
    esp_high_cut: Taper,
    esp_cv: Taper,
    esp_thr: Taper,
}

impl TaperTable {
    fn new() -> Self {
        let t = |c: Control| c.taper(CAL.build).unwrap_or(Taper::B);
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
    fn eval(taper: Taper, dial: f64) -> f64 {
        let d = dial.clamp(0.0, 10.0);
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

    #[allow(clippy::field_reassign_with_default)]
    fn to_panel(&self, p: &Ms20Params) -> Panel {
        let mut panel = Panel::default();
        panel.waveform_one = match p.wave1.value() {
            0 => WaveformOne::Triangle,
            1 => WaveformOne::Saw,
            2 => WaveformOne::Pulse,
            _ => WaveformOne::Noise,
        };
        panel.pulse_width = Self::eval(self.pulse_width, f64::from(p.pw.value()));
        panel.range_one = match p.scale1.value() {
            0 => 8, // 32'
            1 => 4, // 16'
            2 => 2, // 8'
            _ => 1, // 4'
        };

        panel.waveform_two = match p.wave2.value() {
            0 => WaveformTwo::Saw,
            1 => WaveformTwo::Square,
            2 => WaveformTwo::Pulse,
            _ => WaveformTwo::Ring,
        };
        panel.interval = Self::eval(self.interval, f64::from(p.pitch.value()));
        panel.range_two = match p.scale2.value() {
            0 => 8, // 16'
            1 => 4, // 8'
            2 => 2, // 4'
            _ => 1, // 2'
        };

        panel.master_tune = Self::eval(self.master_tune, f64::from(p.tune.value()));
        panel.portamento = Self::eval(self.portamento, f64::from(p.porta.value()));

        panel.mixer_one = Self::eval(self.mixer_one, f64::from(p.lvl1.value()));
        panel.mixer_two = Self::eval(self.mixer_two, f64::from(p.lvl2.value()));

        panel.high_pass = Filter {
            cutoff: Self::eval(self.hp_cutoff, f64::from(p.hp_cut.value())),
            peak: Self::eval(self.hp_peak, f64::from(p.hp_peak.value())),
            modulation_depth: Self::eval(self.hp_mg, f64::from(p.hp_mg.value())),
            eg_depth: Self::eval(self.hp_eg, f64::from(p.hp_eg2.value())),
        };
        panel.low_pass = Filter {
            cutoff: Self::eval(self.lp_cutoff, f64::from(p.lp_cut.value())),
            peak: Self::eval(self.lp_peak, f64::from(p.lp_peak.value())),
            modulation_depth: Self::eval(self.lp_mg, f64::from(p.lp_mg.value())),
            eg_depth: Self::eval(self.lp_eg, f64::from(p.lp_eg2.value())),
        };

        panel.pitch_mg_depth = Self::eval(self.pitch_mg, f64::from(p.fm_mg.value()));
        panel.pitch_eg_depth = Self::eval(self.pitch_eg, f64::from(p.fm_eg1.value()));

        panel.mg_shape = Self::eval(self.mg_shape, f64::from(p.mg_wave.value()));
        panel.mg_rate = Self::eval(self.mg_rate, f64::from(p.mg_freq.value()));

        panel.eg1.delay = Self::eval(self.eg1_delay, f64::from(p.eg1_delay.value()));
        panel.eg1.attack = Self::eval(self.eg1_attack, f64::from(p.eg1_attack.value()));
        panel.eg1.release = Self::eval(self.eg1_release, f64::from(p.eg1_release.value()));

        panel.eg2.hold = Self::eval(self.eg2_hold, f64::from(p.eg2_hold.value()));
        panel.eg2.attack = Self::eval(self.eg2_attack, f64::from(p.eg2_attack.value()));
        panel.eg2.decay = Self::eval(self.eg2_decay, f64::from(p.eg2_decay.value()));
        panel.eg2.sustain = Self::eval(self.eg2_sustain, f64::from(p.eg2_sustain.value()));
        panel.eg2.release = Self::eval(self.eg2_release, f64::from(p.eg2_release.value()));

        panel.volume = Self::eval(self.volume, f64::from(p.volume.value()));
        panel.esp_gain = Self::eval(self.esp_gain, f64::from(p.esp_level.value()));
        panel.esp_low_cut = Self::eval(self.esp_low_cut, f64::from(p.esp_low.value()));
        panel.esp_high_cut = Self::eval(self.esp_high_cut, f64::from(p.esp_high.value()));
        panel.esp_cv_adjust = Self::eval(self.esp_cv, f64::from(p.esp_cv.value()));
        panel.esp_threshold = Self::eval(self.esp_thr, f64::from(p.esp_thr.value()));
        panel
    }

    #[allow(clippy::field_reassign_with_default)]
    fn to_panel_smoothed(&self, p: &Ms20Params, step: u32) -> Panel {
        let mut panel = Panel::default();
        panel.waveform_one = match p.wave1.value() {
            0 => WaveformOne::Triangle,
            1 => WaveformOne::Saw,
            2 => WaveformOne::Pulse,
            _ => WaveformOne::Noise,
        };
        panel.pulse_width = Self::eval(self.pulse_width, f64::from(p.pw.smoothed.next_step(step)));
        panel.range_one = match p.scale1.value() {
            0 => 8, // 32'
            1 => 4, // 16'
            2 => 2, // 8'
            _ => 1, // 4'
        };

        panel.waveform_two = match p.wave2.value() {
            0 => WaveformTwo::Saw,
            1 => WaveformTwo::Square,
            2 => WaveformTwo::Pulse,
            _ => WaveformTwo::Ring,
        };
        panel.interval = Self::eval(self.interval, f64::from(p.pitch.smoothed.next_step(step)));
        panel.range_two = match p.scale2.value() {
            0 => 8, // 16'
            1 => 4, // 8'
            2 => 2, // 4'
            _ => 1, // 2'
        };

        panel.master_tune = Self::eval(self.master_tune, f64::from(p.tune.smoothed.next_step(step)));
        panel.portamento = Self::eval(self.portamento, f64::from(p.porta.smoothed.next_step(step)));

        panel.mixer_one = Self::eval(self.mixer_one, f64::from(p.lvl1.smoothed.next_step(step)));
        panel.mixer_two = Self::eval(self.mixer_two, f64::from(p.lvl2.smoothed.next_step(step)));

        panel.high_pass = Filter {
            cutoff: Self::eval(self.hp_cutoff, f64::from(p.hp_cut.smoothed.next_step(step))),
            peak: Self::eval(self.hp_peak, f64::from(p.hp_peak.smoothed.next_step(step))),
            modulation_depth: Self::eval(self.hp_mg, f64::from(p.hp_mg.smoothed.next_step(step))),
            eg_depth: Self::eval(self.hp_eg, f64::from(p.hp_eg2.smoothed.next_step(step))),
        };
        panel.low_pass = Filter {
            cutoff: Self::eval(self.lp_cutoff, f64::from(p.lp_cut.smoothed.next_step(step))),
            peak: Self::eval(self.lp_peak, f64::from(p.lp_peak.smoothed.next_step(step))),
            modulation_depth: Self::eval(self.lp_mg, f64::from(p.lp_mg.smoothed.next_step(step))),
            eg_depth: Self::eval(self.lp_eg, f64::from(p.lp_eg2.smoothed.next_step(step))),
        };

        panel.pitch_mg_depth = Self::eval(self.pitch_mg, f64::from(p.fm_mg.smoothed.next_step(step)));
        panel.pitch_eg_depth = Self::eval(self.pitch_eg, f64::from(p.fm_eg1.smoothed.next_step(step)));

        panel.mg_shape = Self::eval(self.mg_shape, f64::from(p.mg_wave.smoothed.next_step(step)));
        panel.mg_rate = Self::eval(self.mg_rate, f64::from(p.mg_freq.smoothed.next_step(step)));

        panel.eg1.delay = Self::eval(self.eg1_delay, f64::from(p.eg1_delay.smoothed.next_step(step)));
        panel.eg1.attack = Self::eval(self.eg1_attack, f64::from(p.eg1_attack.smoothed.next_step(step)));
        panel.eg1.release = Self::eval(self.eg1_release, f64::from(p.eg1_release.smoothed.next_step(step)));

        panel.eg2.hold = Self::eval(self.eg2_hold, f64::from(p.eg2_hold.value()));
        panel.eg2.attack = Self::eval(self.eg2_attack, f64::from(p.eg2_attack.smoothed.next_step(step)));
        panel.eg2.decay = Self::eval(self.eg2_decay, f64::from(p.eg2_decay.smoothed.next_step(step)));
        panel.eg2.sustain = Self::eval(self.eg2_sustain, f64::from(p.eg2_sustain.smoothed.next_step(step)));
        panel.eg2.release = Self::eval(self.eg2_release, f64::from(p.eg2_release.smoothed.next_step(step)));

        panel.volume = Self::eval(self.volume, f64::from(p.volume.smoothed.next_step(step)));
        panel.esp_gain = Self::eval(self.esp_gain, f64::from(p.esp_level.smoothed.next_step(step)));
        panel.esp_low_cut = Self::eval(self.esp_low_cut, f64::from(p.esp_low.smoothed.next_step(step)));
        panel.esp_high_cut = Self::eval(self.esp_high_cut, f64::from(p.esp_high.smoothed.next_step(step)));
        panel.esp_cv_adjust = Self::eval(self.esp_cv, f64::from(p.esp_cv.smoothed.next_step(step)));
        panel.esp_threshold = Self::eval(self.esp_thr, f64::from(p.esp_thr.smoothed.next_step(step)));
        panel
    }
}

enum WorkerReq {
    BuildVoice {
        rate: f64,
        panel: Panel,
    },
    BuildRev2 {
        rate: f64,
        panel: Panel,
        controls: rev1::Controls,
    },
    RebuildHold {
        panel: Panel,
    },
    DropVoice(Box<Voice>),
    DropRev2(Box<rev2::Path>),
    DropHold(PreparedHold),
    Shutdown,
}

#[allow(clippy::large_enum_variant)]
enum WorkerResp {
    Voice(Box<Voice>, f64),
    Rev2(Box<rev2::Path>, f64),
    Hold(PreparedHold, f64),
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
                let _ = warm_shared_tables(&CAL);

                while let Ok(first) = req_rx.recv() {
                    let mut build_voice: Option<(f64, Panel)> = None;
                    let mut build_rev2: Option<(f64, Panel, rev1::Controls)> = None;
                    let mut rebuild_hold: Option<Panel> = None;
                    let mut shutdown = false;

                    let mut handle_msg = |msg: WorkerReq| match msg {
                        WorkerReq::BuildVoice { rate, panel } => build_voice = Some((rate, panel)),
                        WorkerReq::BuildRev2 {
                            rate,
                            panel,
                            controls,
                        } => build_rev2 = Some((rate, panel, controls)),
                        WorkerReq::RebuildHold { panel } => rebuild_hold = Some(panel),
                        WorkerReq::DropVoice(v) => drop(v),
                        WorkerReq::DropRev2(p2) => drop(p2),
                        WorkerReq::DropHold(h) => drop(h),
                        WorkerReq::Shutdown => shutdown = true,
                    };
                    handle_msg(first);
                    while let Ok(more) = req_rx.try_recv() {
                        handle_msg(more);
                    }
                    if shutdown {
                        break;
                    }
                    if let Some((rate, panel)) = build_voice {
                        if let Ok(mut v) = Voice::new(&panel, &CAL, rate) {
                            let _ = v.enable_rev2();
                            let _ = resp_tx.send(WorkerResp::Voice(Box::new(v), rate));
                        }
                        continue;
                    }
                    if let Some((rate, panel, controls)) = build_rev2 {
                        if let Ok(p2) =
                            Voice::build_rev2(&panel, &CAL, rate, rev1::Rate::Hi, controls)
                        {
                            let _ = resp_tx.send(WorkerResp::Rev2(p2, rate));
                        }
                    }
                    if let Some(panel) = rebuild_hold {
                        if let Ok(prep) = Voice::prepare_eg2_hold(&CAL, &panel) {
                            let _ = resp_tx.send(WorkerResp::Hold(prep, panel.eg2.hold));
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
    voice: Option<Box<Voice>>,
    voice_rate: f64,
    worker: Worker,
    last_fast: Panel,
    pending_hold: f64,
    held_notes: [u8; HELD_CAP],
    held_len: usize,
    last_note: u8,
    trig_active: bool,
    cables_gen: u64,
    pitch_bend_st: f64,
    mod_wheel: f64,
}

impl Default for If20Test {
    fn default() -> Self {
        let params = Arc::new(Ms20Params::default());
        let ui = Arc::new(SharedUiState::default());
        let tapers = TaperTable::new();
        let initial = tapers.to_panel(&params);
        let worker = Worker::spawn();
        Self {
            params,
            ui,
            tapers,
            sample_rate: 48_000.0,
            voice: None,
            voice_rate: 0.0,
            worker,
            last_fast: initial,
            pending_hold: initial.eg2.hold,
            held_notes: [0; HELD_CAP],
            held_len: 0,
            last_note: 48, // C3 default for TRIG SW auditioning
            trig_active: false,
            cables_gen: 0,
            pitch_bend_st: 0.0,
            mod_wheel: 0.0,
        }
    }
}

impl If20Test {
    fn push_note(&mut self, note: u8) {
        self.remove_note(note);
        if self.held_len == HELD_CAP {
            self.held_notes.copy_within(1..HELD_CAP, 0);
            self.held_len -= 1;
        }
        self.held_notes[self.held_len] = note;
        self.held_len += 1;
        self.last_note = note;
    }

    fn remove_note(&mut self, note: u8) {
        if let Some(pos) = self.held_notes[..self.held_len]
            .iter()
            .position(|&n| n == note)
        {
            self.held_notes.copy_within(pos + 1..self.held_len, pos);
            self.held_len -= 1;
        }
    }

    fn realtime_differs(a: &Panel, b: &Panel) -> bool {
        a.waveform_one != b.waveform_one
            || a.waveform_two != b.waveform_two
            || a.range_one != b.range_one
            || a.range_two != b.range_two
            || (a.pulse_width - b.pulse_width).abs() > 1e-6
            || (a.interval - b.interval).abs() > 1e-6
            || (a.master_tune - b.master_tune).abs() > 1e-6
            || (a.portamento - b.portamento).abs() > 1e-6
            || (a.mixer_one - b.mixer_one).abs() > 1e-6
            || (a.mixer_two - b.mixer_two).abs() > 1e-6
            || (a.pitch_mg_depth - b.pitch_mg_depth).abs() > 1e-6
            || (a.pitch_eg_depth - b.pitch_eg_depth).abs() > 1e-6
            || (a.high_pass.cutoff - b.high_pass.cutoff).abs() > 1e-6
            || (a.high_pass.peak - b.high_pass.peak).abs() > 1e-6
            || (a.high_pass.modulation_depth - b.high_pass.modulation_depth).abs() > 1e-6
            || (a.high_pass.eg_depth - b.high_pass.eg_depth).abs() > 1e-6
            || (a.low_pass.cutoff - b.low_pass.cutoff).abs() > 1e-6
            || (a.low_pass.peak - b.low_pass.peak).abs() > 1e-6
            || (a.low_pass.modulation_depth - b.low_pass.modulation_depth).abs() > 1e-6
            || (a.low_pass.eg_depth - b.low_pass.eg_depth).abs() > 1e-6
            || (a.volume - b.volume).abs() > 1e-6
            || (a.mg_rate - b.mg_rate).abs() > 1e-6
            || (a.mg_shape - b.mg_shape).abs() > 1e-6
            || (a.eg1.delay - b.eg1.delay).abs() > 1e-6
            || (a.eg1.attack - b.eg1.attack).abs() > 1e-6
            || (a.eg1.release - b.eg1.release).abs() > 1e-6
            || (a.eg2.attack - b.eg2.attack).abs() > 1e-6
            || (a.eg2.decay - b.eg2.decay).abs() > 1e-6
            || (a.eg2.sustain - b.eg2.sustain).abs() > 1e-6
            || (a.eg2.release - b.eg2.release).abs() > 1e-6
            || (a.esp_gain - b.esp_gain).abs() > 1e-6
            || (a.esp_low_cut - b.esp_low_cut).abs() > 1e-6
            || (a.esp_high_cut - b.esp_high_cut).abs() > 1e-6
            || (a.esp_cv_adjust - b.esp_cv_adjust).abs() > 1e-6
            || (a.esp_threshold - b.esp_threshold).abs() > 1e-6
    }

    fn sync_cables_to_voice(&mut self) {
        let gen = self.params.cables.generation();
        if gen == self.cables_gen {
            return;
        }
        let Some(v) = self.voice.as_mut() else {
            return;
        };
        if let Some(saved) = self.params.cables.try_snapshot() {
            let mut matrix = PatchMatrix::new();
            for c in &saved {
                matrix.connect_ids(&c.from, &c.to);
            }
            v.set_patch(matrix);
            self.cables_gen = gen;
        }
    }

    fn poll_worker(&mut self, current: &Panel) {
        while let Ok(resp) = self.worker.rx.try_recv() {
            match resp {
                WorkerResp::Voice(mut v, rate) => {
                    if (rate - self.sample_rate).abs() < 1.0 {
                        let _ = v.set_panel_realtime(current);
                        if self.held_len > 0 {
                            v.note_on(self.held_notes[self.held_len - 1]);
                        } else if self.trig_active {
                            v.note_on(self.last_note);
                        }
                        if let Some(old) = self.voice.replace(v) {
                            let _ = self.worker.tx.send(WorkerReq::DropVoice(old));
                        }
                        self.voice_rate = rate;
                        self.last_fast = *current;
                        if let Some(v) = &self.voice {
                            if (v.panel().eg2.hold - current.eg2.hold).abs() > 1e-6 {
                                self.pending_hold = current.eg2.hold;
                                let _ = self
                                    .worker
                                    .tx
                                    .send(WorkerReq::RebuildHold { panel: *current });
                            }
                        }
                    } else {
                        let _ = self.worker.tx.send(WorkerReq::DropVoice(v));
                    }
                }
                WorkerResp::Rev2(p2, rate) => {
                    if (rate - self.sample_rate).abs() < 1.0 {
                        if let Some(v) = self.voice.as_mut() {
                            if let Some(old) = v.install_rev2(p2) {
                                let _ = self.worker.tx.send(WorkerReq::DropRev2(old));
                            }
                        } else {
                            let _ = self.worker.tx.send(WorkerReq::DropRev2(p2));
                        }
                    } else {
                        let _ = self.worker.tx.send(WorkerReq::DropRev2(p2));
                    }
                }
                WorkerResp::Hold(prep, hold) => {
                    if let Some(v) = self.voice.as_mut() {
                        if let Ok(old) = v.swap_eg2_hold(prep, hold) {
                            let _ = self.worker.tx.send(WorkerReq::DropHold(old));
                        }
                    } else {
                        let _ = self.worker.tx.send(WorkerReq::DropHold(prep));
                    }
                }
            }
        }
    }
}

impl Plugin for If20Test {
    const NAME: &'static str = "IF-20 test";
    const VENDOR: &'static str = "Idle Foundry";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[
        AudioIOLayout {
            main_input_channels: None,
            main_output_channels: NonZeroU32::new(2),
            aux_input_ports: &[new_nonzero_u32(2)],
            ..AudioIOLayout::const_default()
        },
        AudioIOLayout {
            main_input_channels: None,
            main_output_channels: NonZeroU32::new(2),
            ..AudioIOLayout::const_default()
        },
        AudioIOLayout {
            main_input_channels: None,
            main_output_channels: NonZeroU32::new(1),
            ..AudioIOLayout::const_default()
        },
    ];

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

    fn initialize(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl InitContext<Self>,
    ) -> bool {
        let sr = f64::from(buffer_config.sample_rate).max(32_000.0);
        self.sample_rate = sr;
        let panel = self.tapers.to_panel(&self.params);
        if (self.voice_rate - sr).abs() > 1.0 || self.voice.is_none() {
            ensure_precomputed();
            self.pending_hold = panel.eg2.hold;
            match Voice::new(&panel, &CAL, sr) {
                Ok(mut v) => {
                    let controls = v.controls_now();
                    if self.params.ftype.value() {
                        let _ = v.enable_rev2();
                    } else {
                        let _ = self.worker.tx.send(WorkerReq::BuildRev2 {
                            rate: sr,
                            panel,
                            controls,
                        });
                    }
                    self.voice = Some(Box::new(v));
                    self.voice_rate = sr;
                    self.last_fast = panel;
                    self.cables_gen = 0;
                    self.sync_cables_to_voice();
                }
                Err(_) => {
                    let _ = self
                        .worker
                        .tx
                        .send(WorkerReq::BuildVoice { rate: sr, panel });
                }
            }
        }
        true
    }

    fn reset(&mut self) {
        self.held_len = 0;
        self.trig_active = false;
        if let Some(v) = self.voice.as_mut() {
            v.note_off();
        }
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let frames = buffer.samples();
        let target_panel = self.tapers.to_panel(&self.params);
        self.poll_worker(&target_panel);
        self.sync_cables_to_voice();
        if let Some(v) = self.voice.as_mut() {
            v.set_switches(
                self.params.sync.value(),
                self.params.fm.value(),
                self.params.ftype.value(),
            );
        }

        if self.voice.is_some() && (self.pending_hold - target_panel.eg2.hold).abs() > 1e-6 {
            self.pending_hold = target_panel.eg2.hold;
            let _ = self
                .worker
                .tx
                .send(WorkerReq::RebuildHold { panel: target_panel });
        }

        // Handle momentary TRIG SW panel button.
        let trig_btn = self.ui.trig_button.load(Ordering::Relaxed);
        if trig_btn != self.trig_active {
            self.trig_active = trig_btn;
            if let Some(v) = self.voice.as_mut() {
                v.set_trig_sw(trig_btn);
                if trig_btn {
                    v.note_on(self.last_note);
                } else if self.held_len > 0 {
                    v.note_on(self.held_notes[self.held_len - 1]);
                } else {
                    v.note_off();
                }
            }
        }

        let mut block_peak = 0.0f32;
        let mut mg_led_sum = 0.0f32;
        let mut esp_peak_max = 0.0f32;
        let mut esp_trig_max = 0.0f32;
        let mut next_event = context.next_event();
        for (sample_id, channel_samples) in buffer.iter_samples().enumerate() {
            if sample_id % CTRL_SUB_BLOCK == 0 {
                let step = (frames - sample_id).min(CTRL_SUB_BLOCK) as u32;
                let sub_panel = self.tapers.to_panel_smoothed(&self.params, step);
                if let Some(v) = self.voice.as_mut() {
                    if Self::realtime_differs(&self.last_fast, &sub_panel) {
                        let _ = v.set_panel_realtime(&sub_panel);
                        self.last_fast = sub_panel;
                    }
                }
            }

            while let Some(event) = next_event {
                if event.timing() > sample_id as u32 {
                    break;
                }
                match event {
                    NoteEvent::NoteOn { note, velocity, .. } if velocity > 0.0 => {
                        self.push_note(note);
                        if let Some(v) = self.voice.as_mut() {
                            v.note_on(note);
                        }
                    }
                    NoteEvent::NoteOn { note, .. } | NoteEvent::NoteOff { note, .. } => {
                        self.remove_note(note);
                        if let Some(v) = self.voice.as_mut() {
                            if self.held_len > 0 {
                                v.note_on(self.held_notes[self.held_len - 1]);
                            } else if !self.trig_active {
                                v.note_off();
                            }
                        }
                    }
                    NoteEvent::MidiPitchBend { value, .. } => {
                        self.pitch_bend_st = (f64::from(value) - 0.5) * 4.0;
                        if let Some(v) = self.voice.as_mut() {
                            v.set_midi_controllers(self.pitch_bend_st, self.mod_wheel);
                        }
                    }
                    NoteEvent::MidiCC { cc: 1, value, .. } => {
                        self.mod_wheel = f64::from(value).clamp(0.0, 1.0);
                        if let Some(v) = self.voice.as_mut() {
                            v.set_midi_controllers(self.pitch_bend_st, self.mod_wheel);
                        }
                    }
                    _ => {}
                }
                next_event = context.next_event();
            }

            // Read optional sidechain/external audio input (mono sum in volts, ~1.33 V peak).
            let ext_audio_v = if let Some(aux_in) = aux.inputs.first() {
                let chs = aux_in.as_slice_immutable();
                if !chs.is_empty() && sample_id < chs[0].len() {
                    let sum: f32 = chs.iter().map(|c| c[sample_id]).sum();
                    f64::from(sum / chs.len() as f32) / OUT_GAIN
                } else {
                    0.0
                }
            } else {
                0.0
            };

            let out = if let Some(v) = self.voice.as_mut() {
                let y = match v.step_with_ext(ext_audio_v) {
                    Ok(y) if y.is_finite() => (y * OUT_GAIN).clamp(-1.0, 1.0) as f32,
                    _ => 0.0,
                };
                // Hardware LED1 is driven by IC15.b (`inverted`) through R152 (4.7k) to -15V.
                let led = ((v.mg_output().inverted as f32 + 15.0 - 1.8) / 26.7).clamp(0.0, 1.0);
                mg_led_sum += led;
                let esp_o = v.esp_output();
                esp_peak_max = esp_peak_max.max(esp_o.peak_led as f32);
                esp_trig_max = esp_trig_max.max(esp_o.trig_led as f32);
                y
            } else {
                0.0
            };

            block_peak = block_peak.max(out.abs());
            for sample in channel_samples {
                *sample = out;
            }
        }

        // Drive the physical 3D faceplate LEDs (MG, EG, Peak) lock-free.
        let mg_brightness = if frames > 0 {
            (mg_led_sum / frames as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.ui
            .mg_led
            .store(mg_brightness.to_bits(), Ordering::Relaxed);

        let eg_brightness = self
            .voice
            .as_ref()
            .map(|v| (v.controls_now().eg2_vca as f32 / 5.0).clamp(0.0, 1.0))
            .unwrap_or(0.0);
        self.ui
            .eg_led
            .store(eg_brightness.to_bits(), Ordering::Relaxed);

        let prev_peak = f32::from_bits(self.ui.peak_led.load(Ordering::Relaxed));
        let next_peak = (block_peak * 1.4).max(esp_peak_max).min(1.0).max(prev_peak * 0.85);
        self.ui
            .peak_led
            .store(next_peak.to_bits(), Ordering::Relaxed);
        self.ui
            .esp_trig_led
            .store(esp_trig_max.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);

        ProcessStatus::KeepAlive
    }
}

impl ClapPlugin for If20Test {
    const CLAP_ID: &'static str = "com.idlefoundry.if-20-test";
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("Korg MS-20 REV 1 (2026-11-23 reference hardware) mono synthesizer");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::Instrument,
        ClapFeature::Synthesizer,
        ClapFeature::Mono,
    ];
}

impl Vst3Plugin for If20Test {
    const VST3_CLASS_ID: [u8; 16] = *b"IdleFoundryIF20!";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Instrument, Vst3SubCategory::Synth];
}

nih_export_clap!(If20Test);
nih_export_vst3!(If20Test);
