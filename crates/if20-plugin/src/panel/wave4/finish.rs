//! Material colours shared by the cabinet's extension plates, key caps and glass.
use super::*;

type Rgb = [u8; 3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Finish {
    pub(super) skin: Skin,
    pub plate: Rgb,
    pub legend: Rgb,
    pub trim: Rgb,
    pub glass: Rgb,
    pub lamp: Rgb,
    pub text: Rgb,
    pub key: Rgb,
    pub radius: f32,
}

pub(crate) fn paint([r, g, b]: Rgb) -> Color {
    Color::from_rgba8(r, g, b, 255)
}

pub(crate) fn blend(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t) as u8)
}

impl Theme {
    pub(super) fn finish(&self) -> Finish {
        // Enamel, screen printing, metal trim, display well, lettering, key cap, corner radius.
        let (plate, legend, trim, glass, text, key, radius) = match self.skin {
            Skin::Orrery => (
                [34, 51, 68],
                [255, 227, 185],
                [204, 154, 87],
                [13, 27, 40],
                [255, 232, 196],
                [42, 58, 72],
                9.,
            ),
            Skin::Switch => (
                [62, 48, 44],
                [255, 232, 202],
                [198, 146, 86],
                [26, 24, 21],
                [246, 227, 193],
                [76, 52, 42],
                6.,
            ),
            Skin::Bloc => (
                [183, 190, 191],
                [16, 29, 39],
                [61, 91, 118],
                [16, 31, 45],
                [219, 235, 242],
                [34, 54, 73],
                3.,
            ),
            Skin::Cargo => (
                [33, 49, 68],
                [240, 226, 202],
                [227, 163, 91],
                [10, 25, 33],
                [222, 246, 245],
                [44, 65, 87],
                4.,
            ),
            Skin::Ligne => (
                [230, 222, 206],
                [17, 36, 52],
                [22, 91, 158],
                [14, 46, 79],
                [255, 245, 220],
                [20, 80, 139],
                7.,
            ),
            Skin::Deco => (
                [30, 49, 43],
                [255, 234, 198],
                [220, 166, 93],
                [47, 22, 14],
                [255, 237, 202],
                [86, 28, 19],
                14.,
            ),
            Skin::Subway => (
                [42, 48, 46],
                [250, 235, 200],
                [187, 147, 81],
                [14, 28, 27],
                [239, 233, 210],
                [47, 60, 58],
                3.,
            ),
        };
        Finish {
            skin: self.skin,
            plate,
            legend,
            trim,
            glass,
            lamp: self.accent,
            text,
            key,
            radius,
        }
    }
}

impl Finish {
    pub(crate) fn glow(self, alpha: u8) -> Color {
        let [r, g, b] = self.lamp;
        Color::from_rgba8(r, g, b, alpha)
    }
    pub(crate) fn muted(self) -> Rgb {
        blend(self.glass, self.text, 0.70)
    }
    pub(crate) fn row(self, hot: bool) -> Color {
        paint(blend(self.glass, self.lamp, if hot { 0.21 } else { 0.065 }))
    }

    /// The shared plate is lit neutral metal. Refinish its material once, keeping the
    /// original grain, engraved scales, screw relief and dark instrument apertures.
    fn plate_art(self, source: &Pixmap) -> Pixmap {
        let stops = [
            (0, self.glass.map(|v| v / 3)),
            (18, self.glass),
            (32, blend(self.glass, self.plate, 0.65)),
            (54, self.plate),
            (86, blend(self.plate, [255; 3], 0.13)),
            (155, blend(self.plate, self.legend, 0.68)),
            (202, self.legend),
            (255, self.legend),
        ];
        let lut: [Rgb; 256] = std::array::from_fn(|i| {
            let j = stops.partition_point(|s| s.0 < i).max(1);
            let ((l, a), (r, b)) = (stops[j - 1], stops[j]);
            blend(a, b, (i - l) as f32 / (r - l) as f32)
        });
        let mut face = source.clone();
        for px in face.data_mut().chunks_exact_mut(4) {
            let c = lut[px[1] as usize];
            px[..3].copy_from_slice(&c);
        }
        face
    }

    pub(super) fn trim_plate(self, face: &mut Pixmap, skin: Skin) {
        let h = face.height() as f32;
        let w = face.width() as f32;
        for x in [0., w - 72.] {
            fill_rrect(face, x, 0., 72., h, 0., paint(self.key));
            for dx in [9., 58.] {
                fill_rrect(face, x + dx, 0., 4., h, 0., paint(self.trim));
            }
            match skin {
                Skin::Cargo => {
                    for y in [64., h - 224.] {
                        for j in 0..6 {
                            let t = y + j as f32 * 26.;
                            fill_poly_aa(
                                face,
                                &[
                                    [x + 16., t],
                                    [x + 56., t + 16.],
                                    [x + 56., t + 30.],
                                    [x + 16., t + 14.],
                                ],
                                paint(self.trim),
                            );
                        }
                    }
                }
                Skin::Deco => {
                    for dx in [21., 33., 45.] {
                        fill_rrect(face, x + dx, 0., 5., h, 0., paint(self.trim));
                    }
                }
                Skin::Subway => {
                    for (i, c) in [self.lamp, [99, 201, 149], [221, 76, 48]]
                        .into_iter()
                        .enumerate()
                    {
                        let y = h * 0.5 + (i as f32 - 1.) * 65.;
                        fill_circle_aa(face, x + 36., y, 19., paint(self.trim));
                        fill_circle_aa(face, x + 36., y, 14., paint(self.glass));
                        fill_circle_aa(face, x + 36., y, 9., paint(c));
                    }
                }
                _ => {}
            }
        }
        stroke_rrect(
            face,
            80.,
            12.,
            w - 160.,
            h - 24.,
            self.radius,
            4.,
            paint(self.trim),
        );
    }

