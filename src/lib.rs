//! IF-20 test: mono CLAP synthesizer playing the real-time Korg MS-20 REV 1
//! (`Calibration::REFERENCE_2026_11_23`, Korg35 filters + KLM-307 VCA) with plain host
//! parameters (no custom editor) and off-audio-thread table preparation and filter updates.

mod editor;

use editor::{If20Editor, UiTelemetry};
use ms20::calibration::Calibration;
use ms20::hi::eg2_events::PreparedHold;
use ms20::hi::rev1::{Controls, Path as Rev1Path};
use ms20::hi::voice::{warm_shared_tables, Voice};
use ms20_circuit::controls::{AudioLaw, Control};
use ms20_circuit::panel::{Filter, Panel, WaveformOne, WaveformTwo};
use ms20_circuit::part::Taper;
use nih_plug::prelude::*;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, OnceLock};
use std::thread::{self, JoinHandle};

const CAL: Calibration = Calibration::REFERENCE_2026_11_23;
const PRECOMPUTED_TABLES: &[u8] = include_bytes!("../assets/ref_2026_11_23.bin");

fn ensure_precomputed() {
    static INSTALLED: OnceLock<()> = OnceLock::new();
    INSTALLED.get_or_init(|| {
        let _ = ms20::hi::precomputed::install(PRECOMPUTED_TABLES);
    });
}
/// Maps SIGNAL OUT volts to DAW float (`2.0 V` peak = `0 dBFS`).
const OUT_GAIN: f64 = 0.75;
const HELD_CAP: usize = 32;

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vco1WaveParam {
    #[name = "Triangle"]
    Triangle,
    #[name = "Saw"]
    Saw,
    #[name = "Pulse"]
    Pulse,
    #[name = "Noise"]
    Noise,
}

impl Vco1WaveParam {
    fn to_circuit(self) -> WaveformOne {
        match self {
            Self::Triangle => WaveformOne::Triangle,
            Self::Saw => WaveformOne::Saw,
            Self::Pulse => WaveformOne::Pulse,
            Self::Noise => WaveformOne::Noise,
        }
    }
}

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vco1ScaleParam {
    #[name = "32'"]
    Feet32,
    #[name = "16'"]
    Feet16,
    #[name = "8'"]
    Feet8,
    #[name = "4'"]
    Feet4,
}

impl Vco1ScaleParam {
    fn to_range(self) -> usize {
        match self {
            Self::Feet32 => 8,
            Self::Feet16 => 4,
            Self::Feet8 => 2,
            Self::Feet4 => 1,
        }
    }
}

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vco2WaveParam {
    #[name = "Saw"]
    Saw,
    #[name = "Square"]
    Square,
    #[name = "Pulse"]
    Pulse,
    #[name = "Ring"]
    Ring,
}

impl Vco2WaveParam {
    fn to_circuit(self) -> WaveformTwo {
        match self {
            Self::Saw => WaveformTwo::Saw,
            Self::Square => WaveformTwo::Square,
            Self::Pulse => WaveformTwo::Pulse,
            Self::Ring => WaveformTwo::Ring,
        }
    }
}

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vco2ScaleParam {
    #[name = "16'"]
    Feet16,
    #[name = "8'"]
    Feet8,
    #[name = "4'"]
    Feet4,
    #[name = "2'"]
    Feet2,
}

impl Vco2ScaleParam {
    fn to_range(self) -> usize {
        match self {
            Self::Feet16 => 8,
            Self::Feet8 => 4,
            Self::Feet4 => 2,
            Self::Feet2 => 1,
        }
    }
}

#[derive(Params)]
pub struct If20Params {
    // VCO 1
    #[id = "vco1_wave"]
    pub vco1_wave: EnumParam<Vco1WaveParam>,
    #[id = "vco1_pw"]
    pub vco1_pw: FloatParam,
    #[id = "vco1_scale"]
    pub vco1_scale: EnumParam<Vco1ScaleParam>,

    // VCO 2
    #[id = "vco2_wave"]
    pub vco2_wave: EnumParam<Vco2WaveParam>,
    #[id = "vco2_pitch"]
    pub vco2_pitch: FloatParam,
    #[id = "vco2_scale"]
    pub vco2_scale: EnumParam<Vco2ScaleParam>,

    // Pitch / Portamento
    #[id = "master_tune"]
    pub master_tune: FloatParam,
    #[id = "portamento"]
    pub portamento: FloatParam,

    // Mixer
    #[id = "mix_vco1"]
    pub mix_vco1: FloatParam,
    #[id = "mix_vco2"]
    pub mix_vco2: FloatParam,

