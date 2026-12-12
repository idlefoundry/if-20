//! Full-height cabinets with their own preset keys, selector dials and illuminated glass.
use super::*;
use crate::output_panel::{draw_wheels, BarRects, BarView};

#[derive(Deserialize)]
pub(super) struct Stop {
    center: [f32; 2],
    index: usize,
}

impl Pack {
    pub(in crate::panel) fn native(&self) -> bool {
        self.layout.native_h.is_some()
    }

    pub(in crate::panel) fn native_height(&self) -> Option<u32> {
        self.layout.native_h
    }

    pub(super) fn rail_y(&self) -> u32 {
        let r = self.layout.rail["preset_box"];
        ((r[1] + r[3]) * 0.5) as u32
    }

    pub(super) fn place_rail(&self, bar: &mut BarRects) {
        if self.native() {
            let r = &self.layout.rail;
            *bar = BarRects {
                prev: r["prev"],
                next: r["next"],
                preset_box: r["preset_box"],
                clear_btn: r["clear_btn"],
                tab_panel: r["tab_panel"],
                tab_output: r["tab_output"],
                tab_lfo: r["tab_lfo"],
                tab_arp: r["tab_arp"],
            };
        }
    }

    pub(in crate::panel) fn rail(&self) -> Option<RailRects> {
        let r = &self.layout.rail;
        self.native().then(|| RailRects {
            quality_lo: r["quality_lo"],
            quality_hi: r["quality_hi"],
            save: r["save"],
        })
    }

    pub(in crate::panel) fn draw_rail(
        &self,
        dst: &mut Pixmap,
        bar: &BarRects,
        v: &BarView<'_>,
        sk: f32,
    ) {
        let cy = self.rail_y();
        let rail = self.rail().expect("native keys");
        for (rect, target, latched) in [
            (bar.prev, HitTarget::PresetPrev, false),
            (bar.next, HitTarget::PresetNext, false),
            (bar.clear_btn, HitTarget::PresetClearCables, false),
            (rail.save, HitTarget::PresetSave, v.save_prompt.is_some()),
            (rail.quality_lo, HitTarget::QualityLo, !v.quality_hi),
            (rail.quality_hi, HitTarget::QualityHi, v.quality_hi),
            (
                bar.tab_panel,
                HitTarget::TabPanel,
                v.drawer == ActiveDrawer::Panel,
            ),
            (
                bar.tab_output,
                HitTarget::TabOutput,
                v.drawer == ActiveDrawer::Output,
            ),
            (
                bar.tab_lfo,
                HitTarget::TabLfo,
                v.drawer == ActiveDrawer::Lfo,
            ),
            (
                bar.tab_arp,
                HitTarget::TabArp,
                v.drawer == ActiveDrawer::Arp,
            ),
        ] {
            let [x, y, r, b] = pixel_bounds(rect, 3840, dst.height());
            if latched {
                for j in y..b {
                    let a = ((j * 3840 + x) * 4) as usize;
                    let Some(row) = (j + 64).checked_sub(cy) else {
                        continue;
                    };
                    let from = ((row * 3840 + x) * 4) as usize;
                    let n = (r.saturating_sub(x) * 4) as usize;
                    if let (Some(to), Some(src)) = (
                        dst.data_mut().get_mut(a..a + n),
                        self.keys.get(from..from + n),
                    ) {
                        to.copy_from_slice(src);
                    }
                }
            }
            if v.hover == Some(target) {
                stroke_rrect(
                    dst,
                    rect[0] + 3.,
                    rect[1] + 3.,
                    rect[2] - rect[0] - 6.,
                    rect[3] - rect[1] - 6.,
                    8.,
                    3.,
                    Color::from_rgba8(255, 206, 119, 226),
                );
            }
        }
        let label = if let Some(name) = v.save_prompt {
            format!("SAVE  {name}_")
        } else if let Some((label, cc)) = v.midi_learn {
            format!(
                "LEARN {label}  {}",
                cc.map_or("MOVE CC".into(), |n| format!("CC {n}"))
            )
        } else if let Some(msg) = v.message {
            msg.to_owned()
        } else {
            let preset = v.user_preset.map_or_else(
                || {
                    let list = &*crate::presets::FACTORY_PRESETS;
                    let idx = v.preset_idx.min(list.len() - 1);
                    format!("{:02}  {}", idx + 1, list[idx].name)
                },
                |name| format!("USR  {name}"),
            );
            format!(
                "{preset}{}{}",
                if v.modified { "*" } else { "" },
                if v.ultra { "  ULTRA" } else { "" }
            )
        };
        let [x, _, r, _] = bar.preset_box;
        let text_width = r - x - 205.;
        let size = (text_width / (6.2 * label.chars().count().max(1) as f32)).min(3.7);
        let [red, green, blue] = v.accent.unwrap_or([255, 185, 98]);
        let ink = Color::from_rgba8(red, green, blue, 255);
        draw_text_5x7_centered(dst, &label, x + 20. + text_width / 2., cy as f32, size, ink);
        draw_wheels(dst, bar, v.wheels, v.hover, v.accent, sk);
        draw_chevron(dst, r - 34., cy as f32, 10., 0, ink, 3.);
    }

