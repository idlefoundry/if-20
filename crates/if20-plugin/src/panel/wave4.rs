//! Immutable artwork shared by every editor. Positions are in 3840-wide face pixels.
//! Parameter and patch IDs always come from the original host manifests.
//!
//! Decoded artwork is cached per theme behind a `Weak`: editors that render a
//! theme hold its `Arc`, so they share one copy, nothing is decoded for a theme
//! no editor shows, and closing the last editor on a theme frees its pixels.
use super::*;
use crate::output_panel::OutputManifest;
use std::sync::{Arc, Mutex, PoisonError, Weak};

pub struct Theme {
    pub id: &'static str,
    pub name: &'static str,
    pub accent: [u8; 3],
    layout: &'static str,
    art: fn() -> (&'static [u8], &'static [u8]),
    cache: Mutex<Weak<Pack>>,
}

macro_rules! theme {
    ($id:literal, $name:literal, $accent:expr) => {
        Theme {
            id: $id,
            name: $name,
            accent: $accent,
            layout: include_str!(concat!("../../vst-pack/wave4/", $id, "/layout.json")),
            art: {
                // Keep the image bytes out of the public constant's metadata.
                #[inline(never)]
                fn images() -> (&'static [u8], &'static [u8]) {
                    (
                        include_bytes!(concat!("../../vst-pack/wave4/", $id, "/plate.png")),
                        include_bytes!(concat!("../../vst-pack/wave4/", $id, "/strip.png")),
                    )
                }
                images
            },
            cache: Mutex::new(Weak::new()),
        }
    };
}
pub static THEMES: &[Theme] = &BUILTINS;
static BUILTINS: [Theme; 5] = [
    theme!("if20-brass-orrery", "BRASS ORRERY", [255, 195, 96]),
    theme!(
        "if20-exchange-switchboard",
        "EXCHANGE SWITCHBOARD",
        [100, 245, 182]
    ),
    theme!("if20-eastern-bloc-v2", "EASTERN BLOC V2", [255, 123, 55]),
    theme!(
        "if20-deep-space-freighter",
        "DEEP-SPACE FREIGHTER",
        [91, 242, 232]
    ),
    theme!("if20-ligne-claire", "LIGNE CLAIRE", [255, 125, 86]),
];

#[derive(Deserialize)]
struct Control {
    pos: [f32; 2],
    size: [f32; 2],
    radius: f32,
    sprite: String,
}
impl Control {
    fn rect(&self) -> [f32; 4] {
        let [x, y] = self.pos;
        let [w, h] = self.size.map(|v| v * 0.5);
        [x - w, y - h, x + w, y + h]
    }
}
#[derive(Deserialize)]
struct Layout {
    scale: f32,
    main_h: u32,
    controls: HashMap<String, Control>,
    sprites: HashMap<String, [usize; 2]>,
}
// Leave one byte of headroom for each premultiplied channel. Every
// weighted sum fits in four independent 16-bit lanes of a single u64.
const LANES: u64 = 0x00ff_00ff_00ff_00ff;
const ROUND: u64 = 0x0080_0080_0080_0080;
#[inline]
fn lanes(px: &[u8]) -> u64 {
    let word = u32::from_le_bytes([px[0], px[1], px[2], px[3]]) as u64;
    (word | word << 24) & LANES
}
#[inline]
fn mix(left: u64, right: u64, weight: u64) -> u64 {
    ((left * (256 - weight) + right * weight + ROUND) >> 8) & LANES
}
struct Cell {
    pixels: Box<[u64]>,
    radius: f32,
}
impl Cell {
    fn from_image(image: Pixmap) -> Self {
        let mut radius = 0f32;
        let pixels = image
            .data()
            .chunks_exact(4)
            .enumerate()
            .map(|(i, px)| {
                if px[3] != 0 {
                    let (x, y) = ((i % 160) as f32 - 79.5, (i / 160) as f32 - 79.5);
                    radius = radius.max(x * x + y * y);
                }
                lanes(px)
            })
            .collect();
        Self {
            pixels,
            radius: radius.sqrt() + 1.5,
        }
    }
}

