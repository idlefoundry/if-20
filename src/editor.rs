//! Native pure-CPU MS-20 REV 1 front-panel editor (`baseview` + `softbuffer` + `tiny-skia`).
//! Zero OpenGL/WebView dependencies; embeds Nimbus Sans OTF for razor-sharp HiDPI silkscreen text.

use crate::{If20Params, Vco1ScaleParam, Vco1WaveParam, Vco2ScaleParam, Vco2WaveParam};
use baseview::{
    Event, EventStatus, MouseButton, MouseCursor, MouseEvent, Point, ScrollDelta, Size, Window,
    WindowEvent, WindowHandle, WindowHandler, WindowOpenOptions, WindowScalePolicy,
};
use keyboard_types::Modifiers;
use nih_plug::prelude::{Editor, GuiContext, Param, ParamSetter, ParentWindowHandle};
use raw_window_handle::{
    HasRawDisplayHandle, HasRawWindowHandle, RawDisplayHandle, RawWindowHandle,
};
use std::any::Any;
use std::f32::consts::PI;
use std::num::NonZeroU32;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LinearGradient, Paint, Path, PathBuilder, Pixmap,
    RadialGradient, Rect, SpreadMode, Stroke, Transform,
};
use ttf_parser::{Face, OutlineBuilder};

pub const PANEL_W: u32 = 1120;
pub const PANEL_H: u32 = 560;

const FONT_BOLD_BYTES: &[u8] = include_bytes!("../assets/NimbusSans-Bold.otf");
const FONT_REG_BYTES: &[u8] = include_bytes!("../assets/NimbusSans-Regular.otf");

/// Lock-free audio-to-UI telemetry updated from `process()`.
pub struct UiTelemetry {
    peak_bits: AtomicU32,
    gate_on: AtomicBool,
}

impl Default for UiTelemetry {
    fn default() -> Self {
        Self {
            peak_bits: AtomicU32::new(0.0f32.to_bits()),
            gate_on: AtomicBool::new(false),
        }
    }
}

impl UiTelemetry {
    #[inline]
    pub fn update(&self, block_peak: f32, gate_on: bool) {
        let prev = f32::from_bits(self.peak_bits.load(Ordering::Relaxed));
        let next = block_peak.max(prev * 0.86);
        self.peak_bits.store(next.to_bits(), Ordering::Relaxed);
        self.gate_on.store(gate_on, Ordering::Relaxed);
    }

    #[inline]
    fn peak(&self) -> f32 {
        f32::from_bits(self.peak_bits.load(Ordering::Relaxed))
    }

    #[inline]
    fn gate(&self) -> bool {
        self.gate_on.load(Ordering::Relaxed)
    }
}

/// Bridge `raw-window-handle` 0.5 (from `baseview`) to `raw-window-handle` 0.6 (for `softbuffer`).
#[derive(Clone, Copy)]
struct RwhDisplay(rwh06::RawDisplayHandle);

#[derive(Clone, Copy)]
struct RwhWindow(rwh06::RawWindowHandle);

impl rwh06::HasDisplayHandle for RwhDisplay {
    fn display_handle(&self) -> Result<rwh06::DisplayHandle<'_>, rwh06::HandleError> {
        Ok(unsafe { rwh06::DisplayHandle::borrow_raw(self.0) })
    }
}

impl rwh06::HasWindowHandle for RwhWindow {
    fn window_handle(&self) -> Result<rwh06::WindowHandle<'_>, rwh06::HandleError> {
        Ok(unsafe { rwh06::WindowHandle::borrow_raw(self.0) })
    }
}

fn bridge_handles(window: &Window<'_>) -> Option<(RwhDisplay, RwhWindow)> {
    let disp = match window.raw_display_handle() {
        RawDisplayHandle::Xlib(d) => {
            let ptr = NonNull::new(d.display);
            rwh06::RawDisplayHandle::Xlib(rwh06::XlibDisplayHandle::new(ptr, d.screen))
        }
        RawDisplayHandle::Xcb(d) => {
            let ptr = NonNull::new(d.connection);
            rwh06::RawDisplayHandle::Xcb(rwh06::XcbDisplayHandle::new(ptr, d.screen))
        }
        _ => return None,
    };
    let win = match window.raw_window_handle() {
        RawWindowHandle::Xlib(w) => {
            if w.window == 0 {
                return None;
            }
            let mut h = rwh06::XlibWindowHandle::new(w.window);
            h.visual_id = w.visual_id;
            rwh06::RawWindowHandle::Xlib(h)
        }
        RawWindowHandle::Xcb(w) => {
            let id = NonZeroU32::new(w.window)?;
            let mut h = rwh06::XcbWindowHandle::new(id);
            h.visual_id = NonZeroU32::new(w.visual_id);
            rwh06::RawWindowHandle::Xcb(h)
        }
        _ => return None,
    };
    Some((RwhDisplay(disp), RwhWindow(win)))
}

struct EditorHandle(WindowHandle);

// SAFETY: `WindowHandle::close()` only signals an `AtomicBool` on Linux X11; `nih_plug` calls drop
// on the host's GUI thread when closing the editor window.
unsafe impl Send for EditorHandle {}

impl Drop for EditorHandle {
    fn drop(&mut self) {
        self.0.close();
    }
}

pub struct If20Editor {
    params: Arc<If20Params>,
    telemetry: Arc<UiTelemetry>,
    scale_bits: Arc<AtomicU32>,
    dirty: Arc<AtomicBool>,
}

impl If20Editor {
    pub fn new(params: Arc<If20Params>, telemetry: Arc<UiTelemetry>) -> Self {
        Self {
            params,
            telemetry,
            scale_bits: Arc::new(AtomicU32::new(1.0f32.to_bits())),
            dirty: Arc::new(AtomicBool::new(true)),
        }
    }
}

impl Editor for If20Editor {
    fn spawn(
        &self,
        parent: ParentWindowHandle,
        context: Arc<dyn GuiContext>,
    ) -> Box<dyn Any + Send> {
        let scale = f32::from_bits(self.scale_bits.load(Ordering::Relaxed)).clamp(0.5, 4.0);
        let params = Arc::clone(&self.params);
        let telemetry = Arc::clone(&self.telemetry);
        let dirty = Arc::clone(&self.dirty);

        let options = WindowOpenOptions {
            title: String::from("IF-20 test"),
            size: Size::new(f64::from(PANEL_W), f64::from(PANEL_H)),
            scale: WindowScalePolicy::ScaleFactor(f64::from(scale)),
        };

        let handle = Window::open_parented(&parent, options, move |window| {
            PanelHandler::new(window, params, telemetry, context, dirty, scale)
        });
        Box::new(EditorHandle(handle))
    }

    fn size(&self) -> (u32, u32) {
        (PANEL_W, PANEL_H)
    }

    fn set_scale_factor(&self, factor: f32) -> bool {
        if factor.is_finite() && (0.5..=4.0).contains(&factor) {
            self.scale_bits.store(factor.to_bits(), Ordering::Relaxed);
            true
        } else {
            false
        }
    }

    fn param_value_changed(&self, _id: &str, _normalized_value: f32) {
        self.dirty.store(true, Ordering::Relaxed);
    }

    fn param_modulation_changed(&self, _id: &str, _modulation_offset: f32) {
        self.dirty.store(true, Ordering::Relaxed);
    }

