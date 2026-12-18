//! The animated cabinets' drawer hardware that moves: rotary knobs with recessed
//! seven-segment readouts, the running lamp and the second lane of the contour glass.
use super::*;
use crate::panel::wave4::{blend, paint, Finish, Pack};

/// Everything the cabinet's fixed layer shows: when it is unchanged, the cached layer is
/// the same pixels.
#[derive(PartialEq)]
pub(crate) struct Key {
    plate: usize,
    lights: u32,
    hover: Option<ArpHover>,
    wells: Vec<(String, bool)>,
    knobs: Vec<u32>,
    lamps: [bool; 2],
}

impl Key {
    pub(crate) fn of(
        pack: &Pack,
        assets: &ArpPanelAssets,
        ui: &ArpUiState,
        model: &ArpModel<'_>,
        view: &ArpView<'_>,
    ) -> Self {
        let seq = model.sequence;
        Self {
            plate: std::ptr::from_ref(pack.arp_plate(assets)) as usize,
            lights: assets
                .buttons
                .iter()
                .enumerate()
                .fold(0, |mask, (i, (button, _))| {
                    mask | (u32::from(eval_arp_button(*button, ui, model.params)) << i)
                }),
            hover: ui
                .visual_hover()
                .filter(|h| matches!(h, ArpHover::Button(_) | ArpHover::Well(_))),
            wells: assets
                .wells
                .iter()
                .filter(|(w, _)| *w != ArpWell::Loop)
                .map(|(w, _)| eval_arp_well(*w, view, model))
                .collect(),
            knobs: assets
                .wells
                .iter()
                .map(|(w, _)| knob_unit(*w, model).to_bits())
                .collect(),
            lamps: [seq.running && model.params.on, model.params.on],
        }
    }
}