    pub(in crate::panel) fn button_bounds(&self, id: &str) -> FaceRect {
        let c = &self.layout.controls[id];
        match &c.stop {
            Some(stop) => bounds(stop.center, c.radius * 1.06 + 2.),
            None => bounds(c.pos, 75.),
        }
    }

    pub(in crate::panel) fn draw_selectors(
        &self,
        frame: &mut Pixmap,
        output: &OutputManifest,
        lit: &[bool],
        touches: &impl Fn(FaceRect) -> bool,
    ) {
        for (b, &on) in output.buttons.iter().zip(lit) {
            let c = &self.layout.controls[&b.id];
            if !touches(self.button_bounds(&b.id)) {
                continue;
            }
            match &c.stop {
                Some(stop) if on => Self::stamp(
                    frame,
                    self.sprite(&c.sprite, stop.index),
                    stop.center,
                    c.radius / 72.,
                    0.,
                ),
                Some(_) => (),
                None => Self::stamp(
                    frame,
                    self.sprite(&c.sprite, usize::from(on)),
                    c.pos,
                    1.,
                    0.,
                ),
            }
        }
    }
}

const PIVOT: [f32; 2] = [1920., 740.];
const LENGTH: [f32; 2] = [493., 366.];

fn hand_point(v: f32, radius: f32, side: f32) -> [f32; 2] {
    let (s, c) = ((v - 0.5) * 178_f32.to_radians()).sin_cos();
    [
        PIVOT[0] + s * radius + c * side,
        PIVOT[1] - c * radius + s * side,
    ]
}

fn hand_bounds(v: f32, length: f32) -> FaceRect {
    union_rect(
        bounds(hand_point(v, 73., 0.), 19.),
        bounds(hand_point(v, length, 0.), 19.),
    )
}