    fn param_values_changed(&self) {
        self.dirty.store(true, Ordering::Relaxed);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ControlId {
    Vco1Wave,
    Vco1Pw,
    Vco1Scale,
    Vco2Wave,
    Vco2Pitch,
    Vco2Scale,
    MasterTune,
    Portamento,
    MixVco1,
    MixVco2,
    HpCutoff,
    HpPeak,
    HpMg,
    HpEg2,
    LpCutoff,
    LpPeak,
    LpMg,
    LpEg2,
    FmMg,
    FmEg1,
    MgShape,
    MgRate,
    Eg1Delay,
    Eg1Attack,
    Eg1Release,
    Eg2Hold,
    Eg2Attack,
    Eg2Decay,
    Eg2Sustain,
    Eg2Release,
    Volume,
}

#[derive(Clone, Copy)]
enum KnobKind {
    Continuous { bipolar: bool },
    Detent4(&'static [&'static str; 4]),
}

#[derive(Clone, Copy)]
struct KnobSpec {
    id: ControlId,
    x: f32,
    y: f32,
    radius: f32,
    label: &'static str,
    full_name: &'static str,
    kind: KnobKind,
}

const VCO1_WAVES: [&str; 4] = ["TRI", "SAW", "PLS", "NSE"];
const VCO1_SCALES: [&str; 4] = ["32'", "16'", "8'", "4'"];
const VCO2_WAVES: [&str; 4] = ["SAW", "SQR", "PLS", "RNG"];
const VCO2_SCALES: [&str; 4] = ["16'", "8'", "4'", "2'"];

const KNOBS: [KnobSpec; 31] = [
    // Row 1 — VCO 1 & VCO 2 (x = 16..376)
    KnobSpec {
        id: ControlId::Vco1Wave,
        x: 76.0,
        y: 126.0,
        radius: 22.0,
        label: "VCO 1 WAVE",
        full_name: "VCO 1 WAVEFORM",
        kind: KnobKind::Detent4(&VCO1_WAVES),
    },
    KnobSpec {
        id: ControlId::Vco1Pw,
        x: 196.0,
        y: 126.0,
        radius: 22.0,
        label: "PW",
        full_name: "VCO 1 PULSE WIDTH",
        kind: KnobKind::Continuous { bipolar: false },
    },
    KnobSpec {
        id: ControlId::Vco1Scale,
        x: 316.0,
        y: 126.0,
        radius: 22.0,
        label: "SCALE",
        full_name: "VCO 1 SCALE",
        kind: KnobKind::Detent4(&VCO1_SCALES),
    },
    KnobSpec {
        id: ControlId::Vco2Wave,
        x: 76.0,
        y: 236.0,
        radius: 22.0,
        label: "VCO 2 WAVE",
        full_name: "VCO 2 WAVEFORM",
        kind: KnobKind::Detent4(&VCO2_WAVES),
    },
    KnobSpec {
        id: ControlId::Vco2Pitch,
        x: 196.0,
        y: 236.0,
        radius: 22.0,
        label: "PITCH",
        full_name: "VCO 2 PITCH",
        kind: KnobKind::Continuous { bipolar: true },
    },
    KnobSpec {
        id: ControlId::Vco2Scale,
        x: 316.0,
        y: 236.0,
        radius: 22.0,
        label: "SCALE",
        full_name: "VCO 2 SCALE",
        kind: KnobKind::Detent4(&VCO2_SCALES),
    },
    // Row 1 — PITCH & MIXER (x = 388..608)
    KnobSpec {
        id: ControlId::MasterTune,
        x: 446.0,
        y: 126.0,
        radius: 22.0,
        label: "MASTER TUNE",
        full_name: "MASTER TUNE",
        kind: KnobKind::Continuous { bipolar: true },
    },
    KnobSpec {
        id: ControlId::Portamento,
        x: 550.0,
        y: 126.0,
        radius: 22.0,
        label: "PORTAMENTO",
        full_name: "PORTAMENTO",
        kind: KnobKind::Continuous { bipolar: false },
    },
    KnobSpec {
        id: ControlId::MixVco1,
        x: 446.0,
        y: 236.0,
        radius: 22.0,
        label: "VCO 1 LVL",
        full_name: "MIXER VCO 1 LEVEL",
        kind: KnobKind::Continuous { bipolar: false },
    },
    KnobSpec {
        id: ControlId::MixVco2,
        x: 550.0,
        y: 236.0,
        radius: 22.0,
        label: "VCO 2 LVL",
        full_name: "MIXER VCO 2 LEVEL",
        kind: KnobKind::Continuous { bipolar: false },
    },
    // Row 1 — HIGH PASS FILTER (x = 620..856)
    KnobSpec {
        id: ControlId::HpCutoff,
        x: 682.0,
        y: 126.0,
        radius: 25.0,
        label: "CUTOFF",
        full_name: "HPF CUTOFF",
        kind: KnobKind::Continuous { bipolar: false },
    },
    KnobSpec {
        id: ControlId::HpPeak,
        x: 794.0,
        y: 126.0,
        radius: 22.0,
        label: "PEAK",
        full_name: "HPF PEAK",
        kind: KnobKind::Continuous { bipolar: false },
    },
    KnobSpec {
        id: ControlId::HpMg,
        x: 682.0,
        y: 236.0,
        radius: 21.0,
        label: "MG / T.EXT",
        full_name: "HPF MG MOD",
        kind: KnobKind::Continuous { bipolar: false },
    },
    KnobSpec {
        id: ControlId::HpEg2,
        x: 794.0,
        y: 236.0,
        radius: 21.0,
        label: "EG2 / EXT",
        full_name: "HPF EG2 MOD",
        kind: KnobKind::Continuous { bipolar: false },
    },
    // Row 1 — LOW PASS FILTER (x = 868..1104)
    KnobSpec {
        id: ControlId::LpCutoff,
        x: 930.0,
        y: 126.0,
        radius: 25.0,
        label: "CUTOFF",
        full_name: "LPF CUTOFF",
        kind: KnobKind::Continuous { bipolar: false },
    },
    KnobSpec {
        id: ControlId::LpPeak,
        x: 1042.0,
        y: 126.0,
        radius: 22.0,
        label: "PEAK",
        full_name: "LPF PEAK",
        kind: KnobKind::Continuous { bipolar: false },
    },
    KnobSpec {
        id: ControlId::LpMg,
        x: 930.0,
        y: 236.0,
        radius: 21.0,
        label: "MG / T.EXT",
        full_name: "LPF MG MOD",
        kind: KnobKind::Continuous { bipolar: false },
    },
    KnobSpec {
        id: ControlId::LpEg2,
        x: 1042.0,
        y: 236.0,
        radius: 21.0,
        label: "EG2 / EXT",
        full_name: "LPF EG2 MOD",
        kind: KnobKind::Continuous { bipolar: false },
    },
    // Row 2 — MODULATION (x = 16..268)
    KnobSpec {
        id: ControlId::FmMg,
        x: 82.0,
        y: 378.0,
        radius: 21.0,
        label: "FM MG",
        full_name: "FREQ MOD MG",
        kind: KnobKind::Continuous { bipolar: false },
    },
    KnobSpec {
        id: ControlId::FmEg1,
        x: 202.0,
        y: 378.0,
        radius: 21.0,
        label: "FM EG1",
        full_name: "FREQ MOD EG1",
        kind: KnobKind::Continuous { bipolar: false },
    },
    KnobSpec {
        id: ControlId::MgShape,
        x: 82.0,
        y: 486.0,
        radius: 21.0,
        label: "MG WAVE",
        full_name: "MG WAVEFORM",
        kind: KnobKind::Continuous { bipolar: false },
    },
    KnobSpec {
        id: ControlId::MgRate,
        x: 202.0,
        y: 486.0,
        radius: 21.0,
        label: "MG FREQ",
        full_name: "MG FREQUENCY",
        kind: KnobKind::Continuous { bipolar: false },
    },
    // Row 2 — ENVELOPE GENERATOR 1 (x = 280..540)
    KnobSpec {
        id: ControlId::Eg1Delay,
        x: 328.0,
        y: 432.0,
        radius: 22.0,
        label: "DELAY",
        full_name: "EG1 DELAY",
        kind: KnobKind::Continuous { bipolar: false },
    },
    KnobSpec {
        id: ControlId::Eg1Attack,
        x: 410.0,
        y: 432.0,
        radius: 22.0,
        label: "ATTACK",
        full_name: "EG1 ATTACK",
        kind: KnobKind::Continuous { bipolar: false },
    },
    KnobSpec {
        id: ControlId::Eg1Release,
        x: 492.0,
        y: 432.0,
        radius: 22.0,
        label: "RELEASE",
        full_name: "EG1 RELEASE",
        kind: KnobKind::Continuous { bipolar: false },
    },
    // Row 2 — ENVELOPE GENERATOR 2 (x = 552..968)
    KnobSpec {
        id: ControlId::Eg2Hold,
        x: 600.0,
        y: 432.0,
        radius: 22.0,
        label: "HOLD",
        full_name: "EG2 HOLD",
        kind: KnobKind::Continuous { bipolar: false },
    },
    KnobSpec {
        id: ControlId::Eg2Attack,
        x: 680.0,
        y: 432.0,
        radius: 22.0,
        label: "ATTACK",
        full_name: "EG2 ATTACK",
        kind: KnobKind::Continuous { bipolar: false },
    },
    KnobSpec {
        id: ControlId::Eg2Decay,
        x: 760.0,
        y: 432.0,
        radius: 22.0,
        label: "DECAY",
        full_name: "EG2 DECAY",
        kind: KnobKind::Continuous { bipolar: false },
    },
    KnobSpec {
        id: ControlId::Eg2Sustain,
        x: 840.0,
        y: 432.0,
        radius: 22.0,
        label: "SUSTAIN",
        full_name: "EG2 SUSTAIN",
        kind: KnobKind::Continuous { bipolar: false },
    },
    KnobSpec {
        id: ControlId::Eg2Release,
        x: 920.0,
        y: 432.0,
        radius: 22.0,
        label: "RELEASE",
        full_name: "EG2 RELEASE",
        kind: KnobKind::Continuous { bipolar: false },
    },
    // Row 2 — OUTPUT (x = 980..1104)
    KnobSpec {
        id: ControlId::Volume,
        x: 1042.0,
        y: 440.0,
        radius: 26.0,
        label: "VOLUME",
        full_name: "OUTPUT VOLUME",
        kind: KnobKind::Continuous { bipolar: false },
    },
];

impl ControlId {
    fn normalized(self, p: &If20Params) -> f32 {
        match self {
            Self::Vco1Wave => p.vco1_wave.unmodulated_normalized_value(),
            Self::Vco1Pw => p.vco1_pw.unmodulated_normalized_value(),
            Self::Vco1Scale => p.vco1_scale.unmodulated_normalized_value(),
            Self::Vco2Wave => p.vco2_wave.unmodulated_normalized_value(),
            Self::Vco2Pitch => p.vco2_pitch.unmodulated_normalized_value(),
            Self::Vco2Scale => p.vco2_scale.unmodulated_normalized_value(),
            Self::MasterTune => p.master_tune.unmodulated_normalized_value(),
            Self::Portamento => p.portamento.unmodulated_normalized_value(),
            Self::MixVco1 => p.mix_vco1.unmodulated_normalized_value(),
            Self::MixVco2 => p.mix_vco2.unmodulated_normalized_value(),
            Self::HpCutoff => p.hp_cutoff.unmodulated_normalized_value(),
            Self::HpPeak => p.hp_peak.unmodulated_normalized_value(),
            Self::HpMg => p.hp_mg.unmodulated_normalized_value(),
            Self::HpEg2 => p.hp_eg2.unmodulated_normalized_value(),
            Self::LpCutoff => p.lp_cutoff.unmodulated_normalized_value(),
            Self::LpPeak => p.lp_peak.unmodulated_normalized_value(),
            Self::LpMg => p.lp_mg.unmodulated_normalized_value(),
            Self::LpEg2 => p.lp_eg2.unmodulated_normalized_value(),
            Self::FmMg => p.fm_mg.unmodulated_normalized_value(),
            Self::FmEg1 => p.fm_eg1.unmodulated_normalized_value(),
            Self::MgShape => p.mg_shape.unmodulated_normalized_value(),
            Self::MgRate => p.mg_rate.unmodulated_normalized_value(),
            Self::Eg1Delay => p.eg1_delay.unmodulated_normalized_value(),
            Self::Eg1Attack => p.eg1_attack.unmodulated_normalized_value(),
            Self::Eg1Release => p.eg1_release.unmodulated_normalized_value(),
            Self::Eg2Hold => p.eg2_hold.unmodulated_normalized_value(),
            Self::Eg2Attack => p.eg2_attack.unmodulated_normalized_value(),
            Self::Eg2Decay => p.eg2_decay.unmodulated_normalized_value(),
            Self::Eg2Sustain => p.eg2_sustain.unmodulated_normalized_value(),
            Self::Eg2Release => p.eg2_release.unmodulated_normalized_value(),
            Self::Volume => p.volume.unmodulated_normalized_value(),
        }
    }

