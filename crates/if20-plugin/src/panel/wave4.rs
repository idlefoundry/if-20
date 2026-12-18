//! Table-driven 7-skin animated Cycles panel runtime (3840-wide face pixels).
//! Editors share one cabinet (its plate, cells and cut hardware) while it is open, through
//! weak caches: nothing is decoded per frame, and the last editor to close frees it all.
//! The strip sheet is dropped as soon as its cells are cut.
mod finish;
pub(crate) mod hardware;
use super::*;
use crate::output_panel::{BarRects, BarView, OutputButtonSpec, OutputManifest};
pub(crate) use finish::{blend, paint, Finish};
pub(crate) use hardware::{key_wheels, keys_tab};
use smallvec::SmallVec;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Skin {
    Orrery,
    Switch,
    Bloc,
    Cargo,
    Ligne,
    Deco,
    Subway,
}
pub struct Theme {
    pub id: &'static str,
    pub name: &'static str,
    pub accent: [u8; 3],
    skin: Skin,
    damage: &'static [[f32; 4]],
    layout: &'static str,
    art: fn() -> (&'static [u8], &'static [u8]),
    cache: Mutex<Weak<Pack>>,
    hardware_png: fn() -> &'static [u8],
    /// The cut drawer hardware, shared by every open cabinet of this finish.
    parts: Mutex<Weak<hardware::Hardware>>,
    header: OnceLock<Header>,
}
const TRAINS: [(f32, f32, f32, f32, &str); 4] = [
    (350., 64., 380., 60., "satin-orb"),
    (475., 65., 446., 58., "azure-orb"),
    (558., 412., 586., 412., "jade-orb"),
    (262., 443., 286., 425., "red-orb"),
];
const PIVOT: [f32; 2] = [1920., 740.];
const HAND_LEN: [f32; 2] = [493., 366.];
macro_rules! themes {
    ($(($id:literal, $name:literal, $accent:expr, $skin:ident, $dmg:expr)),* $(,)?) => {[$(
        Theme {
            id: $id, name: $name, accent: $accent, skin: Skin::$skin, damage: $dmg,
            layout: include_str!(concat!("../../vst-pack/wave4/", $id, "/layout.json")),
            art: {
                #[inline(never)]
                fn img() -> (&'static [u8], &'static [u8]) {
                    (include_bytes!(concat!("../../vst-pack/wave4/", $id, "/plate.png")),
                     include_bytes!(concat!("../../vst-pack/wave4/", $id, "/strip.png")))
                }
                img
            },
            cache: Mutex::new(Weak::new()), header: OnceLock::new(),
            parts: Mutex::new(Weak::new()),
            hardware_png: {
                #[inline(never)]
                fn png() -> &'static [u8] {
                    include_bytes!(concat!("../../vst-pack/wave4/", $id, "/hardware.png"))
                }
                png
            },
        }
    ),*]};
}
pub static THEMES: &[Theme] = &BUILTINS;
static BUILTINS: [Theme; 7] = themes! {
    ("if20-brass-orrery", "BRASS ORRERY", [255, 195, 96], Orrery, &[[350., 64., 46., 46.], [475., 65., 46., 46.], [558., 412., 46., 46.], [262., 443., 46., 46.]]),
    ("if20-exchange-switchboard", "EXCHANGE SWITCHBOARD", [100, 245, 182], Switch, &[[412., 60., 92., 17.], [288., 675., 205., 10.], [706., 294., 34., 18.]]),
    ("if20-eastern-bloc-v2", "EASTERN BLOC V2", [255, 123, 55], Bloc, &[[636., 29., 177., 10.]]),
    ("if20-deep-space-freighter", "DEEP-SPACE FREIGHTER", [91, 242, 232], Cargo, &[[1058., 59., 176., 22.], [715., 57., 58., 22.]]),
    ("if20-ligne-claire", "LIGNE CLAIRE", [255, 125, 86], Ligne, &[[275., 394., 19., 19.], [106., 395., 76., 20.], [638., 395., 76., 20.]]),
    ("if20-deco-waterfall-radio", "DECO WATERFALL RADIO", [255, 186, 101], Deco, &[]),
    ("if20-subway-interlocking", "SUBWAY INTERLOCKING", [255, 193, 110], Subway, &[]),
};

#[derive(Deserialize)]
struct Stop {
    center: [f32; 2],
    index: usize,
}
#[derive(Deserialize)]
struct Control {
    pos: [f32; 2],
    size: [f32; 2],
    radius: f32,
    sprite: String,
    stop: Option<Stop>,
}
impl Control {
    fn rect(&self) -> [f32; 4] {
        let ([x, y], [w, h]) = (self.pos, self.size.map(|v| v * 0.5));
        [x - w, y - h, x + w, y + h]
    }
}
#[derive(Deserialize)]
struct Rail {
    #[serde(flatten)]
    bar: BarRects,
    #[serde(flatten)]
    extra: RailRects,
}
#[derive(Deserialize)]
struct Layout {
    scale: f32,
    main_h: u32,
    controls: HashMap<String, Control>,
    sprites: HashMap<String, [usize; 2]>,
    #[serde(default)]
    native_h: Option<u32>,
    #[serde(default)]
    rail: Option<Rail>,
    #[serde(default)]
    signals: Vec<Control>,
}
#[derive(Deserialize)]
pub(crate) struct Header {
    pub main_h: u32,
    #[serde(default)]
    pub native_h: Option<u32>,
}

const LANES: u64 = 0x00ff_00ff_00ff_00ff;
const ROUND: u64 = 0x0080_0080_0080_0080;
#[inline(always)]
fn lanes_u32(w: u32) -> u64 {
    let w = w as u64;
    (w | (w << 24)) & LANES
}
#[inline(always)]
fn lanes(p: &[u8]) -> u64 {
    lanes_u32(u32::from_le_bytes([p[0], p[1], p[2], p[3]]))
}
#[inline(always)]
fn mix(l: u64, r: u64, w: u64) -> u64 {
    // l*256 + (r-l)*w, modulo 2^64. The final weighted sum plus
    // rounding fits in each 16-bit lane, even when the difference borrows.
    let delta = r.wrapping_sub(l).wrapping_mul(w);
    (((l << 8).wrapping_add(delta) + ROUND) >> 8) & LANES
}
#[inline(always)]
fn div_65025(n: u32) -> u8 {
    ((u64::from(n) * 0x0102_0305) >> 40) as u8
}
#[inline(always)]
fn chord(cx: f32, x0: u32, x1: u32, r2: f32, dy: f32, pad: f32) -> Option<(u32, u32)> {
    let s = (r2 - dy * dy > 0.).then(|| (r2 - dy * dy).sqrt())?;
    let a = ((cx - s - pad).floor().max(0.) as u32).max(x0);
    let b = ((cx + s + pad).ceil().max(0.) as u32).min(x1);
    (a < b).then_some((a, b))
}