fn lance(dst: &mut Pixmap, v: f32, length: f32, inner: bool) {
    let metal = if inner {
        [235, 208, 174]
    } else {
        [247, 192, 98]
    };
    let enamel = if inner {
        [255, 103, 46]
    } else {
        [255, 235, 169]
    };
    let color = |[r, g, b]: [u8; 3]| Color::from_rgba8(r, g, b, 255);
    let mut facet = |a, b, tip, offset, ink| {
        let mut path = PathBuilder::new();
        for (i, (d, w)) in [
            (73., a),
            (length - 35., a * 1.3),
            (tip, 0.),
            (length - 35., b * 1.3),
            (73., b),
        ]
        .into_iter()
        .enumerate()
        {
            let [x, y] = hand_point(v, d, w);
            if i == 0 {
                path.move_to(x + offset, y + offset);
            } else {
                path.line_to(x + offset, y + offset);
            }
        }
        path.close();
        let mut paint = Paint::default();
        paint.set_color(ink);
        if let Some(path) = path.finish() {
            dst.fill_path(
                &path,
                &paint,
                tiny_skia::FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    };
    facet(-10., 10., length, 4., Color::from_rgba8(58, 16, 3, 149));
    facet(-10., 10., length, 0., color([111, 58, 27]));
    facet(-9., 8., length - 1., 0., color(metal));
    facet(-8., -5., length - 3., 0., color([255, 242, 196]));
    facet(-2., 2., length - 12., 0., color(enamel));
}

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Instruments {
    hands: [f32; 2],
    lamps: [f32; 20],
}

impl Instruments {
    pub(super) fn changed(self, previous: Self, dial: bool) -> bool {
        if dial {
            self.hands != previous.hands
        } else {
            self.lamps != previous.lamps
        }
    }

    pub(super) fn read(motion: &Motion, get: &impl Fn(&str) -> f32, led: [f32; 5]) -> Self {
        let [_, mg, eg, peak, trig] = led;
        let gate = u8::from(motion.gate) as f32;
        let hands = std::array::from_fn(|i| {
            let hand = motion.cut[i] + motion.cut_mod[i];
            if hand.is_finite() {
                hand.clamp(0., 1.)
            } else {
                0.
            }
        });
        let v1 = gate * get("lvl1").sqrt();
        let v2 = gate * get("lvl2").sqrt();
        let mix = (v1 + v2) * 0.5;
        let audio = motion.level;
        let drive = get("drive");
        let hp = (mix * (1. - hands[0]) * 0.74 + audio * 0.5).min(1.);
        let lp = (hp * hands[1] + audio * 0.7).min(1.);
        let overload = peak.max((audio * 4. - 3.).clamp(0., 1.));
        // Native drawing order: five destinations, two sources, branch repeaters,
        // four interstage lamps, two monitor feeds and five auxiliary routes.
        let lamps = [
            (mix * (0.55 + drive)).min(1.),
            hp,
            lp,
            eg,
            audio,
            v1,
            v2,
            gate * mg,
            gate * (1. - mg),
            drive.max(overload) * mix,
            hp,
            lp,
            overload,
            audio,
            audio.sqrt(),
            trig,
            hands[0] * eg,
            hands[1] * eg,
            eg,
            audio * eg,
        ];
        Self { hands, lamps }
    }
}

impl Pack {
    pub(in crate::panel) fn pilot_radius(&self, id: &str) -> f32 {
        if self.native() {
            self.layout.controls[id].radius * 1.3 + 1.
        } else {
            47.
        }
    }

    pub(in crate::panel) fn pilot(
        &self,
        frame: &mut Pixmap,
        led: &LedSpec,
        color: LedColor,
        level: f32,
    ) {
        if self.native() {
            self.lens(frame, &self.layout.controls[&led.id], level);
        } else {
            pilot(frame, led.pos, color, level);
        }
    }

    fn lens(&self, frame: &mut Pixmap, c: &Control, level: f32) {
        if level <= 0. {
            return;
        }
        let tint = match c.sprite.as_str() {
            "lit-amber" => [255, 126, 18],
            "lit-green" => [15, 255, 120],
            _ => [255, 25, 9],
        };
        let [cx, cy] = c.pos;
        // Use the actual illuminated Cycles glass inside the stationary cup.
        // Square-law interpolation approximates linear light. Keep the brass lip.
        let r = c.radius;
        let bright = &self.sprite(&c.sprite, 0).pixels;
        let [left, top, right, bottom] = bounds(c.pos, r * 0.68);
        let stride = frame.width() as usize;
        let scale = 52. / r;
        let weight = (level.clamp(0., 1.) * 256.) as u32;
        for y in top..bottom {
            let dy = (y as f32 + 0.5 - cy) * scale;
            let row = (80. + dy) as usize * 160;
            let start = (y as usize * stride + left as usize) * 4;
            let line = &mut frame.data_mut()[start..start + ((right - left) * 4) as usize];
            for (col, px) in line.chunks_exact_mut(4).enumerate() {
                let dx = ((left as usize + col) as f32 + 0.5 - cx) * scale;
                if dx * dx + dy * dy > 35. * 35. {
                    continue;
                }
                let lit = bright[row + (80. + dx) as usize];
                for (channel, shift) in px[..3].iter_mut().zip([0, 32, 16]) {
                    let a = *channel as u32;
                    let b = ((lit >> shift) & 255u64) as u32;
                    *channel =
                        (((a * a * (256 - weight) + b * b * weight) as f32).sqrt() / 16.) as u8;
                }
            }
        }
        light(frame, c.pos, r * 1.3, level * level * 0.3, tint);
    }

    pub(in crate::panel) fn scope(
        &self,
        frame: &mut Pixmap,
        motion: &Motion,
        dots: &[(f32, f32); 20],
    ) {
        let [x, y] = self.layout.controls["stereo_scope"].pos;
        if self.id == DECO {
            for j in 0..19 {
                let f = j as f32 * 15. / 18.;
                let a = f as usize;
                let b = (a + 1).min(15);
                let value = motion.bands[a] + (motion.bands[b] - motion.bands[a]) * f.fract();
                if value <= 0. {
                    continue;
                }
                let cx = x + (j as f32 - 9.) * 21.3;
                let cy = y + 39. - value * 78.;
                let pos = [cx, cy];
                light(frame, pos, 14., 0.8, [255, 110, 18]);
                line(
                    frame,
                    [cx, y + 43.],
                    pos,
                    5.,
                    Color::from_rgba8(252, 134, 46, 201),
                );
                line(
                    frame,
                    [cx, cy - 6.],
                    [cx, cy + 6.],
                    8.,
                    Color::from_rgba8(255, 217, 151, 255),
                );
            }
        } else {
            for i in -8..=8 {
                let at = x + i as f32 * 24.;
                let amount = dots
                    .iter()
                    .map(|&(pan, level)| level * (1. - (pan * 8. - i as f32).abs()).max(0.))
                    .fold(0., f32::max);
                light(frame, [at, y], 10., amount * 1.8, [255, 124, 30]);
            }
        }
    }

    pub(super) fn instrument_bounds(&self, state: Instruments, rects: &mut Vec<FaceRect>) {
        if self.id == DECO {
            for (v, len) in state.hands.into_iter().zip(LENGTH) {
                rects.push(hand_bounds(v, len));
            }
        } else {
            rects.extend(
                self.layout
                    .signals
                    .iter()
                    .map(|c| bounds(c.pos, c.radius * 1.3 + 1.)),
            );
        }
    }

    pub(super) fn instruments(
        &self,
        dst: &mut Pixmap,
        state: Instruments,
        touches: &impl Fn(FaceRect) -> bool,
    ) {
        if self.id == DECO {
            for (i, (v, len)) in state.hands.into_iter().zip(LENGTH).enumerate() {
                if touches(hand_bounds(v, len)) {
                    lance(dst, v, len, i == 1);
                }
            }
        } else {
            for (signal, level) in self.layout.signals.iter().zip(state.lamps) {
                if touches(bounds(signal.pos, signal.radius * 1.3 + 1.)) {
                    self.lens(dst, signal, level);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointers_share_the_hub_and_stop_at_their_own_scale() {
        let m = Motion {
            cut: [0.25, 0.9],
            cut_mod: [0.25, 0.25],
            ..Motion::default()
        };
        let state = Instruments::read(&m, &|_| 0., [0.; 5]);
        assert_eq!(state.hands, [0.5, 1.]);
        assert_eq!(hand_point(state.hands[0], LENGTH[0], 0.), [1920., 247.]);
        let [x, y] = hand_point(state.hands[1], LENGTH[1], 0.);
        assert!((x - 2286.).abs() < 1. && (y - 734.).abs() < 1.);
        for v in [0., 0.5, 1.] {
            assert_eq!(hand_point(v, 0., 0.), PIVOT);
        }
    }

    #[test]
    fn route_lamps_follow_gate_drive_and_post_filter_audio() {
        let mut m = Motion {
            cut: [0.15, 0.8],
            ..Motion::default()
        };
        let read = |m: &Motion, drive| {
            Instruments::read(m, &|id| if id == "drive" { drive } else { 0.64 }, [0.; 5]).lamps
        };
        assert_eq!(read(&m, 0.), [0.; 20]);
        m.gate = true;
        let dry = read(&m, 0.);
        let driven = read(&m, 1.);
        assert!(dry[5] > 0. && dry[6] > 0.);
        assert!(driven[0] > dry[0] && driven[9] > dry[9]);
        assert_eq!(driven[4], 0.);
        m.level = 1.;
        let loud = read(&m, 1.);
        for i in [4, 12, 13, 14] {
            assert_eq!(loud[i], 1.);
        }
    }
}
