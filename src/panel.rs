#![allow(
    dead_code,
    clippy::too_many_arguments,
    clippy::field_reassign_with_default,
    clippy::needless_range_loop,
    clippy::unnecessary_cast,
    clippy::new_without_default
)]
use serde::Deserialize;
use std::collections::HashMap;
use tiny_skia::{
    BlendMode, Color, FilterQuality, LineCap, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke,
    Transform,
};

// Embed the 0-degree flat-orthographic Blender Cycles VST pack into the plugin binary.
const MANIFEST_JSON: &str = include_str!("../vst-pack/manifest.json");
const FACE_PNG: &[u8] = include_bytes!("../vst-pack/face-3d.png");
const KNOB_LARGE_PNG: &[u8] = include_bytes!("../vst-pack/knob-large-atlas.png");
const KNOB_DETENT_PNG: &[u8] = include_bytes!("../vst-pack/knob-large-detent-atlas.png");
const KNOB_SMALL_PNG: &[u8] = include_bytes!("../vst-pack/knob-small-atlas.png");
const SWITCH_PNG: &[u8] = include_bytes!("../vst-pack/slide-switch-atlas.png");
const TRIG_PNG: &[u8] = include_bytes!("../vst-pack/trig-button-atlas.png");
const PLUGS_PNG: &[u8] = include_bytes!("../vst-pack/patch-plugs-atlas.png");

#[derive(Debug, Deserialize)]
pub struct Manifest {
    pub face: FaceSpec,
    pub sprites: HashMap<String, SpriteMeta>,
    pub knobs: Vec<KnobSpec>,
    pub switches: Vec<SwitchSpec>,
    pub jacks: Vec<JackSpec>,
    pub leds: Vec<LedSpec>,
    pub trig_sw: TrigSpec,
}

#[derive(Debug, Deserialize)]
pub struct FaceSpec {
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Deserialize)]
pub struct SpriteMeta {
    pub cell_w: Option<u32>,
    pub cell_h: Option<u32>,
    pub w: Option<u32>,
    pub h: Option<u32>,
    pub anchor: [f32; 2],
    pub cols: Option<u32>,
    pub frames: Option<u32>,
    pub colors: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
pub struct KnobSpec {
    pub id: String,
    pub name: String,
    pub sprite: String,
    pub pos: [f32; 2],
    pub hit_r: f32,
    pub det: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
pub struct SwitchSpec {
    pub id: String,
    pub name: String,
    pub pos: [f32; 2],
    pub hit_w: f32,
    pub hit_h: f32,
}

#[derive(Debug, Deserialize)]
pub struct JackSpec {
    pub id: String,
    pub name: String,
    pub pos: [f32; 2],
    pub hit_r: f32,
    pub out: bool,
}

#[derive(Debug, Deserialize)]
pub struct LedSpec {
    pub id: String,
    pub pos: [f32; 2],
    pub sprite: String,
}

#[derive(Debug, Deserialize)]
pub struct TrigSpec {
    pub pos: [f32; 2],
    pub hit_r: f32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cable {
    pub a: usize,
    pub b: usize,
    pub color_idx: usize,
}

#[derive(Clone, Copy, Debug)]
pub enum HitTarget {
    Knob(usize),
    Switch(usize),
    Trig,
    Jack(usize),
    ResizeGrip,
}

#[derive(Clone, Copy, Debug)]
pub enum LedColor {
    Red,
    Amber,
}

#[derive(Clone, Copy, Debug)]
pub struct LedLevels {
    pub on: f32,
    pub mg: f32,
    pub eg: f32,
    pub peak: f32,
    pub esptrig: f32,
}

impl Default for LedLevels {
    fn default() -> Self {
        Self {
            on: 0.72,
            mg: 0.0,
            eg: 0.0,
            peak: 0.0,
            esptrig: 0.0,
        }
    }
}

/// Face-space inclusive-exclusive bounding box `[x0, y0, x1, y1]`.
pub type FaceRect = [u32; 4];

pub struct PanelRenderer {
    pub manifest: Manifest,
    face: Pixmap,
    knob_large: Vec<Pixmap>,
    knob_detent: Vec<Pixmap>,
    knob_small: Vec<Pixmap>,
    /// Per-knob cached spatially-lit & angle-aligned interpolated Pixmap
    knob_cache: Vec<Option<(f32, Pixmap)>>,
    switches: Vec<Pixmap>,
    trig: Vec<Pixmap>,
    plugs: Vec<Pixmap>,
    pub frame: Pixmap,
    pub cables: Vec<Cable>,
    /// Real-time point-to-point cable currently being drawn: (origin_jack_idx, live_cursor_face_px)
    pub pending_jack: Option<(usize, [f32; 2])>,
    pub next_color_idx: usize,