    fn default_normalized(self, p: &If20Params) -> f32 {
        match self {
            Self::Vco1Wave => p.vco1_wave.default_normalized_value(),
            Self::Vco1Pw => p.vco1_pw.default_normalized_value(),
            Self::Vco1Scale => p.vco1_scale.default_normalized_value(),
            Self::Vco2Wave => p.vco2_wave.default_normalized_value(),
            Self::Vco2Pitch => p.vco2_pitch.default_normalized_value(),
            Self::Vco2Scale => p.vco2_scale.default_normalized_value(),
            Self::MasterTune => p.master_tune.default_normalized_value(),
            Self::Portamento => p.portamento.default_normalized_value(),
            Self::MixVco1 => p.mix_vco1.default_normalized_value(),
            Self::MixVco2 => p.mix_vco2.default_normalized_value(),
            Self::HpCutoff => p.hp_cutoff.default_normalized_value(),
            Self::HpPeak => p.hp_peak.default_normalized_value(),
            Self::HpMg => p.hp_mg.default_normalized_value(),
            Self::HpEg2 => p.hp_eg2.default_normalized_value(),
            Self::LpCutoff => p.lp_cutoff.default_normalized_value(),
            Self::LpPeak => p.lp_peak.default_normalized_value(),
            Self::LpMg => p.lp_mg.default_normalized_value(),
            Self::LpEg2 => p.lp_eg2.default_normalized_value(),
            Self::FmMg => p.fm_mg.default_normalized_value(),
            Self::FmEg1 => p.fm_eg1.default_normalized_value(),
            Self::MgShape => p.mg_shape.default_normalized_value(),
            Self::MgRate => p.mg_rate.default_normalized_value(),
            Self::Eg1Delay => p.eg1_delay.default_normalized_value(),
            Self::Eg1Attack => p.eg1_attack.default_normalized_value(),
            Self::Eg1Release => p.eg1_release.default_normalized_value(),
            Self::Eg2Hold => p.eg2_hold.default_normalized_value(),
            Self::Eg2Attack => p.eg2_attack.default_normalized_value(),
            Self::Eg2Decay => p.eg2_decay.default_normalized_value(),
            Self::Eg2Sustain => p.eg2_sustain.default_normalized_value(),
            Self::Eg2Release => p.eg2_release.default_normalized_value(),
            Self::Volume => p.volume.default_normalized_value(),
        }
    }

    fn format_value(self, p: &If20Params) -> String {
        let n = self.normalized(p);
        match self {
            Self::Vco1Wave => p.vco1_wave.normalized_value_to_string(n, true),
            Self::Vco1Pw => format!("{:.2}", p.vco1_pw.value()),
            Self::Vco1Scale => p.vco1_scale.normalized_value_to_string(n, true),
            Self::Vco2Wave => p.vco2_wave.normalized_value_to_string(n, true),
            Self::Vco2Pitch => format!("{:+.2}", p.vco2_pitch.value()),
            Self::Vco2Scale => p.vco2_scale.normalized_value_to_string(n, true),
            Self::MasterTune => format!("{:+.2}", p.master_tune.value()),
            Self::Portamento => format!("{:.2}", p.portamento.value()),
            Self::MixVco1 => format!("{:.2}", p.mix_vco1.value()),
            Self::MixVco2 => format!("{:.2}", p.mix_vco2.value()),
            Self::HpCutoff => format!("{:.2}", p.hp_cutoff.value()),
            Self::HpPeak => format!("{:.2}", p.hp_peak.value()),
            Self::HpMg => format!("{:.2}", p.hp_mg.value()),
            Self::HpEg2 => format!("{:.2}", p.hp_eg2.value()),
            Self::LpCutoff => format!("{:.2}", p.lp_cutoff.value()),
            Self::LpPeak => format!("{:.2}", p.lp_peak.value()),
            Self::LpMg => format!("{:.2}", p.lp_mg.value()),
            Self::LpEg2 => format!("{:.2}", p.lp_eg2.value()),
            Self::FmMg => format!("{:.2}", p.fm_mg.value()),
            Self::FmEg1 => format!("{:.2}", p.fm_eg1.value()),
            Self::MgShape => format!("{:.2}", p.mg_shape.value()),
            Self::MgRate => format!("{:.2}", p.mg_rate.value()),
            Self::Eg1Delay => format!("{:.2}", p.eg1_delay.value()),
            Self::Eg1Attack => format!("{:.2}", p.eg1_attack.value()),
            Self::Eg1Release => format!("{:.2}", p.eg1_release.value()),
            Self::Eg2Hold => format!("{:.2}", p.eg2_hold.value()),
            Self::Eg2Attack => format!("{:.2}", p.eg2_attack.value()),
            Self::Eg2Decay => format!("{:.2}", p.eg2_decay.value()),
            Self::Eg2Sustain => format!("{:.2}", p.eg2_sustain.value()),
            Self::Eg2Release => format!("{:.2}", p.eg2_release.value()),
            Self::Volume => format!("{:.2}", p.volume.value()),
        }
    }

    fn begin_set(self, setter: &ParamSetter<'_>, p: &If20Params) {
        match self {
            Self::Vco1Wave => setter.begin_set_parameter(&p.vco1_wave),
            Self::Vco1Pw => setter.begin_set_parameter(&p.vco1_pw),
            Self::Vco1Scale => setter.begin_set_parameter(&p.vco1_scale),
            Self::Vco2Wave => setter.begin_set_parameter(&p.vco2_wave),
            Self::Vco2Pitch => setter.begin_set_parameter(&p.vco2_pitch),
            Self::Vco2Scale => setter.begin_set_parameter(&p.vco2_scale),
            Self::MasterTune => setter.begin_set_parameter(&p.master_tune),
            Self::Portamento => setter.begin_set_parameter(&p.portamento),
            Self::MixVco1 => setter.begin_set_parameter(&p.mix_vco1),
            Self::MixVco2 => setter.begin_set_parameter(&p.mix_vco2),
            Self::HpCutoff => setter.begin_set_parameter(&p.hp_cutoff),
            Self::HpPeak => setter.begin_set_parameter(&p.hp_peak),
            Self::HpMg => setter.begin_set_parameter(&p.hp_mg),
            Self::HpEg2 => setter.begin_set_parameter(&p.hp_eg2),
            Self::LpCutoff => setter.begin_set_parameter(&p.lp_cutoff),
            Self::LpPeak => setter.begin_set_parameter(&p.lp_peak),
            Self::LpMg => setter.begin_set_parameter(&p.lp_mg),
            Self::LpEg2 => setter.begin_set_parameter(&p.lp_eg2),
            Self::FmMg => setter.begin_set_parameter(&p.fm_mg),
            Self::FmEg1 => setter.begin_set_parameter(&p.fm_eg1),
            Self::MgShape => setter.begin_set_parameter(&p.mg_shape),
            Self::MgRate => setter.begin_set_parameter(&p.mg_rate),
            Self::Eg1Delay => setter.begin_set_parameter(&p.eg1_delay),
            Self::Eg1Attack => setter.begin_set_parameter(&p.eg1_attack),
            Self::Eg1Release => setter.begin_set_parameter(&p.eg1_release),
            Self::Eg2Hold => setter.begin_set_parameter(&p.eg2_hold),
            Self::Eg2Attack => setter.begin_set_parameter(&p.eg2_attack),
            Self::Eg2Decay => setter.begin_set_parameter(&p.eg2_decay),
            Self::Eg2Sustain => setter.begin_set_parameter(&p.eg2_sustain),
            Self::Eg2Release => setter.begin_set_parameter(&p.eg2_release),
            Self::Volume => setter.begin_set_parameter(&p.volume),
        }
    }