pub(super) struct Pack {
    id: &'static str,
    layout: Layout,
    pub(super) plate: Pixmap,
    cells: Vec<Cell>,
}
pub fn main_height(id: &str) -> u32 {
    #[derive(Deserialize)]
    struct Header {
        main_h: u32,
    }
    THEMES.iter().find(|t| t.id == id).map_or(1245, |t| {
        serde_json::from_str::<Header>(t.layout)
            .expect("embedded layout")
            .main_h
    })
}
#[cfg(test)]
thread_local! {
    /// Wave 4 decodes performed on the current thread, so tests stay independent.
    static DECODES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
impl Theme {
    /// The decoded artwork, shared with every other holder of this theme.
    /// Decodes only when no live editor already holds it.
    fn pack(&self, stock: &Pixmap) -> Arc<Pack> {
        let mut slot = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(pack) = slot.upgrade() {
            return pack;
        }
        let pack = Arc::new(self.decode(stock));
        *slot = Arc::downgrade(&pack);
        pack
    }

    fn decode(&self, stock: &Pixmap) -> Pack {
        #[cfg(test)]
        DECODES.with(|n| n.set(n.get() + 1));
        {
            let layout: Layout = serde_json::from_str(self.layout).expect("embedded Wave 4 layout");
            let (background, strip) = (self.art)();
            let mut plate = Pixmap::decode_png(background).expect("Wave 4 face");
            let sheet = Pixmap::decode_png(strip).expect("Wave 4 strip");
            let cells = slice_atlas(&sheet, 160, 160, 10, sheet.height() / 160 * 10)
                .into_iter()
                .map(Cell::from_image)
                .collect();
            let y = layout.main_h as usize;
            let stride = 3840 * 4;
            // Share the existing preset bridge, including the two performance wheels.
            plate.data_mut()[y * stride..(y + 116) * stride]
                .copy_from_slice(&stock.data()[1245 * stride..1361 * stride]);
            Pack {
                id: self.id,
                layout,
                plate,
                cells,
            }
        }
    }
}
impl PanelRenderer {
    /// Install a skin. A Wave 4 theme is decoded here on first use and shared
    /// with any other open editor showing it; the stock skin decodes nothing.
    pub fn set_theme(&mut self, id: &str) {
        let pack = THEMES
            .iter()
            .find(|t| t.id == id)
            .map(|t| t.pack(&self.face));
        if self.wave.as_ref().map(|p| p.id) == pack.as_ref().map(|p| p.id) {
            return;
        }
        let mut m: Manifest = serde_json::from_str(MANIFEST_JSON).expect("base layout");
        let mut out: OutputManifest =
            serde_json::from_str(OUTPUT_MANIFEST_JSON).expect("output layout");
        let main_h = pack.as_ref().map_or(m.face.h, |p| p.layout.main_h);
        let output_y = main_h + self.bar_h;
        out.place(main_h, output_y);
        m.face.h = output_y + self.output_h;
        m.knobs.append(&mut out.knobs);
        m.switches.append(&mut out.switches);
        self.knob_anchors =
            knob_anchors_from_manifests(MANIFEST_JSON, OUTPUT_MANIFEST_JSON, output_y as f32);
        if let Some(p) = &pack {
            let c = &p.layout.controls;
            for k in &mut m.knobs {
                let a = &c[&k.id];
                k.pos = a.pos;
                k.hit_r = a.radius * 1.09;
            }
            for s in &mut m.switches {
                let a = &c[&s.id];
                s.pos = a.pos;
                [s.hit_w, s.hit_h] = a.size;
            }
            for j in &mut m.jacks {
                let a = &c[&j.id];
                j.pos = a.pos;
                j.hit_r = (a.size[0] * 0.5).max(32.);
            }
            for l in &mut m.leds {
                l.pos = c[&l.id].pos;
            }
            m.trig_sw.pos = c["trig_sw"].pos;
            m.trig_sw.hit_r = 35.;
            for b in &mut out.buttons {
                let a = &c[&b.id];
                b.pos = a.pos;
                [b.w, b.h] = a.size;
            }
            for r in &mut out.readouts {
                r.rect = c[&format!("{}_readout", r.id)].rect();
            }
            out.stereo_scope = c["stereo_scope"].rect();
            for a in &mut self.knob_anchors {
                let id = a.target.id().trim_start_matches("jack_");
                let v = &c[id];
                [a.cx, a.cy] = v.pos;
                a.r = if a.target.is_patch_jack() {
                    32.
                } else {
                    v.radius * 1.09
                };
            }
        }
        self.output.manifest = out;
        self.lfo
            .manifest
            .offset_y(output_y as f32 - self.lfo.y_offset);
        self.lfo.y_offset = output_y as f32;
        self.arp_ui.origin[1] = output_y as f32;
        self.output_y = output_y;
        self.main_face_h = main_h;
        self.bar_y = main_h;
        self.frame = Pixmap::new(m.face.w, m.face.h).expect("panel frame");
        self.manifest = m;
        self.knob_cache.fill(None);
        self.pending_jack = None;
        self.cords.clear();
        self.bends.clear();
        self.wave = pack;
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
impl Pack {
    fn sprite(&self, key: &str, k: usize) -> &Cell {
        let [start, n] = self.layout.sprites[key];
        &self.cells[start + k.min(n - 1)]
    }
    pub(super) fn knob_bounds(&self, k: &KnobSpec) -> FaceRect {
        bounds(k.pos, self.layout.controls[&k.id].radius * 1.06 + 2.)
    }
    fn stamp(dst: &mut Pixmap, src: &Cell, [x, y]: [f32; 2], s: f32, angle: f32) {
        // Inverse affine map from pixel centres to the 160-pixel cell. Advance
        // in 16.16 fixed point and sample only the part that can contain ink.
        let (sin, cos) = angle.sin_cos();
        let (a, b) = (cos * 65536. / s, sin * 65536. / s);
        let (du, dv) = (a.round() as i32, -b.round() as i32);
        let [x0, y0, x1, y1] = bounds([x, y], src.radius * s);
        let stride = dst.width();
        let x1 = x1.min(stride);
        let dx = x0 as f32 + 0.5 - x;
        for j in y0..y1.min(dst.height()) {
            let dy = j as f32 + 0.5 - y;
            let mut u = (79.5 * 65536. + a * dx + b * dy).round() as i32;
            let mut v = (79.5 * 65536. - b * dx + a * dy).round() as i32;
            let row = j * stride;
            let out = &mut dst.data_mut()[((row + x0) * 4) as usize..((row + x1) * 4) as usize];
            for pixel in out.chunks_exact_mut(4) {
                let (ix, iy) = (u as u32 >> 16, v as u32 >> 16);
                let (fx, fy) = ((u >> 8 & 255) as u64, (v >> 8 & 255) as u64);
                u += du;
                v += dv;
                if ix >= 159 || iy >= 159 {
                    continue;
                }
                let index = (iy * 160 + ix) as usize;
                let q = &src.pixels[index..index + 162];
                if (q[0] | q[1] | q[160] | q[161]) == 0 {
                    continue;
                }
                let top = mix(q[0], q[1], fx);
                let bottom = mix(q[160], q[161], fx);
                let fg = mix(top, bottom, fy);
                let alpha = fg >> 48;
                if alpha == 0 {
                    continue;
                }
                let rgb = if alpha == 255 {
                    fg
                } else {
                    let bg = lanes(pixel);
                    let t = bg * (255 - alpha) + ROUND;
                    fg + (((t + ((t >> 8) & LANES)) >> 8) & LANES)
                };
                let rgba = ((rgb | (rgb >> 24)) as u32 | 0xff00_0000).to_le_bytes();
                pixel.copy_from_slice(&rgba);
            }
        }
    }
    pub(super) fn switch(&self, dst: &mut Pixmap, sw: &SwitchSpec, on: bool) {
        let key = if self.id == "if20-ligne-claire" && sw.id == "ftype" {
            "horizontal"
        } else {
            "switch"
        };
        Self::stamp(dst, self.sprite(key, usize::from(on)), sw.pos, 1., 0.);
    }
    pub(super) fn trigger(&self, dst: &mut Pixmap, pos: [f32; 2], down: bool) {
        Self::stamp(dst, self.sprite("trigger", usize::from(down)), pos, 1., 0.);
    }
    pub(super) fn knob(&self, dst: &mut Pixmap, k: &KnobSpec, v: f32) {
        let c = &self.layout.controls[&k.id];
        let [_, n] = self.layout.sprites[&c.sprite];
        let frame = v * (n - 1) as f32;
        let nearest = frame.round();
        let sweep = if n == 4 { 114.0_f32 } else { 300.0 };
        let angle = (frame - nearest) * sweep.to_radians() / (n - 1) as f32;
        Self::stamp(
            dst,
            self.sprite(&c.sprite, nearest as usize),
            c.pos,
            c.radius / 64.,
            angle,
        );
    }
}

// Audio publishes only the most recent window. A late display can skip any number
// of blocks. Reading across a write may mix two windows, never delays a voice.
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
const N: usize = 256;
pub struct Meter {
    gate: AtomicBool,
    eg1: AtomicU32,
    cursor: AtomicU32,
    samples: [AtomicU32; N],
    spectrum: AtomicBool,
}
impl Default for Meter {
    fn default() -> Self {
        Self {
            gate: AtomicBool::new(false),
            eg1: AtomicU32::new(0),
            cursor: AtomicU32::new(0),
            samples: std::array::from_fn(|_| AtomicU32::new(0)),
            spectrum: AtomicBool::new(false),
        }
    }
}
impl Meter {
    pub(crate) fn publish(&self, gate: bool, eg1: f32, l: &[f32], r: &[f32]) {
        self.gate.store(gate, Ordering::Relaxed);
        self.eg1.store(eg1.to_bits(), Ordering::Relaxed);
        if !self.spectrum.load(Ordering::Relaxed) {
            return;
        }
        let mut pos = self.cursor.load(Ordering::Relaxed) as usize;
        for (left, right) in l.iter().zip(r).skip(l.len().saturating_sub(N)) {
            self.samples[pos].store(((left + right) * 0.5).to_bits(), Ordering::Relaxed);
            pos = (pos + 1) % N;
        }
        self.cursor.store(pos as u32, Ordering::Release);
    }
    /// Enable capture only while the spectrum is visible.
    pub fn watch(&self, on: bool) {
        self.spectrum.store(on, Ordering::Relaxed);
    }
}
#[derive(Default)]
pub struct Motion {
    pub gate: bool,
    pub eg1: f32,
    pub bands: [f32; 16],
    prev: [f32; 2],
    stage: [Option<usize>; 2],
    turn: [f32; 2],
    cut: [f32; 2],
    clock: Option<std::time::Instant>,
    /// Offline rendering supplies the frame interval explicitly.
    pub interval: Option<f32>,
}
impl Motion {
    pub fn spectrum(&mut self, samples: &[f32; N]) {
        // Hann window and logarithmically spaced Goertzel bins on the GUI thread.
        use std::f32::consts::TAU;
        let window: [f32; N] =
            std::array::from_fn(|i| samples[i] * (0.5 - 0.5 * (TAU * i as f32 / N as f32).cos()));
        for (i, value) in self.bands.iter_mut().enumerate() {
            let coefficient = 2. * (TAU * 2.0_f32.powf(i as f32 * 0.45) / N as f32).cos();
            let (mut a, mut b) = (0., 0.);
            for x in window {
                (a, b) = (x + coefficient * a - b, a);
            }
            let mag = (a * a + b * b - coefficient * a * b).max(0.).sqrt() / 64.;
            *value = ((*value - 0.06).max((1. + mag * 128.).ln() * 0.23)).min(1.);
        }
    }
    pub(super) fn advance(&mut self, get: &impl Fn(&str) -> f32, leds: [f32; 5]) {
        let now = std::time::Instant::now();
        let dt = self.interval.unwrap_or_else(|| {
            self.clock
                .map_or(0., |t| now.duration_since(t).as_secs_f32().min(0.1))
        });
        self.clock = Some(now);
        self.cut = [get("hp_cut"), get("lp_cut")];
        for (i, level) in [self.eg1, leds[2]].into_iter().enumerate() {
            let rate = 0.22 + 0.8 * self.cut[i] + 0.4 * leds[1];
            self.turn[i] = (self.turn[i] + rate * dt) % (std::f32::consts::TAU * 7.);
            // Follow the change in each actual envelope voltage and its gate.
            if dt == 0. && self.interval.is_some() {
                continue;
            }
            let slope = level - self.prev[i];
            self.stage[i] = if !self.gate {
                (level > 0.006).then_some(3)
            } else if slope > 0.001 || level < 0.005 {
                Some(0)
            } else if slope < -0.001 {
                Some(1)
            } else {
                Some(2)
            };
            self.prev[i] = level;
        }
    }
}
impl PanelRenderer {
    pub(crate) fn read_meter(&mut self, meter: &Meter, trigger: bool) {
        let spectrum = self
            .wave
            .as_ref()
            .is_some_and(|p| p.id == "if20-deep-space-freighter");
        meter.watch(spectrum);
        self.motion.gate = meter.gate.load(Ordering::Relaxed) || trigger;
        self.motion.eg1 = f32::from_bits(meter.eg1.load(Ordering::Relaxed));
        if spectrum {
            let pos = meter.cursor.load(Ordering::Acquire) as usize;
            let samples = std::array::from_fn(|i| {
                f32::from_bits(meter.samples[(pos + i) % N].load(Ordering::Relaxed))
            });
            self.motion.spectrum(&samples);
        }
    }
}

use std::f32::consts::{FRAC_PI_2, PI, TAU};

// The large and small wheel have 24 and 14 teeth. Along the line of
// centres, align a crest on the driver with a valley on the follower.
fn mesh_angles(bearing: f32, drive: f32) -> [f32; 2] {
    [bearing + drive, bearing + PI + PI / 14. - drive * 24. / 14.]
}
const TRAINS: [(f32, f32, f32, f32, &str); 4] = [
    (350., 64., 380., 60., "satin-orb"),
    (475., 65., 446., 58., "azure-orb"),
    (558., 412., 586., 412., "jade-orb"),
    (262., 443., 286., 425., "red-orb"),
];
fn line(p: &mut Pixmap, a: [f32; 2], b: [f32; 2], width: f32, color: Color) {
    let mut path = PathBuilder::new();
    path.move_to(a[0], a[1]);
    path.line_to(b[0], b[1]);
    let mut paint = Paint::default();
    paint.set_color(color);
    let stroke = Stroke {
        width,
        line_cap: LineCap::Round,
        ..Default::default()
    };
    if let Some(path) = path.finish() {
        p.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}
fn light(p: &mut Pixmap, [cx, cy]: [f32; 2], radius: f32, level: f32, tint: [u8; 3]) {
    let [x0, y0, x1, y1] = bounds([cx, cy], radius);
    let w = p.width();
    let h = p.height();
    let pixels = p.data_mut();
    let inv = 1. / (radius * radius);
    for y in y0..y1.min(h) {
        let dy = y as f32 + 0.5 - cy;
        for x in x0..x1.min(w) {
            let dx = x as f32 + 0.5 - cx;
            let inside = 1. - (dx * dx + dy * dy) * inv;
            if inside <= 0. {
                continue;
            }
            let v = (level * inside * inside * 255.).min(255.) as u32;
            let n = ((y * w + x) * 4) as usize;
            for (c, &t) in pixels[n..n + 3].iter_mut().zip(&tint) {
                *c += ((255 - u32::from(*c)) * v * u32::from(t) / 65025) as u8;
            }
        }
    }
}
/// The unlit glass, reflector, specular highlights and bezel are on the plate.
/// Add only the lamp's emission. The warm core is smaller than the coloured lens.
pub(super) fn pilot(p: &mut Pixmap, pos: [f32; 2], color: LedColor, level: f32) {
    if level <= 0. {
        return;
    }
    let tint = match color {
        LedColor::Red => [255, 32, 11],
        LedColor::Amber => [255, 144, 17],
    };
    light(p, pos, 46., level * level * 0.34, tint);
    light(p, pos, 16., level * 1.65, tint);
    light(p, [pos[0] - 1., pos[1] - 1.], 7.5, level, [255, 201, 110]);
}

impl Pack {
    pub(super) fn damage(&self, dirty: &mut Vec<FaceRect>, m: &Manifest) {
        let s = self.layout.scale;
        let mut rect = |x: f32, y: f32, w: f32, h: f32| {
            dirty.push(pixel_bounds(
                [(x - w) * s, (y - h) * s, (x + w) * s, (y + h) * s],
                3840,
                self.layout.main_h,
            ))
        };
        match self.id {
            "if20-brass-orrery" => {
                for (x, y, _, _, _) in TRAINS {
                    rect(x, y, 46., 46.)
                }
            }
            "if20-exchange-switchboard" => {
                rect(412., 60., 92., 17.);
                rect(288., 675., 205., 10.);
                rect(706., 294., 34., 18.);
                for j in &m.jacks {
                    rect(j.pos[0] / s, j.pos[1] / s - 15., 4.5, 4.5);
                }
            }
            "if20-eastern-bloc-v2" => rect(636., 29., 177., 10.),
            "if20-deep-space-freighter" => {
                rect(1058., 59., 176., 22.);
                rect(715., 57., 58., 22.);
            }
            "if20-ligne-claire" => {
                rect(275., 394., 19., 19.);
                for x in [106., 638.] {
                    rect(x, 395., 76., 20.)
                }
            }
            _ => unreachable!(),
        }
    }
    pub(super) fn animate(
        &self,
        frame: &mut Pixmap,
        motion: &Motion,
        m: &Manifest,
        cables: &[Cable],
        led: [f32; 5],
    ) {
        let s = self.layout.scale;
        let pos = |x: f32, y: f32| [s * x, s * y];
        let amber = [255, 118, 19];
        let gate = f32::from(u8::from(motion.gate));
        let [_, mg, eg, peak, _] = led;
        match self.id {
            "if20-brass-orrery" => {
                for (i, (x, y, u, v, orb)) in TRAINS.into_iter().enumerate() {
                    let drive = motion.turn[i % 2] + motion.cut[i % 2] * TAU + mg * 0.16;
                    let [a, b] = mesh_angles((v - y).atan2(u - x) + FRAC_PI_2, drive);
                    let pitch = (x - u).hypot(y - v) / 38.;
                    let hub = pos(x, y);
                    for (center, key, z, angle) in
                        [(hub, "gear24", 24., a), (pos(u, v), "gear14", 14., b)]
                    {
                        let r = pitch * z / 0.956;
                        Self::stamp(frame, self.sprite(key, 0), center, r / 20., angle);
                    }
                    let arm = drive + i as f32 * FRAC_PI_2;
                    let tip = pos(x + 21. * arm.sin(), y - 21. * arm.cos());
                    line(frame, hub, tip, 4.6 * s, Color::from_rgba8(95, 54, 18, 255));
                    line(
                        frame,
                        hub,
                        tip,
                        2.7 * s,
                        Color::from_rgba8(236, 195, 121, 255),
                    );
                    Self::stamp(frame, self.sprite(orb, 0), tip, 0.82, 0.);
                }
            }
            "if20-exchange-switchboard" => {
                for (idx, j) in m.jacks.iter().enumerate() {
                    let on = cables.iter().any(|c| c.a == idx || c.b == idx);
                    let level = if on {
                        0.86 + 0.25 * mg
                    } else if j.out {
                        0.08 + 0.35 * eg
                    } else {
                        0.06 + 0.12 * gate
                    };
                    light(
                        frame,
                        [j.pos[0], j.pos[1] - 15. * s],
                        4.3 * s,
                        level,
                        if j.out { [255, 59, 15] } else { amber },
                    );
                }
                for j in 0..13 {
                    light(
                        frame,
                        pos(96. + 32. * j as f32, 675.),
                        7. * s,
                        if j < cables.len() { 1. } else { 0.08 },
                        amber,
                    );
                }
                for j in 0..8 {
                    light(
                        frame,
                        pos(683. + 15. * (j % 4) as f32, 286. + 16. * (j / 4) as f32),
                        6. * s,
                        [mg, gate, eg, peak][j % 4],
                        amber,
                    );
                }
                // The long lamp behind the brass lip illuminates a narrow
                // band of green glass, brightest next to the filament.
                let drive = 0.22 + 0.37 * mg + 0.08 * gate + 0.07 * motion.turn[0].sin();
                let width = frame.width() as usize;
                let left = (321. * s) as usize;
                let right = (503. * s) as usize;
                for y in (44. * s) as usize..(76. * s) as usize {
                    let dy = ((y as f32 + 0.5) / s - 60.) / 16.;
                    let power = (drive * (1. - dy * dy).max(0.).powi(2) * 256.) as u32;
                    let start = (y * width + left) * 4;
                    let end = (y * width + right) * 4;
                    for px in frame.data_mut()[start..end].chunks_exact_mut(4) {
                        px[1] += (((255 - px[1]) as u32 * power) >> 8) as u8;
                        px[2] += (((255 - px[2]) as u32 * power) >> 10) as u8;
                    }
                }
            }
            "if20-eastern-bloc-v2" => {
                for j in 0..13 {
                    let level = (peak.sqrt() * 13. - j as f32).clamp(0., 1.);
                    let x = 474. + j as f32 * 27.;
                    let tint = if j < 10 { amber } else { [255, 27, 8] };
                    light(frame, pos(x, 29.), 9. * s, level, tint);
                    fill_rrect(
                        frame,
                        (x - 7.) * s,
                        26.7 * s,
                        14. * s,
                        4.6 * s,
                        2.,
                        Color::from_rgba8(tint[0], tint[1], tint[2], (245. * level) as u8),
                    );
                }
            }
            "if20-deep-space-freighter" => {
                let label = format!(
                    "HP {:03.0}  LP {:03.0}  MG {:03.0}  J{:02}",
                    motion.cut[0] * 100.,
                    motion.cut[1] * 100.,
                    mg * 100.,
                    cables.len()
                );
                draw_text_5x7_centered(
                    frame,
                    &label,
                    1058. * s,
                    59. * s,
                    1.91 * s,
                    Color::from_rgba8(83, 255, 221, 242),
                );
                for (j, &v) in motion.bands.iter().enumerate() {
                    for k in 0..4 {
                        let p = pos(667. + j as f32 * 6.35, 69. - k as f32 * 7.6);
                        let intensity = (v * 4. - k as f32).clamp(0., 1.);
                        light(frame, p, 4.8 * s, intensity * 1.8, amber);
                    }
                }
            }
            "if20-ligne-claire" => {
                let angle = (mg - 0.5) * 126.0_f32.to_radians();
                let pivot = pos(275., 398.86);
                let tip = pos(275. + 14.9 * angle.sin(), 398.86 - 14.9 * angle.cos());
                line(
                    frame,
                    pivot,
                    tip,
                    1.1 * s,
                    Color::from_rgba8(201, 33, 16, 255),
                );
                for (i, x) in [106., 638.].into_iter().enumerate() {
                    for (j, (dx, dy)) in [(-66., 6.), (-35., -10.), (12., -5.), (66., 6.)]
                        .into_iter()
                        .enumerate()
                    {
                        if motion.stage[i] == Some(j) {
                            light(frame, pos(x + dx, 395. + dy), 6. * s, 1.5, [255, 73, 18]);
                        }
                    }
                }
            }
            _ => unreachable!(),
        }
    }
}

/// Gravity alone sends a vertical lead straight through every socket below it.
/// Choose the least obstructed quadratic path, keeping both plug centres fixed.
/// The result is cached by socket pair, including while a live drag is snapped.
pub(super) fn route(m: &Manifest, main_h: u32, a: usize, b: usize, scale: f32) -> [f32; 2] {
    let start = m.jacks[a].pos;
    let end = m.jacks[b].pos;
    let sag = cable_sag(start, end, scale);
    // Inner bores, dial faces and toggle bats must stay accessible. Legends
    // below a jack are a softer constraint when the patch field is crowded.
    let mut avoid = Vec::new();
    for (idx, j) in m.jacks.iter().enumerate() {
        let [x, y] = j.pos;
        if idx != a && idx != b {
            avoid.push((x, y, 65., 140.));
        }
        avoid.push((x, y + 63., 52., 1.));
    }
    for k in &m.knobs {
        if k.pos[1] < main_h as f32 {
            avoid.push((k.pos[0], k.pos[1], k.hit_r + 35., 180.));
            avoid.push((k.pos[0], k.pos[1] + k.hit_r + 24., 56., 2.));
        }
    }
    for sw in &m.switches {
        avoid.push((sw.pos[0], sw.pos[1], 62., 120.));
    }
    avoid.push((m.trig_sw.pos[0], m.trig_sw.pos[1], 62., 120.));
    let mut best = [0., sag];
    let mut min_score = f32::INFINITY;
    for dx in [
        0_f32, 126., -126., 180., -180., 246., -246., 332., -332., 448., -448.,
    ] {
        for dy in [sag, 96., 198., 0., -120., -238., 340.] {
            let mut score = 0.00002 * (dx * dx + (sag - dy) * (sag - dy));
            for i in 1..32 {
                if score >= min_score {
                    break;
                }
                let t = i as f32 / 32.;
                let k = 2. * t * (1. - t);
                let x = start[0] + (end[0] - start[0]) * t + k * dx;
                let y = start[1] + (end[1] - start[1]) * t + k * dy;
                if x < 38. || x > m.face.w as f32 - 38. || y < 38. || y > main_h as f32 - 38. {
                    score += 500.;
                }
                for &(cx, cy, r, weight) in &avoid {
                    let dist = (x - cx) * (x - cx) + (y - cy) * (y - cy);
                    if dist < r * r {
                        score += weight * (1. - dist / (r * r));
                    }
                }
            }
            if score < min_score {
                best = [dx, dy];
                min_score = score;
            }
        }
    }
    best
}

// Each placed lead is rendered once, with the same path, plug and shadow
// as a live drag. Store only the non-transparent runs. Long diagonal leads
// would otherwise reserve several megapixels of blank space per cable.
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
impl CordLayer {
    pub(super) fn new(rect: FaceRect, image: &Pixmap) -> Self {
        let [x, y, r, b] = rect;
        assert_eq!((image.width(), image.height()), (r - x, b - y));
        let mut runs = Vec::new();
        let mut pixels = Vec::new();
        let w = image.width() as usize;
        for (j, row) in image.data().chunks_exact(w * 4).enumerate() {
            let mut i = 0;
            while i < w {
                if row[4 * i + 3] == 0 {
                    i += 1;
                    continue;
                }
                let start = i;
                while i < w && row[i * 4 + 3] != 0 {
                    i += 1;
                }
                runs.push(Run {
                    y: y + j as u32,
                    left: x + start as u32,
                    offset: pixels.len(),
                    len: (i - start) as u32,
                });
                pixels.extend_from_slice(&row[4 * start..4 * i]);
            }
        }
        Self { rect, runs, pixels }
    }

    pub(super) fn over(&self, frame: &mut Pixmap, dirty: &[FaceRect]) {
        let stride = frame.width() as usize;
        let dst = frame.data_mut();
        let clips: Vec<_> = dirty
            .iter()
            .filter(|&&d| rects_intersect(d, self.rect))
            .collect();
        let mut intervals = Vec::with_capacity(clips.len());
        for run in &self.runs {
            let left = run.left;
            let right = left + run.len;
            intervals.clear();
            for &&[a, b, c, d] in &clips {
                if b <= run.y && run.y < d && left < c && right > a {
                    intervals.push((left.max(a), right.min(c)));
                }
            }
            // An overlay or an adjacent control may damage the same pixel.
            // Blend a translucent cable shadow only once.
            intervals.sort_unstable();
            let mut until = left;
            for &(start, end) in &intervals {
                let x = until.max(start);
                if x >= end {
                    continue;
                }
                until = end;
                let n = ((end - x) * 4) as usize;
                let si = run.offset + ((x - left) * 4) as usize;
                let di = (run.y as usize * stride + x as usize) * 4;
                for (s, d) in self.pixels[si..si + n]
                    .chunks_exact(4)
                    .zip(dst[di..di + n].chunks_exact_mut(4))
                {
                    let inv = 255 - u16::from(s[3]);
                    for i in 0..3 {
                        d[i] = s[i] + ((u16::from(d[i]) * inv + 127) / 255) as u8;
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
        let mut image = Pixmap::new(6, 3).expect("cord surface");
        image.fill(Color::from_rgba8(0, 0, 0, 128));
        let layer = CordLayer::new([1, 1, 7, 4], &image);
        let mut dst = Pixmap::new(8, 6).expect("test surface");
        dst.fill(Color::from_rgba8(255, 255, 255, 255));
        layer.over(&mut dst, &[[4, 1, 8, 3], [0, 2, 6, 4], [2, 2, 3, 3]]);
        for y in 0..6 {
            for x in 0..8 {
                let shaded = match y {
                    1 => (4..7).contains(&x),
                    2 => (1..7).contains(&x),
                    3 => (1..6).contains(&x),
                    _ => false,
                };
                let expected = if shaded { 127 } else { 255 };
                assert_eq!(dst.data()[(y * 8 + x) * 4], expected);
            }
        }
    }

    #[test]
    fn opposite_teeth_maintain_half_a_pitch_of_separation() {
        for step in -360..=360 {
            let bearing = -0.51;
            let [a, b] = mesh_angles(bearing, step as f32 * 0.037);
            let phase = (bearing - a) * 24. + (bearing + PI - b) * 14.;
            assert!((phase + PI).abs() < 0.0001);
        }
    }

    #[test]
    fn packed_filter_agrees_with_separate_channels() {
        for k in 0..=255 {
            let p = [k as u8, 255 - k as u8, 109, 255];
            let q = [1, 62, 254, 17];
            let result = mix(lanes(&p), lanes(&q), k);
            let px = ((result | (result >> 24)) as u32).to_le_bytes();
            for i in 0..4 {
                assert_eq!(
                    px[i] as u64,
                    (p[i] as u64 * (256 - k) + q[i] as u64 * k + 128) / 256
                );
            }
        }
    }

    #[test]
    fn meter_retains_the_last_window_even_across_block_boundaries() {
        let m = Meter::default();
        m.publish(true, 0.75, &[1.; 16], &[1.; 16]);
        assert!(m.gate.load(Ordering::Relaxed));
        assert_eq!(f32::from_bits(m.eg1.load(Ordering::Relaxed)), 0.75);
        assert_eq!(m.cursor.load(Ordering::Relaxed), 0);
        m.watch(true);
        let left: [f32; N + 4] = std::array::from_fn(|k| k as f32 * 2.);
        m.publish(false, 0., &left, &[0.; N + 4]);
        m.publish(false, 0., &[1.; 3], &[0.; 3]);
        let start = m.cursor.load(Ordering::Acquire) as usize;
        for i in 0..N {
            let sample = f32::from_bits(m.samples[(start + i) % N].load(Ordering::Relaxed));
            assert_eq!(sample, if i < N - 3 { (i + 7) as f32 } else { 0.5 });
        }
    }

    #[test]
    fn spectrum_tracks_frequency_and_decays_on_silence() {
        let mut m = Motion::default();
        for i in [3, 10, 14] {
            m.bands.fill(0.);
            let tone = std::array::from_fn(|j| {
                0.25 * (TAU * j as f32 * 2.0_f32.powf(i as f32 * 0.45) / N as f32).sin()
            });
            m.spectrum(&tone);
            let peak = m.bands[i];
            assert!(peak > 0.5);
            assert!(m.bands.iter().all(|&b| b <= peak));
            m.spectrum(&[0.; N]);
            assert!(m.bands[i] < peak);
        }
    }

    #[test]
    fn controls_and_patch_endpoints_survive_theme_roundtrip() {
        let mut p = PanelRenderer::new();
        let jack_ids: Vec<_> = p
            .manifest
            .jacks
            .iter()
            .map(|j| (j.id.clone(), j.out))
            .collect();
        assert_eq!(jack_ids.len(), 37);
        assert!(p.toggle_or_connect_jack(9, 3));
        let cords = p.cables.clone();
        for t in THEMES {
            p.set_theme(t.id);
            let pack = p.wave.clone().expect("installed panel");
            assert_eq!(pack.layout.controls.len(), 110);
            assert_eq!(pack.plate.height(), p.active_h());
            for (i, j) in p.manifest.jacks.iter().enumerate() {
                assert_eq!((&j.id, j.out), (&jack_ids[i].0, jack_ids[i].1));
                assert_eq!(p.hit_test(j.pos[0], j.pos[1]), Some(HitTarget::Jack(i)));
            }
            for (i, k) in p.manifest.knobs.iter().enumerate() {
                assert_eq!(p.hit_test(k.pos[0], k.pos[1]), Some(HitTarget::Knob(i)));
                let key = &pack.layout.controls[&k.id].sprite;
                assert_eq!(
                    pack.layout.sprites[key][1],
                    if key.ends_with("-det") { 4 } else { 49 }
                );
            }
            for cell in &pack.cells {
                for j in 0..160 {
                    for (x, y) in [(0, j), (159, j), (j, 0), (j, 159)] {
                        assert_eq!(cell.pixels[y * 160 + x] >> 48, 0, "{} {x},{y}", t.id);
                    }
                }
            }
            assert_eq!(p.cables, cords);
            p.set_theme("default");
            assert_eq!(p.active_h(), 2261);
            p.set_theme(t.id);
            assert!(Arc::ptr_eq(p.wave.as_ref().expect("reopened panel"), &pack));
        }
    }

    fn decodes() -> usize {
        DECODES.with(std::cell::Cell::get)
    }

    #[test]
    fn default_skin_decodes_no_wave4_theme() {
        let before = decodes();
        let mut p = PanelRenderer::new();
        p.set_theme("default");
        p.set_theme("no-such-skin");
        assert!(p.wave.is_none());
        assert_eq!(p.active_h(), 2261);
        assert_eq!(
            decodes(),
            before,
            "the stock skin must not decode Wave 4 art"
        );
    }

    #[test]
    fn editors_on_the_same_theme_share_one_decoded_copy() {
        let id = THEMES[1].id;
        let mut a = PanelRenderer::new();
        a.set_theme(id);
        let after_first = decodes();
        let mut b = PanelRenderer::new();
        b.set_theme(id);
        assert_eq!(decodes(), after_first, "second editor re-decoded");
        let (pa, pb) = (a.wave.as_ref().unwrap(), b.wave.as_ref().unwrap());
        assert!(Arc::ptr_eq(pa, pb));
        assert!(Arc::strong_count(pa) >= 2);
    }

    #[test]
    fn closing_the_last_holder_frees_the_decoded_art() {
        // A private copy of a theme, so no other test can hold its art.
        let theme = theme!("if20-ligne-claire", "LIGNE CLAIRE", [255, 125, 86]);
        let stock = PanelRenderer::new().face;
        let before = decodes();
        let first = theme.pack(&stock);
        let second = theme.pack(&stock);
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(decodes(), before + 1);
        let weak = Arc::downgrade(&first);
        drop(first);
        assert!(weak.upgrade().is_some(), "freed while still held");
        drop(second);
        assert!(weak.upgrade().is_none());
        assert!(theme.cache.lock().unwrap().upgrade().is_none());
        drop(theme.pack(&stock));
        assert_eq!(decodes(), before + 2, "a reopened editor decodes afresh");
    }
}
