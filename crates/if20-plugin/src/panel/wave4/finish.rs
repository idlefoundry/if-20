//! Material colours shared by the cabinet's extension plates, key caps and glass.
use super::*;

type Rgb = [u8; 3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Finish {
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

    fn trim_plate(self, face: &mut Pixmap, skin: Skin) {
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

    /// A recessed key with a bevel lit along the top edge. The caption and
    /// illuminated face move together and stay inside the same hit rectangle.
    pub(crate) fn button(
        self,
        dst: &mut Pixmap,
        rect: [f32; 4],
        caption: &str,
        on: bool,
        hot: bool,
        cell: f32,
    ) {
        let [x, y, r, b] = rect;
        let (w, h) = (r - x, b - y);
        let rad = self.radius.min(h * 0.16);
        let face = if on {
            self.lamp
        } else if hot {
            blend(self.key, self.text, 0.19)
        } else {
            self.key
        };
        fill_rrect(dst, x, y, w, h, rad, paint([8, 10, 12]));
        stroke_rrect(
            dst,
            x + 1.5,
            y + 1.5,
            w - 3.,
            h - 3.,
            rad,
            2.,
            paint(if hot { self.text } else { self.trim }),
        );
        let top = if on { 6. } else { 4. };
        fill_rrect(
            dst,
            x + 4.,
            y + top,
            w - 8.,
            h - 10.,
            rad * 0.7,
            paint(face),
        );
        fill_rrect(
            dst,
            x + 6.,
            y + top,
            w - 12.,
            2.,
            1.,
            paint(blend(face, [255; 3], 0.30)),
        );
        let scale = cell.min((w - 12.) / (6.2 * caption.len().max(1) as f32));
        draw_text_5x7_centered(
            dst,
            caption,
            (x + r) * 0.5,
            (y + b) * 0.5 + top - 5.,
            scale,
            paint(if on { [10, 19, 24] } else { self.text }),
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

    pub(super) fn rail_base(self, plate: &mut Pixmap, y: u32) {
        for (i, row) in plate
            .data_mut()
            .chunks_exact_mut(3840 * 4)
            .skip(y as usize)
            .take(116)
            .enumerate()
        {
            let c = match i {
                0..=3 | 112.. => self.glass,
                4..=7 | 108..=111 => self.trim,
                _ => blend(self.plate, self.glass, i as f32 / 420.),
            };
            for pixel in row.chunks_exact_mut(4) {
                pixel.copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
        for x in [45., 3795.] {
            let cy = y as f32 + 58.;
            fill_circle_aa(plate, x, cy + 2., 16., paint(self.glass));
            fill_circle_aa(plate, x, cy, 13., paint(self.trim));
            stroke_round_line_aa(
                plate,
                [x - 7., cy + 6.],
                [x + 7., cy - 6.],
                3.,
                paint(self.glass),
            );
        }
    }
}

impl Pack {
    /// Both extension plates are opaque RGB artwork spanning the frame width.
    pub(crate) fn restore_drawer(dst: &mut Pixmap, plate: &Pixmap, y: f32) {
        assert_eq!(dst.width(), plate.width());
        let offset = (y.round() as usize) * dst.width() as usize * 4;
        dst.data_mut()[offset..offset + plate.data().len()].copy_from_slice(plate.data());
    }

    pub(crate) fn arp_plate(&self, assets: &crate::arp::ArpPanelAssets) -> &Pixmap {
        self.arp.get_or_init(|| {
            let mut face = self.finish.plate_art(&assets.face);
            crate::arp::draw_glass(
                &mut face,
                assets.manifest.plot,
                assets.face.width() as f32 / 2400.,
                self.finish.glow(6),
            );
            self.finish.trim_plate(&mut face, self.skin);
            face
        })
    }
    pub(crate) fn lfo_plate<'a>(&'a self, assets: &LfoPanelAssets) -> &'a Pixmap {
        self.lfo.get_or_init(|| {
            let mut face = self.finish.plate_art(&assets.face);
            self.finish.trim_plate(&mut face, self.skin);
            for bay in &assets.manifest.lfos {
                let [x, y] = bay.jack.pos;
                let y = y - assets.y_offset;
                for (r, c) in [
                    (34., self.finish.glass),
                    (31., self.finish.trim),
                    (26., self.finish.key),
                    (21., self.finish.text),
                    (18., [9, 10, 12]),
                ] {
                    fill_circle_aa(&mut face, x, y, r, paint(c));
                }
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