struct Cell {
    // Expand once at decode. Stamp samples four neighbours per output
    // pixel and can interpolate these lanes without unpacking them again.
    pixels: Box<[[u64; 160]; 160]>,
    radius: f32,
}
impl Cell {
    fn from_image(image: Pixmap) -> Self {
        let mut r2 = 0f32;
        let mut px = vec![[0u64; 160]; 160].into_boxed_slice();
        for (y, row) in image.data().chunks_exact(160 * 4).enumerate() {
            for (x, p) in row.chunks_exact(4).enumerate() {
                if p[3] != 0 {
                    let (dx, dy) = (x as f32 - 79.5, y as f32 - 79.5);
                    r2 = r2.max(dx * dx + dy * dy);
                }
                px[y][x] = lanes(p);
            }
        }
        Self {
            pixels: px.try_into().expect("160x160"),
            radius: r2.sqrt() + 1.5,
        }
    }
}
pub(crate) struct Pack {
    pub(crate) finish: Finish,
    lfo: OnceLock<Pixmap>,
    arp: OnceLock<Pixmap>,
    id: &'static str,
    skin: Skin,
    damage: &'static [[f32; 4]],
    layout: Layout,
    pub(super) plate: Pixmap,
    cells: Vec<Cell>,
    keybed: OnceLock<Pixmap>,
    /// Keeps this finish's cut hardware alive while the cabinet is open.
    hardware: Arc<hardware::Hardware>,
}
pub(crate) fn theme_index(id: &str) -> u32 {
    THEMES
        .iter()
        .position(|t| t.id == id)
        .map_or(1, |i| i as u32 + 2)
}
pub(crate) fn header(index: u32) -> &'static Header {
    static STOCK: Header = Header {
        main_h: 1245,
        native_h: None,
    };
    let Some(t) = THEMES.get(index.wrapping_sub(2) as usize) else {
        return &STOCK;
    };
    t.header
        .get_or_init(|| serde_json::from_str(t.layout).expect("layout"))
}
pub fn main_height(id: &str) -> u32 {
    header(theme_index(id)).main_h
}
#[cfg(test)]
thread_local! {
    static DECODES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static HARDWARE_DECODES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl Theme {
    fn pack(&self) -> Arc<Pack> {
        crate::panel::atlas::shared(&self.cache, || self.decode())
    }
    /// This finish's cut drawer hardware, decoded only when no open cabinet holds it.
    fn hardware(&self) -> Arc<hardware::Hardware> {
        crate::panel::atlas::shared(&self.parts, || {
            #[cfg(test)]
            HARDWARE_DECODES.with(|n| n.set(n.get() + 1));
            hardware::Hardware::load((self.hardware_png)(), self.finish())
        })
    }
    fn decode(&self) -> Pack {
        #[cfg(test)]
        DECODES.with(|n| n.set(n.get() + 1));
        let layout: Layout = serde_json::from_str(self.layout).expect("Wave 4 layout");
        let art = self.hardware();
        let (bg, strip) = (self.art)();
        let mut plate = Pixmap::decode_png(bg).expect("face");
        // Only the cells are kept: the decoded strip sheet is freed here.
        let sheet = Pixmap::decode_png(strip).expect("strip");
        let n = sheet.height() / 160 * 10;
        let cells = slice_atlas(&sheet, 160, 160, 10, n)
            .into_iter()
            .map(Cell::from_image)
            .collect();
        drop(sheet);
        let st = 3840 * 4;
        if let Some(h) = layout.native_h {
            // The old four-tab highlight strip is outside the visible cabinet.
            plate.data_mut()[h as usize * st..].fill(0);
        } else {
            self.finish().rail_base(&art, &mut plate, layout.main_h);
        }
        let (id, skin, damage) = (self.id, self.skin, self.damage);
        Pack {
            finish: self.finish(),
            lfo: OnceLock::new(),
            arp: OnceLock::new(),
            id,
            skin,
            damage,
            layout,
            plate,
            cells,
            keybed: OnceLock::new(),
            hardware: art,
        }
    }
}

impl PanelRenderer {
    /// Decode only the selected panel and share it with any other open editor.
    pub fn set_theme(&mut self, id: &str) {
        let theme = THEMES.iter().find(|t| t.id == id);
        if theme.is_none() && self.active_drawer == ActiveDrawer::Keys {
            self.active_drawer = ActiveDrawer::Output;
        }
        if self.wave.as_ref().map(|p| p.id) == theme.map(|p| p.id) {
            return;
        }
        let pack = theme.map(|t| t.pack());
        let mut m: Manifest = serde_json::from_str(MANIFEST_JSON).expect("base");
        let mut out: OutputManifest = serde_json::from_str(OUTPUT_MANIFEST_JSON).expect("output");
        let mh = pack.as_ref().map_or(m.face.h, |p| p.layout.main_h);
        let oy = mh + self.bar_h;
        out.place(mh, oy);
        m.face.h = oy + self.output_h;
        m.knobs.append(&mut out.knobs);
        m.switches.append(&mut out.switches);
        let mut anc = knob_anchors_from_manifests(MANIFEST_JSON, OUTPUT_MANIFEST_JSON, oy as f32);
        let plugs = m.sprites.get_mut("patch_plugs").expect("plug atlas");
        self.plugs = patch_plugs(&self.plug_sheet, plugs);
        if let Some(p) = &pack {
            p.finish.cords(plugs, &mut self.plugs);
            p.relayout(&mut m, &mut out, &mut anc);
        }
        (self.knob_anchors, self.output.manifest) = (anc, out);
        self.lfo.manifest.offset_y(oy as f32 - self.lfo.y_offset);
        (self.lfo.y_offset, self.arp_ui.origin[1]) = (oy as f32, oy as f32);
        self.arp.use_cabinet(pack.is_some());
        (self.output_y, self.main_face_h) = (oy, mh);
        self.bar_y = pack
            .as_ref()
            .filter(|p| p.native())
            .map_or(mh, |p| p.rail_y() - 58);
        self.frame = Pixmap::new(m.face.w, m.face.h).expect("panel frame");
        self.manifest = m;
        self.knob_cache.fill(None);
        self.lfo_backing = None;
        self.pending_jack = None;
        self.cached_midi_drawer = None;
        self.cords.clear();
        self.bends.clear();
        (self.wave, self.motion) = (pack, Motion::default());
        self.invalidate_all();
    }
}

pub(super) fn bounds([x, y]: [f32; 2], r: f32) -> FaceRect {
    [
        (x - r).floor() as u32,
        (y - r).floor() as u32,
        (x + r).ceil() as u32,
        (y + r).ceil() as u32,
    ]
}
const N: usize = 256;
pub struct Meter {
    gate: AtomicBool,
    eg1: AtomicU32,
    offsets: [AtomicU32; 2],
    cursor: AtomicU32,
    samples: [[AtomicU32; 2]; N],
    spectrum: AtomicBool,
}
impl Default for Meter {
    fn default() -> Self {
        let z = || AtomicU32::new(0);
        let samples = [const { [AtomicU32::new(0), AtomicU32::new(0)] }; N];
        Self {
            gate: AtomicBool::new(false),
            eg1: z(),
            offsets: [z(), z()],
            cursor: z(),
            samples,
            spectrum: AtomicBool::new(false),
        }
    }
}
impl Meter {
    pub(crate) fn publish(&self, gate: bool, eg1: f32, off: [f32; 2], l: &[f32], r: &[f32]) {
        self.gate.store(gate, Ordering::Relaxed);
        self.eg1.store(eg1.to_bits(), Ordering::Relaxed);
        if !self.spectrum.load(Ordering::Relaxed) {
            return;
        }
        off.into_iter()
            .zip(&self.offsets)
            .for_each(|(v, s)| s.store(v.to_bits(), Ordering::Relaxed));
        let mut pos = self.cursor.load(Ordering::Relaxed) as usize;
        for (lv, rv) in l.iter().zip(r).skip(l.len().saturating_sub(N)) {
            self.samples[pos][0].store(lv.to_bits(), Ordering::Relaxed);
            self.samples[pos][1].store(rv.to_bits(), Ordering::Relaxed);
            pos = (pos + 1) % N;
        }
        self.cursor.store(pos as u32, Ordering::Release);
    }
    pub fn watch(&self, on: bool) {
        self.spectrum.store(on, Ordering::Relaxed);
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Instruments {
    hands: [f32; 2],
    lamps: [f32; 20],
}
impl Instruments {
    fn read(m: &Motion, get: &impl Fn(&str) -> f32, [_, mg, eg, pk, tr]: [f32; 5]) -> Self {
        let g = u8::from(m.gate) as f32;
        let f = |i: usize| {
            let h = m.cut[i] + m.cut_mod[i];
            if h.is_finite() {
                h.clamp(0., 1.)
            } else {
                0.
            }
        };
        let (hands, v1, v2) = ([f(0), f(1)], g * get("lvl1").sqrt(), g * get("lvl2").sqrt());
        let (mx, au, dr) = ((v1 + v2) * 0.5, m.level, get("drive"));
        let hp = (mx * (1. - hands[0]) * 0.74 + au * 0.5).min(1.);
        let lp = (hp * hands[1] + au * 0.7).min(1.);
        let ov = pk.max((au * 4. - 3.).clamp(0., 1.));
        let (a, d) = ((mx * (0.55 + dr)).min(1.), dr.max(ov) * mx);
        let (m0, m1, sq) = (g * mg, g * (1. - mg), au.sqrt());
        let (h0, h1, ae) = (hands[0] * eg, hands[1] * eg, au * eg);
        let lamps = [
            a, hp, lp, eg, au, v1, v2, m0, m1, d, hp, lp, ov, au, sq, tr, h0, h1, eg, ae,
        ];
        Self { hands, lamps }
    }
}

#[derive(Default)]
pub struct Motion {
    pub gate: bool,
    pub eg1: f32,
    pub bands: [f32; 16],
    pub cut_mod: [f32; 2],
    level: f32,
    instruments: Instruments,
    prev: [f32; 2],
    stage: [Option<usize>; 2],
    turn: [f32; 2],
    cut: [f32; 2],
    clock: Option<std::time::Instant>,
    pub interval: Option<f32>,
}
impl Motion {
    pub fn spectrum(&mut self, s: &[f32; N]) {
        self.stereo_spectrum(s, s);
    }
    pub fn stereo_spectrum(&mut self, l: &[f32; N], r: &[f32; N]) {
        static TAB: OnceLock<([f32; N], [f32; 16])> = OnceLock::new();
        let (hann, coeffs) = TAB.get_or_init(|| {
            (
                std::array::from_fn(|i| 0.5 - 0.5 * (TAU * i as f32 / N as f32).cos()),
                std::array::from_fn(|i| {
                    2. * (TAU * 2.0_f32.powf(i as f32 * 0.45) / N as f32).cos()
                }),
            )
        });
        let pk = l.iter().chain(r).map(|s| s.abs()).fold(0., f32::max);
        self.level = (self.level - 0.055).max(pk.sqrt()).min(1.);
        let win: [[f32; 2]; N] = std::array::from_fn(|i| [l[i] * hann[i], r[i] * hann[i]]);
        for (val, &c) in self.bands.iter_mut().zip(coeffs) {
            let (mut a0, mut a1, mut b0, mut b1) = (0f32, 0f32, 0f32, 0f32);
            for &[x0, x1] in &win {
                (a0, b0, a1, b1) = (x0 + c * a0 - b0, a0, x1 + c * a1 - b1, a1);
            }
            let p0 = a0 * a0 + b0 * b0 - c * a0 * b0;
            let p1 = a1 * a1 + b1 * b1 - c * a1 * b1;
            let mag = p0.max(p1).max(0.).sqrt() / 64.;
            *val = ((*val - 0.06).max((1. + mag * 128.).ln() * 0.23)).min(1.);
        }
    }
    fn advance(&mut self, get: &impl Fn(&str) -> f32, leds: [f32; 5]) {
        let now = std::time::Instant::now();
        let dt = self.interval.unwrap_or_else(|| {
            self.clock
                .map_or(0., |t| now.duration_since(t).as_secs_f32().min(0.1))
        });
        (self.clock, self.cut) = (Some(now), [get("hp_cut"), get("lp_cut")]);
        for (i, lv) in [self.eg1, leds[2]].into_iter().enumerate() {
            self.turn[i] =
                (self.turn[i] + (0.22 + 0.8 * self.cut[i] + 0.4 * leds[1]) * dt) % (TAU * 7.);
            if dt == 0. && self.interval.is_some() {
                continue;
            }
            let sl = lv - self.prev[i];
            self.stage[i] = match (self.gate, sl > 0.001 || lv < 0.005, sl < -0.001) {
                (false, _, _) => (lv > 0.006).then_some(3),
                (true, true, _) => Some(0),
                (true, false, true) => Some(1),
                (true, false, false) => Some(2),
            };
            self.prev[i] = lv;
        }
    }
}
impl PanelRenderer {
    pub(crate) fn read_meter(&mut self, meter: &Meter, trigger: bool) {
        let spec = self
            .wave
            .as_ref()
            .is_some_and(|p| matches!(p.skin, Skin::Cargo | Skin::Deco | Skin::Subway));
        meter.watch(spec);
        let ld = |a: &AtomicU32| f32::from_bits(a.load(Ordering::Relaxed));
        self.motion.gate = meter.gate.load(Ordering::Relaxed) || trigger;
        self.motion.eg1 = ld(&meter.eg1);
        if spec {
            let pos = meter.cursor.load(Ordering::Acquire) as usize;
            let fin = |a: &AtomicU32| {
                let v = ld(a);
                if v.is_finite() {
                    v
                } else {
                    0.
                }
            };
            self.motion.cut_mod = [fin(&meter.offsets[0]), fin(&meter.offsets[1])];
            let ch = |c| std::array::from_fn(|i| ld(&meter.samples[(pos + i) % N][c]));
            self.motion.stereo_spectrum(&ch(0), &ch(1));
        }
    }
}

fn mesh_angles(b: f32, d: f32) -> [f32; 2] {
    [b + d, b + PI + PI / 14. - d * 24. / 14.]
}
fn hand_point(v: f32, r: f32, side: f32) -> [f32; 2] {
    let (s, c) = ((v - 0.5) * 178_f32.to_radians()).sin_cos();
    [PIVOT[0] + s * r + c * side, PIVOT[1] - c * r + s * side]
}
fn hand_bounds(v: f32, l: f32) -> FaceRect {
    union_rect(
        bounds(hand_point(v, 73., 0.), 19.),
        bounds(hand_point(v, l, 0.), 19.),
    )
}
fn lance(dst: &mut Pixmap, v: f32, l: f32, inner: bool) {
    let ([mr, mg, mb], [er, eg, eb]) = if inner {
        ([235, 208, 174], [255, 103, 46])
    } else {
        ([247, 192, 98], [255, 235, 169])
    };
    let layers = [
        (-10., 10., l, 4., [58, 16, 3, 149]),
        (-10., 10., l, 0., [111, 58, 27, 255]),
        (-9., 8., l - 1., 0., [mr, mg, mb, 255]),
        (-8., -5., l - 3., 0., [255, 242, 196, 255]),
        (-2., 2., l - 12., 0., [er, eg, eb, 255]),
    ];
    for (a, b, tip, o, [r, g, bl, al]) in layers {
        let p = |rad, side| {
            let [x, y] = hand_point(v, rad, side);
            [x + o, y + o]
        };
        let pts = [
            p(73., a),
            p(l - 35., a * 1.3),
            p(tip, 0.),
            p(l - 35., b * 1.3),
            p(73., b),
        ];
        fill_poly_aa(dst, &pts, Color::from_rgba8(r, g, bl, al));
    }
}
fn light(p: &mut Pixmap, [cx, cy]: [f32; 2], r: f32, lv: f32, tint: [u8; 3]) {
    let peak = lv * 255.;
    if peak < 1. {
        return;
    }
    let ([x0, y0, x1, y1], w, h) = (bounds([cx, cy], r), p.width(), p.height());
    let (x1, y1, r2, inv, st) = (x1.min(w), y1.min(h), r * r, 1. / (r * r), w as usize * 4);
    // The glow truncates to zero where peak * (1 - d^2/r^2)^2 < 1.
    // Bound the chord conservatively for f32 rounding. Keep the original
    // reciprocal and operation order for every surviving pixel.
    let r2 = r2 * (1. - 1. / peak.sqrt() + 8. * f32::EPSILON);
    let (t, data) = (tint.map(u32::from), p.data_mut());
    for y in y0..y1 {
        let dy = y as f32 + 0.5 - cy;
        let Some((rx0, rx1)) = chord(cx, x0, x1, r2, dy, 0.5) else {
            continue;
        };
        let row = &mut data[y as usize * st + rx0 as usize * 4..y as usize * st + rx1 as usize * 4];
        for (i, px) in row.chunks_exact_mut(4).enumerate() {
            let dx = (rx0 + i as u32) as f32 + 0.5 - cx;
            let k = 1. - (dx * dx + dy * dy) * inv;
            let k = k.max(0.);
            let v = (lv * k * k * 255.).min(255.) as u32;
            for c in 0..3 {
                px[c] += div_65025((255 - u32::from(px[c])) * v * t[c]);
            }
        }
    }
}

#[inline(always)]
fn clip_axis(v0: i32, dv: i32, lo: &mut i32, hi: &mut i32) {
    const LIM: i32 = 159 << 16;
    if dv == 0 {
        if !(0..LIM).contains(&v0) {
            *lo = *hi;
        }
    } else if dv > 0 {
        if v0 < 0 {
            *lo = (*lo).max((-v0 + dv - 1) / dv);
        }
        if v0 >= LIM {
            *lo = *hi;
        } else {
            *hi = (*hi).min((LIM - 1 - v0) / dv + 1);
        }
    } else if v0 < 0 {
        *lo = *hi;
    } else {
        let ad = -dv;
        if v0 >= LIM {
            *lo = (*lo).max((v0 - LIM + ad) / ad);
        }
        *hi = (*hi).min(v0 / ad + 1);
    }
}
#[inline(always)]
fn stamp_px(px: &mut [u8; 4], w00: u64, w10: u64, w01: u64, w11: u64, fx: u64, fy: u64) {
    if (w00 | w10 | w01 | w11) == 0 {
        return;
    }
    let fg = mix(mix(w00, w10, fx), mix(w01, w11, fx), fy);
    let al = fg >> 48;
    if al == 0 {
        return;
    }
    let rgb = if al == 255 {
        fg
    } else {
        let t = lanes_u32(u32::from_le_bytes(*px)) * (255 - al) + ROUND;
        fg + (((t + ((t >> 8) & LANES)) >> 8) & LANES)
    };
    *px = ((rgb | (rgb >> 24)) as u32 | 0xff00_0000).to_le_bytes();
}

impl Pack {
    pub(super) fn native(&self) -> bool {
        self.layout.native_h.is_some()
    }
    pub(super) fn native_height(&self) -> Option<u32> {
        self.layout.native_h
    }
    fn sprite(&self, key: &str, k: usize) -> &Cell {
        let [s, n] = self.layout.sprites[key];
        &self.cells[s + k.min(n - 1)]
    }
    fn rail_y(&self) -> u32 {
        let r = self.layout.rail.as_ref().unwrap().bar.preset_box;
        ((r[1] + r[3]) * 0.5) as u32
    }
    pub(super) fn rail(&self) -> Option<RailRects> {
        self.layout.rail.as_ref().map(|r| r.extra)
    }
    fn relayout(&self, m: &mut Manifest, out: &mut OutputManifest, anc: &mut [KnobAnchor]) {
        if let Some(r) = &self.layout.rail {
            out.bar = r.bar;
        }
        hardware::place_tabs(&mut out.bar);
        let g = |id: &str| &self.layout.controls[id];
        m.knobs
            .iter_mut()
            .for_each(|k| (k.pos, k.hit_r) = (g(&k.id).pos, g(&k.id).radius * 1.09));
        m.switches
            .iter_mut()
            .for_each(|s| (s.pos, [s.hit_w, s.hit_h]) = (g(&s.id).pos, g(&s.id).size));
        m.jacks
            .iter_mut()
            .for_each(|j| (j.pos, j.hit_r) = (g(&j.id).pos, (g(&j.id).size[0] * 0.5).max(32.)));
        m.leds.iter_mut().for_each(|l| l.pos = g(&l.id).pos);
        (m.trig_sw.pos, m.trig_sw.hit_r) =
            (g("trig_sw").pos, if self.native() { 58. } else { 35. });
        out.buttons
            .iter_mut()
            .for_each(|b| (b.pos, [b.w, b.h]) = (g(&b.id).pos, g(&b.id).size));
        out.readouts
            .iter_mut()
            .for_each(|r| r.rect = g(&format!("{}_readout", r.id)).rect());
        out.stereo_scope = g("stereo_scope").rect();
        for a in anc {
            let v = g(a.target.id().trim_start_matches("jack_"));
            ([a.cx, a.cy], a.r) = (
                v.pos,
                if a.target.is_patch_jack() {
                    32.
                } else {
                    v.radius * 1.09
                },
            );
        }
    }
    pub(super) fn knob_bounds(&self, k: &KnobSpec) -> FaceRect {
        let c = &self.layout.controls[&k.id];
        bounds(c.pos, c.radius * 1.06 + 2.)
    }
    pub(super) fn button_bounds(&self, b: &OutputButtonSpec) -> FaceRect {
        let c = &self.layout.controls[&b.id];
        match &c.stop {
            Some(s) => bounds(s.center, c.radius * 1.06 + 2.),
            None if self.native() => bounds(c.pos, 75.),
            None => pixel_bounds(c.rect(), 3840, self.plate.height()),
        }
    }
    pub(super) fn led_bounds(&self, l: &LedSpec) -> FaceRect {
        let c = &self.layout.controls[&l.id];
        bounds(
            c.pos,
            if self.native() {
                c.radius * 1.3 + 1.
            } else {
                47.
            },
        )
    }
    #[inline]
    fn stamp(dst: &mut Pixmap, src: &Cell, [x, y]: [f32; 2], s: f32, angle: f32) {
        let ((sin, cos), rad) = (angle.sin_cos(), src.radius * s);
        let (a, b) = (cos * 65536. / s, sin * 65536. / s);
        let (du, dv, [x0, y0, x1, y1]) = (a.round() as i32, -b.round() as i32, bounds([x, y], rad));
        let (st, x1, y1) = (dst.width(), x1.min(dst.width()), y1.min(dst.height()));
        let (r2, sp, data) = ((rad + 1.5).powi(2), &src.pixels, dst.data_mut());
        for j in y0..y1 {
            let dy = j as f32 + 0.5 - y;
            let Some((rx0, rx1)) = chord(x, x0, x1, r2, dy, 0.5) else {
                continue;
            };
            let (dx, skip) = (x0 as f32 + 0.5 - x, (rx0 - x0) as i32);
            let u0 = (79.5 * 65536. + a * dx + b * dy).round() as i32 + skip * du;
            let v0 = (79.5 * 65536. - b * dx + a * dy).round() as i32 + skip * dv;
            let (mut k0, mut k1) = (0i32, (rx1 - rx0) as i32);
            clip_axis(u0, du, &mut k0, &mut k1);
            clip_axis(v0, dv, &mut k0, &mut k1);
            if k0 >= k1 {
                continue;
            }
            let (mut u, mut v) = (u0 + k0 * du, v0 + k0 * dv);
            let base = ((j * st + rx0 + k0 as u32) * 4) as usize;
            let out = &mut data[base..base + ((k1 - k0) as usize) * 4];
            if dv == 0 {
                let iy = ((v as u32 >> 16) as usize).min(158);
                let (fy, r0, r1) = ((v >> 8 & 255) as u64, &sp[iy], &sp[iy + 1]);
                for px in out.as_chunks_mut::<4>().0 {
                    let (ix, fx) = (((u as u32 >> 16) as usize).min(158), (u >> 8 & 255) as u64);
                    u += du;
                    stamp_px(px, r0[ix], r0[ix + 1], r1[ix], r1[ix + 1], fx, fy);
                }
            } else {
                for px in out.as_chunks_mut::<4>().0 {
                    let ix = ((u as u32 >> 16) as usize).min(158);
                    let iy = ((v as u32 >> 16) as usize).min(158);
                    let (fx, fy) = ((u >> 8 & 255) as u64, (v >> 8 & 255) as u64);
                    (u, v) = (u + du, v + dv);
                    let (r0, r1) = (&sp[iy], &sp[iy + 1]);
                    stamp_px(px, r0[ix], r0[ix + 1], r1[ix], r1[ix + 1], fx, fy);
                }
            }
        }
    }
    pub(super) fn switch(&self, dst: &mut Pixmap, sw: &SwitchSpec, on: bool) {
        let k = if self.native() {
            self.layout.controls[&sw.id].sprite.as_str()
        } else if self.skin == Skin::Ligne && sw.id == "ftype" {
            "horizontal"
        } else {
            "switch"
        };
        Self::stamp(dst, self.sprite(k, usize::from(on)), sw.pos, 1., 0.);
    }
    pub(super) fn trigger(&self, dst: &mut Pixmap, pos: [f32; 2], down: bool) {
        Self::stamp(dst, self.sprite("trigger", usize::from(down)), pos, 1., 0.);
    }
    pub(super) fn knob(&self, dst: &mut Pixmap, k: &KnobSpec, v: f32) {
        let c = &self.layout.controls[&k.id];
        let n = self.layout.sprites[&c.sprite][1];
        let (fr, denom) = (v * (n - 1) as f32, if self.native() { 72. } else { 64. });
        let nr = fr.round();
        let sw: f32 = match (n, self.skin) {
            (4, _) => 114.,
            (_, Skin::Deco) => 280.,
            (_, Skin::Subway) => 274.,
            _ => 300.,
        };
        let (sp, ang) = (
            self.sprite(&c.sprite, nr as usize),
            (fr - nr) * sw.to_radians() / (n - 1) as f32,
        );
        Self::stamp(dst, sp, c.pos, c.radius / denom, ang);
    }
    /// The full sweep of this cabinet's knobs, in degrees.
    pub(crate) fn knob_sweep(&self) -> f32 {
        match self.skin {
            Skin::Deco => 280.,
            Skin::Subway => 274.,
            _ => 300.,
        }
    }
    /// One of this cabinet's own rotary knobs (the envelope's), at `v` in 0..=1 of its
    /// sweep, centred at `pos` with radius `radius`: the ARP drawer's RATE, GATE and the rest.
    pub(crate) fn arp_knob(&self, dst: &mut Pixmap, pos: [f32; 2], radius: f32, v: f32) {
        let key = &self.layout.controls["eg1_attack"].sprite;
        let n = self.layout.sprites[key.as_str()][1];
        let v = if v.is_finite() { v.clamp(0., 1.) } else { 0. };
        let (fr, denom) = (v * (n - 1) as f32, if self.native() { 72. } else { 64. });
        let nr = fr.round();
        let ang = (fr - nr) * self.knob_sweep().to_radians() / (n - 1).max(1) as f32;
        Self::stamp(dst, self.sprite(key, nr as usize), pos, radius / denom, ang);
    }
    /// A pilot lamp of this cabinet's drawers, lit or dark.
    pub(crate) fn arp_pilot(&self, dst: &mut Pixmap, x: f32, y: f32, on: bool) {
        self.hardware.pilot(dst, x, y, on);
    }
    // Lamp energy is a weighted sum of squared bytes with weights summing
    // to 256. Dropping the fraction before the integer root preserves floor
    // rounding. The differential test checks every possible energy.
    #[inline(always)]
    fn lamp_channel(energy: u32) -> u8 {
        static ROOT: [u8; 65536] = {
            let mut table = [0; 65536];
            let (mut i, mut root) = (0, 0);
            while i < table.len() {
                if (root + 1) * (root + 1) <= i {
                    root += 1;
                }
                table[i] = root as u8;
                i += 1;
            }
            table
        };
        ROOT[(energy >> 8) as u16 as usize]
    }
    fn lens(&self, frame: &mut Pixmap, c: &Control, lv: f32) {
        if lv <= 0. {
            return;
        }
        let ([cx, cy], r, lit_px) = (c.pos, c.radius, &self.sprite(&c.sprite, 0).pixels);
        let ([l, t, ri, b], st, sc) = (bounds(c.pos, r * 0.68), frame.width() as usize, 52. / r);
        let (wt, data) = ((lv.clamp(0., 1.) * 256.) as u32, frame.data_mut());
        let (keep, rr2) = (256 - wt, (35. / sc).powi(2));
        for y in t..b {
            let dy_f = y as f32 + 0.5 - cy;
            let Some((rx0, rx1)) = chord(cx, l, ri, rr2, dy_f, 1.5) else {
                continue;
            };
            let (dy, row, off) = (
                dy_f * sc,
                &lit_px[(80. + dy_f * sc) as usize],
                (y as usize * st + rx0 as usize) * 4,
            );
            for (col, px) in data[off..off + ((rx1 - rx0) * 4) as usize]
                .chunks_exact_mut(4)
                .enumerate()
            {
                let dx = ((rx0 as usize + col) as f32 + 0.5 - cx) * sc;
                if dx * dx + dy * dy <= 35. * 35. {
                    let source = row[(80. + dx) as usize];
                    let lit = ((source | (source >> 24)) as u32).to_le_bytes();
                    for ch in 0..3 {
                        let (a, bv) = (u32::from(px[ch]), u32::from(lit[ch]));
                        px[ch] = Self::lamp_channel(a * a * keep + bv * bv * wt);
                    }
                }
            }
        }
        let tint = match c.sprite.as_str() {
            "lit-amber" => [255, 126, 18],
            "lit-green" => [15, 255, 120],
            _ => [255, 25, 9],
        };
        light(frame, c.pos, r * 1.3, lv * lv * 0.3, tint);
    }
    pub(super) fn pilot(&self, f: &mut Pixmap, l: &LedSpec, col: LedColor, lv: f32) {
        if self.native() {
            self.lens(f, &self.layout.controls[&l.id], lv);
        } else if lv > 0. {
            let t = if l.id == "peak" {
                [255, 32, 11]
            } else if matches!(col, LedColor::Red) {
                blend(self.finish.lamp, [255, 52, 26], 0.58)
            } else {
                self.finish.lamp
            };
            light(f, l.pos, 46., lv * lv * 0.34, t);
            light(f, l.pos, 16., lv * 1.65, t);
            light(f, [l.pos[0] - 1., l.pos[1] - 1.], 7.5, lv, [255, 201, 110]);
        }
    }
    pub(super) fn draw_selectors(
        &self,
        f: &mut Pixmap,
        btns: &[OutputButtonSpec],
        lit: &[bool],
        hit: &impl Fn(FaceRect) -> bool,
    ) {
        for (b, &on) in btns
            .iter()
            .zip(lit)
            .filter(|(b, _)| hit(self.button_bounds(b)))
        {
            let c = &self.layout.controls[&b.id];
            let (idx, pos, sc) = match &c.stop {
                Some(s) if on => (s.index, s.center, c.radius / 72.),
                Some(_) => continue,
                None => (usize::from(on), c.pos, 1.),
            };
            Self::stamp(f, self.sprite(&c.sprite, idx), pos, sc, 0.);
        }
    }
    pub(super) fn draw_rail(&self, dst: &mut Pixmap, bar: &BarRects, v: &BarView<'_>, sk: f32) {
        use {ActiveDrawer as D, HitTarget as H};
        let cy = (bar.preset_box[1] + bar.preset_box[3]) * 0.5;
        let rail = self.rail().unwrap_or_else(|| RailRects::new(bar));
        let mut clear = StackStr::<32>::new();
        if v.cable_count > 0 {
            let _ = write!(clear, "CLEAR ({})", v.cable_count);
        } else {
            let _ = clear.write_str("CLEAR CABLES");
        }
        let items = [
            (bar.prev, H::PresetPrev, false, ""),
            (bar.next, H::PresetNext, false, ""),
            (bar.clear_btn, H::PresetClearCables, false, clear.as_str()),
            (rail.save, H::PresetSave, v.save_prompt.is_some(), "SAVE"),
            (rail.quality_lo, H::QualityLo, !v.quality_hi, "LO"),
            (
                rail.quality_hi,
                H::QualityHi,
                v.quality_hi,
                if v.ultra { "ULTRA" } else { "HI" },
            ),
            (bar.tab_panel, H::TabPanel, v.drawer == D::Panel, "PANEL"),
            (
                bar.tab_output,
                H::TabOutput,
                v.drawer == D::Output,
                "OUTPUT",
            ),
            (bar.tab_lfo, H::TabLfo, v.drawer == D::Lfo, "LFO"),
            (bar.tab_arp, H::TabArp, v.drawer == D::Arp, "ARP"),
            (keys_tab(bar), H::TabKeys, v.drawer == D::Keys, "KEYS"),
        ];
        let f = self.finish;
        if self.native() {
            let [x, y, _, b] = bar.tab_panel;
            fill_rrect(
                dst,
                x - 3.,
                y - 3.,
                keys_tab(bar)[2] - x + 6.,
                b - y + 6.,
                4.,
                paint(f.glass),
            );
        }
        for (r, tgt, on, caption) in items {
            let hot = v.hover == Some(tgt);
            f.button(dst, r, caption, on, hot, 4.2);
            if tgt == H::TabArp && v.arp_running && !on {
                // Playing behind another drawer: a soft lamp under the cap, never lit.
                let [x, _, r, b] = r;
                fill_rrect(dst, x + 26., b - 12., r - x - 52., 5., 2.5, f.glow(150));
                fill_rrect(dst, x + 20., b - 15., r - x - 40., 11., 5., f.glow(40));
            }
            if matches!(tgt, H::PresetNext | H::PresetPrev) {
                draw_chevron(
                    dst,
                    (r[0] + r[2]) * 0.5,
                    cy,
                    8. * sk,
                    if tgt == H::PresetPrev { -1 } else { 1 },
                    paint(f.text),
                    3.,
                );
            }
        }
        let [x, y, r, b] = bar.preset_box;
        let edit = v.save_prompt.is_some() || v.midi_learn.is_some();
        let hot = v.menu_open || v.hover == Some(H::PresetToggle) || edit;
        fill_rrect(dst, x, y, r - x, b - y, f.radius, paint(f.glass));
        stroke_rrect(
            dst,
            x + 2.,
            y + 2.,
            r - x - 4.,
            b - y - 4.,
            f.radius,
            if hot { 5. } else { 3. },
            paint(if hot { f.lamp } else { f.trim }),
        );
        let mut lb = StackStr::<256>::new();
        let mut hint = StackStr::<64>::new();
        let _ = match (v.save_prompt, v.midi_learn, v.message) {
            (Some(name), _, _) => {
                let _ = hint.write_str("ENTER SAVE   ESC CANCEL");
                write!(lb, "SAVE  {name}_")
            }
            (_, Some((label, cc)), _) => {
                let _ = hint.write_str("MOVE CC   ESC CANCEL   DEL CLEAR");
                let _ = write!(lb, "MIDI LEARN  {label}");
                if let Some(n) = cc {
                    write!(lb, "  CC {n}")
                } else {
                    Ok(())
                }
            }
            (_, _, Some(message)) => lb.write_str(message),
            _ => {
                let _ = if let Some(name) = v.user_preset {
                    write!(lb, "USR  {name}")
                } else {
                    let list = &*crate::presets::FACTORY_PRESETS;
                    let i = v.preset_idx.min(list.len() - 1);
                    write!(lb, "{:02}  {}", i + 1, list[i].name)
                };
                write!(
                    lb,
                    "{}  [REV {}]",
                    if v.modified { "*" } else { "" },
                    if v.rev2_active { 2 } else { 1 }
                )
            }
        };
        let tw = r - x - if edit { 32. } else { 200. };
        let cx = x + 16. + tw / 2.;
        let line = |dst: &mut Pixmap, text: &str, y: f32, cell: f32, color| {
            let sz = cell.min(tw / (6.2 * text.chars().count().max(1) as f32));
            draw_text_5x7_centered(dst, text, cx, y, sz, paint(color));
        };
        if edit {
            line(dst, lb.as_str(), cy - 13., 3.2, f.lamp);
            line(dst, hint.as_str(), cy + 14., 2.4, f.text);
        } else {
            line(dst, lb.as_str(), cy, 3.7, f.lamp);
            self.hardware.wheels(
                dst,
                crate::output_panel::wheel_rects(bar),
                v.wheels,
                match v.hover {
                    Some(H::Wheel(i)) => Some(i),
                    _ => None,
                },
            );
            draw_chevron(
                dst,
                r - 34.,
                cy,
                10.,
                0,
                paint(if hot { f.text } else { f.lamp }),
                3.,
            );
        }
    }
    pub(super) fn scope(&self, f: &mut Pixmap, m: &Motion, dots: &[(f32, f32); 20]) {
        let [x, y] = self.layout.controls["stereo_scope"].pos;
        if self.skin == Skin::Deco {
            let (c1, c2) = (
                Color::from_rgba8(252, 134, 46, 201),
                Color::from_rgba8(255, 217, 151, 255),
            );
            for j in 0..19 {
                let (pos, a) = (j as f32 * 15. / 18., (j as f32 * 15. / 18.) as usize);
                let v = m.bands[a] + (m.bands[(a + 1).min(15)] - m.bands[a]) * pos.fract();
                if v > 0. {
                    let (cx, cy) = (x + (j as f32 - 9.) * 21.3, y + 39. - v * 78.);
                    light(f, [cx, cy], 14., 0.8, [255, 110, 18]);
                    stroke_round_line_aa(f, [cx, y + 43.], [cx, cy], 5., c1);
                    stroke_round_line_aa(f, [cx, cy - 6.], [cx, cy + 6.], 8., c2);
                }
            }
        } else {
            for i in -8..=8 {
                let mut amt = 0f32;
                dots.iter().for_each(|&(p, l)| {
                    amt = amt.max(l * (1. - (p * 8. - i as f32).abs()).max(0.))
                });
                light(f, [x + i as f32 * 24., y], 10., amt * 1.8, [255, 124, 30]);
            }
        }
    }
    pub(super) fn advance(
        &self,
        m: &mut Motion,
        get: &impl Fn(&str) -> f32,
        led: [f32; 5],
        jacks: &[JackSpec],
        dirty: Option<&mut Vec<FaceRect>>,
    ) {
        m.advance(get, led);
        if self.native() {
            let next = Instruments::read(m, get, led);
            if let Some(dirty) = dirty {
                if self.skin == Skin::Deco {
                    for i in 0..2 {
                        if next.hands[i] != m.instruments.hands[i] {
                            dirty.push(hand_bounds(m.instruments.hands[i], HAND_LEN[i]));
                            dirty.push(hand_bounds(next.hands[i], HAND_LEN[i]));
                        }
                    }
                } else {
                    for (i, s) in self.layout.signals.iter().enumerate() {
                        if next.lamps[i] != m.instruments.lamps[i] {
                            dirty.push(bounds(s.pos, s.radius * 1.3 + 1.));
                        }
                    }
                }
            }
            m.instruments = next;
        } else if let Some(dirty) = dirty {
            let (s, h) = (self.layout.scale, self.layout.main_h);
            let mut add = |r: [f32; 4]| dirty.push(pixel_bounds(r, 3840, h));
            for &[x, y, w, bh] in self.damage {
                add([(x - w) * s, (y - bh) * s, (x + w) * s, (y + bh) * s]);
            }
            if self.skin == Skin::Switch {
                for j in jacks {
                    let (jx, jy, r) = (j.pos[0], j.pos[1] - 15. * s, 4.5 * s);
                    add([jx - r, jy - r, jx + r, jy + r]);
                }
            }
        }
    }
    pub(super) fn elements(&self, m: &Motion, el: &mut Vec<FaceRect>) {
        if self.skin == Skin::Deco {
            m.instruments
                .hands
                .into_iter()
                .zip(HAND_LEN)
                .for_each(|(v, l)| el.push(hand_bounds(v, l)));
        } else if self.skin == Skin::Subway {
            self.layout
                .signals
                .iter()
                .for_each(|s| el.push(bounds(s.pos, s.radius * 1.3 + 1.)));
        }
    }
    pub(super) fn animate(
        &self,
        f: &mut Pixmap,
        m: &Motion,
        man: &Manifest,
        cables: &[Cable],
        [_, mg, eg, pk, _]: [f32; 5],
        hit: &impl Fn(FaceRect) -> bool,
    ) {
        let (s, amb, g) = (
            self.layout.scale,
            [255, 118, 19],
            f32::from(u8::from(m.gate)),
        );
        let (pos, rgba) = (|x: f32, y: f32| [s * x, s * y], Color::from_rgba8);
        let glow = |f: &mut Pixmap, p, r, lv, t| light(f, p, r * s, lv, t);
        let seg = |f: &mut Pixmap, a, b, w, c| stroke_round_line_aa(f, a, b, w * s, c);
        match self.skin {
            Skin::Deco => {
                for (i, (v, l)) in m.instruments.hands.into_iter().zip(HAND_LEN).enumerate() {
                    if hit(hand_bounds(v, l)) {
                        lance(f, v, l, i == 1);
                    }
                }
            }
            Skin::Subway => {
                for (sig, lv) in self.layout.signals.iter().zip(m.instruments.lamps) {
                    if hit(bounds(sig.pos, sig.radius * 1.3 + 1.)) {
                        self.lens(f, sig, lv);
                    }
                }
            }
            Skin::Orrery => {
                let (c0, c1) = (rgba(95, 54, 18, 255), rgba(236, 195, 121, 255));
                let (g0, g1) = (self.sprite("gear24", 0), self.sprite("gear14", 0));
                for (i, (x, y, u, v, orb)) in TRAINS.into_iter().enumerate() {
                    let drv = m.turn[i % 2] + m.cut[i % 2] * TAU + mg * 0.16;
                    let [a, b] = mesh_angles((v - y).atan2(u - x) + FRAC_PI_2, drv);
                    let (pt, hub) = ((x - u).hypot(y - v) / 38., pos(x, y));
                    Self::stamp(f, g0, hub, pt * 24. / 0.956 / 20., a);
                    Self::stamp(f, g1, pos(u, v), pt * 14. / 0.956 / 20., b);
                    let arm = drv + i as f32 * FRAC_PI_2;
                    let tip = pos(x + 21. * arm.sin(), y - 21. * arm.cos());
                    seg(f, hub, tip, 4.6, c0);
                    seg(f, hub, tip, 2.7, c1);
                    Self::stamp(f, self.sprite(orb, 0), tip, 0.82, 0.);
                }
            }
            Skin::Switch => {
                for (i, j) in man.jacks.iter().enumerate() {
                    let on = cables.iter().any(|c| c.a == i || c.b == i);
                    let lv = match (on, j.out) {
                        (true, _) => 0.86 + 0.25 * mg,
                        (_, true) => 0.08 + 0.35 * eg,
                        _ => 0.06 + 0.12 * g,
                    };
                    let (p, t) = (
                        [j.pos[0], j.pos[1] - 15. * s],
                        if j.out { [255, 59, 15] } else { amb },
                    );
                    glow(f, p, 4.3, lv, t);
                }
                for j in 0..13 {
                    let (p, lv) = (
                        pos(96. + 32. * j as f32, 675.),
                        if j < cables.len() { 1. } else { 0.08 },
                    );
                    glow(f, p, 7., lv, amb);
                }
                for j in 0..8 {
                    let p = pos(683. + 15. * (j % 4) as f32, 286. + 16. * (j / 4) as f32);
                    glow(f, p, 6., [mg, g, eg, pk][j % 4], amb);
                }
                let drv = 0.22 + 0.37 * mg + 0.08 * g + 0.07 * m.turn[0].sin();
                let (w, l, r) = (f.width() as usize, (321. * s) as usize, (503. * s) as usize);
                let data = f.data_mut();
                for y in (44. * s) as usize..(76. * s) as usize {
                    let dy = ((y as f32 + 0.5) / s - 60.) / 16.;
                    let pwr = (drv * (1. - dy * dy).max(0.).powi(2) * 256.) as u32;
                    for px in data[(y * w + l) * 4..(y * w + r) * 4].chunks_exact_mut(4) {
                        px[1] += (((255 - px[1]) as u32 * pwr) >> 8) as u8;
                        px[2] += (((255 - px[2]) as u32 * pwr) >> 10) as u8;
                    }
                }
            }
            Skin::Bloc => {
                for j in 0..13 {
                    let (x, lv) = (
                        474. + j as f32 * 27.,
                        (pk.sqrt() * 13. - j as f32).clamp(0., 1.),
                    );
                    let t = if j < 10 { amb } else { [255, 27, 8] };
                    glow(f, pos(x, 29.), 9., lv, t);
                    let a = (245. * lv) as u8;
                    if a > 0 {
                        let (col, rx, ry) = (rgba(t[0], t[1], t[2], a), (x - 7.) * s, 26.7 * s);
                        fill_rrect(f, rx, ry, 14. * s, 4.6 * s, 2., col);
                    }
                }
            }
            Skin::Cargo => {
                let mut lb = StackStr::<48>::new();
                let (h, l, m0, n) = (m.cut[0] * 100., m.cut[1] * 100., mg * 100., cables.len());
                let _ = write!(lb, "HP {h:03.0}  LP {l:03.0}  MG {m0:03.0}  J{n:02}");
                let col = rgba(83, 255, 221, 242);
                draw_text_5x7_centered(f, lb.as_str(), 1058. * s, 59. * s, 1.91 * s, col);
                for (j, &v) in m.bands.iter().enumerate() {
                    for k in 0..4 {
                        let p = pos(667. + j as f32 * 6.35, 69. - k as f32 * 7.6);
                        glow(f, p, 4.8, (v * 4. - k as f32).clamp(0., 1.) * 1.8, amb);
                    }
                }
            }
            Skin::Ligne => {
                let ang = (mg - 0.5) * 126.0_f32.to_radians();
                let tip = pos(275. + 14.9 * ang.sin(), 398.86 - 14.9 * ang.cos());
                seg(f, pos(275., 398.86), tip, 1.1, rgba(201, 33, 16, 255));
                let pts = [(-66., 6.), (-35., -10.), (12., -5.), (66., 6.)];
                for (i, x) in [106., 638.].into_iter().enumerate() {
                    if let Some((dx, dy)) = m.stage[i].map(|j| pts[j]) {
                        glow(f, pos(x + dx, 395. + dy), 6., 1.5, [255, 73, 18]);
                    }
                }
            }
        }
    }
}

pub(super) fn route(m: &Manifest, mh: u32, a: usize, b: usize, sc: f32, cab: bool) -> [f32; 2] {
    let (st, end) = (m.jacks[a].pos, m.jacks[b].pos);
    let sag = cable_sag(st, end, sc);
    let mut avoid =
        Vec::with_capacity(m.jacks.len() * 2 + m.knobs.len() * 2 + m.switches.len() + 1);
    let (jdy, jr, jw) = if cab { (78., 49., 3.) } else { (63., 52., 1.) };
    for (i, j) in m.jacks.iter().enumerate() {
        if i != a && i != b {
            avoid.push((j.pos[0], j.pos[1], 65., 140.));
        }
        avoid.push((j.pos[0], j.pos[1] + jdy, jr, jw));
    }
    for k in m.knobs.iter().filter(|k| k.pos[1] < mh as f32) {
        avoid.push((k.pos[0], k.pos[1], k.hit_r + 35., 180.));
        avoid.push((k.pos[0], k.pos[1] + k.hit_r + 24., 56., 2.));
    }
    m.switches
        .iter()
        .for_each(|sw| avoid.push((sw.pos[0], sw.pos[1], 62., 120.)));
    avoid.push((m.trig_sw.pos[0], m.trig_sw.pos[1], 62., 120.));
    let ([vx, vy], mut best, mut min_s) =
        ([end[0] - st[0], end[1] - st[1]], [0., sag], f32::INFINITY);
    let (len, fw, fh) = (vx.hypot(vy).max(1.), m.face.w as f32 - 38., mh as f32 - 38.);
    const XS: [f32; 13] = [
        0., 126., -126., 180., -180., 246., -246., 332., -332., 448., -448., 60., -60.,
    ];
    let ys = [
        sag, 96., 198., 0., -120., -238., 340., 44., 148., 260., 410.,
    ];
    for &dx in &XS[..if cab { 13 } else { 11 }] {
        for &dy in &ys[..if cab { 11 } else { 7 }] {
            let mut s = 0.00002 * (dx * dx + (sag - dy) * (sag - dy));
            if cab {
                if (vx * dx + vy * dy).abs() > 0.44 * len * len {
                    continue;
                }
                let cross = (1. - (vx * dy - vy * dx).abs() / len / 110.).max(0.) * 17.;
                s += cross + if dy <= 0. { 4. } else { 0. };
            }
            for i in 1..32 {
                if s >= min_s {
                    break;
                }
                let (t, k) = (
                    i as f32 / 32.,
                    2. * (i as f32 / 32.) * (1. - i as f32 / 32.),
                );
                let (x, y) = (st[0] + vx * t + k * dx, st[1] + vy * t + k * dy);
                if x < 38. || x > fw || y < 38. || y > fh {
                    s += 500.;
                }
                for &(cx, cy, r, w) in &avoid {
                    let d = (x - cx) * (x - cx) + (y - cy) * (y - cy);
                    if d < r * r {
                        s += w * (1. - d / (r * r));
                    }
                }
            }
            if s < min_s {
                (best, min_s) = ([dx, dy], s);
            }
        }
    }
    best
}

struct Run {
    y: u32,
    left: u32,
    offset: usize,
    len: u32,
}
pub(super) struct CordLayer {
    pub(super) rect: FaceRect,
    runs: Vec<Run>,
    pixels: Vec<u8>,
}
#[inline(always)]
fn swar_over_rgb(d: &mut [u8; 4], s: [u8; 4]) {
    const L: u32 = 0x00ff_00ff;
    let (keep, dw, sw) = (
        255 - u32::from(s[3]),
        u32::from_le_bytes(*d),
        u32::from_le_bytes(s),
    );
    let ret = |v: u32| {
        let t = v * keep + 0x0080_0080;
        ((t + ((t >> 8) & L)) >> 8) & L
    };
    let rb = ((sw & L) + ret(dw & L)) & L;
    let g = (((sw >> 8) & 0xff) + (ret((dw >> 8) & 0xff) & 0xff)) & 0xff;
    *d = (rb | (g << 8) | (u32::from(d[3]) << 24)).to_le_bytes();
}
impl CordLayer {
    pub(super) fn new(rect: FaceRect, img: Pixmap) -> Self {
        let ([x, y, r, b], mut runs, mut pixels, w) =
            (rect, Vec::new(), Vec::new(), img.width() as usize);
        assert_eq!((img.width(), img.height()), (r - x, b - y));
        for (j, row) in img.data().chunks_exact(w * 4).enumerate() {
            let mut i = 0;
            while i < w {
                while i < w && row[4 * i + 3] == 0 {
                    i += 1;
                }
                let st = i;
                while i < w && row[4 * i + 3] != 0 {
                    i += 1;
                }
                if i > st {
                    let (left, offset, len) = (x + st as u32, pixels.len(), (i - st) as u32);
                    runs.push(Run {
                        y: y + j as u32,
                        left,
                        offset,
                        len,
                    });
                    pixels.extend_from_slice(&row[4 * st..4 * i]);
                }
            }
        }
        Self { rect, runs, pixels }
    }
    pub(super) fn over(&self, frame: &mut Pixmap, dirty: &[FaceRect]) {
        // Keep common repaints on the stack. A bounding box would repaint the gaps
        // between restored regions, and separate batches could blend overlaps twice.
        let mut clips = SmallVec::<[FaceRect; 64]>::new();
        let (mut y0, mut y1) = (u32::MAX, 0);
        for &d in dirty.iter().filter(|&&d| rects_intersect(d, self.rect)) {
            (y0, y1) = (y0.min(d[1]), y1.max(d[3]));
            clips.push(d);
        }
        if clips.is_empty() {
            return;
        }
        let (stride, dst, first) = (
            frame.width() as usize,
            frame.data_mut(),
            self.runs.partition_point(|r| r.y < y0),
        );
        let mut ivs = SmallVec::<[(u32, u32); 64]>::new();
        for run in &self.runs[first..] {
            if run.y >= y1 {
                break;
            }
            let (left, right) = (run.left, run.left + run.len);
            ivs.clear();
            for &[a, b, c, d] in &clips {
                if b <= run.y && run.y < d && left < c && right > a {
                    ivs.push((left.max(a), right.min(c)));
                }
            }
            ivs.sort_unstable();
            let mut until = left;
            for &(s, e) in &ivs {
                let x = until.max(s);
                if x < e {
                    until = e;
                    let (n, si) = (
                        ((e - x) * 4) as usize,
                        run.offset + ((x - left) * 4) as usize,
                    );
                    let di = (run.y as usize * stride + x as usize) * 4;
                    let src = self.pixels[si..si + n].as_chunks::<4>().0;
                    for (&sp, dp) in src.iter().zip(dst[di..di + n].as_chunks_mut::<4>().0) {
                        swar_over_rgb(dp, sp);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cord_layer_blends_each_damaged_pixel_once() {
        let (mut img, mut dst) = (Pixmap::new(6, 3).unwrap(), Pixmap::new(8, 6).unwrap());
        img.fill(Color::from_rgba8(0, 0, 0, 128));
        dst.fill(Color::from_rgba8(255, 255, 255, 255));
        let d = [[4, 1, 8, 3], [0, 2, 6, 4], [2, 2, 3, 3]];
        CordLayer::new([1, 1, 7, 4], img).over(&mut dst, &d);
        for y in 0..6 {
            for x in 0..8 {
                let lit = matches!((y, x), (1, 4..7) | (2, 1..7) | (3, 1..6));
                assert_eq!(dst.data()[(y * 8 + x) * 4], if lit { 127 } else { 255 });
            }
        }
    }
    #[test]
    fn cord_layer_keeps_gaps_between_more_than_64_damage_rects() {
        let mut img = Pixmap::new(260, 2).unwrap();
        img.fill(Color::from_rgba8(0, 0, 0, 128));
        let cord = CordLayer::new([0, 0, 260, 2], img);
        let mut frame = Pixmap::new(260, 2).unwrap();
        // The cord was already painted. Restore only alternating pixels on the first row.
        frame.fill(Color::from_rgba8(127, 127, 127, 255));
        let mut dirty = Vec::new();
        for x in (0..260).step_by(2) {
            frame.data_mut()[4 * x..4 * x + 4].fill(255);
            dirty.push([x as u32, 0, x as u32 + 1, 1]);
        }
        // Repeated damage across the old limit must still blend just once.
        dirty.push(dirty[0]);
        cord.over(&mut frame, &dirty);
        for (i, pixel) in frame.data().chunks_exact(4).enumerate() {
            assert_eq!(pixel, [127, 127, 127, 255], "pixel {i}");
        }
    }

    #[test]
    fn swar_helpers_are_bit_exact() {
        for d in 0u8..=255 {
            for a in 0u8..=255 {
                let mut px = [d, 255 - d, d / 2, 255];
                swar_over_rgb(&mut px, [0, 0, 0, a]);
                let inv = 255 - u16::from(a);
                let e = [d, 255 - d, d / 2].map(|c| ((u16::from(c) * inv + 127) / 255) as u8);
                assert_eq!(px, [e[0], e[1], e[2], 255]);
            }
        }
        for q in 0u32..=255 {
            assert!(
                div_65025(q * 65025) == q as u8
                    && (q == 0 || div_65025(q * 65025 - 1) == (q - 1) as u8)
            );
        }
        assert_eq!(div_65025(255 * 255 * 255), 255);
    }
    #[test]
    fn lamp_energy_and_glow_match_the_full_reference() {
        for energy in 0..=255 * 255 * 256 {
            let reference = ((energy as f32).sqrt() * 0.0625) as u8;
            assert_eq!(Pack::lamp_channel(energy), reference, "energy {energy}");
        }
        let tint = [255, 118, 19];
        for (cx, cy, r) in [(39.5, 32.5, 31.), (4.27, 12.95, 46.), (58.25, 57.625, 13.2)] {
            for level in [
                0.,
                0.0039,
                1. / 255.,
                0.004,
                0.06,
                0.08,
                0.18,
                0.55,
                1.,
                1.8,
            ] {
                let mut dst = Pixmap::new(80, 65).unwrap();
                dst.fill(Color::from_rgba8(0, 51, 124, 255));
                let mut expected = dst.clone();
                light(&mut dst, [cx, cy], r, level, tint);
                let inv = 1. / (r * r);
                for (i, px) in expected.data_mut().chunks_exact_mut(4).enumerate() {
                    let dx = (i % 80) as f32 + 0.5 - cx;
                    let dy = (i / 80) as f32 + 0.5 - cy;
                    let k = (1. - (dx * dx + dy * dy) * inv).max(0.);
                    let v = (level * k * k * 255.).min(255.) as u32;
                    for c in 0..3 {
                        px[c] += ((255 - u32::from(px[c])) * v * u32::from(tint[c]) / 65025) as u8;
                    }
                }
                assert!(dst.data() == expected.data(), "level {level}, radius {r}");
            }
        }
    }

    #[test]
    fn opposite_teeth_maintain_half_a_pitch_of_separation() {
        for step in -360..=360 {
            let [a, b] = mesh_angles(-0.51, step as f32 * 0.037);
            assert!(((-0.51 - a) * 24. + (-0.51 + PI - b) * 14. + PI).abs() < 0.0001);
        }
    }
    #[test]
    fn packed_filter_agrees_with_separate_channels() {
        for k in 0..=255 {
            let (p, q) = ([k as u8, 255 - k as u8, 109, 255], [1, 62, 254, 17]);
            let px = ((mix(lanes(&p), lanes(&q), k) | (mix(lanes(&p), lanes(&q), k) >> 24)) as u32)
                .to_le_bytes();
            assert!((0..4)
                .all(|i| px[i] as u64 == (p[i] as u64 * (256 - k) + q[i] as u64 * k + 128) / 256));
        }
    }
    #[test]
    fn meter_retains_the_last_window_even_across_block_boundaries() {
        let m = Meter::default();
        m.publish(true, 0.75, [0.; 2], &[1.; 16], &[1.; 16]);
        let eg = f32::from_bits(m.eg1.load(Ordering::Relaxed));
        assert!(
            m.gate.load(Ordering::Relaxed) && eg == 0.75 && m.cursor.load(Ordering::Relaxed) == 0
        );
        m.watch(true);
        let left: [f32; N + 4] = std::array::from_fn(|k| k as f32 * 2.);
        m.publish(false, 0., [0.; 2], &left, &[0.; N + 4]);
        m.publish(false, 0., [0.; 2], &[1.; 3], &[0.; 3]);
        let st = m.cursor.load(Ordering::Acquire) as usize;
        for i in 0..N {
            let got = f32::from_bits(m.samples[(st + i) % N][0].load(Ordering::Relaxed));
            assert_eq!(got, if i < N - 3 { 2. * (i + 7) as f32 } else { 1. });
        }
    }
    #[test]
    fn spectrum_tracks_frequency_and_decays_on_silence() {
        let mut m = Motion::default();
        for i in [3, 10, 14] {
            m.bands.fill(0.);
            let f = 2.0_f32.powf(i as f32 * 0.45) / N as f32;
            let tone = std::array::from_fn(|j| 0.25 * (TAU * j as f32 * f).sin());
            m.spectrum(&tone);
            let pk = m.bands[i];
            assert!(pk > 0.5 && m.bands.iter().all(|&b| b <= pk));
            m.bands.fill(0.);
            m.stereo_spectrum(&tone, &tone.map(|v| -v));
            assert_eq!(m.bands[i], pk);
            m.spectrum(&[0.; N]);
            assert!(m.bands[i] < pk);
        }
    }
    #[test]
    fn pointers_share_the_hub_and_stop_at_their_own_scale() {
        let m = Motion {
            cut: [0.25, 0.9],
            cut_mod: [0.25, 0.25],
            ..Motion::default()
        };
        let st = Instruments::read(&m, &|_| 0., [0.; 5]);
        assert!(st.hands == [0.5, 1.] && hand_point(st.hands[0], HAND_LEN[0], 0.) == [1920., 247.]);
        let [x, y] = hand_point(st.hands[1], HAND_LEN[1], 0.);
        assert!((x - 2286.).abs() < 1. && (y - 734.).abs() < 1.);
        assert!([0., 0.5, 1.]
            .into_iter()
            .all(|v| hand_point(v, 0., 0.) == PIVOT));
    }
    #[test]
    fn route_lamps_follow_gate_drive_and_post_filter_audio() {
        let mut m = Motion {
            cut: [0.15, 0.8],
            ..Motion::default()
        };
        let rd = |m: &Motion, d| {
            Instruments::read(m, &|id| if id == "drive" { d } else { 0.64 }, [0.; 5]).lamps
        };
        assert_eq!(rd(&m, 0.), [0.; 20]);
        m.gate = true;
        let (dry, drv) = (rd(&m, 0.), rd(&m, 1.));
        assert!(dry[5] > 0. && dry[6] > 0. && drv[0] > dry[0] && drv[9] > dry[9] && drv[4] == 0.);
        m.level = 1.;
        let loud = rd(&m, 1.);
        assert!([4, 12, 13, 14].into_iter().all(|i| loud[i] == 1.));
    }
    #[test]
    fn controls_and_patch_endpoints_survive_theme_roundtrip() {
        use HitTarget as H;
        let mut p = PanelRenderer::new();
        let jacks: Vec<_> = p
            .manifest
            .jacks
            .iter()
            .map(|j| (j.id.clone(), j.out))
            .collect();
        assert!(jacks.len() == 37 && p.toggle_or_connect_jack(9, 3));
        let cords = p.cables.clone();
        for t in THEMES {
            p.set_theme(t.id);
            let pack = p.wave.clone().expect("installed");
            let nh = pack.layout.native_h.unwrap_or(pack.plate.height());
            assert!(
                pack.layout.controls.len() == 110
                    && pack.plate.height() == p.output_y + p.output_h
                    && nh == p.active_h()
            );
            for (i, j) in p.manifest.jacks.iter().enumerate() {
                assert!(
                    (&j.id, j.out) == (&jacks[i].0, jacks[i].1)
                        && p.hit_test(j.pos[0], j.pos[1]) == Some(H::Jack(i))
                );
            }
            for (i, k) in p.manifest.knobs.iter().enumerate() {
                let key = &pack.layout.controls[&k.id].sprite;
                let exp = if key.ends_with("-det") { 4 } else { 49 };
                assert!(
                    p.hit_test(k.pos[0], k.pos[1]) == Some(H::Knob(i))
                        && pack.layout.sprites[key][1] == exp
                );
            }
            if pack.native() {
                let pairs = [
                    ("white", "sh_in"),
                    ("eg2_out", "lp_cv"),
                    ("sh_out", "freq"),
                    ("mg_tri", "hp_cv"),
                ];
                for (f, to) in pairs {
                    let ji = |id| p.manifest.jacks.iter().position(|j| j.id == id).unwrap();
                    let (a, b) = (ji(f), ji(to));
                    let ([x, y], [r, d]) = (p.manifest.jacks[a].pos, p.manifest.jacks[b].pos);
                    let ([dx, dy], vx, vy) = (
                        route(&p.manifest, p.main_face_h, a, b, p.scale_k(), true),
                        r - x,
                        d - y,
                    );
                    assert!((vx * dx + vy * dy).abs() < 0.5 * (vx * vx + vy * vy));
                }
                let meter = Meter::default();
                p.read_meter(&meter, false);
                meter.publish(true, 0.6, [0.14, -0.25], &[0.49; N], &[-0.49; N]);
                p.read_meter(&meter, false);
                assert!(p.motion.cut_mod == [0.14, -0.25] && p.motion.gate && p.motion.level > 0.6);
                let (b, rl) = (&p.output.manifest.bar, p.rail_rects());
                let hits = [
                    (b.prev, H::PresetPrev),
                    (b.next, H::PresetNext),
                    (b.preset_box, H::PresetToggle),
                    (b.clear_btn, H::PresetClearCables),
                    (b.tab_output, H::TabOutput),
                    (b.tab_panel, H::TabPanel),
                    (b.tab_arp, H::TabArp),
                    (b.tab_lfo, H::TabLfo),
                    (rl.save, H::PresetSave),
                    (rl.quality_lo, H::QualityLo),
                    (rl.quality_hi, H::QualityHi),
                ];
                for (r, tgt) in hits {
                    assert_eq!(
                        p.hit_test((r[0] + r[2]) * 0.5, (r[1] + r[3]) * 0.5),
                        Some(tgt)
                    );
                }
                let [x, y, r, b] = p.preset_menu_bounds();
                assert!(x >= 0. && y >= 0. && r <= 3840. && b <= p.output_y as f32);
            }
            for cell in &pack.cells {
                for j in 0..160 {
                    assert!([(0, j), (159, j), (j, 0), (j, 159)]
                        .into_iter()
                        .all(|(x, y)| cell.pixels[y][x] >> 48 == 0));
                }
            }
            assert_eq!(p.cables, cords);
            p.set_theme("default");
            assert_eq!(p.active_h(), 2261);
            p.set_theme(t.id);
            assert!(Arc::ptr_eq(p.wave.as_ref().unwrap(), &pack));
        }
    }
    fn decodes() -> usize {
        DECODES.with(std::cell::Cell::get)
    }
    #[test]
    fn default_skin_decodes_no_wave4_theme() {
        let (before, mut p) = (decodes(), PanelRenderer::new());
        p.set_theme("default");
        p.set_theme("no-such-skin");
        assert!(p.wave.is_none() && p.active_h() == 2261 && decodes() == before);
    }
    #[test]
    fn editors_on_the_same_theme_share_one_decoded_copy() {
        let (id, mut a, mut b) = (THEMES[1].id, PanelRenderer::new(), PanelRenderer::new());
        a.set_theme(id);
        let after = decodes();
        b.set_theme(id);
        let (pa, pb) = (a.wave.as_ref().unwrap(), b.wave.as_ref().unwrap());
        assert!(decodes() == after && Arc::ptr_eq(pa, pb) && Arc::strong_count(pa) >= 2);
    }
    #[test]
    fn closing_the_last_holder_frees_the_decoded_art() {
        for t in themes! {
            ("if20-ligne-claire", "LIGNE CLAIRE", [255, 125, 86], Ligne, &[]),
            ("if20-deco-waterfall-radio", "DECO WATERFALL RADIO", [255, 186, 101], Deco, &[]),
            ("if20-subway-interlocking", "SUBWAY INTERLOCKING", [255, 193, 110], Subway, &[]),
        } {
            let (before, first, second) = (decodes(), t.pack(), t.pack());
            assert!(Arc::ptr_eq(&first, &second) && decodes() == before + 1);
            let weak = Arc::downgrade(&first);
            drop(first);
            assert!(weak.upgrade().is_some());
            drop(second);
            assert!(weak.upgrade().is_none() && t.cache.lock().unwrap().upgrade().is_none());
            drop(t.pack());
            assert_eq!(decodes(), before + 2);
        }
    }
    fn hardware_decodes() -> usize {
        HARDWARE_DECODES.with(std::cell::Cell::get)
    }
    /// Two holders of one cabinet share one plate and one set of cut hardware; frames drawn
    /// while either is open decode nothing; the first close keeps everything, the last frees
    /// the plate, the cells and the hardware, and the weak caches hold nothing.
    #[test]
    fn two_holders_share_one_cabinet_and_its_hardware_until_the_last_closes() {
        use arp_contour::KeySet;
        for t in themes! {
            ("if20-brass-orrery", "BRASS ORRERY", [255, 195, 96], Orrery, &[]),
            ("if20-eastern-bloc-v2", "EASTERN BLOC V2", [255, 123, 55], Bloc, &[]),
        } {
            let (packs, parts) = (decodes(), hardware_decodes());
            let (first, second) = (t.pack(), t.pack());
            assert!(Arc::ptr_eq(&first, &second));
            assert!(Arc::ptr_eq(&first.hardware, &second.hardware));
            assert!(Arc::ptr_eq(&first.hardware, &t.hardware()));
            assert_eq!((decodes(), hardware_decodes()), (packs + 1, parts + 1));
            let mut dst = Pixmap::new(3840, 900).expect("keys drawer");
            for frame in 0..8u8 {
                let holder = if frame % 2 == 0 { &first } else { &second };
                let wheels = [frame as f32 / 4. - 1., frame as f32 / 8.];
                let (none, hover) = (KeySet::default(), Some(HitTarget::KeyWheel(1)));
                holder.draw_keys(&mut dst, 0, none, none, wheels, hover);
                assert!(Arc::ptr_eq(&holder.hardware, &t.hardware()));
            }
            assert_eq!((decodes(), hardware_decodes()), (packs + 1, parts + 1));
            let (pack, hardware) = (Arc::downgrade(&first), Arc::downgrade(&first.hardware));
            drop(first);
            assert!(pack.upgrade().is_some() && hardware.upgrade().is_some());
            drop(second);
            assert!(pack.upgrade().is_none() && hardware.upgrade().is_none());
            assert!(t.cache.lock().unwrap().upgrade().is_none());
            assert!(t.parts.lock().unwrap().upgrade().is_none());
        }
    }
    /// Two open editors on one theme: one shared cabinet, and no PNG decoded by any frame of
    /// either, the KEYS drawer included (counted on this test's own thread).
    #[test]
    fn open_editors_render_frames_without_decoding_any_png() {
        let params = crate::params::Ms20Params::default();
        let fx = crate::panel::tests::DrawerFixture::new(&params);
        let (mut a, mut b) = (PanelRenderer::new(), PanelRenderer::new());
        let id = THEMES[5].id;
        a.set_theme(id);
        b.set_theme(id);
        let (pa, pb) = (a.wave.clone().unwrap(), b.wave.clone().unwrap());
        assert!(Arc::ptr_eq(&pa, &pb) && Arc::ptr_eq(&pa.hardware, &pb.hardware));
        let count = || {
            (
                decodes(),
                hardware_decodes(),
                crate::panel::atlas::SHEET_DECODES.with(std::cell::Cell::get),
            )
        };
        let before = count();
        assert!(Arc::ptr_eq(&pa.hardware, &pa.finish.hardware()));
        for drawer in [
            ActiveDrawer::Output,
            ActiveDrawer::Keys,
            ActiveDrawer::Lfo,
            ActiveDrawer::Arp,
        ] {
            for p in [&mut a, &mut b] {
                p.active_drawer = drawer;
                p.render(
                    |id| params.normalized_by_id(id),
                    false,
                    LedLevels::default(),
                    &fx.input(),
                );
            }
        }
        assert_eq!(count(), before, "a frame decoded a PNG");
        drop((pa, pb, a));
        assert!(b.wave.as_ref().is_some_and(|p| Arc::strong_count(p) >= 1));
    }
}