    // High-Pass Filter (REV 1 Korg35)
    #[id = "hp_cutoff"]
    pub hp_cutoff: FloatParam,
    #[id = "hp_peak"]
    pub hp_peak: FloatParam,
    #[id = "hp_mg"]
    pub hp_mg: FloatParam,
    #[id = "hp_eg2"]
    pub hp_eg2: FloatParam,

    // Low-Pass Filter (REV 1 Korg35)
    #[id = "lp_cutoff"]
    pub lp_cutoff: FloatParam,
    #[id = "lp_peak"]
    pub lp_peak: FloatParam,
    #[id = "lp_mg"]
    pub lp_mg: FloatParam,
    #[id = "lp_eg2"]
    pub lp_eg2: FloatParam,

    // Frequency Modulation
    #[id = "fm_mg"]
    pub fm_mg: FloatParam,
    #[id = "fm_eg1"]
    pub fm_eg1: FloatParam,

    // Modulation Generator
    #[id = "mg_shape"]
    pub mg_shape: FloatParam,
    #[id = "mg_rate"]
    pub mg_rate: FloatParam,

    // EG 1
    #[id = "eg1_delay"]
    pub eg1_delay: FloatParam,
    #[id = "eg1_attack"]
    pub eg1_attack: FloatParam,
    #[id = "eg1_release"]
    pub eg1_release: FloatParam,

    // EG 2
    #[id = "eg2_hold"]
    pub eg2_hold: FloatParam,
    #[id = "eg2_attack"]
    pub eg2_attack: FloatParam,
    #[id = "eg2_decay"]
    pub eg2_decay: FloatParam,
    #[id = "eg2_sustain"]
    pub eg2_sustain: FloatParam,
    #[id = "eg2_release"]
    pub eg2_release: FloatParam,

    // Output
    #[id = "volume"]
    pub volume: FloatParam,
}

fn dial_param(name: &str, default: f32) -> FloatParam {
    FloatParam::new(
        name,
        default,
        FloatRange::Linear {
            min: 0.0,
            max: 10.0,
        },
    )
    .with_step_size(0.01)
}

fn bipolar_param(name: &str, default: f32) -> FloatParam {
    FloatParam::new(
        name,
        default,
        FloatRange::Linear {
            min: -5.0,
            max: 5.0,
        },
    )
    .with_step_size(0.01)
}

impl Default for If20Params {
    fn default() -> Self {
        Self {
            vco1_wave: EnumParam::new("VCO 1 Wave", Vco1WaveParam::Saw),
            vco1_pw: dial_param("VCO 1 PW", 0.0),
            vco1_scale: EnumParam::new("VCO 1 Scale", Vco1ScaleParam::Feet8),

            vco2_wave: EnumParam::new("VCO 2 Wave", Vco2WaveParam::Saw),
            vco2_pitch: bipolar_param("VCO 2 Pitch", 0.0),
            vco2_scale: EnumParam::new("VCO 2 Scale", Vco2ScaleParam::Feet8),

            master_tune: bipolar_param("Master Tune", 0.0),
            portamento: dial_param("Portamento", 0.0),

            mix_vco1: dial_param("VCO 1 Level", 8.0),
            mix_vco2: dial_param("VCO 2 Level", 8.0),

            hp_cutoff: dial_param("HPF Cutoff", 0.0),
            hp_peak: dial_param("HPF Peak", 0.0),
            hp_mg: dial_param("HPF MG/T.EXT", 0.0),
            hp_eg2: dial_param("HPF EG2/EXT", 0.0),

            lp_cutoff: dial_param("LPF Cutoff", 10.0),
            lp_peak: dial_param("LPF Peak", 0.0),
            lp_mg: dial_param("LPF MG/T.EXT", 0.0),
            lp_eg2: dial_param("LPF EG2/EXT", 0.0),

            fm_mg: dial_param("FM MG/T.EXT", 0.0),
            fm_eg1: dial_param("FM EG1/EXT", 0.0),

            mg_shape: dial_param("MG Waveform", 5.0),
            mg_rate: dial_param("MG Frequency", 5.0),

            eg1_delay: dial_param("EG1 Delay", 0.0),
            eg1_attack: dial_param("EG1 Attack", 0.0),
            eg1_release: dial_param("EG1 Release", 0.0),

            eg2_hold: dial_param("EG2 Hold", 0.0),
            eg2_attack: dial_param("EG2 Attack", 0.0),
            eg2_decay: dial_param("EG2 Decay", 2.0),
            eg2_sustain: dial_param("EG2 Sustain", 10.0),
            eg2_release: dial_param("EG2 Release", 2.5),

            volume: dial_param("Volume", 6.0),
        }
    }
}