    fn set_normalized(self, setter: &ParamSetter<'_>, p: &If20Params, norm: f32) {
        let n = norm.clamp(0.0, 1.0);
        match self {
            Self::Vco1Wave => {
                let v = match (n * 3.0).round() as usize {
                    0 => Vco1WaveParam::Triangle,
                    1 => Vco1WaveParam::Saw,
                    2 => Vco1WaveParam::Pulse,
                    _ => Vco1WaveParam::Noise,
                };
                setter.set_parameter(&p.vco1_wave, v);
            }
            Self::Vco1Scale => {
                let v = match (n * 3.0).round() as usize {
                    0 => Vco1ScaleParam::Feet32,
                    1 => Vco1ScaleParam::Feet16,
                    2 => Vco1ScaleParam::Feet8,
                    _ => Vco1ScaleParam::Feet4,
                };
                setter.set_parameter(&p.vco1_scale, v);
            }
            Self::Vco2Wave => {
                let v = match (n * 3.0).round() as usize {
                    0 => Vco2WaveParam::Saw,
                    1 => Vco2WaveParam::Square,
                    2 => Vco2WaveParam::Pulse,
                    _ => Vco2WaveParam::Ring,
                };
                setter.set_parameter(&p.vco2_wave, v);
            }
            Self::Vco2Scale => {
                let v = match (n * 3.0).round() as usize {
                    0 => Vco2ScaleParam::Feet16,
                    1 => Vco2ScaleParam::Feet8,
                    2 => Vco2ScaleParam::Feet4,
                    _ => Vco2ScaleParam::Feet2,
                };
                setter.set_parameter(&p.vco2_scale, v);
            }
            Self::Vco1Pw => setter.set_parameter(&p.vco1_pw, p.vco1_pw.preview_plain(n)),
            Self::Vco2Pitch => setter.set_parameter(&p.vco2_pitch, p.vco2_pitch.preview_plain(n)),
            Self::MasterTune => {
                setter.set_parameter(&p.master_tune, p.master_tune.preview_plain(n))
            }
            Self::Portamento => setter.set_parameter(&p.portamento, p.portamento.preview_plain(n)),
            Self::MixVco1 => setter.set_parameter(&p.mix_vco1, p.mix_vco1.preview_plain(n)),
            Self::MixVco2 => setter.set_parameter(&p.mix_vco2, p.mix_vco2.preview_plain(n)),
            Self::HpCutoff => setter.set_parameter(&p.hp_cutoff, p.hp_cutoff.preview_plain(n)),
            Self::HpPeak => setter.set_parameter(&p.hp_peak, p.hp_peak.preview_plain(n)),
            Self::HpMg => setter.set_parameter(&p.hp_mg, p.hp_mg.preview_plain(n)),
            Self::HpEg2 => setter.set_parameter(&p.hp_eg2, p.hp_eg2.preview_plain(n)),
            Self::LpCutoff => setter.set_parameter(&p.lp_cutoff, p.lp_cutoff.preview_plain(n)),
            Self::LpPeak => setter.set_parameter(&p.lp_peak, p.lp_peak.preview_plain(n)),
            Self::LpMg => setter.set_parameter(&p.lp_mg, p.lp_mg.preview_plain(n)),
            Self::LpEg2 => setter.set_parameter(&p.lp_eg2, p.lp_eg2.preview_plain(n)),
            Self::FmMg => setter.set_parameter(&p.fm_mg, p.fm_mg.preview_plain(n)),
            Self::FmEg1 => setter.set_parameter(&p.fm_eg1, p.fm_eg1.preview_plain(n)),
            Self::MgShape => setter.set_parameter(&p.mg_shape, p.mg_shape.preview_plain(n)),
            Self::MgRate => setter.set_parameter(&p.mg_rate, p.mg_rate.preview_plain(n)),
            Self::Eg1Delay => setter.set_parameter(&p.eg1_delay, p.eg1_delay.preview_plain(n)),
            Self::Eg1Attack => setter.set_parameter(&p.eg1_attack, p.eg1_attack.preview_plain(n)),
            Self::Eg1Release => {
                setter.set_parameter(&p.eg1_release, p.eg1_release.preview_plain(n))
            }
            Self::Eg2Hold => setter.set_parameter(&p.eg2_hold, p.eg2_hold.preview_plain(n)),
            Self::Eg2Attack => setter.set_parameter(&p.eg2_attack, p.eg2_attack.preview_plain(n)),
            Self::Eg2Decay => setter.set_parameter(&p.eg2_decay, p.eg2_decay.preview_plain(n)),
            Self::Eg2Sustain => {
                setter.set_parameter(&p.eg2_sustain, p.eg2_sustain.preview_plain(n))
            }
            Self::Eg2Release => {
                setter.set_parameter(&p.eg2_release, p.eg2_release.preview_plain(n))
            }
            Self::Volume => setter.set_parameter(&p.volume, p.volume.preview_plain(n)),
        }
    }

    fn end_set(self, setter: &ParamSetter<'_>, p: &If20Params) {
        match self {
            Self::Vco1Wave => setter.end_set_parameter(&p.vco1_wave),
            Self::Vco1Pw => setter.end_set_parameter(&p.vco1_pw),
            Self::Vco1Scale => setter.end_set_parameter(&p.vco1_scale),
            Self::Vco2Wave => setter.end_set_parameter(&p.vco2_wave),
            Self::Vco2Pitch => setter.end_set_parameter(&p.vco2_pitch),
            Self::Vco2Scale => setter.end_set_parameter(&p.vco2_scale),
            Self::MasterTune => setter.end_set_parameter(&p.master_tune),
            Self::Portamento => setter.end_set_parameter(&p.portamento),
            Self::MixVco1 => setter.end_set_parameter(&p.mix_vco1),
            Self::MixVco2 => setter.end_set_parameter(&p.mix_vco2),
            Self::HpCutoff => setter.end_set_parameter(&p.hp_cutoff),
            Self::HpPeak => setter.end_set_parameter(&p.hp_peak),
            Self::HpMg => setter.end_set_parameter(&p.hp_mg),
            Self::HpEg2 => setter.end_set_parameter(&p.hp_eg2),
            Self::LpCutoff => setter.end_set_parameter(&p.lp_cutoff),
            Self::LpPeak => setter.end_set_parameter(&p.lp_peak),
            Self::LpMg => setter.end_set_parameter(&p.lp_mg),
            Self::LpEg2 => setter.end_set_parameter(&p.lp_eg2),
            Self::FmMg => setter.end_set_parameter(&p.fm_mg),
            Self::FmEg1 => setter.end_set_parameter(&p.fm_eg1),
            Self::MgShape => setter.end_set_parameter(&p.mg_shape),
            Self::MgRate => setter.end_set_parameter(&p.mg_rate),
            Self::Eg1Delay => setter.end_set_parameter(&p.eg1_delay),
            Self::Eg1Attack => setter.end_set_parameter(&p.eg1_attack),
            Self::Eg1Release => setter.end_set_parameter(&p.eg1_release),
            Self::Eg2Hold => setter.end_set_parameter(&p.eg2_hold),
            Self::Eg2Attack => setter.end_set_parameter(&p.eg2_attack),
            Self::Eg2Decay => setter.end_set_parameter(&p.eg2_decay),
            Self::Eg2Sustain => setter.end_set_parameter(&p.eg2_sustain),
            Self::Eg2Release => setter.end_set_parameter(&p.eg2_release),
            Self::Volume => setter.end_set_parameter(&p.volume),
        }
    }
}

struct GlyphSink {
    pb: PathBuilder,
    ox: f32,
    oy: f32,
    scale: f32,
}

impl OutlineBuilder for GlyphSink {
    fn move_to(&mut self, x: f32, y: f32) {
        self.pb
            .move_to(self.ox + x * self.scale, self.oy - y * self.scale);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.pb
            .line_to(self.ox + x * self.scale, self.oy - y * self.scale);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.pb.quad_to(
            self.ox + x1 * self.scale,
            self.oy - y1 * self.scale,
            self.ox + x * self.scale,
            self.oy - y * self.scale,
        );
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.pb.cubic_to(
            self.ox + x1 * self.scale,
            self.oy - y1 * self.scale,
            self.ox + x2 * self.scale,
            self.oy - y2 * self.scale,
            self.ox + x * self.scale,
            self.oy - y * self.scale,
        );
    }
    fn close(&mut self) {
        self.pb.close();
    }
}

#[derive(Clone, Copy)]
enum Align {
    Left,
    Center,
    Right,
}

fn measure_text(face: &Face<'_>, text: &str, size_px: f32, tracking: f32) -> f32 {
    let scale = size_px / f32::from(face.units_per_em());
    let mut w = 0.0f32;
    let mut count = 0usize;
    for ch in text.chars() {
        if let Some(gid) = face.glyph_index(ch) {
            let adv = face.glyph_hor_advance(gid).unwrap_or(0);
            w += f32::from(adv) * scale;
            count += 1;
        }
    }
    if count > 1 {
        w += tracking * (count - 1) as f32;
    }
    w
}

#[allow(clippy::too_many_arguments)]
fn draw_text(
    pm: &mut Pixmap,
    xform: Transform,
    face: &Face<'_>,
    text: &str,
    x: f32,
    baseline_y: f32,
    size_px: f32,
    tracking: f32,
    align: Align,
    color: Color,
) {
    let total_w = measure_text(face, text, size_px, tracking);
    let mut pen_x = match align {
        Align::Left => x,
        Align::Center => x - total_w * 0.5,
        Align::Right => x - total_w,
    };
    let scale = size_px / f32::from(face.units_per_em());
    let mut paint = Paint::default();
    paint.set_color(color);
    paint.anti_alias = true;

    for ch in text.chars() {
        if let Some(gid) = face.glyph_index(ch) {
            let mut sink = GlyphSink {
                pb: PathBuilder::new(),
                ox: pen_x,
                oy: baseline_y,
                scale,
            };
            if face.outline_glyph(gid, &mut sink).is_some() {
                if let Some(path) = sink.pb.finish() {
                    pm.fill_path(&path, &paint, FillRule::Winding, xform, None);
                }
            }
            let adv = face.glyph_hor_advance(gid).unwrap_or(0);
            pen_x += f32::from(adv) * scale + tracking;
        }
    }
}

fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w * 0.5).min(h * 0.5);
    let k = r * 0.552_284_8;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