/// Where a well's knob sits in its sweep: 0 at the stop on the left, 1 on the right.
fn knob_unit(well: ArpWell, model: &ArpModel<'_>) -> f32 {
    let Some(param) = well.param() else {
        return 0.0;
    };
    let (lo, hi, _) = param.range();
    let v = model.params.get(param);
    if hi > lo {
        ((v - lo) / (hi - lo)).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// The knobs and their readouts, and the lamp on the top rail that burns while the
/// arpeggiator runs.
pub(crate) fn draw_hardware(
    pixmap: &mut Pixmap,
    pack: &Pack,
    assets: &ArpPanelAssets,
    ui: &ArpUiState,
    model: &ArpModel<'_>,
    view: &ArpView<'_>,
) {
    let f = pack.finish;
    let (ox, oy) = (ui.origin[0], ui.origin[1]);
    let hover = ui.visual_hover();
    for (w, i) in &assets.wells {
        let s = &assets.manifest.wells[*i];
        let Some(k) = s.knob else {
            continue;
        };
        let pos = [k.pos[0] + ox, k.pos[1] + oy];
        if hover == Some(ArpHover::Well(*w)) {
            crate::panel::fill_circle_aa(pixmap, pos[0], pos[1], k.radius + 7.0, f.glow(70));
        }
        pack.arp_knob(pixmap, pos, k.radius, knob_unit(*w, model));
        let (text, lit) = eval_arp_well(*w, view, model);
        let [l, t, r, b] = k.readout;
        seg7(pixmap, f, &text, [l + ox, t + oy, r + ox, b + oy], lit);
    }
    let seq = model.sequence;
    let running = seq.running && model.params.on;
    pack.arp_pilot(pixmap, 3610.0 + ox, 75.0 + oy, running);
    pack.arp_pilot(pixmap, 600.0 + ox, 75.0 + oy, model.params.on);
}

/// Segments a..g of each character, as bits 0..6 (a top, b top right, c bottom right,
/// d bottom, e bottom left, f top left, g middle).
fn segments(c: char) -> u8 {
    match c.to_ascii_uppercase() {
        '0' | 'O' => 0b011_1111,
        '1' => 0b000_0110,
        '2' => 0b101_1011,
        '3' => 0b100_1111,
        '4' => 0b110_0110,
        '5' | 'S' => 0b110_1101,
        '6' => 0b111_1101,
        '7' => 0b000_0111,
        '8' => 0b111_1111,
        '9' => 0b110_1111,
        'A' => 0b111_0111,
        'B' => 0b111_1100,
        'C' => 0b011_1001,
        'D' => 0b101_1110,
        'E' => 0b111_1001,
        'F' => 0b111_0001,
        'T' => 0b111_1000,
        'U' => 0b011_1110,
        '-' => 0b100_0000,
        _ => 0,
    }
}

/// A seven-segment readout centred in `rect`, lit in the cabinet's lamp colour over the
/// ghosts of its dark segments. `/` and `%` are the panel's own glyphs between digits, a
/// `.` lights the decimal point of the digit before it.
pub(crate) fn seg7(pixmap: &mut Pixmap, f: Finish, text: &str, rect: [f32; 4], lit: bool) {
    let [l, t, r, b] = rect;
    let h = (b - t) * 0.7;
    let w = h * 0.5;
    let th = (h * 0.15).max(2.0);
    let gap = h * 0.17;
    // Lay the cells out: a digit is `w` wide, the punctuation narrower.
    let advance = |c: char| match c {
        '.' => 0.0,
        // A one lights only its right-hand segments: give it no more room than they need.
        '1' => w * 0.45,
        '/' => w * 0.62,
        '%' => w * 0.95,
        _ => w,
    };
    let chars: Vec<char> = text.chars().collect();
    let total: f32 = chars.iter().map(|&c| advance(c)).sum::<f32>()
        + gap
            * chars
                .iter()
                .filter(|&&c| c != '.')
                .count()
                .saturating_sub(1) as f32;
    let scale = ((r - l - 10.0) / total.max(1.0)).min(1.0);
    let (w, h, th, gap) = (w * scale, h * scale, th * scale, gap * scale);
    let advance = |c: char| advance(c) * scale;
    let total = total * scale;
    let lamp = if lit {
        f.lamp
    } else {
        blend(f.glass, f.lamp, 0.42)
    };
    let ghost = paint(blend(f.glass, f.lamp, 0.09));
    let on = paint(lamp);
    let halo = f.glow(if lit { 60 } else { 0 });
    let mut x = (l + r - total) * 0.5;
    let top = (t + b - h) * 0.5;
    for (i, &c) in chars.iter().enumerate() {
        if c == '.' {
            continue;
        }
        let dot = chars.get(i + 1) == Some(&'.');
        match c {
            '/' => {
                stroke(
                    pixmap,
                    [x + advance(c) - th * 0.5, top],
                    [x + th * 0.5, top + h],
                    th,
                    on,
                );
            }
            '%' => {
                let a = advance(c);
                stroke(
                    pixmap,
                    [x + a - th * 0.5, top],
                    [x + th * 0.5, top + h],
                    th * 0.8,
                    on,
                );
                crate::panel::fill_circle_aa(pixmap, x + a * 0.22, top + h * 0.2, th * 0.9, on);
                crate::panel::fill_circle_aa(pixmap, x + a * 0.78, top + h * 0.8, th * 0.9, on);
            }
            _ => {
                let bits = segments(c);
                // The italic slant of an LED digit; a one sits against its right edge.
                let k = h * 0.08;
                let x = if c == '1' { x - w * 0.55 } else { x };
                let at = |u: f32, v: f32| [x + u + k * (1.0 - v / h), top + v];
                let half = h * 0.5;
                let segs: [([f32; 2], [f32; 2]); 7] = [
                    (at(th, 0.0), at(w - th, 0.0)),
                    (at(w, th * 0.6), at(w, half - th * 0.6)),
                    (at(w, half + th * 0.6), at(w, h - th * 0.6)),
                    (at(th, h), at(w - th, h)),
                    (at(0.0, half + th * 0.6), at(0.0, h - th * 0.6)),
                    (at(0.0, th * 0.6), at(0.0, half - th * 0.6)),
                    (at(th, half), at(w - th, half)),
                ];
                for (n, (a, z)) in segs.into_iter().enumerate() {
                    let lit_seg = bits & (1 << n) != 0;
                    if c == '1' && !lit_seg {
                        continue;
                    }
                    if lit_seg && lit {
                        stroke(pixmap, a, z, th * 2.4, halo);
                    }
                    stroke(pixmap, a, z, th, if lit_seg { on } else { ghost });
                }
                let p = at(w + th * 1.1, h - th * 0.3);
                crate::panel::fill_circle_aa(
                    pixmap,
                    p[0],
                    p[1],
                    th * 0.6,
                    if dot { on } else { ghost },
                );
            }
        }
        x += advance(c) + gap;
    }
}

fn stroke(pixmap: &mut Pixmap, a: [f32; 2], b: [f32; 2], width: f32, color: Color) {
    if color.alpha() <= 0.0 {
        return;
    }
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx.hypot(dy).max(1e-3);
    let (ux, uy) = (dx / len, dy / len);
    let (nx, ny) = (-uy * width * 0.5, ux * width * 0.5);
    // Bevelled ends, as the segments of a real display.
    let (ex, ey) = (ux * width * 0.5, uy * width * 0.5);
    crate::panel::fill_poly_aa(
        pixmap,
        &[
            [a[0] - ex, a[1] - ey],
            [a[0] + nx, a[1] + ny],
            [b[0] + nx, b[1] + ny],
            [b[0] + ex, b[1] + ey],
            [b[0] - nx, b[1] - ny],
            [a[0] - nx, a[1] - ny],
        ],
        color,
    );
}

/// The lane under the plot: the layer not being edited, live, a scope trace of the same
/// steps. Velocity shows as glowing bars with its contour across them; pitch as the
/// quantised steps the chord plays.
/// A note's bar in the lane: its column filled down to the floor, a halo and a core.
#[allow(clippy::too_many_arguments)]
fn lane_bar(
    pixmap: &mut Pixmap,
    px: impl Fn(f64) -> f32,
    y: f32,
    view: &ArpView<'_>,
    i: usize,
    floor: f32,
    sk: f32,
    ink: (u8, u8, u8),
    a: f32,
) {
    let (x0, x1) = (
        px(view.phase(i)),
        px(view.end(i)).max(px(view.phase(i)) + 3.0 * sk),
    );
    fill_rect(pixmap, x0, y, x1 - x0, floor - y, c3(ink, 0.16 * a));
    fill_rect(
        pixmap,
        x0 - sk,
        y - 4.0 * sk,
        x1 - x0 + 2.0 * sk,
        8.0 * sk,
        c3(ink, 0.22 * a),
    );
    fill_rect(pixmap, x0, y - 2.0 * sk, x1 - x0, 4.0 * sk, c3(ink, a));
}

pub(crate) fn draw_lane(
    pixmap: &mut Pixmap,
    assets: &ArpPanelAssets,
    ui: &ArpUiState,
    model: &ArpModel<'_>,
    view: &ArpView<'_>,
    sk: f32,
    f: Finish,
    layer: Layer,
) {
    let Some(lane) = assets.manifest.lane else {
        return;
    };
    let (ox, oy) = (ui.origin[0], ui.origin[1]);
    let p = [lane[0] + ox, lane[1] + oy, lane[2] + ox, lane[3] + oy];
    let (pw, ph) = (p[2] - p[0], p[3] - p[1]);
    let px = |x: f64| p[0] + x as f32 * pw;
    let py = |y: f64| p[1] + 6.0 * sk + (1.0 - y as f32) * (ph - 12.0 * sk);
    let v = view.view();
    let total = view.total();
    let live = if model.params.on && !view.preview {
        1.0
    } else {
        0.62
    };
    let ink: (u8, u8, u8) = match ui.layer {
        // The velocity lane wears the lettering's ivory, as the velocity layer does.
        ArpLayer::Pitch => f.text.into(),
        ArpLayer::Velocity => f.lamp.into(),
    };
    let still = layer != Layer::Live;
    let playing = layer.playing(model, total);
    if let Some(s) = playing {
        let (x0, x1) = (px(view.phase(s)), px(view.cell_end(s)));
        fill_rect(pixmap, x0, p[1], x1 - x0, ph, f.glow(24));
        stroke_line(pixmap, &[(x0, p[1]), (x0, p[3])], 2.0 * sk, f.glow(150));
    }
    if !still {
        // The live layer: the playing step's bar alone, lit.
        if let Some(s) = playing.filter(|s| v.kind(*s as i64) == StepKind::Note) {
            let level = match ui.layer {
                ArpLayer::Pitch => Some(f64::from(v.velocity_at(s as i64)) / 100.0),
                ArpLayer::Velocity => {
                    let rank = v.rank_for(s as i64);
                    (rank >= 0).then(|| view.level(rank))
                }
            };
            if let Some(level) = level {
                lane_bar(
                    pixmap,
                    px,
                    py(level.clamp(0.0, 1.0)),
                    view,
                    s,
                    p[3],
                    sk,
                    ink,
                    1.0,
                );
            }
        }
        return;
    }
    let label = match ui.layer {
        ArpLayer::Pitch => "VEL",
        ArpLayer::Velocity => "PITCH",
    };
    // The lane's name sits on the rail left of the glass, as the pitch names do.
    let cell = fit_cell(
        label,
        p[0] - assets.manifest.display[0] - ox - 16.0 * sk,
        2.0 * sk,
    );
    text_right(
        pixmap,
        label,
        p[0] - 8.0 * sk,
        (p[1] + p[3]) * 0.5,
        cell,
        c3(f.muted().into(), 0.9),
    );
    let mut trace: Vec<(f32, f32)> = Vec::with_capacity(2 * total + 2);
    for i in 0..total {
        let (x0, x1) = (
            px(view.phase(i)),
            px(view.end(i)).max(px(view.phase(i)) + 3.0 * sk),
        );
        let kind = v.kind(i as i64);
        let hot = playing == Some(i);
        let level = match ui.layer {
            ArpLayer::Pitch => f64::from(v.velocity_at(i as i64)) / 100.0,
            ArpLayer::Velocity => {
                let rank = v.rank_for(i as i64);
                if rank < 0 {
                    continue;
                }
                view.level(rank)
            }
        };
        let y = py(level.clamp(0.0, 1.0));
        trace.push((px(view.phase(i)), y));
        trace.push((px(view.cell_end(i)), y));
        if kind != StepKind::Note {
            stroke_line(pixmap, &[(x0, y), (x1, y)], 1.4 * sk, c3(ink, 0.3 * live));
            continue;
        }
        let a = if hot { 1.0 } else { 0.85 * live };
        lane_bar(pixmap, px, y, view, i, p[3], sk, ink, a);
    }
    if trace.len() >= 2 {
        stroke_line(pixmap, &trace, 5.0 * sk, c3(ink, 0.10 * live));
        stroke_line(pixmap, &trace, 1.2 * sk, c3(ink, 0.55 * live));
    }
}