/// Pre-cached `Control::taper(CAL.build)` for allocation-free dial-mark conversion on the audio thread.
struct TaperTable {
    portamento: Taper,
    master_tune: Taper,
    interval: Taper,
    pulse_width: Taper,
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
}

impl TaperTable {
    fn new() -> Self {
        let t = |c: Control| c.taper(CAL.build).unwrap_or(Taper::B);
        Self {
            portamento: t(Control::Portamento),
            master_tune: t(Control::MasterTune),
            interval: t(Control::Interval),
            pulse_width: t(Control::PulseWidth),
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
    fn to_panel(&self, p: &If20Params) -> Panel {
        let mut panel = Panel::default();
        panel.waveform_one = p.vco1_wave.value().to_circuit();
        panel.pulse_width = Self::eval(self.pulse_width, f64::from(p.vco1_pw.value()));
        panel.range_one = p.vco1_scale.value().to_range();

        panel.waveform_two = p.vco2_wave.value().to_circuit();
        panel.interval = Self::eval(self.interval, f64::from(p.vco2_pitch.value()) + 5.0);
        panel.range_two = p.vco2_scale.value().to_range();

        panel.master_tune = Self::eval(self.master_tune, f64::from(p.master_tune.value()) + 5.0);
        panel.portamento = Self::eval(self.portamento, f64::from(p.portamento.value()));

        panel.mixer_one = Self::eval(self.mixer_one, f64::from(p.mix_vco1.value()));
        panel.mixer_two = Self::eval(self.mixer_two, f64::from(p.mix_vco2.value()));

        panel.high_pass = Filter {
            cutoff: Self::eval(self.hp_cutoff, f64::from(p.hp_cutoff.value())),
            peak: Self::eval(self.hp_peak, f64::from(p.hp_peak.value())),
            modulation_depth: Self::eval(self.hp_mg, f64::from(p.hp_mg.value())),
            eg_depth: Self::eval(self.hp_eg, f64::from(p.hp_eg2.value())),
        };
        panel.low_pass = Filter {
            cutoff: Self::eval(self.lp_cutoff, f64::from(p.lp_cutoff.value())),
            peak: Self::eval(self.lp_peak, f64::from(p.lp_peak.value())),
            modulation_depth: Self::eval(self.lp_mg, f64::from(p.lp_mg.value())),
            eg_depth: Self::eval(self.lp_eg, f64::from(p.lp_eg2.value())),
        };

        panel.pitch_mg_depth = Self::eval(self.pitch_mg, f64::from(p.fm_mg.value()));
        panel.pitch_eg_depth = Self::eval(self.pitch_eg, f64::from(p.fm_eg1.value()));

        panel.mg_shape = Self::eval(self.mg_shape, f64::from(p.mg_shape.value()));
        panel.mg_rate = Self::eval(self.mg_rate, f64::from(p.mg_rate.value()));

        panel.eg1.delay = Self::eval(self.eg1_delay, f64::from(p.eg1_delay.value()));
        panel.eg1.attack = Self::eval(self.eg1_attack, f64::from(p.eg1_attack.value()));
        panel.eg1.release = Self::eval(self.eg1_release, f64::from(p.eg1_release.value()));

        panel.eg2.hold = Self::eval(self.eg2_hold, f64::from(p.eg2_hold.value()));
        panel.eg2.attack = Self::eval(self.eg2_attack, f64::from(p.eg2_attack.value()));
        panel.eg2.decay = Self::eval(self.eg2_decay, f64::from(p.eg2_decay.value()));
        panel.eg2.sustain = Self::eval(self.eg2_sustain, f64::from(p.eg2_sustain.value()));
        panel.eg2.release = Self::eval(self.eg2_release, f64::from(p.eg2_release.value()));

        panel.volume = Self::eval(self.volume, f64::from(p.volume.value()));
        panel
    }
}

enum WorkerReq {
    BuildVoice {
        rate: f64,
        panel: Panel,
    },
    RebuildFilters {
        rate: f64,
        panel: Panel,
        controls: Controls,
    },
    RebuildHold {
        panel: Panel,
    },
    DropVoice(Box<Voice>),
    DropFilters(Box<Rev1Path>),
    DropHold(PreparedHold),
    Shutdown,
}

#[allow(clippy::large_enum_variant)]
enum WorkerResp {
    Voice(Box<Voice>, f64),
    Filters(Box<Rev1Path>, Panel),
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
                // Install embedded precomputed tables (< 5 ms once) so any table lookup is instant.
                ensure_precomputed();
                let _ = warm_shared_tables(&CAL);

                while let Ok(first) = req_rx.recv() {
                    // Coalesce burst knob drags to the latest request of each kind while dropping old objects.
                    let mut build_voice: Option<(f64, Panel)> = None;
                    let mut rebuild_filters: Option<(f64, Panel, Controls)> = None;
                    let mut rebuild_hold: Option<Panel> = None;
                    let mut shutdown = false;

                    let mut handle_msg = |msg: WorkerReq| match msg {
                        WorkerReq::BuildVoice { rate, panel } => build_voice = Some((rate, panel)),
                        WorkerReq::RebuildFilters {
                            rate,
                            panel,
                            controls,
                        } => rebuild_filters = Some((rate, panel, controls)),
                        WorkerReq::RebuildHold { panel } => rebuild_hold = Some(panel),
                        WorkerReq::DropVoice(v) => drop(v),
                        WorkerReq::DropFilters(f) => drop(f),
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
                        if let Ok(v) = Voice::new(&panel, &CAL, rate) {
                            let _ = resp_tx.send(WorkerResp::Voice(Box::new(v), rate));
                        }
                        continue;
                    }
                    if let Some((rate, panel, controls)) = rebuild_filters {
                        if let Ok(path) = Voice::build_filters(&CAL, rate, &panel, controls) {
                            let _ = resp_tx.send(WorkerResp::Filters(Box::new(path), panel));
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
    params: Arc<If20Params>,
    telemetry: Arc<UiTelemetry>,
    tapers: TaperTable,
    sample_rate: f64,
    voice: Option<Box<Voice>>,
    voice_rate: f64,
    worker: Worker,
    last_fast: Panel,
    pending_filter: Panel,
    pending_hold: f64,
    held_notes: [u8; HELD_CAP],
    held_len: usize,
}

impl Default for If20Test {
    fn default() -> Self {
        let params = Arc::new(If20Params::default());
        let tapers = TaperTable::new();
        let initial = tapers.to_panel(&params);
        let worker = Worker::spawn();
        Self {
            params,
            telemetry: Arc::new(UiTelemetry::default()),
            tapers,
            sample_rate: 48_000.0,
            voice: None,
            voice_rate: 0.0,
            worker,
            last_fast: initial,
            pending_filter: initial,
            pending_hold: initial.eg2.hold,
            held_notes: [0; HELD_CAP],
            held_len: 0,
        }
    }
}

impl If20Test {
    fn push_note(&mut self, note: u8) {
        self.remove_note(note);
        if self.held_len == HELD_CAP {
            for i in 1..HELD_CAP {
                self.held_notes[i - 1] = self.held_notes[i];
            }
            self.held_notes[HELD_CAP - 1] = note;
        } else {
            self.held_notes[self.held_len] = note;
            self.held_len += 1;
        }
    }

    fn remove_note(&mut self, note: u8) {
        if let Some(pos) = self.held_notes[..self.held_len]
            .iter()
            .position(|&n| n == note)
        {
            for i in (pos + 1)..self.held_len {
                self.held_notes[i - 1] = self.held_notes[i];
            }
            self.held_len -= 1;
        }
    }

    fn filter_differs(a: &Panel, b: &Panel) -> bool {
        (a.high_pass.cutoff - b.high_pass.cutoff).abs() > 1e-6
            || (a.high_pass.peak - b.high_pass.peak).abs() > 1e-6
            || (a.high_pass.eg_depth - b.high_pass.eg_depth).abs() > 1e-6
            || (a.high_pass.modulation_depth - b.high_pass.modulation_depth).abs() > 1e-6
            || (a.low_pass.cutoff - b.low_pass.cutoff).abs() > 1e-6
            || (a.low_pass.peak - b.low_pass.peak).abs() > 1e-6
            || (a.low_pass.eg_depth - b.low_pass.eg_depth).abs() > 1e-6
            || (a.low_pass.modulation_depth - b.low_pass.modulation_depth).abs() > 1e-6
            || (a.volume - b.volume).abs() > 1e-6
    }

    fn fast_differs(a: &Panel, b: &Panel) -> bool {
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
            || (a.mg_rate - b.mg_rate).abs() > 1e-6
            || (a.mg_shape - b.mg_shape).abs() > 1e-6
            || (a.eg1.delay - b.eg1.delay).abs() > 1e-6
            || (a.eg1.attack - b.eg1.attack).abs() > 1e-6
            || (a.eg1.release - b.eg1.release).abs() > 1e-6
            || (a.eg2.attack - b.eg2.attack).abs() > 1e-6
            || (a.eg2.decay - b.eg2.decay).abs() > 1e-6
            || (a.eg2.sustain - b.eg2.sustain).abs() > 1e-6
            || (a.eg2.release - b.eg2.release).abs() > 1e-6
    }

    fn poll_worker(&mut self, current: &Panel) {
        while let Ok(resp) = self.worker.rx.try_recv() {
            match resp {
                WorkerResp::Voice(mut v, rate) => {
                    if (rate - self.sample_rate).abs() < 1.0 {
                        let _ = v.set_panel_realtime(current);
                        if self.held_len > 0 {
                            v.note_on(self.held_notes[self.held_len - 1]);
                        }
                        if let Some(old) = self.voice.replace(v) {
                            let _ = self.worker.tx.send(WorkerReq::DropVoice(old));
                        }
                        self.voice_rate = rate;
                        self.last_fast = *current;
                        if let Some(v) = &self.voice {
                            if Self::filter_differs(v.panel(), current) {
                                self.pending_filter = *current;
                                let _ = self.worker.tx.send(WorkerReq::RebuildFilters {
                                    rate: self.sample_rate,
                                    panel: *current,
                                    controls: v.controls_now(),
                                });
                            }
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
                WorkerResp::Filters(path, panel) => {
                    if let Some(v) = self.voice.as_mut() {
                        if let Ok(old) = v.swap_filters(*path, &panel) {
                            let _ = self.worker.tx.send(WorkerReq::DropFilters(Box::new(old)));
                        }
                    } else {
                        let _ = self.worker.tx.send(WorkerReq::DropFilters(path));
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
            ..AudioIOLayout::const_default()
        },
        AudioIOLayout {
            main_input_channels: None,
            main_output_channels: NonZeroU32::new(1),
            ..AudioIOLayout::const_default()
        },
    ];

    const MIDI_INPUT: MidiConfig = MidiConfig::Basic;
    const SAMPLE_ACCURATE_AUTOMATION: bool = true;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        Some(Box::new(If20Editor::new(
            Arc::clone(&self.params),
            Arc::clone(&self.telemetry),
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
            self.pending_filter = panel;
            self.pending_hold = panel.eg2.hold;
            match Voice::new(&panel, &CAL, sr) {
                Ok(v) => {
                    self.voice = Some(Box::new(v));
                    self.voice_rate = sr;
                    self.last_fast = panel;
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
        if let Some(v) = self.voice.as_mut() {
            v.note_off();
        }
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let panel = self.tapers.to_panel(&self.params);
        self.poll_worker(&panel);

        if let Some(v) = self.voice.as_mut() {
            if Self::fast_differs(&self.last_fast, &panel) {
                let _ = v.set_panel_realtime(&panel);
                self.last_fast = panel;
            }
            if Self::filter_differs(&self.pending_filter, &panel) {
                self.pending_filter = panel;
                let _ = self.worker.tx.send(WorkerReq::RebuildFilters {
                    rate: self.sample_rate,
                    panel,
                    controls: v.controls_now(),
                });
            }
            if (self.pending_hold - panel.eg2.hold).abs() > 1e-6 {
                self.pending_hold = panel.eg2.hold;
                let _ = self.worker.tx.send(WorkerReq::RebuildHold { panel });
            }
        }

        let mut block_peak = 0.0f32;
        let mut next_event = context.next_event();
        for (sample_id, channel_samples) in buffer.iter_samples().enumerate() {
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
                            } else {
                                v.note_off();
                            }
                        }
                    }
                    _ => {}
                }
                next_event = context.next_event();
            }

            let out = if let Some(v) = self.voice.as_mut() {
                match v.step() {
                    Ok(y) if y.is_finite() => (y * OUT_GAIN).clamp(-1.0, 1.0) as f32,
                    _ => 0.0,
                }
            } else {
                0.0
            };

            block_peak = block_peak.max(out.abs());
            for sample in channel_samples {
                *sample = out;
            }
        }
        self.telemetry.update(block_peak, self.held_len > 0);

        ProcessStatus::KeepAlive
    }
}

impl ClapPlugin for If20Test {
    const CLAP_ID: &'static str = "com.idlefoundry.if-20-test";
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("Real-time Korg MS-20 REV 1 (2026-11-23 hardware reference) mono synthesizer");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::Instrument,
        ClapFeature::Synthesizer,
        ClapFeature::Mono,
        ClapFeature::Stereo,
    ];
}

nih_export_clap!(If20Test);