fn fill_circle(pm: &mut Pixmap, xform: Transform, cx: f32, cy: f32, r: f32, paint: &Paint<'_>) {
    if let Some(p) = PathBuilder::from_circle(cx, cy, r) {
        pm.fill_path(&p, paint, FillRule::Winding, xform, None);
    }
}

#[allow(clippy::too_many_arguments)]
fn stroke_line(
    pm: &mut Pixmap,
    xform: Transform,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    width: f32,
    color: Color,
    round_cap: bool,
) {
    let mut pb = PathBuilder::new();
    pb.move_to(x0, y0);
    pb.line_to(x1, y1);
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(color);
        paint.anti_alias = true;
        let stroke = Stroke {
            width,
            line_cap: if round_cap {
                LineCap::Round
            } else {
                LineCap::Butt
            },
            ..Stroke::default()
        };
        pm.stroke_path(&path, &paint, &stroke, xform, None);
    }
}

fn knob_angle_rad(kind: KnobKind, norm: f32) -> f32 {
    let deg = match kind {
        KnobKind::Continuous { .. } => -145.0 + norm.clamp(0.0, 1.0) * 290.0,
        KnobKind::Detent4(_) => {
            let idx = (norm.clamp(0.0, 1.0) * 3.0).round().clamp(0.0, 3.0);
            -54.0 + idx * 36.0
        }
    };
    (deg - 90.0) * (PI / 180.0)
}