    // Dirty-tracking state so idle/drag frames only touch changed tiles (<1ms at any window size)
    full_dirty: bool,
    prev_knobs: Vec<f32>,
    prev_switches: Vec<bool>,
    prev_trig: bool,
    prev_leds: [f32; 5],
    prev_cables: Vec<Cable>,
    prev_pending: Option<(usize, [i32; 2])>,
}

fn slice_atlas(sheet: &Pixmap, cell_w: u32, cell_h: u32, cols: u32, count: u32) -> Vec<Pixmap> {
    let mut out = Vec::with_capacity(count as usize);
    let sw = sheet.width() as usize;
    let cw = cell_w as usize;
    let ch = cell_h as usize;
    let src = sheet.data();
    for i in 0..count {
        let col = (i % cols) as usize;
        let row = (i / cols) as usize;
        let mut cell = Pixmap::new(cell_w, cell_h).expect("cell pixmap");
        let dst = cell.data_mut();
        for y in 0..ch {
            let s0 = ((row * ch + y) * sw + col * cw) * 4;
            let d0 = y * cw * 4;
            dst[d0..d0 + cw * 4].copy_from_slice(&src[s0..s0 + cw * 4]);
        }
        out.push(cell);
    }
    out
}

fn parse_hex_color(hx: &str) -> Color {
    let h = hx.trim_start_matches('#');
    let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(200);
    let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(80);
    let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(80);
    Color::from_rgba8(r, g, b, 255)
}

#[inline]
fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
fn linear_to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Studio light field multiplier matching `face-3d.png`'s top-left key softbox falloff
/// so right-side knobs (`VOLUME`, `ESP`) sit naturally in the same lighting as the steel plate.
#[inline]
fn studio_light_gain(pos: [f32; 2], face_w: f32, face_h: f32) -> f32 {
    let u = (pos[0] / face_w).clamp(0.0, 1.0);
    let v = (pos[1] / face_h).clamp(0.0, 1.0);
    1.03 - 0.14 * u - 0.02 * v
}

/// Catmull-Rom bicubic weight kernel for crisp, blur-free sub-degree knob rotation.
#[inline]
fn catmull_rom_weights(t: f32) -> [f32; 4] {
    let t2 = t * t;
    let t3 = t2 * t;
    [
        -0.5 * t + t2 - 0.5 * t3,
        1.0 - 2.5 * t2 + 1.5 * t3,
        0.5 * t + 2.0 * t2 - 1.5 * t3,
        -0.5 * t2 + 0.5 * t3,
    ]
}

#[inline]
fn sample_bicubic(src: &[u8], w: usize, h: usize, sx: f32, sy: f32) -> [f32; 4] {
    if sx < 1.0 || sy < 1.0 || sx >= (w - 2) as f32 || sy >= (h - 2) as f32 {
        return [0.0; 4];
    }
    let ix = sx.floor() as isize;
    let iy = sy.floor() as isize;
    let wx = catmull_rom_weights(sx - ix as f32);
    let wy = catmull_rom_weights(sy - iy as f32);

    let mut acc = [0.0_f32; 4];
    for j in 0..4 {
        let row = ((iy + j as isize - 1) as usize) * w;
        let ky = wy[j];
        let mut r = 0.0_f32;
        let mut g = 0.0_f32;
        let mut b = 0.0_f32;
        let mut a = 0.0_f32;
        for i in 0..4 {
            let p = (row + (ix + i as isize - 1) as usize) * 4;
            let kx = wx[i];
            r += src[p] as f32 * kx;
            g += src[p + 1] as f32 * kx;
            b += src[p + 2] as f32 * kx;
            a += src[p + 3] as f32 * kx;
        }
        acc[0] += r * ky;
        acc[1] += g * ky;
        acc[2] += b * ky;
        acc[3] += a * ky;
    }
    acc
}

/// Apply spatial studio lighting gain cleanly to a premultiplied RGBA knob sprite.
fn copy_lit_knob(src_pix: &Pixmap, light_gain: f32, dst: &mut Pixmap) {
    let s = src_pix.data();
    let d = dst.data_mut();
    if (light_gain - 1.0).abs() < 0.005 {
        d.copy_from_slice(s);
        return;
    }
    for (out, p) in d.chunks_exact_mut(4).zip(s.chunks_exact(4)) {
        let a = p[3];
        if a == 0 {
            out.copy_from_slice(&[0, 0, 0, 0]);
        } else {
            // Preserve premultiplied invariant (rgb <= a)
            let am = a as f32;
            out[0] = (p[0] as f32 * light_gain).clamp(0.0, am).round() as u8;
            out[1] = (p[1] as f32 * light_gain).clamp(0.0, am).round() as u8;
            out[2] = (p[2] as f32 * light_gain).clamp(0.0, am).round() as u8;
            out[3] = a;
        }
    }
}

/// Angle-aligned rotational frame interpolation with Catmull-Rom bicubic sharpness
/// and studio-matched spatial lighting.
pub fn blend_rotated_knob(
    f0: &Pixmap,
    f1: &Pixmap,
    t: f32,
    ax: f32,
    ay: f32,
    body_r: f32,
    dtheta_rad: f32,
    light_gain: f32,
    dst: &mut Pixmap,
) {
    let w = f0.width() as usize;
    let h = f0.height() as usize;
    let s0 = f0.data();
    let s1 = f1.data();
    let out = dst.data_mut();

    let a0 = t * dtheta_rad;
    let a1 = -(1.0 - t) * dtheta_rad;
    let (s_a0, c_a0) = a0.sin_cos();
    let (s_a1, c_a1) = a1.sin_cos();
    let w0 = 1.0 - t;
    let w1 = t;
    let r_rot_max = body_r + 2.2;
    let r_rot_max_sq = r_rot_max * r_rot_max;

    for y in 0..h {
        let dy = y as f32 - ay;
        let dy2 = dy * dy;
        let row = y * w * 4;
        for x in 0..w {
            let dx = x as f32 - ax;
            let r2 = dx * dx + dy2;
            let idx = row + x * 4;

            if r2 >= r_rot_max_sq {
                // Pure cast-shadow zone: unrotated in world space, smooth blend
                out[idx] = (s0[idx] as f32 * w0 + s1[idx] as f32 * w1).round() as u8;
                out[idx + 1] = (s0[idx + 1] as f32 * w0 + s1[idx + 1] as f32 * w1).round() as u8;
                out[idx + 2] = (s0[idx + 2] as f32 * w0 + s1[idx + 2] as f32 * w1).round() as u8;
                out[idx + 3] = (s0[idx + 3] as f32 * w0 + s1[idx + 3] as f32 * w1).round() as u8;
            } else {
                let sx0 = ax + dx * c_a0 + dy * s_a0;
                let sy0 = ay - dx * s_a0 + dy * c_a0;
                let sx1 = ax + dx * c_a1 + dy * s_a1;
                let sy1 = ay - dx * s_a1 + dy * c_a1;

                let p0 = sample_bicubic(s0, w, h, sx0, sy0);
                let p1 = sample_bicubic(s1, w, h, sx1, sy1);

                let r = r2.sqrt();
                let shadow_mix = smoothstep(body_r - 0.5, r_rot_max, r);
                let (rr, gg, bb, aa) = if shadow_mix <= 0.001 {
                    (
                        (p0[0] * w0 + p1[0] * w1) * light_gain,
                        (p0[1] * w0 + p1[1] * w1) * light_gain,
                        (p0[2] * w0 + p1[2] * w1) * light_gain,
                        p0[3] * w0 + p1[3] * w1,
                    )
                } else {
                    let bm = 1.0 - shadow_mix;
                    let rot_r = (p0[0] * w0 + p1[0] * w1) * light_gain;
                    let rot_g = (p0[1] * w0 + p1[1] * w1) * light_gain;
                    let rot_b = (p0[2] * w0 + p1[2] * w1) * light_gain;
                    let rot_a = p0[3] * w0 + p1[3] * w1;
                    let sh_r = s0[idx] as f32 * w0 + s1[idx] as f32 * w1;
                    let sh_g = s0[idx + 1] as f32 * w0 + s1[idx + 1] as f32 * w1;
                    let sh_b = s0[idx + 2] as f32 * w0 + s1[idx + 2] as f32 * w1;
                    let sh_a = s0[idx + 3] as f32 * w0 + s1[idx + 3] as f32 * w1;
                    (
                        rot_r * bm + sh_r * shadow_mix,
                        rot_g * bm + sh_g * shadow_mix,
                        rot_b * bm + sh_b * shadow_mix,
                        rot_a * bm + sh_a * shadow_mix,
                    )
                };
                let a_clamped = aa.clamp(0.0, 255.0);
                out[idx] = rr.clamp(0.0, a_clamped).round() as u8;
                out[idx + 1] = gg.clamp(0.0, a_clamped).round() as u8;
                out[idx + 2] = bb.clamp(0.0, a_clamped).round() as u8;
                out[idx + 3] = a_clamped.round() as u8;
            }
        }
    }
}

/// Physically-based multi-brightness 3mm epoxy-dome LED shader in linear light.
pub fn render_physical_led(
    pixmap: &mut Pixmap,
    cx: f32,
    cy: f32,
    color: LedColor,
    level: f32,
    scale: f32,
) {
    let b = level.clamp(0.0, 1.0);
    if b <= 0.004 {
        return;
    }

    let die_drive = b.powf(0.85);
    let dome_drive = b.powf(1.05);
    let spill_drive = b.powf(1.65);

    let (sat_rgb, mid_rgb, hot_rgb, spill_rgb) = match color {
        LedColor::Red => (
            [1.00_f32, 0.018, 0.004],
            [1.00_f32, 0.14, 0.018],
            [1.00_f32, 0.72, 0.42],
            [1.00_f32, 0.035, 0.008],
        ),
        LedColor::Amber => (
            [1.00_f32, 0.34, 0.008],
            [1.00_f32, 0.62, 0.06],
            [1.00_f32, 0.93, 0.64],
            [1.00_f32, 0.48, 0.03],
        ),
    };

    let w = pixmap.width() as i32;
    let h = pixmap.height() as i32;
    let max_r_base = 26.0 + 22.0 * b;
    let max_r = (max_r_base * scale).ceil() as i32;
    let x0 = ((cx.floor() as i32) - max_r).max(0);
    let x1 = ((cx.ceil() as i32) + max_r).min(w - 1);
    let y0 = ((cy.floor() as i32) - max_r).max(0);
    let y1 = ((cy.ceil() as i32) + max_r).min(h - 1);

    let data = pixmap.data_mut();
    let dome_r = 9.0_f32;
    let bezel_outer_r = 12.3_f32;
    let inv_scale = 1.0 / scale.max(0.25);

    for py in y0..=y1 {
        let dy = ((py as f32) + 0.5 - cy) * inv_scale;
        let row_off = (py as usize) * (w as usize) * 4;
        for px in x0..=x1 {
            let dx = ((px as f32) + 0.5 - cx) * inv_scale;
            let r = dx.hypot(dy);
            if r > max_r_base {
                continue;
            }

            let idx = row_off + (px as usize) * 4;
            let br = srgb_to_linear(data[idx] as f32 / 255.0);
            let bg = srgb_to_linear(data[idx + 1] as f32 / 255.0);
            let bb = srgb_to_linear(data[idx + 2] as f32 / 255.0);

            let mut er = 0.0_f32;
            let mut eg = 0.0_f32;
            let mut eb = 0.0_f32;

            let in_dome = 1.0 - smoothstep(dome_r - 1.1, dome_r + 0.5, r);
            if in_dome > 0.001 {
                let rn = (r / dome_r).min(1.0);
                let nz = (1.0 - rn * rn).max(0.0).sqrt();
                let die_r = (dx + 0.6).hypot(dy + 0.8);

                let body = (0.35 + 0.65 * nz.powf(0.55)) * dome_drive * 1.45;
                let rim_band = smoothstep(0.52, 0.84, rn) * (1.0 - smoothstep(0.86, 1.0, rn));
                let rim_dir =
                    0.55 + 0.45 * ((dx * 0.5 + dy * 0.866) / (r.max(0.5))).clamp(-0.4, 1.0);
                let rim = rim_band * rim_dir * dome_drive * 0.72;

                let die_core =
                    (-die_r * die_r / (2.0 * (2.35 + 1.25 * b).powi(2))).exp() * die_drive;
                let hot = smoothstep(0.32, 1.0, b)
                    * (-die_r * die_r / (2.0 * (1.55 + 0.75 * b).powi(2))).exp();

                er += in_dome
                    * (sat_rgb[0] * (body + rim)
                        + mid_rgb[0] * die_core * 1.35
                        + hot_rgb[0] * hot * 1.55);
                eg += in_dome
                    * (sat_rgb[1] * (body + rim)
                        + mid_rgb[1] * die_core * 1.35
                        + hot_rgb[1] * hot * 1.55);
                eb += in_dome
                    * (sat_rgb[2] * (body + rim)
                        + mid_rgb[2] * die_core * 1.35
                        + hot_rgb[2] * hot * 1.55);
            }

            let bezel_lip = smoothstep(dome_r - 0.4, dome_r + 0.6, r)
                * (1.0 - smoothstep(dome_r + 0.7, dome_r + 2.2, r));
            if bezel_lip > 0.001 {
                let lip_amt = bezel_lip * spill_drive * 0.24;
                er += sat_rgb[0] * lip_amt;
                eg += sat_rgb[1] * lip_amt;
                eb += sat_rgb[2] * lip_amt;
            }

            let outside_bezel = smoothstep(bezel_outer_r - 1.6, bezel_outer_r + 1.4, r);
            if outside_bezel > 0.001 && spill_drive > 0.005 {
                let d_panel = (r - dome_r).max(0.0);
                let sigma = 7.5 + 4.5 * b;
                let inv_sq = 1.0 / (1.0 + (d_panel / sigma).powf(2.25));
                let outer_cut = 1.0 - smoothstep(max_r_base * 0.62, max_r_base, r);
                let surf_luma = (0.2126 * br + 0.7152 * bg + 0.0722 * bb).clamp(0.02, 0.55);
                let tex_mod = 0.72 + 0.65 * surf_luma;
                let spill = outside_bezel * inv_sq * outer_cut * spill_drive * 0.42 * tex_mod;
                er += spill_rgb[0] * spill;
                eg += spill_rgb[1] * spill;
                eb += spill_rgb[2] * spill;
            }

            let high_bloom = smoothstep(0.58, 1.0, b);
            if high_bloom > 0.001 {
                let glare = (-r * r / (2.0 * (8.2 + 3.0 * b).powi(2))).exp() * high_bloom * 0.16;
                er += sat_rgb[0] * glare;
                eg += sat_rgb[1] * glare;
                eb += sat_rgb[2] * glare;
            }

            let mut lr = br + er;
            let mut lg = bg + eg;
            let mut lb = bb + eb;
            let peak = lr.max(lg).max(lb);
            if peak > 0.85 {
                let mapped = 0.85 + (peak - 0.85) / (1.0 + (peak - 0.85) * 1.4);
                let scale_p = mapped / peak;
                lr *= scale_p;
                lg *= scale_p;
                lb *= scale_p;
                let sat_lift = ((peak - 1.15) * 0.14).clamp(0.0, 0.35);
                lr = lr + (mapped - lr) * sat_lift;
                lg = lg + (mapped - lg) * sat_lift;
                lb = lb + (mapped - lb) * sat_lift;
            }

            data[idx] = (linear_to_srgb(lr) * 255.0).round().clamp(0.0, 255.0) as u8;
            data[idx + 1] = (linear_to_srgb(lg) * 255.0).round().clamp(0.0, 255.0) as u8;
            data[idx + 2] = (linear_to_srgb(lb) * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
}

#[inline]
fn rects_intersect(a: FaceRect, b: FaceRect) -> bool {
    a[0] < b[2] && a[2] > b[0] && a[1] < b[3] && a[3] > b[1]
}

fn clamp_rect(x0: i32, y0: i32, x1: i32, y1: i32, fw: u32, fh: u32) -> FaceRect {
    [
        x0.max(0).min(fw as i32) as u32,
        y0.max(0).min(fh as i32) as u32,
        x1.max(0).min(fw as i32) as u32,
        y1.max(0).min(fh as i32) as u32,
    ]
}

impl PanelRenderer {
    pub fn new() -> Self {
        let manifest: Manifest = serde_json::from_str(MANIFEST_JSON).expect("manifest.json");
        let face = Pixmap::decode_png(FACE_PNG).expect("face-3d.png");

        let kl_meta = &manifest.sprites["knob_large"];
        let kd_meta = &manifest.sprites["knob_large_detent"];
        let ks_meta = &manifest.sprites["knob_small"];
        let sw_meta = &manifest.sprites["slide_switch"];
        let tr_meta = &manifest.sprites["trig_button"];
        let pl_meta = &manifest.sprites["patch_plugs"];

        let knob_large = slice_atlas(
            &Pixmap::decode_png(KNOB_LARGE_PNG).expect("knob-large"),
            kl_meta.cell_w.unwrap(),
            kl_meta.cell_h.unwrap(),
            kl_meta.cols.unwrap(),
            kl_meta.frames.unwrap(),
        );
        let knob_detent = slice_atlas(
            &Pixmap::decode_png(KNOB_DETENT_PNG).expect("knob-detent"),
            kd_meta.cell_w.unwrap(),
            kd_meta.cell_h.unwrap(),
            kd_meta.cols.unwrap(),
            kd_meta.frames.unwrap(),
        );
        let knob_small = slice_atlas(
            &Pixmap::decode_png(KNOB_SMALL_PNG).expect("knob-small"),
            ks_meta.cell_w.unwrap(),
            ks_meta.cell_h.unwrap(),
            ks_meta.cols.unwrap(),
            ks_meta.frames.unwrap(),
        );
        let switches = slice_atlas(
            &Pixmap::decode_png(SWITCH_PNG).expect("switches"),
            sw_meta.cell_w.unwrap(),
            sw_meta.cell_h.unwrap(),
            sw_meta.cols.unwrap(),
            sw_meta.frames.unwrap(),
        );
        let trig = slice_atlas(
            &Pixmap::decode_png(TRIG_PNG).expect("trig"),
            tr_meta.cell_w.unwrap(),
            tr_meta.cell_h.unwrap(),
            tr_meta.cols.unwrap(),
            tr_meta.frames.unwrap(),
        );
        let plugs = slice_atlas(
            &Pixmap::decode_png(PLUGS_PNG).expect("plugs"),
            pl_meta.cell_w.unwrap(),
            pl_meta.cell_h.unwrap(),
            pl_meta.cols.unwrap(),
            pl_meta.cols.unwrap(),
        );
        let frame = Pixmap::new(manifest.face.w, manifest.face.h).expect("frame pixmap");
        let knob_count = manifest.knobs.len();
        let sw_count = manifest.switches.len();

        Self {
            manifest,
            face,
            knob_large,
            knob_detent,
            knob_small,
            knob_cache: vec![None; knob_count],
            switches,
            trig,
            plugs,
            frame,
            cables: Vec::new(),
            pending_jack: None,
            next_color_idx: 0,
            full_dirty: true,
            prev_knobs: vec![-1.0; knob_count],
            prev_switches: vec![false; sw_count],
            prev_trig: false,
            prev_leds: [-1.0; 5],
            prev_cables: Vec::new(),
            prev_pending: None,
        }
    }

    pub fn invalidate_all(&mut self) {
        self.full_dirty = true;
    }

    #[inline]
    fn scale_k(&self) -> f32 {
        self.manifest.face.w as f32 / 2400.0
    }

    pub fn hit_test(&self, fx: f32, fy: f32) -> Option<HitTarget> {
        let fw = self.manifest.face.w as f32;
        let fh = self.manifest.face.h as f32;
        let grip_sz = 44.0 * self.scale_k();
        if fx >= fw - grip_sz && fy >= fh - grip_sz {
            return Some(HitTarget::ResizeGrip);
        }
        for (i, k) in self.manifest.knobs.iter().enumerate() {
            if (fx - k.pos[0]).hypot(fy - k.pos[1]) <= k.hit_r {
                return Some(HitTarget::Knob(i));
            }
        }
        for (i, sw) in self.manifest.switches.iter().enumerate() {
            if (fx - sw.pos[0]).abs() <= sw.hit_w * 0.5 && (fy - sw.pos[1]).abs() <= sw.hit_h * 0.5
            {
                return Some(HitTarget::Switch(i));
            }
        }
        if (fx - self.manifest.trig_sw.pos[0]).hypot(fy - self.manifest.trig_sw.pos[1])
            <= self.manifest.trig_sw.hit_r
        {
            return Some(HitTarget::Trig);
        }
        for (i, j) in self.manifest.jacks.iter().enumerate() {
            if (fx - j.pos[0]).hypot(fy - j.pos[1]) <= j.hit_r {
                return Some(HitTarget::Jack(i));
            }
        }
        None
    }

    pub fn plug_color_count(&self) -> usize {
        self.plugs.len().max(1)
    }

    pub fn is_jack_occupied(&self, idx: usize) -> bool {
        self.cables.iter().any(|c| c.a == idx || c.b == idx)
    }

    pub fn can_connect(&self, from: usize, to: usize) -> bool {
        if from == to {
            return false;
        }
        let ja = &self.manifest.jacks[from];
        let jb = &self.manifest.jacks[to];
        if ja.id == "phones" || jb.id == "phones" || ja.out == jb.out {
            return false;
        }
        !self.is_jack_occupied(from) && !self.is_jack_occupied(to)
    }

    pub fn toggle_or_connect_jack(&mut self, from: usize, to: usize) -> bool {
        if !self.can_connect(from, to) {
            return false;
        }
        let color_idx = self.next_color_idx % self.plugs.len();
        self.next_color_idx = self.next_color_idx.wrapping_add(1);
        self.cables.push(Cable {
            a: from,
            b: to,
            color_idx,
        });
        true
    }

    pub fn unplug_jack(&mut self, idx: usize) -> bool {
        let before = self.cables.len();
        self.cables.retain(|c| c.a != idx && c.b != idx);
        self.cables.len() != before
    }

    fn knob_rect(&self, idx: usize) -> FaceRect {
        let k = &self.manifest.knobs[idx];
        let fw = self.manifest.face.w;
        let fh = self.manifest.face.h;
        let meta = &self.manifest.sprites[&k.sprite];
        let x0 = (k.pos[0] - meta.anchor[0]).round() as i32;
        let y0 = (k.pos[1] - meta.anchor[1]).round() as i32;
        clamp_rect(
            x0,
            y0,
            x0 + meta.cell_w.unwrap() as i32,
            y0 + meta.cell_h.unwrap() as i32,
            fw,
            fh,
        )
    }

    fn switch_rect(&self, idx: usize) -> FaceRect {
        let sw = &self.manifest.switches[idx];
        let meta = &self.manifest.sprites["slide_switch"];
        let x0 = (sw.pos[0] - meta.anchor[0]).round() as i32;
        let y0 = (sw.pos[1] - meta.anchor[1]).round() as i32;
        clamp_rect(
            x0,
            y0,
            x0 + meta.cell_w.unwrap() as i32,
            y0 + meta.cell_h.unwrap() as i32,
            self.manifest.face.w,
            self.manifest.face.h,
        )
    }

    fn trig_rect(&self) -> FaceRect {
        let meta = &self.manifest.sprites["trig_button"];
        let x0 = (self.manifest.trig_sw.pos[0] - meta.anchor[0]).round() as i32;
        let y0 = (self.manifest.trig_sw.pos[1] - meta.anchor[1]).round() as i32;
        clamp_rect(
            x0,
            y0,
            x0 + meta.cell_w.unwrap() as i32,
            y0 + meta.cell_h.unwrap() as i32,
            self.manifest.face.w,
            self.manifest.face.h,
        )
    }

    fn led_rect(&self, idx: usize) -> FaceRect {
        let l = &self.manifest.leds[idx];
        let r = (50.0 * self.scale_k()).ceil() as i32;
        clamp_rect(
            l.pos[0].round() as i32 - r,
            l.pos[1].round() as i32 - r,
            l.pos[0].round() as i32 + r,
            l.pos[1].round() as i32 + r,
            self.manifest.face.w,
            self.manifest.face.h,
        )
    }

    /// Full frame render (convenience wrapper used by offline benchmarks/tests).
    pub fn render(&mut self, get_norm: impl Fn(&str) -> f32, trig_down: bool, leds: LedLevels) {
        self.full_dirty = true;
        let _ = self.render_dirty(get_norm, trig_down, leds);
    }

    /// Incremental dirty-rect render: updates ONLY changed regions of `self.frame` and
    /// returns the exact dirty face-space rectangles (empty if nothing changed!).
    pub fn render_dirty(
        &mut self,
        get_norm: impl Fn(&str) -> f32,
        trig_down: bool,
        leds: LedLevels,
    ) -> Vec<FaceRect> {
        let fw = self.manifest.face.w;
        let fh = self.manifest.face.h;
        let sk = self.scale_k();
        let patchbay_x = (1380.0 * sk).floor() as u32;

        let cur_knobs: Vec<f32> = self
            .manifest
            .knobs
            .iter()
            .map(|k| get_norm(&k.id).clamp(0.0, 1.0))
            .collect();
        let cur_switches: Vec<bool> = self
            .manifest
            .switches
            .iter()
            .map(|sw| get_norm(&sw.id) >= 0.5)
            .collect();
        let cur_leds = [
            leds.on.clamp(0.0, 1.0),
            leds.mg.clamp(0.0, 1.0),
            leds.eg
                .max(if trig_down { 0.95 } else { 0.0 })
                .clamp(0.0, 1.0),
            leds.peak.clamp(0.0, 1.0),
            leds.esptrig.clamp(0.0, 1.0),
        ];
        let cur_pending = self
            .pending_jack
            .map(|(j, p)| (j, [p[0].round() as i32, p[1].round() as i32]));

        let mut dirty: Vec<FaceRect> = Vec::new();
        let patchbay_changed = self.cables != self.prev_cables || cur_pending != self.prev_pending;

        if self.full_dirty {
            dirty.push([0, 0, fw, fh]);
        } else {
            for (i, &v) in cur_knobs.iter().enumerate() {
                if (v - self.prev_knobs[i]).abs() > 1e-4 {
                    dirty.push(self.knob_rect(i));
                }
            }
            for (i, &s) in cur_switches.iter().enumerate() {
                if s != self.prev_switches[i] {
                    dirty.push(self.switch_rect(i));
                }
            }
            if trig_down != self.prev_trig {
                dirty.push(self.trig_rect());
            }
            for i in 0..5.min(self.manifest.leds.len()) {
                if (cur_leds[i] - self.prev_leds[i]).abs() > 0.008 {
                    dirty.push(self.led_rect(i));
                }
            }
            if patchbay_changed {
                // Redraw patchbay half cleanly whenever cables or live-drag cursor move
                dirty.push([patchbay_x, 0, fw, fh]);
            }
        }

        if dirty.is_empty() {
            return dirty;
        }

        // Record latest state
        self.full_dirty = false;
        self.prev_knobs.copy_from_slice(&cur_knobs);
        self.prev_switches.copy_from_slice(&cur_switches);
        self.prev_trig = trig_down;
        self.prev_leds = cur_leds;
        if patchbay_changed {
            self.prev_cables = self.cables.clone();
            self.prev_pending = cur_pending;
        }

        // If full frame dirty, simplify to single rect
        let is_full = dirty.len() == 1 && dirty[0] == [0, 0, fw, fh];

        // 1. Restore static base plate ONLY inside dirty rects!
        if is_full {
            self.frame.data_mut().copy_from_slice(self.face.data());
        } else {
            let src = self.face.data();
            let dst = self.frame.data_mut();
            let stride = fw as usize * 4;
            for r in &dirty {
                let x0 = r[0] as usize * 4;
                let x1 = r[2] as usize * 4;
                for y in r[1] as usize..r[3] as usize {
                    let row = y * stride;
                    dst[row + x0..row + x1].copy_from_slice(&src[row + x0..row + x1]);
                }
            }
        }

        // Helper: check if an element rect overlaps any dirty rect
        let touches_dirty =
            |r: FaceRect| -> bool { is_full || dirty.iter().any(|&d| rects_intersect(r, d)) };

        let over = PixmapPaint {
            opacity: 1.0,
            blend_mode: BlendMode::SourceOver,
            quality: FilterQuality::Nearest,
        };

        // 2. Slide switches overlapping dirty rects
        let sw_anc = self.manifest.sprites["slide_switch"].anchor;
        for (i, sw) in self.manifest.switches.iter().enumerate() {
            if !touches_dirty(self.switch_rect(i)) {
                continue;
            }
            let idx = usize::from(cur_switches[i]);
            self.frame.draw_pixmap(
                (sw.pos[0] - sw_anc[0]).round() as i32,
                (sw.pos[1] - sw_anc[1]).round() as i32,
                self.switches[idx].as_ref(),
                &over,
                Transform::identity(),
                None,
            );
        }

        // 3. TRIG SW button
        if touches_dirty(self.trig_rect()) {
            let tr_anc = self.manifest.sprites["trig_button"].anchor;
            self.frame.draw_pixmap(
                (self.manifest.trig_sw.pos[0] - tr_anc[0]).round() as i32,
                (self.manifest.trig_sw.pos[1] - tr_anc[1]).round() as i32,
                self.trig[usize::from(trig_down)].as_ref(),
                &over,
                Transform::identity(),
                None,
            );
        }

        // 4. Knobs overlapping dirty rects (with cached bicubic angle-aligned interpolation + studio lighting)
        const CONTINUOUS_SWEEP_RAD: f32 = 300.0 * std::f32::consts::PI / 180.0;
        let large_anc = self.manifest.sprites["knob_large"].anchor;
        let detent_anc = self.manifest.sprites["knob_large_detent"].anchor;
        let small_anc = self.manifest.sprites["knob_small"].anchor;
        let fw_f = fw as f32;
        let fh_f = fh as f32;

        for (ki, k) in self.manifest.knobs.iter().enumerate() {
            if !touches_dirty(self.knob_rect(ki)) {
                continue;
            }
            let v = cur_knobs[ki];
            let light_gain = studio_light_gain(k.pos, fw_f, fh_f);

            if k.sprite == "knob_large_detent" {
                let n = self.knob_detent.len();
                let idx = ((v * (n - 1) as f32).round() as usize).min(n - 1);
                let key = idx as f32;
                let need_update = match &self.knob_cache[ki] {
                    Some((cv, _)) => (*cv - key).abs() > 0.1,
                    None => true,
                };
                if need_update {
                    let src_p = &self.knob_detent[idx];
                    let mut buf = self.knob_cache[ki]
                        .take()
                        .map(|(_, p)| p)
                        .unwrap_or_else(|| Pixmap::new(src_p.width(), src_p.height()).unwrap());
                    copy_lit_knob(src_p, light_gain, &mut buf);
                    self.knob_cache[ki] = Some((key, buf));
                }
                if let Some((_, ref pix)) = self.knob_cache[ki] {
                    self.frame.draw_pixmap(
                        (k.pos[0] - detent_anc[0]).round() as i32,
                        (k.pos[1] - detent_anc[1]).round() as i32,
                        pix.as_ref(),
                        &over,
                        Transform::identity(),
                        None,
                    );
                }
                continue;
            }

            let (frames, anc, body_r) = if k.sprite == "knob_large" {
                (&self.knob_large, large_anc, 48.1_f32 * sk)
            } else {
                (&self.knob_small, small_anc, 37.2_f32 * sk)
            };
            let n = frames.len();
            let fpos = v * (n - 1) as f32;
            let i0 = (fpos.floor() as usize).min(n - 1);
            let i1 = (i0 + 1).min(n - 1);
            let t = (fpos - i0 as f32).clamp(0.0, 1.0);

            let need_update = match &self.knob_cache[ki] {
                Some((cached_v, _)) => (cached_v - v).abs() > 1e-4,
                None => true,
            };
            if need_update {
                let cw = frames[0].width();
                let ch = frames[0].height();
                let mut buf = self.knob_cache[ki]
                    .take()
                    .map(|(_, p)| p)
                    .unwrap_or_else(|| Pixmap::new(cw, ch).expect("knob interp buf"));
                if i0 == i1 || t < 0.004 {
                    copy_lit_knob(&frames[i0], light_gain, &mut buf);
                } else if t > 0.996 {
                    copy_lit_knob(&frames[i1], light_gain, &mut buf);
                } else {
                    let dtheta = CONTINUOUS_SWEEP_RAD / (n - 1) as f32;
                    blend_rotated_knob(
                        &frames[i0],
                        &frames[i1],
                        t,
                        anc[0],
                        anc[1],
                        body_r,
                        dtheta,
                        light_gain,
                        &mut buf,
                    );
                }
                self.knob_cache[ki] = Some((v, buf));
            }
            if let Some((_, ref pix)) = self.knob_cache[ki] {
                self.frame.draw_pixmap(
                    (k.pos[0] - anc[0]).round() as i32,
                    (k.pos[1] - anc[1]).round() as i32,
                    pix.as_ref(),
                    &over,
                    Transform::identity(),
                    None,
                );
            }
        }

        // 5. Physically-based multi-brightness LEDs overlapping dirty rects
        for (i, l) in self.manifest.leds.iter().enumerate() {
            if !touches_dirty(self.led_rect(i)) {
                continue;
            }
            let (color, level) = match l.id.as_str() {
                "on" => (LedColor::Amber, cur_leds[0]),
                "mg" => (LedColor::Red, cur_leds[1]),
                "eg" => (LedColor::Red, cur_leds[2]),
                "peak" => (LedColor::Red, cur_leds[3]),
                "esptrig" => (LedColor::Red, cur_leds[4]),
                _ => (LedColor::Red, 0.0),
            };
            render_physical_led(&mut self.frame, l.pos[0], l.pos[1], color, level, sk);
        }

        // 6. Patchbay cables & live point-to-point cable (only if patchbay is touched)
        let patchbay_rect = [patchbay_x, 0, fw, fh];
        if touches_dirty(patchbay_rect) && (!self.cables.is_empty() || self.pending_jack.is_some())
        {
            let pl_anc = self.manifest.sprites["patch_plugs"].anchor;
            let colors = self.manifest.sprites["patch_plugs"]
                .colors
                .as_deref()
                .unwrap_or(&[]);
            for c in &self.cables {
                let pa = self.manifest.jacks[c.a].pos;
                let pb = self.manifest.jacks[c.b].pos;
                let plug = &self.plugs[c.color_idx % self.plugs.len()];
                self.frame.draw_pixmap(
                    (pa[0] - pl_anc[0]).round() as i32,
                    (pa[1] - pl_anc[1]).round() as i32,
                    plug.as_ref(),
                    &over,
                    Transform::identity(),
                    None,
                );
                self.frame.draw_pixmap(
                    (pb[0] - pl_anc[0]).round() as i32,
                    (pb[1] - pl_anc[1]).round() as i32,
                    plug.as_ref(),
                    &over,
                    Transform::identity(),
                    None,
                );
                let col = colors
                    .get(c.color_idx % colors.len().max(1))
                    .map(|s| parse_hex_color(s))
                    .unwrap_or_else(|| Color::from_rgba8(217, 56, 46, 255));
                draw_cable(&mut self.frame, pa, pb, col, 1.0, sk);
            }

            if let Some((from, cursor_pt)) = self.pending_jack {
                let pa = self.manifest.jacks[from].pos;
                let color_idx = self.next_color_idx % self.plugs.len();
                let col = colors
                    .get(color_idx % colors.len().max(1))
                    .map(|s| parse_hex_color(s))
                    .unwrap_or_else(|| Color::from_rgba8(217, 56, 46, 255));

                let snapped_to = match self.hit_test(cursor_pt[0], cursor_pt[1]) {
                    Some(HitTarget::Jack(to)) if self.can_connect(from, to) => Some(to),
                    _ => None,
                };

                for (i, j) in self.manifest.jacks.iter().enumerate() {
                    if self.can_connect(from, i) {
                        draw_jack_ring(&mut self.frame, j.pos, snapped_to == Some(i), col, sk);
                    }
                }

                let plug = &self.plugs[color_idx];
                self.frame.draw_pixmap(
                    (pa[0] - pl_anc[0]).round() as i32,
                    (pa[1] - pl_anc[1]).round() as i32,
                    plug.as_ref(),
                    &over,
                    Transform::identity(),
                    None,
                );

                let end_pt = if let Some(to) = snapped_to {
                    let pb = self.manifest.jacks[to].pos;
                    self.frame.draw_pixmap(
                        (pb[0] - pl_anc[0]).round() as i32,
                        (pb[1] - pl_anc[1]).round() as i32,
                        plug.as_ref(),
                        &over,
                        Transform::identity(),
                        None,
                    );
                    pb
                } else {
                    cursor_pt
                };

                draw_cable(
                    &mut self.frame,
                    pa,
                    end_pt,
                    col,
                    if snapped_to.is_some() { 0.96 } else { 0.86 },
                    sk,
                );
            }
        }

        // 7. Bottom-right machined resize grip
        let g_pad = (48.0 * sk).ceil() as u32;
        if touches_dirty([fw.saturating_sub(g_pad), fh.saturating_sub(g_pad), fw, fh]) {
            draw_resize_grip(&mut self.frame, sk);
        }

        dirty
    }

    /// Blit ONLY the dirty face-space rects directly into the `softbuffer` destination `u32` buffer
    /// (with fast inline bilinear scaling when `dst_w != 2400`) and return the scaled pixel damage rects!
    pub fn blit_dirty_to_u32(
        &self,
        dirty: &[FaceRect],
        dst: &mut [u32],
        dst_w: u32,
        dst_h: u32,
    ) -> Vec<[u32; 4]> {
        let sw = self.frame.width() as usize;
        let sh = self.frame.height() as usize;
        let dw = dst_w as usize;
        let dh = dst_h as usize;
        if dw == 0 || dh == 0 || dst.len() < dw * dh {
            return Vec::new();
        }
        let src = self.frame.data();
        let mut out_rects = Vec::with_capacity(dirty.len());

        if dw == sw && dh == sh {
            // Fast 1:1 copy for exact 2400x778 physical size
            for &r in dirty {
                let x0 = (r[0] as usize).min(dw);
                let y0 = (r[1] as usize).min(dh);
                let x1 = (r[2] as usize).min(dw);
                let y1 = (r[3] as usize).min(dh);
                if x1 <= x0 || y1 <= y0 {
                    continue;
                }
                for y in y0..y1 {
                    let s_row = y * sw;
                    let d_row = y * dw;
                    for x in x0..x1 {
                        let p = (s_row + x) * 4;
                        dst[d_row + x] = 0xff00_0000
                            | (u32::from(src[p]) << 16)
                            | (u32::from(src[p + 1]) << 8)
                            | u32::from(src[p + 2]);
                    }
                }
                out_rects.push([x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32]);
            }
            return out_rects;
        }

        // Fixed-point 16.16 bilinear scaler operating strictly on dirty tiles!
        let sx_scale = sw as f64 / dw as f64;
        let sy_scale = sh as f64 / dh as f64;
        let inv_sx = dw as f64 / sw as f64;
        let inv_sy = dh as f64 / sh as f64;
        let max_sx = (sw - 2) as usize;
        let max_sy = (sh - 2) as usize;

        for &r in dirty {
            let dx0 = ((r[0] as f64 * inv_sx).floor() as usize).saturating_sub(1);
            let dy0 = ((r[1] as f64 * inv_sy).floor() as usize).saturating_sub(1);
            let dx1 = ((r[2] as f64 * inv_sx).ceil() as usize + 1).min(dw);
            let dy1 = ((r[3] as f64 * inv_sy).ceil() as usize + 1).min(dh);
            if dx1 <= dx0 || dy1 <= dy0 {
                continue;
            }

            // Precompute horizontal source offsets & weights for this rect width
            let rw = dx1 - dx0;
            let mut x_idx = Vec::with_capacity(rw);
            let mut x_frac = Vec::with_capacity(rw);
            for dx in dx0..dx1 {
                let fx = ((dx as f64 + 0.5) * sx_scale - 0.5).clamp(0.0, (sw - 1) as f64);
                let ix = (fx.floor() as usize).min(max_sx);
                let wx = ((fx - ix as f64) * 256.0).round() as u32;
                x_idx.push(ix);
                x_frac.push(wx);
            }

            for dy in dy0..dy1 {
                let fy = ((dy as f64 + 0.5) * sy_scale - 0.5).clamp(0.0, (sh - 1) as f64);
                let iy = (fy.floor() as usize).min(max_sy);
                let wy = ((fy - iy as f64) * 256.0).round() as u32;
                let iwy = 256 - wy;

                let s_row0 = iy * sw;
                let s_row1 = (iy + 1) * sw;
                let d_row = dy * dw + dx0;

                for k in 0..rw {
                    let ix = x_idx[k];
                    let wx = x_frac[k];
                    let iwx = 256 - wx;

                    let p00 = (s_row0 + ix) * 4;
                    let p10 = p00 + 4;
                    let p01 = (s_row1 + ix) * 4;
                    let p11 = p01 + 4;

                    let w00 = iwx * iwy;
                    let w10 = wx * iwy;
                    let w01 = iwx * wy;
                    let w11 = wx * wy;

                    let rr = (u32::from(src[p00]) * w00
                        + u32::from(src[p10]) * w10
                        + u32::from(src[p01]) * w01
                        + u32::from(src[p11]) * w11
                        + 32768)
                        >> 16;
                    let gg = (u32::from(src[p00 + 1]) * w00
                        + u32::from(src[p10 + 1]) * w10
                        + u32::from(src[p01 + 1]) * w01
                        + u32::from(src[p11 + 1]) * w11
                        + 32768)
                        >> 16;
                    let bb = (u32::from(src[p00 + 2]) * w00
                        + u32::from(src[p10 + 2]) * w10
                        + u32::from(src[p01 + 2]) * w01
                        + u32::from(src[p11 + 2]) * w11
                        + 32768)
                        >> 16;

                    dst[d_row + k] = 0xff00_0000 | (rr << 16) | (gg << 8) | bb;
                }
            }
            out_rects.push([
                dx0 as u32,
                dy0 as u32,
                (dx1 - dx0) as u32,
                (dy1 - dy0) as u32,
            ]);
        }

        out_rects
    }
}

fn draw_resize_grip(pixmap: &mut Pixmap, s: f32) {
    let w = pixmap.width() as f32;
    let h = pixmap.height() as f32;
    let mut stroke = Stroke {
        width: 2.2 * s,
        line_cap: LineCap::Round,
        ..Stroke::default()
    };
    for &offset in &[10.0_f32, 18.0, 26.0] {
        let o = offset * s;
        let mut pb = PathBuilder::new();
        pb.move_to(w - o - 3.0 * s, h - 5.0 * s);
        pb.line_to(w - 5.0 * s, h - o - 3.0 * s);
        if let Some(path) = pb.finish() {
            let mut paint = Paint::default();
            paint.anti_alias = true;
            paint.set_color(Color::from_rgba(0.0, 0.0, 0.0, 0.55).unwrap());
            pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
        let mut pb = PathBuilder::new();
        pb.move_to(w - o - 4.2 * s, h - 6.2 * s);
        pb.line_to(w - 6.2 * s, h - o - 4.2 * s);
        if let Some(path) = pb.finish() {
            let mut paint = Paint::default();
            paint.anti_alias = true;
            paint.set_color(Color::from_rgba(0.84, 0.86, 0.90, 0.42).unwrap());
            stroke.width = 1.6 * s;
            pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
            stroke.width = 2.2 * s;
        }
    }
}

fn draw_jack_ring(pixmap: &mut Pixmap, pos: [f32; 2], hovered: bool, col: Color, s: f32) {
    let mut pb = PathBuilder::new();
    let r = (if hovered { 25.0 } else { 22.0 }) * s;
    pb.push_circle(pos[0], pos[1], r);
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        if hovered {
            paint.set_color(Color::from_rgba(col.red(), col.green(), col.blue(), 0.92).unwrap());
        } else {
            paint.set_color(Color::from_rgba(1.0, 0.86, 0.56, 0.34).unwrap());
        }
        let stroke = Stroke {
            width: (if hovered { 3.5 } else { 2.0 }) * s,
            ..Stroke::default()
        };
        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}

fn draw_cable(pixmap: &mut Pixmap, a: [f32; 2], b: [f32; 2], col: Color, alpha: f32, s: f32) {
    let dist = (b[0] - a[0]).hypot(b[1] - a[1]);
    let sag = (38.0 * s + dist * 0.32).min(205.0 * s);
    let mx = (a[0] + b[0]) * 0.5;
    let my = (a[1] + b[1]) * 0.5 + sag;

    let mut stroke = Stroke {
        width: 16.0 * s,
        line_cap: LineCap::Round,
        ..Stroke::default()
    };

    let mut pb = PathBuilder::new();
    pb.move_to(a[0] + 9.0 * s, a[1] + 13.0 * s);
    pb.quad_to(
        mx + 14.0 * s,
        my + 19.0 * s,
        b[0] + 9.0 * s,
        b[1] + 13.0 * s,
    );
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba(0.0, 0.0, 0.0, 0.28 * alpha).unwrap());
        paint.anti_alias = true;
        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }

    stroke.width = 13.0 * s;
    let mut pb = PathBuilder::new();
    pb.move_to(a[0], a[1]);
    pb.quad_to(mx, my, b[0], b[1]);
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(
            Color::from_rgba(
                col.red() * 0.52,
                col.green() * 0.52,
                col.blue() * 0.52,
                alpha,
            )
            .unwrap(),
        );
        paint.anti_alias = true;
        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }

    stroke.width = 10.6 * s;
    let mut pb = PathBuilder::new();
    pb.move_to(a[0], a[1]);
    pb.quad_to(mx, my, b[0], b[1]);
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba(col.red(), col.green(), col.blue(), alpha).unwrap());
        paint.anti_alias = true;
        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }

    stroke.width = 2.8 * s;
    let mut pb = PathBuilder::new();
    pb.move_to(a[0] - 1.4 * s, a[1] - 2.0 * s);
    pb.quad_to(mx - 1.4 * s, my - 2.0 * s, b[0] - 1.4 * s, b[1] - 2.0 * s);
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba(1.0, 1.0, 1.0, 0.30 * alpha).unwrap());
        paint.anti_alias = true;
        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::Ms20Params;

    #[test]
    fn render_3d_panel_smoke() {
        let params = Ms20Params::default();
        let mut r = PanelRenderer::new();
        let dirty = r.render_dirty(|id| params.normalized_by_id(id), false, LedLevels::default());
        assert!(!dirty.is_empty());
        assert_eq!(r.frame.width(), 3840);
        assert_eq!(r.frame.height(), 1245);
        let mut buf = vec![0u32; 1480 * 480];
        let rects = r.blit_dirty_to_u32(&dirty, &mut buf, 1480, 480);
        assert!(!rects.is_empty());
        assert!(buf.iter().any(|&px| (px & 0x00ff_ffff) != 0));
    }
}