    /// Start from the original plug atlas on each switch. Keep the six cable
    /// identities and tint both ends and the jacket by the same amount.
    pub(super) fn cords(self, meta: &mut SpriteMeta, plugs: &mut [Pixmap]) {
        let colors = meta.colors.as_mut().expect("plug colours");
        for (i, (hex, plug)) in colors.iter_mut().zip(plugs).enumerate() {
            let base = parse_hex_color(hex).to_color_u8();
            let tint = if i == 1 { self.text } else { self.lamp };
            let [r, g, b] = blend([base.red(), base.green(), base.blue()], tint, 0.23);
            *hex = format!("#{r:02x}{g:02x}{b:02x}");
            for px in plug.data_mut().chunks_exact_mut(4) {
                let a = px[3];
                let lit = px[0].max(px[1]).max(px[2]);
                if a > 0 {
                    let color = blend(
                        [px[0], px[1], px[2]],
                        tint.map(|v| (v as u16 * lit as u16 / 255) as u8),
                        0.23,
                    );
                    px[..3].copy_from_slice(&color);
                }
            }
        }
    }

    pub(super) fn rail_base(self, art: &hardware::Hardware, plate: &mut Pixmap, y: u32) {
        art.bar(plate, [0., y as f32, 3840., y as f32 + 116.]);
        for x in [45., 3795.] {
            art.screw(plate, x, y as f32 + 58.);
        }
    }
}

/// A recessed window: a trim bezel lit from the upper left round a well of display glass.
fn well(plate: &mut Pixmap, f: Finish, [l, t, r, b]: [f32; 4]) {
    let rad = f.radius.min(10.);
    fill_rrect(
        plate,
        l - 7.,
        t - 7.,
        r - l + 14.,
        b - t + 14.,
        rad + 5.,
        paint(blend(f.trim, [255; 3], 0.18)),
    );
    fill_rrect(
        plate,
        l - 4.,
        t - 4.,
        r - l + 9.,
        b - t + 9.,
        rad + 3.,
        paint(blend(f.trim, [0; 3], 0.45)),
    );
    fill_rrect(plate, l, t, r - l, b - t, rad, paint(f.glass));
    // The lip's shadow falls on the glass from the upper left.
    fill_rrect(
        plate,
        l,
        t,
        r - l,
        4.,
        rad.min(2.),
        paint(blend(f.glass, [0; 3], 0.55)),
    );
    fill_rrect(
        plate,
        l,
        t,
        4.,
        b - t,
        rad.min(2.),
        paint(blend(f.glass, [0; 3], 0.4)),
    );
}

fn stroke_seg(plate: &mut Pixmap, a: [f32; 2], b: [f32; 2], width: f32, color: Color) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx.hypot(dy).max(1e-3);
    let (nx, ny) = (-dy / len * width * 0.5, dx / len * width * 0.5);
    fill_poly_aa(
        plate,
        &[
            [a[0] + nx, a[1] + ny],
            [b[0] + nx, b[1] + ny],
            [b[0] - nx, b[1] - ny],
            [a[0] - nx, a[1] - ny],
        ],
        color,
    );
}

impl Pack {
    /// Both extension plates are opaque RGB artwork spanning the frame width.
    pub(crate) fn restore_drawer(dst: &mut Pixmap, plate: &Pixmap, y: f32) {
        assert_eq!(dst.width(), plate.width());
        let offset = (y.round() as usize) * dst.width() as usize * 4;
        dst.data_mut()[offset..offset + plate.data().len()].copy_from_slice(plate.data());
    }