fn draw_screw(pm: &mut Pixmap, xform: Transform, cx: f32, cy: f32) {
    let mut p_shadow = Paint::default();
    p_shadow.set_color(Color::from_rgba8(0, 0, 0, 140));
    p_shadow.anti_alias = true;
    fill_circle(pm, xform, cx + 1.0, cy + 1.4, 5.5, &p_shadow);

    let mut p_head = Paint {
        anti_alias: true,
        ..Default::default()
    };
    if let Some(grad) = LinearGradient::new(
        tiny_skia::Point::from_xy(cx - 4.0, cy - 4.0),
        tiny_skia::Point::from_xy(cx + 4.0, cy + 4.0),
        vec![
            GradientStop::new(0.0, Color::from_rgba8(74, 78, 86, 255)),
            GradientStop::new(1.0, Color::from_rgba8(28, 30, 34, 255)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    ) {
        p_head.shader = grad;
    } else {
        p_head.set_color(Color::from_rgba8(52, 55, 62, 255));
    }
    fill_circle(pm, xform, cx, cy, 5.0, &p_head);
    stroke_line(
        pm,
        xform,
        cx - 2.7,
        cy - 1.2,
        cx + 2.7,
        cy + 1.2,
        1.1,
        Color::from_rgba8(14, 15, 18, 230),
        true,
    );
    stroke_line(
        pm,
        xform,
        cx - 1.2,
        cy + 2.7,
        cx + 1.2,
        cy - 2.7,
        1.1,
        Color::from_rgba8(14, 15, 18, 230),
        true,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_section_box(
    pm: &mut Pixmap,
    xform: Transform,
    bold: &Face<'_>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    title: &str,
) {
    // Subtle recessed fill inside section bay.
    if let Some(path) = rounded_rect_path(x, y, w, h, 5.0) {
        let mut fill = Paint::default();
        fill.set_color(Color::from_rgba8(18, 20, 23, 120));
        fill.anti_alias = true;
        pm.fill_path(&path, &fill, FillRule::Winding, xform, None);

        let mut border = Paint::default();
        border.set_color(Color::from_rgba8(214, 208, 196, 110));
        border.anti_alias = true;
        let stroke = Stroke {
            width: 1.2,
            ..Stroke::default()
        };
        pm.stroke_path(&path, &border, &stroke, xform, None);
    }

    // Section title pill mask & silkscreen header.
    let tw = measure_text(bold, title, 11.5, 0.9) + 16.0;
    let tx = x + 14.0;
    if let Some(r) = Rect::from_xywh(tx - 6.0, y - 6.0, tw, 13.0) {
        let mut mask = Paint::default();
        mask.set_color(Color::from_rgba8(27, 30, 34, 255));
        pm.fill_rect(r, &mask, xform, None);
    }
    draw_text(
        pm,
        xform,
        bold,
        title,
        tx + 2.0,
        y + 4.0,
        11.5,
        0.9,
        Align::Left,
        Color::from_rgba8(236, 231, 220, 255),
    );
}

fn draw_static_knob_scale(
    pm: &mut Pixmap,
    xform: Transform,
    reg: &Face<'_>,
    bold: &Face<'_>,
    k: &KnobSpec,
) {
    let ivory = Color::from_rgba8(232, 227, 216, 235);
    let dim_ivory = Color::from_rgba8(192, 187, 176, 170);

    match k.kind {
        KnobKind::Continuous { bipolar } => {
            for i in 0..=10 {
                let frac = i as f32 / 10.0;
                let a = (-145.0 + frac * 290.0 - 90.0) * (PI / 180.0);
                let major = i == 0 || i == 5 || i == 10;
                let r0 = k.radius + 4.5;
                let r1 = k.radius + if major { 10.0 } else { 7.5 };
                let col = if bipolar && i == 5 {
                    Color::from_rgba8(238, 152, 62, 240)
                } else if major {
                    ivory
                } else {
                    dim_ivory
                };
                stroke_line(
                    pm,
                    xform,
                    k.x + a.cos() * r0,
                    k.y + a.sin() * r0,
                    k.x + a.cos() * r1,
                    k.y + a.sin() * r1,
                    if major { 1.5 } else { 1.0 },
                    col,
                    true,
                );
            }
            // Endpoint dial numbers (0 / 10 or -5 / 0 / +5).
            if bipolar {
                draw_text(
                    pm,
                    xform,
                    reg,
                    "-5",
                    k.x - k.radius - 7.5,
                    k.y + k.radius + 7.5,
                    8.5,
                    0.0,
                    Align::Center,
                    dim_ivory,
                );
                draw_text(
                    pm,
                    xform,
                    reg,
                    "0",
                    k.x,
                    k.y - k.radius - 12.5,
                    8.5,
                    0.0,
                    Align::Center,
                    Color::from_rgba8(238, 152, 62, 230),
                );
                draw_text(
                    pm,
                    xform,
                    reg,
                    "+5",
                    k.x + k.radius + 8.0,
                    k.y + k.radius + 7.5,
                    8.5,
                    0.0,
                    Align::Center,
                    dim_ivory,
                );
            } else {
                draw_text(
                    pm,
                    xform,
                    reg,
                    "0",
                    k.x - k.radius - 5.0,
                    k.y + k.radius + 7.5,
                    8.5,
                    0.0,
                    Align::Center,
                    dim_ivory,
                );
                draw_text(
                    pm,
                    xform,
                    reg,
                    "10",
                    k.x + k.radius + 6.0,
                    k.y + k.radius + 7.5,
                    8.5,
                    0.0,
                    Align::Center,
                    dim_ivory,
                );
            }
        }
        KnobKind::Detent4(labels) => {
            for (idx, lbl) in labels.iter().enumerate() {
                let deg = -54.0 + idx as f32 * 36.0;
                let a = (deg - 90.0) * (PI / 180.0);
                let r0 = k.radius + 4.5;
                let r1 = k.radius + 10.5;
                stroke_line(
                    pm,
                    xform,
                    k.x + a.cos() * r0,
                    k.y + a.sin() * r0,
                    k.x + a.cos() * r1,
                    k.y + a.sin() * r1,
                    1.5,
                    ivory,
                    true,
                );
                let rl = k.radius + 17.5;
                let lx = k.x
                    + a.cos() * rl
                    + match idx {
                        0 => -5.0,
                        3 => 5.0,
                        _ => 0.0,
                    };
                let ly = k.y + a.sin() * rl + 3.0;
                draw_text(pm, xform, bold, lbl, lx, ly, 8.2, 0.2, Align::Center, ivory);
            }
        }
    }

    draw_text(
        pm,
        xform,
        bold,
        k.label,
        k.x,
        k.y + k.radius + 21.0,
        9.8,
        0.55,
        Align::Center,
        Color::from_rgba8(236, 231, 220, 245),
    );
}

fn draw_dynamic_knob(
    pm: &mut Pixmap,
    xform: Transform,
    k: &KnobSpec,
    norm: f32,
    hovered: bool,
    active: bool,
) {
    let angle = knob_angle_rad(k.kind, norm);

    // Subtle cast shadow (top-left studio key light).
    let mut p_shadow = Paint::default();
    p_shadow.set_color(Color::from_rgba8(0, 0, 0, 145));
    p_shadow.anti_alias = true;
    fill_circle(pm, xform, k.x + 2.4, k.y + 3.6, k.radius + 1.0, &p_shadow);

    // Active / hover halo.
    if active || hovered {
        let mut p_halo = Paint {
            anti_alias: true,
            ..Default::default()
        };
        p_halo.set_color(if active {
            Color::from_rgba8(238, 148, 56, 220)
        } else {
            Color::from_rgba8(238, 148, 56, 115)
        });
        if let Some(ring) = PathBuilder::from_circle(k.x, k.y, k.radius + 2.2) {
            let stroke = Stroke {
                width: if active { 2.2 } else { 1.6 },
                ..Stroke::default()
            };
            pm.stroke_path(&ring, &p_halo, &stroke, xform, None);
        }
    }

    // Outer dark skirt.
    let mut p_skirt = Paint {
        anti_alias: true,
        ..Default::default()
    };
    if let Some(grad) = LinearGradient::new(
        tiny_skia::Point::from_xy(k.x - k.radius, k.y - k.radius),
        tiny_skia::Point::from_xy(k.x + k.radius, k.y + k.radius),
        vec![
            GradientStop::new(0.0, Color::from_rgba8(62, 66, 74, 255)),
            GradientStop::new(0.45, Color::from_rgba8(24, 26, 30, 255)),
            GradientStop::new(1.0, Color::from_rgba8(12, 13, 16, 255)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    ) {
        p_skirt.shader = grad;
    } else {
        p_skirt.set_color(Color::from_rgba8(22, 24, 28, 255));
    }
    fill_circle(pm, xform, k.x, k.y, k.radius, &p_skirt);

    // 8 machined Korg flutes rotating with knob.
    let flute_r_in = k.radius * 0.72;
    let flute_r_out = k.radius * 0.96;
    for i in 0..8 {
        let a = angle + i as f32 * (PI * 0.25);
        stroke_line(
            pm,
            xform,
            k.x + a.cos() * flute_r_in,
            k.y + a.sin() * flute_r_in,
            k.x + a.cos() * flute_r_out,
            k.y + a.sin() * flute_r_out,
            1.6,
            Color::from_rgba8(82, 87, 96, 120),
            true,
        );
    }

    // Inner satin cap.
    let cap_r = k.radius * 0.74;
    let mut p_cap = Paint {
        anti_alias: true,
        ..Default::default()
    };
    if let Some(grad) = RadialGradient::new(
        tiny_skia::Point::from_xy(k.x - cap_r * 0.35, k.y - cap_r * 0.35),
        tiny_skia::Point::from_xy(k.x, k.y),
        cap_r * 1.15,
        vec![
            GradientStop::new(0.0, Color::from_rgba8(66, 70, 78, 255)),
            GradientStop::new(0.65, Color::from_rgba8(34, 37, 42, 255)),
            GradientStop::new(1.0, Color::from_rgba8(20, 22, 26, 255)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    ) {
        p_cap.shader = grad;
    } else {
        p_cap.set_color(Color::from_rgba8(36, 39, 44, 255));
    }
    fill_circle(pm, xform, k.x, k.y, cap_r, &p_cap);

    // Subtle metallic bevel ring around cap.
    if let Some(ring) = PathBuilder::from_circle(k.x, k.y, cap_r) {
        let mut p_rim = Paint::default();
        p_rim.set_color(Color::from_rgba8(110, 116, 128, 70));
        p_rim.anti_alias = true;
        let stroke = Stroke {
            width: 0.9,
            ..Stroke::default()
        };
        pm.stroke_path(&ring, &p_rim, &stroke, xform, None);
    }

    // Crisp ivory MS-20 pointer line.
    let ptr_col = if active {
        Color::from_rgba8(255, 214, 150, 255)
    } else {
        Color::from_rgba8(245, 242, 234, 255)
    };
    stroke_line(
        pm,
        xform,
        k.x + angle.cos() * (k.radius * 0.14),
        k.y + angle.sin() * (k.radius * 0.14),
        k.x + angle.cos() * (k.radius * 0.88),
        k.y + angle.sin() * (k.radius * 0.88),
        2.6,
        ptr_col,
        true,
    );
}

fn draw_led(pm: &mut Pixmap, xform: Transform, cx: f32, cy: f32, brightness: f32) {
    let b = brightness.clamp(0.0, 1.0);
    // Dark anodized bezel.
    let mut bezel = Paint::default();
    bezel.set_color(Color::from_rgba8(14, 16, 19, 255));
    bezel.anti_alias = true;
    fill_circle(pm, xform, cx, cy, 6.2, &bezel);

    // Subtle grazing glow when lit.
    if b > 0.02 {
        let mut glow = Paint {
            anti_alias: true,
            ..Default::default()
        };
        if let Some(g) = RadialGradient::new(
            tiny_skia::Point::from_xy(cx, cy),
            tiny_skia::Point::from_xy(cx, cy),
            13.0,
            vec![
                GradientStop::new(0.0, Color::from_rgba8(255, 110, 48, (b * 130.0) as u8)),
                GradientStop::new(1.0, Color::from_rgba8(255, 60, 20, 0)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        ) {
            glow.shader = g;
            fill_circle(pm, xform, cx, cy, 13.0, &glow);
        }
    }

    // Epoxy dome.
    let r = (74.0 + b * 181.0) as u8;
    let g = (22.0 + b * b * 145.0) as u8;
    let bl = (20.0 + b * b * 65.0) as u8;
    let mut dome = Paint {
        anti_alias: true,
        ..Default::default()
    };
    dome.set_color(Color::from_rgba8(r, g, bl, 255));
    fill_circle(pm, xform, cx, cy, 4.4, &dome);

    // Specular highlight.
    let mut spec = Paint {
        anti_alias: true,
        ..Default::default()
    };
    spec.set_color(Color::from_rgba8(255, 240, 225, (90.0 + b * 150.0) as u8));
    fill_circle(pm, xform, cx - 1.3, cy - 1.3, 1.3, &spec);
}

pub struct PanelRenderer {
    phys_w: u32,
    phys_h: u32,
    bg: Pixmap,
    frame: Pixmap,
}

impl PanelRenderer {
    pub fn new(phys_w: u32, phys_h: u32) -> Option<Self> {
        let w = phys_w.max(1);
        let h = phys_h.max(1);
        let mut bg = Pixmap::new(w, h)?;
        let frame = Pixmap::new(w, h)?;
        Self::render_static(&mut bg);
        Some(Self {
            phys_w: w,
            phys_h: h,
            bg,
            frame,
        })
    }

    fn xform(&self) -> Transform {
        Transform::from_scale(
            self.phys_w as f32 / PANEL_W as f32,
            self.phys_h as f32 / PANEL_H as f32,
        )
    }

    fn render_static(pm: &mut Pixmap) {
        let xform = Transform::from_scale(
            pm.width() as f32 / PANEL_W as f32,
            pm.height() as f32 / PANEL_H as f32,
        );
        let bold = Face::parse(FONT_BOLD_BYTES, 0).ok();
        let reg = Face::parse(FONT_REG_BYTES, 0).ok();

        // Powder-coated charcoal steel faceplate gradient.
        let mut bg_paint = Paint::default();
        if let Some(grad) = LinearGradient::new(
            tiny_skia::Point::from_xy(0.0, 0.0),
            tiny_skia::Point::from_xy(0.0, PANEL_H as f32),
            vec![
                GradientStop::new(0.0, Color::from_rgba8(34, 37, 42, 255)),
                GradientStop::new(0.5, Color::from_rgba8(26, 28, 32, 255)),
                GradientStop::new(1.0, Color::from_rgba8(20, 22, 25, 255)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        ) {
            bg_paint.shader = grad;
        } else {
            bg_paint.set_color(Color::from_rgba8(26, 28, 32, 255));
        }
        if let Some(r) = Rect::from_xywh(0.0, 0.0, PANEL_W as f32, PANEL_H as f32) {
            pm.fill_rect(r, &bg_paint, xform, None);
        }

        // Top header bar strip.
        if let Some(r) = Rect::from_xywh(0.0, 0.0, PANEL_W as f32, 46.0) {
            let mut hdr = Paint::default();
            hdr.set_color(Color::from_rgba8(18, 20, 23, 255));
            pm.fill_rect(r, &hdr, xform, None);
        }
        stroke_line(
            pm,
            xform,
            0.0,
            46.0,
            PANEL_W as f32,
            46.0,
            1.2,
            Color::from_rgba8(236, 231, 220, 85),
            false,
        );

        // Outer metallic frame & 4 corner Phillips screws.
        if let Some(frame_path) =
            rounded_rect_path(4.0, 4.0, PANEL_W as f32 - 8.0, PANEL_H as f32 - 8.0, 6.0)
        {
            let mut border = Paint::default();
            border.set_color(Color::from_rgba8(90, 96, 108, 95));
            border.anti_alias = true;
            let stroke = Stroke {
                width: 1.2,
                ..Stroke::default()
            };
            pm.stroke_path(&frame_path, &border, &stroke, xform, None);
        }
        draw_screw(pm, xform, 14.0, 23.0);
        draw_screw(pm, xform, PANEL_W as f32 - 14.0, 23.0);
        draw_screw(pm, xform, 14.0, PANEL_H as f32 - 12.0);
        draw_screw(pm, xform, PANEL_W as f32 - 14.0, PANEL_H as f32 - 12.0);

        if let (Some(bold), Some(reg)) = (bold.as_ref(), reg.as_ref()) {
            // Branding.
            draw_text(
                pm,
                xform,
                bold,
                "IF-20 TEST",
                32.0,
                29.5,
                20.0,
                1.4,
                Align::Left,
                Color::from_rgba8(244, 240, 230, 255),
            );
            draw_text(
                pm,
                xform,
                reg,
                "MS-20 REV 1  ·  KORG35  ·  KLM-307",
                172.0,
                28.5,
                11.0,
                0.7,
                Align::Left,
                Color::from_rgba8(186, 181, 170, 200),
            );

            // Header meter labels.
            draw_text(
                pm,
                xform,
                bold,
                "GATE",
                902.0,
                27.5,
                9.5,
                0.6,
                Align::Right,
                Color::from_rgba8(190, 186, 176, 200),
            );
            draw_text(
                pm,
                xform,
                bold,
                "OUT",
                956.0,
                27.5,
                9.5,
                0.6,
                Align::Right,
                Color::from_rgba8(190, 186, 176, 200),
            );

            // Section frames — Row 1.
            draw_section_box(pm, xform, bold, 16.0, 58.0, 360.0, 236.0, "VCO 1 & 2");
            draw_section_box(pm, xform, bold, 388.0, 58.0, 220.0, 236.0, "PITCH / MIXER");
            draw_section_box(
                pm,
                xform,
                bold,
                620.0,
                58.0,
                236.0,
                236.0,
                "HIGH PASS FILTER",
            );
            draw_section_box(
                pm,
                xform,
                bold,
                868.0,
                58.0,
                236.0,
                236.0,
                "LOW PASS FILTER",
            );

            // Subtle divider lines between sub-rows inside VCO & Pitch/Mixer & Modulation.
            let div_col = Color::from_rgba8(214, 208, 196, 42);
            stroke_line(pm, xform, 32.0, 180.0, 360.0, 180.0, 1.0, div_col, false);
            stroke_line(pm, xform, 404.0, 180.0, 592.0, 180.0, 1.0, div_col, false);
            stroke_line(pm, xform, 32.0, 430.0, 252.0, 430.0, 1.0, div_col, false);

            // Section frames — Row 2.
            draw_section_box(pm, xform, bold, 16.0, 308.0, 252.0, 234.0, "MODULATION");
            draw_section_box(
                pm,
                xform,
                bold,
                280.0,
                308.0,
                260.0,
                234.0,
                "ENVELOPE GEN 1",
            );
            draw_section_box(
                pm,
                xform,
                bold,
                552.0,
                308.0,
                416.0,
                234.0,
                "ENVELOPE GEN 2",
            );
            draw_section_box(pm, xform, bold, 980.0, 308.0, 124.0, 234.0, "OUTPUT");

            draw_text(
                pm,
                xform,
                bold,
                "SIGNAL",
                1042.0,
                372.0,
                9.2,
                0.7,
                Align::Center,
                Color::from_rgba8(190, 186, 176, 200),
            );

            // Static tick rings & knob labels.
            for k in &KNOBS {
                draw_static_knob_scale(pm, xform, reg, bold, k);
            }
        }
    }

    pub fn render_frame(
        &mut self,
        params: &If20Params,
        hovered: Option<usize>,
        active: Option<usize>,
        peak: f32,
        gate: bool,
    ) -> &Pixmap {
        self.frame.data_mut().copy_from_slice(self.bg.data());
        let xform = self.xform();
        let bold = Face::parse(FONT_BOLD_BYTES, 0).ok();
        let reg = Face::parse(FONT_REG_BYTES, 0).ok();

        // Draw dynamic knobs.
        for (idx, k) in KNOBS.iter().enumerate() {
            let norm = k.id.normalized(params);
            draw_dynamic_knob(
                &mut self.frame,
                xform,
                k,
                norm,
                hovered == Some(idx),
                active == Some(idx),
            );
        }

        // Readout pill in header bar.
        if let Some(pill) = rounded_rect_path(520.0, 9.0, 340.0, 28.0, 4.0) {
            let mut fill = Paint::default();
            fill.set_color(Color::from_rgba8(11, 13, 15, 255));
            self.frame
                .fill_path(&pill, &fill, FillRule::Winding, xform, None);
            let mut rim = Paint::default();
            rim.set_color(Color::from_rgba8(72, 78, 88, 170));
            let stroke = Stroke {
                width: 1.0,
                ..Stroke::default()
            };
            self.frame.stroke_path(&pill, &rim, &stroke, xform, None);
        }

        if let (Some(bold), Some(reg)) = (bold.as_ref(), reg.as_ref()) {
            if let Some(idx) = active.or(hovered) {
                let k = &KNOBS[idx];
                let val_str = k.id.format_value(params);
                draw_text(
                    &mut self.frame,
                    xform,
                    bold,
                    k.full_name,
                    534.0,
                    27.0,
                    11.0,
                    0.6,
                    Align::Left,
                    Color::from_rgba8(238, 160, 74, 255),
                );
                draw_text(
                    &mut self.frame,
                    xform,
                    bold,
                    &val_str,
                    846.0,
                    27.0,
                    12.0,
                    0.4,
                    Align::Right,
                    Color::from_rgba8(245, 242, 234, 255),
                );
            } else {
                draw_text(
                    &mut self.frame,
                    xform,
                    reg,
                    "DRAG KNOB  ·  SHIFT FINE  ·  DBL-CLICK / R-CLICK RESET",
                    690.0,
                    26.5,
                    9.8,
                    0.4,
                    Align::Center,
                    Color::from_rgba8(148, 152, 160, 210),
                );
            }
        }

        // Header GATE LED & OUTPUT bay SIGNAL LED.
        let gate_b = if gate { 1.0 } else { 0.0 };
        draw_led(&mut self.frame, xform, 916.0, 23.0, gate_b);
        let sig_b = (peak * 3.2).clamp(0.0, 1.0);
        draw_led(&mut self.frame, xform, 1042.0, 350.0, sig_b);

        // Segmented OUT meter bar (12 segments, x = 964..1084).
        let level = (peak * 1.6).clamp(0.0, 1.0);
        let segs = 12;
        for i in 0..segs {
            let thresh = (i as f32 + 0.35) / segs as f32;
            let lit = level >= thresh;
            let col = if !lit {
                Color::from_rgba8(32, 35, 40, 255)
            } else if i >= 10 {
                Color::from_rgba8(236, 72, 54, 255)
            } else if i >= 8 {
                Color::from_rgba8(238, 166, 56, 255)
            } else {
                Color::from_rgba8(142, 206, 102, 255)
            };
            if let Some(r) = Rect::from_xywh(966.0 + i as f32 * 10.0, 16.0, 7.5, 14.0) {
                let mut p = Paint::default();
                p.set_color(col);
                self.frame.fill_rect(r, &p, xform, None);
            }
        }

        &self.frame
    }
}

struct DragState {
    knob_idx: usize,
    start_pos: Point,
    last_pos: Point,
    accum: f32,
    moved_px: f32,
}

struct PanelHandler {
    params: Arc<If20Params>,
    telemetry: Arc<UiTelemetry>,
    context: Arc<dyn GuiContext>,
    dirty: Arc<AtomicBool>,
    // Drop surface BEFORE context so X11/XCB handles stay valid during Surface teardown.
    surface: Option<softbuffer::Surface<RwhDisplay, RwhWindow>>,
    _sb_context: Option<softbuffer::Context<RwhDisplay>>,
    renderer: Option<PanelRenderer>,
    phys_w: u32,
    phys_h: u32,
    cursor: Point,
    hovered: Option<usize>,
    drag: Option<DragState>,
    last_click: Option<(usize, Instant)>,
    last_peak_quant: i32,
    last_gate: bool,
}

impl PanelHandler {
    fn new(
        window: &mut Window<'_>,
        params: Arc<If20Params>,
        telemetry: Arc<UiTelemetry>,
        context: Arc<dyn GuiContext>,
        dirty: Arc<AtomicBool>,
        scale: f32,
    ) -> Self {
        let phys_w = ((PANEL_W as f32 * scale).round() as u32).max(1);
        let phys_h = ((PANEL_H as f32 * scale).round() as u32).max(1);

        let (sb_context, surface) = if let Some((disp, win)) = bridge_handles(window) {
            match softbuffer::Context::new(disp) {
                Ok(ctx) => match softbuffer::Surface::new(&ctx, win) {
                    Ok(mut surf) => {
                        if let (Some(nw), Some(nh)) =
                            (NonZeroU32::new(phys_w), NonZeroU32::new(phys_h))
                        {
                            let _ = surf.resize(nw, nh);
                        }
                        (Some(ctx), Some(surf))
                    }
                    Err(_) => (Some(ctx), None),
                },
                Err(_) => (None, None),
            }
        } else {
            (None, None)
        };

        let renderer = PanelRenderer::new(phys_w, phys_h);
        dirty.store(true, Ordering::Relaxed);

        Self {
            params,
            telemetry,
            context,
            dirty,
            surface,
            _sb_context: sb_context,
            renderer,
            phys_w,
            phys_h,
            cursor: Point::new(-1.0, -1.0),
            hovered: None,
            drag: None,
            last_click: None,
            last_peak_quant: -1,
            last_gate: false,
        }
    }

    fn hit_test(pos: Point) -> Option<usize> {
        let x = pos.x as f32;
        let y = pos.y as f32;
        for (idx, k) in KNOBS.iter().enumerate() {
            let dx = x - k.x;
            let dy = y - k.y;
            let hit_r = k.radius + 9.0;
            if dx * dx + dy * dy <= hit_r * hit_r {
                return Some(idx);
            }
        }
        None
    }

    fn reset_knob(&mut self, idx: usize) {
        let id = KNOBS[idx].id;
        let def = id.default_normalized(&self.params);
        let setter = ParamSetter::new(self.context.as_ref());
        id.begin_set(&setter, &self.params);
        id.set_normalized(&setter, &self.params, def);
        id.end_set(&setter, &self.params);
        self.dirty.store(true, Ordering::Relaxed);
    }

    fn resize_buffers(&mut self, phys_w: u32, phys_h: u32) {
        let w = phys_w.max(1);
        let h = phys_h.max(1);
        if w == self.phys_w && h == self.phys_h {
            return;
        }
        self.phys_w = w;
        self.phys_h = h;
        if let Some(surf) = self.surface.as_mut() {
            if let (Some(nw), Some(nh)) = (NonZeroU32::new(w), NonZeroU32::new(h)) {
                let _ = surf.resize(nw, nh);
            }
        }
        self.renderer = PanelRenderer::new(w, h);
        self.dirty.store(true, Ordering::Relaxed);
    }
}

impl WindowHandler for PanelHandler {
    fn on_frame(&mut self, _window: &mut Window<'_>) {
        let peak = self.telemetry.peak();
        let gate = self.telemetry.gate();
        let peak_q = (peak * 64.0).round() as i32;
        let meter_changed = peak_q != self.last_peak_quant || gate != self.last_gate;
        let was_dirty = self.dirty.swap(false, Ordering::Relaxed);
        if !was_dirty && !meter_changed {
            return;
        }
        self.last_peak_quant = peak_q;
        self.last_gate = gate;

        let (Some(renderer), Some(surf)) = (self.renderer.as_mut(), self.surface.as_mut()) else {
            return;
        };
        let active = self.drag.as_ref().map(|d| d.knob_idx);
        let pm = renderer.render_frame(&self.params, self.hovered, active, peak, gate);
        if let Ok(mut buf) = surf.buffer_mut() {
            let src = pm.data();
            let dst = &mut *buf;
            let count = dst.len().min(src.len() / 4);
            for (i, out) in dst.iter_mut().take(count).enumerate() {
                let o = i * 4;
                *out = ((src[o] as u32) << 16) | ((src[o + 1] as u32) << 8) | (src[o + 2] as u32);
            }
            let _ = buf.present();
        }
    }

    fn on_event(&mut self, window: &mut Window<'_>, event: Event) -> EventStatus {
        match event {
            Event::Window(WindowEvent::Resized(info)) => {
                let ps = info.physical_size();
                self.resize_buffers(ps.width, ps.height);
                EventStatus::Captured
            }
            Event::Keyboard(_) => EventStatus::Ignored,
            Event::Mouse(me) => {
                match me {
                    MouseEvent::CursorMoved {
                        position,
                        modifiers,
                    } => {
                        self.cursor = position;
                        if let Some(drag) = self.drag.as_mut() {
                            let dx = (position.x - drag.last_pos.x) as f32;
                            let dy = (position.y - drag.last_pos.y) as f32;
                            drag.last_pos = position;
                            drag.moved_px += dx.hypot(dy);

                            let k = &KNOBS[drag.knob_idx];
                            let fine = modifiers.contains(Modifiers::SHIFT);
                            let delta = match k.kind {
                                KnobKind::Continuous { .. } => {
                                    let sens = if fine { 1.0 / 900.0 } else { 1.0 / 200.0 };
                                    -dy * sens
                                }
                                KnobKind::Detent4(_) => {
                                    let sens = if fine { 1.0 / 260.0 } else { 1.0 / 110.0 };
                                    (-dy + dx) * sens
                                }
                            };
                            drag.accum = (drag.accum + delta).clamp(0.0, 1.0);
                            let setter = ParamSetter::new(self.context.as_ref());
                            k.id.set_normalized(&setter, &self.params, drag.accum);
                            self.dirty.store(true, Ordering::Relaxed);
                        } else {
                            let next_hover = Self::hit_test(position);
                            if next_hover != self.hovered {
                                self.hovered = next_hover;
                                window.set_mouse_cursor(if next_hover.is_some() {
                                    MouseCursor::Hand
                                } else {
                                    MouseCursor::Default
                                });
                                self.dirty.store(true, Ordering::Relaxed);
                            }
                        }
                    }
                    MouseEvent::ButtonPressed { button, .. } => {
                        if let Some(idx) = Self::hit_test(self.cursor) {
                            match button {
                                MouseButton::Right => {
                                    self.reset_knob(idx);
                                }
                                MouseButton::Left => {
                                    let now = Instant::now();
                                    if let Some((prev_idx, prev_t)) = self.last_click {
                                        if prev_idx == idx
                                            && now.duration_since(prev_t)
                                                < Duration::from_millis(320)
                                        {
                                            self.last_click = None;
                                            self.reset_knob(idx);
                                            return EventStatus::Captured;
                                        }
                                    }
                                    self.last_click = Some((idx, now));
                                    let id = KNOBS[idx].id;
                                    let start_norm = id.normalized(&self.params);
                                    let setter = ParamSetter::new(self.context.as_ref());
                                    id.begin_set(&setter, &self.params);
                                    self.drag = Some(DragState {
                                        knob_idx: idx,
                                        start_pos: self.cursor,
                                        last_pos: self.cursor,
                                        accum: start_norm,
                                        moved_px: 0.0,
                                    });
                                    self.dirty.store(true, Ordering::Relaxed);
                                }
                                _ => {}
                            }
                        }
                    }
                    MouseEvent::ButtonReleased {
                        button: MouseButton::Left,
                        ..
                    } => {
                        if let Some(drag) = self.drag.take() {
                            let k = &KNOBS[drag.knob_idx];
                            let setter = ParamSetter::new(self.context.as_ref());
                            // Single click on a 4-way detented selector cycles to the next detent.
                            if matches!(k.kind, KnobKind::Detent4(_))
                                && drag.moved_px < 4.0
                                && (self.cursor.x - drag.start_pos.x)
                                    .hypot(self.cursor.y - drag.start_pos.y)
                                    < 4.0
                            {
                                let cur = (k.id.normalized(&self.params) * 3.0).round() as usize;
                                let next = ((cur + 1) % 4) as f32 / 3.0;
                                k.id.set_normalized(&setter, &self.params, next);
                            }
                            k.id.end_set(&setter, &self.params);
                            self.dirty.store(true, Ordering::Relaxed);
                        }
                    }
                    MouseEvent::WheelScrolled { delta, modifiers } => {
                        if let Some(idx) = Self::hit_test(self.cursor) {
                            let dy = match delta {
                                ScrollDelta::Lines { y, .. } => y,
                                ScrollDelta::Pixels { y, .. } => y / 30.0,
                            };
                            if dy.abs() > 1e-4 {
                                let k = &KNOBS[idx];
                                let cur = k.id.normalized(&self.params);
                                let step = match k.kind {
                                    KnobKind::Continuous { .. } => {
                                        let s = if modifiers.contains(Modifiers::SHIFT) {
                                            0.004
                                        } else {
                                            0.025
                                        };
                                        dy * s
                                    }
                                    KnobKind::Detent4(_) => {
                                        if dy > 0.0 {
                                            1.0 / 3.0
                                        } else {
                                            -1.0 / 3.0
                                        }
                                    }
                                };
                                let next = (cur + step).clamp(0.0, 1.0);
                                let setter = ParamSetter::new(self.context.as_ref());
                                k.id.begin_set(&setter, &self.params);
                                k.id.set_normalized(&setter, &self.params, next);
                                k.id.end_set(&setter, &self.params);
                                self.dirty.store(true, Ordering::Relaxed);
                            }
                        }
                    }
                    MouseEvent::CursorLeft if self.drag.is_none() && self.hovered.is_some() => {
                        self.hovered = None;
                        window.set_mouse_cursor(MouseCursor::Default);
                        self.dirty.store(true, Ordering::Relaxed);
                    }
                    _ => {}
                }
                EventStatus::Captured
            }
            _ => EventStatus::Ignored,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_panel_preview() {
        let params = If20Params::default();
        let mut renderer = PanelRenderer::new(PANEL_W, PANEL_H).expect("renderer init");
        let pm = renderer.render_frame(&params, Some(14), None, 0.42, true);
        assert_eq!(pm.width(), PANEL_W);
        assert_eq!(pm.height(), PANEL_H);
        let png = pm.encode_png().expect("encode png");
        assert!(png.len() > 20_000, "unexpectedly small PNG: {}", png.len());
        if let Ok(out) = std::env::var("IF20_PREVIEW_OUT") {
            std::fs::write(out, &png).expect("write preview png");
        }
    }
}