    /// The ARP drawer's fixed plate in this cabinet's own hardware: its enamel and stiles,
    /// the screwed rails of the KEYS drawer, engraved captions and knob scales, recessed
    /// readout windows and the smoked contour glass. Composed once per open cabinet.
    pub(crate) fn arp_plate(&self, assets: &crate::arp::ArpPanelAssets) -> &Pixmap {
        self.arp.get_or_init(|| {
            let m = &assets.manifest;
            let f = self.finish;
            let art = &self.hardware;
            let mut plate = Pixmap::new(m.face.w, m.face.h).expect("arp plate");
            plate.fill(paint(f.plate));
            f.trim_plate(&mut plate, self.skin);
            art.bar(&mut plate, [91., 31., 3749., 119.]);
            art.bar(&mut plate, [91., 779., 3749., 868.]);
            for y in [75., 824.] {
                for x in [135., 3705.] {
                    art.screw(&mut plate, x, y);
                }
            }
            draw_text_5x7_centered(&mut plate, "ARPEGGIATOR", 360., 74., 3.9, paint(f.text));
            draw_text_5x7_centered(&mut plate, "CONTOUR", 3360., 74., 3.9, paint(f.text));
            draw_text_5x7_centered(&mut plate, "LOOP", 1420., 824., 3.7, paint(f.text));
            let shade = paint(blend(f.plate, [0; 3], 0.42));
            let catch = paint(blend(f.plate, [255; 3], 0.22));
            for &x in &m.dividers {
                fill_rrect(&mut plate, x - 2., 140., 3., 228., 1., shade);
                fill_rrect(&mut plate, x + 1., 140., 2., 228., 1., catch);
            }
            for (text, x, y) in &m.legends {
                // A long caption (RESTS & TIES) keeps 30 px clear of the dividers beside it.
                let chars = text.chars().count() as f32;
                let room = m
                    .dividers
                    .iter()
                    .map(|d| (d - x).abs())
                    .fold(f32::INFINITY, f32::min);
                let cell = if chars > 8. {
                    3.1f32.min(2. * (room - 30.) / (6.2 * chars - 1.2))
                } else {
                    3.1
                };
                draw_text_5x7_centered(&mut plate, text, *x, *y, cell, paint(f.legend));
            }
            let sweep = self.knob_sweep().to_radians();
            for w in &m.wells {
                match &w.knob {
                    Some(k) => {
                        let [cx, cy] = k.pos;
                        // A machined collar and an engraved scale, ten divisions.
                        fill_circle_aa(&mut plate, cx + 3., cy + 5., k.radius + 9., shade);
                        fill_circle_aa(&mut plate, cx, cy, k.radius + 8., paint(f.trim));
                        fill_circle_aa(&mut plate, cx, cy, k.radius + 4., paint(f.key));
                        for i in 0..=10 {
                            let a = -sweep * 0.5 + sweep * i as f32 / 10.;
                            let (s, c) = a.sin_cos();
                            let (r0, r1) = (
                                k.radius + 13.,
                                k.radius + if i % 5 == 0 { 24. } else { 19. },
                            );
                            let w = if i % 5 == 0 { 3.2 } else { 2.2 };
                            stroke_seg(
                                &mut plate,
                                [cx + s * r0, cy - c * r0],
                                [cx + s * r1, cy - c * r1],
                                w,
                                paint(f.legend),
                            );
                        }
                        well(&mut plate, f, k.readout);
                    }
                    None => well(&mut plate, f, w.rect),
                }
            }
            // The contour glass: one bezel, two lanes, a step trough beneath.
            let [l, t, r, b] = m.display;
            well(&mut plate, f, [l, t, r, b]);
            let sk = m.face.w as f32 / 2400.;
            crate::arp::draw_glass(&mut plate, m.plot, sk, f.glow(6));
            if let Some(lane) = m.lane {
                fill_rrect(
                    &mut plate,
                    lane[0],
                    lane[1] - 9.,
                    lane[2] - lane[0],
                    2.,
                    1.,
                    paint(blend(f.glass, f.trim, 0.45)),
                );
                crate::arp::draw_glass(&mut plate, lane, sk, f.glow(4));
            }
            let [l, t, r, b] = m.steps;
            fill_rrect(
                &mut plate,
                l - 4.,
                t - 2.,
                r - l + 8.,
                b - t + 4.,
                5.,
                shade,
            );
            plate
        })
    }
    pub(crate) fn lfo_plate<'a>(&'a self, assets: &LfoPanelAssets) -> &'a Pixmap {
        self.lfo.get_or_init(|| {
            let mut face = self.finish.plate_art(&assets.face);
            self.finish.trim_plate(&mut face, self.skin);
            for bay in &assets.manifest.lfos {
                let [x, y] = bay.jack.pos;
                let y = y - assets.y_offset;
                self.hardware.jack(&mut face, x, y);
            }
            face
        })
    }
    pub(crate) fn lfo_knob(&self, dst: &mut Pixmap, pos: [f32; 2], v: f32) {
        let key = &self.layout.controls["mg_freq"].sprite;
        let n = self.layout.sprites[key][1];
        let f = v * (n - 1) as f32;
        let sweep: f32 = match self.skin {
            Skin::Deco => 280.,
            Skin::Subway => 274.,
            _ => 300.,
        };
        // The drawer scale spans 300 degrees even on shorter cabinet scales.
        let angle = (300. * (v - 0.5) - sweep * (f.round() / (n - 1) as f32 - 0.5)).to_radians();
        Self::stamp(
            dst,
            self.sprite(key, f.round() as usize),
            pos,
            if self.native() { 0.61 } else { 58. / 64. },
            angle,
        );
    }
}
