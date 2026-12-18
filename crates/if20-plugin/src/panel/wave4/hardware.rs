//! Pixel cells from tools/render_drawers.py. Decode and cut the sheet once.
use super::*;
use arp_contour::KeySet;

pub(super) struct Hardware {
    naturals: [Pixmap; 2],
    sharps: [Pixmap; 2],
    wheels: [Pixmap; 33],
    caps: [Pixmap; 5],
    inserts: [Pixmap; 3],
    rail: Pixmap,
    screw: Pixmap,
}

fn stamp(dst: &mut Pixmap, src: &Pixmap, [x, y, r, b]: [f32; 4]) {
    let transform = Transform::from_row(
        (r - x) / src.width() as f32,
        0.,
        0.,
        (b - y) / src.height() as f32,
        x,
        y,
    );
    dst.draw_pixmap(
        0,
        0,
        src.as_ref(),
        &PixmapPaint {
            quality: FilterQuality::Bilinear,
            ..Default::default()
        },
        transform,
        None,
    );
}

// Bake a soft contact shadow into each accidental once. The light is
// above and left. A pressed key sits closer to the neighbouring keys.
fn accidental(key: Pixmap, down: bool) -> Pixmap {
    let mut out = Pixmap::new(108, 432).expect("key and shadow");
    let (shift, spread) = if down { (2., 5.) } else { (5., 9.) };
    for (i, pixel) in out.data_mut().chunks_exact_mut(4).enumerate() {
        let dx = ((i % 108) as f32 - 52. - shift).abs() - 28.;
        let dy = (i / 108) as f32 - 401. - shift;
        let distance = dx.max(0.).hypot(dy.max(0.)) - 7.;
        let t = (0.5 - distance / (2. * spread)).clamp(0., 1.);
        pixel[3] = (125. * t * t * (3. - 2. * t)).round() as u8;
    }
    out.draw_pixmap(
        12,
        0,
        key.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
    out
}

// A cap that does nothing just now (the ARP drawer's AUTO, SKIP and WAIT under a drawn
// shape): the finish's own cap, sunk part way into its display glass, so it stays the
// cabinet's colour and only reads as set back.
fn recessed(cap: &Pixmap, glass: [u8; 3], depth: f32) -> Pixmap {
    let mut out = cap.clone();
    for px in out.data_mut().chunks_exact_mut(4) {
        let alpha = f32::from(px[3]);
        for (c, g) in px[..3].iter_mut().zip(glass) {
            let v = f32::from(*c);
            *c = (v + (f32::from(g) * alpha / 255. - v) * depth)
                .round()
                .clamp(0., alpha) as u8;
        }
    }
    out
}

impl Hardware {
    /// `finish` recolours the two set-back caps: the sheet's own are one neutral grey for
    /// every cabinet.
    pub(super) fn load(bytes: &[u8], finish: Finish) -> Self {
        let sheet = Pixmap::decode_png(bytes).expect("drawer hardware");
        assert_eq!((sheet.width(), sheet.height()), (1792, 1024));
        let cut = |x, y, w, h| {
            sheet
                .clone_rect(tiny_skia::IntRect::from_xywh(x, y, w, h).expect("cell"))
                .expect("hardware bounds")
        };
        Self {
            naturals: [cut(0, 0, 112, 656), cut(112, 0, 112, 656)],
            sharps: [
                accidental(cut(224, 0, 80, 416), false),
                accidental(cut(304, 0, 80, 416), true),
            ],
            wheels: std::array::from_fn(|i| {
                cut(384 + 128 * (i % 11) as i32, 256 * (i / 11) as i32, 128, 256)
            }),
            caps: {
                let cap = |i: i32| cut(i * 240, 780, 240, 112);
                let (off, on) = (cap(0), cap(2));
                let (dim_off, dim_on) = (
                    recessed(&off, finish.glass, 0.42),
                    recessed(&on, finish.glass, 0.28),
                );
                [off, cap(1), on, dim_off, dim_on]
            },
            inserts: std::array::from_fn(|i| cut(1200 + i as i32 * 128, 772, 128, 128)),
            rail: cut(0, 901, 1024, 120),
            screw: cut(1056, 916, 88, 88),
        }
    }
    pub(super) fn bar(&self, dst: &mut Pixmap, rect: [f32; 4]) {
        stamp(dst, &self.rail, rect);
    }
    pub(super) fn screw(&self, dst: &mut Pixmap, x: f32, y: f32) {
        stamp(dst, &self.screw, [x - 18., y - 18., x + 18., y + 18.]);
    }
    pub(super) fn jack(&self, dst: &mut Pixmap, x: f32, y: f32) {
        stamp(dst, &self.inserts[0], [x - 38., y - 38., x + 38., y + 38.]);
    }
    pub(super) fn pilot(&self, dst: &mut Pixmap, x: f32, y: f32, on: bool) {
        stamp(
            dst,
            &self.inserts[1 + usize::from(on)],
            [x - 25., y - 25., x + 25., y + 25.],
        );
    }
    pub(super) fn wheels(
        &self,
        dst: &mut Pixmap,
        slots: [[f32; 4]; 2],
        values: [f32; 2],
        hovered: Option<usize>,
    ) {
        for (i, rect) in slots.into_iter().enumerate() {
            let v = if values[i].is_finite() { values[i] } else { 0. };
            let unit = if i == 0 { 0.5 + 0.5 * v } else { v };
            stamp(
                dst,
                &self.wheels[(unit.clamp(0., 1.) * 32.).round() as usize],
                rect,
            );
            if hovered == Some(i) {
                let [x, y, r, b] = rect;
                stroke_rrect(
                    dst,
                    x + 2.,
                    y + 2.,
                    r - x - 4.,
                    b - y - 4.,
                    4.,
                    3.,
                    paint([255, 243, 201]),
                );
            }
        }
    }
}

impl Finish {
    /// The finish's hardware: an open cabinet ([`Pack::hardware`]) always holds it, so this
    /// only takes a lock and a reference count while an editor draws.
    pub(super) fn hardware(self) -> Arc<Hardware> {
        THEMES
            .iter()
            .find(|t| t.skin == self.skin)
            .expect("cabinet")
            .hardware()
    }

    pub(crate) fn button(
        self,
        dst: &mut Pixmap,
        rect: [f32; 4],
        caption: &str,
        on: bool,
        hot: bool,
        cell: f32,
    ) {
        self.selector(dst, rect, caption, [on, hot, false], cell);
    }

    pub(crate) fn selector(
        self,
        dst: &mut Pixmap,
        rect: [f32; 4],
        caption: &str,
        [on, hot, dim]: [bool; 3],
        cell: f32,
    ) {
        let [x, y, r, b] = rect;
        let index = match (dim, on, hot) {
            (true, true, _) => 4,
            (true, false, _) => 3,
            (_, true, _) => 2,
            (_, _, true) => 1,
            _ => 0,
        };
        stamp(dst, &self.hardware().caps[index], rect);
        if hot {
            stroke_rrect(
                dst,
                x + 2.,
                y + 2.,
                r - x - 4.,
                b - y - 4.,
                4.,
                2.,
                paint(self.text),
            );
        }
        let size = cell
            .min((r - x) * 0.83 / (6.2 * caption.chars().count().max(1) as f32))
            .min((b - y) * 0.54 / 7.);
        let travel = if on { 3. } else { -2. };
        draw_text_5x7_centered(
            dst,
            caption,
            (x + r) * 0.5,
            (y + b) * 0.5 + travel * (b - y) / 112.,
            size,
            paint(if on {
                [10, 16, 21]
            } else if dim {
                self.muted()
            } else {
                self.text
            }),
        );
    }
}

// Keep the outer rail ends fixed even on the two cabinets with inset rails.
pub(super) fn place_tabs(bar: &mut BarRects) {
    let [x, y, _, b] = bar.tab_panel;
    let stride = (bar.tab_arp[2] - x + 8.) / 5.;
    let tab = |i: f32| [x + stride * i, y, x + stride * (i + 1.) - 8., b];
    [bar.tab_panel, bar.tab_output, bar.tab_lfo, bar.tab_arp] =
        [tab(0.), tab(1.), tab(2.), tab(3.)];
}

pub(crate) fn keys_tab(bar: &BarRects) -> [f32; 4] {
    let [x, y, r, b] = bar.tab_arp;
    [r + 8., y, 2. * r - x + 8., b]
}

pub(crate) fn key_wheels(y: f32) -> [[f32; 4]; 2] {
    [186., 352.].map(|x| [x - 68., y + 309., x + 68., y + 581.])
}

const FIRST: u8 = 36;
const LAST: u8 = 84;
const LEFT: i32 = 484;
const PITCH: i32 = 112;
const TOP: i32 = 120;

/// The key edges are half-open. Offset the accidentals away from the
/// centres of D, G and A just as on a physical keyboard.
pub(crate) fn key_rect(note: u8, origin: u32) -> ([u32; 4], bool) {
    let semitone = note - FIRST;
    let octave = i32::from(semitone / 12);
    let (slot, offset) = [
        (0, 0),
        (1, -9),
        (1, 0),
        (2, 9),
        (2, 0),
        (3, 0),
        (4, -10),
        (4, 0),
        (5, 0),
        (5, 0),
        (6, 10),
        (6, 0),
    ][usize::from(semitone % 12)];
    let sharp = matches!(semitone % 12, 1 | 3 | 6 | 8 | 10);
    let x = (LEFT + (octave * 7 + slot) * PITCH + offset - if sharp { 40 } else { 0 }) as u32;
    let y = origin + TOP as u32;
    (
        [
            x,
            y,
            x + if sharp { 80 } else { 112 },
            y + if sharp { 416 } else { 656 },
        ],
        sharp,
    )
}

impl Pack {
    fn key(&self, dst: &mut Pixmap, origin: u32, note: u8, down: bool, latched: bool) {
        let ([x, y, r, b], sharp) = key_rect(note, origin);
        let art = &self.hardware;
        let sprite = if sharp { &art.sharps } else { &art.naturals };
        dst.draw_pixmap(
            x as i32 - if sharp { 12 } else { 0 },
            y as i32,
            sprite[usize::from(down)].as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
        let cx = (x + r) as f32 * 0.5;
        if note.is_multiple_of(12) {
            let label = ["C2", "C3", "C4", "C5", "C6"][usize::from((note - FIRST) / 12)];
            draw_text_5x7_centered(
                dst,
                label,
                cx,
                b as f32 - 119.,
                4.5,
                paint(if down { self.finish.text } else { [49, 42, 35] }),
            );
        }
        if latched && !down {
            self.hardware.pilot(dst, cx, b as f32 - 54., true);
        }
    }
    fn key_plate(&self) -> Pixmap {
        let mut plate = Pixmap::new(3840, 900).expect("keybed");
        let f = self.finish;
        let art = &self.hardware;
        plate.fill(paint(f.plate));
        f.trim_plate(&mut plate, self.skin);
        art.bar(&mut plate, [91., 31., 3749., 119.]);
        art.bar(&mut plate, [91., 779., 3749., 868.]);
        for y in [75., 824.] {
            for x in [135., 3705.] {
                art.screw(&mut plate, x, y);
            }
        }
        draw_text_5x7_centered(&mut plate, "PERFORMANCE", 335., 74., 3.9, paint(f.text));
        draw_text_5x7_centered(&mut plate, "MIDI IN", 270., 206., 4.9, paint(f.legend));
        draw_text_5x7_centered(&mut plate, "PITCH", 186., 635., 3.4, paint(f.legend));
        draw_text_5x7_centered(&mut plate, "MOD", 352., 635., 3.4, paint(f.legend));
        draw_text_5x7_centered(&mut plate, "C2  -  C6", 270., 706., 3., paint(f.legend));
        fill_rrect(&mut plate, 472., 115., 3272., 666., 4., paint([11, 12, 14]));
        for note in FIRST..=LAST {
            if !key_rect(note, 0).1 {
                self.key(&mut plate, 0, note, false, false);
            }
        }
        plate
    }
    pub(in crate::panel) fn draw_keys(
        &self,
        dst: &mut Pixmap,
        y: u32,
        down: KeySet,
        keys: KeySet,
        wheels: [f32; 2],
        hover: Option<HitTarget>,
    ) {
        let plate = self.keybed.get_or_init(|| self.key_plate());
        Self::restore_drawer(dst, plate, y as f32);
        let art = &self.hardware;
        let hovered = match hover {
            Some(HitTarget::KeyWheel(i)) => Some(i),
            _ => None,
        };
        art.wheels(dst, key_wheels(y as f32), wheels, hovered);
        art.pilot(dst, 557., y as f32 + 75., !down.is_empty());
        let mut line = StackStr::<64>::new();
        let _ = write!(
            line,
            "HELD  {:02}     SUSTAIN  {:02}",
            down.len(),
            keys.iter().filter(|&k| !down.contains(k)).count()
        );
        draw_text_5x7_centered(
            dst,
            line.as_str(),
            1920.,
            y as f32 + 824.,
            3.7,
            paint(self.finish.text),
        );
        // Restore the naturals beneath any moved accidental before applying
        // its shadow. No layer accumulates over a previous frame.
        let active = |n: u8| down.contains(n) || keys.contains(n);
        for note in FIRST..=LAST {
            if !key_rect(note, 0).1 && active(note) {
                self.key(dst, y, note, down.contains(note), keys.contains(note));
            }
        }
        for note in FIRST..=LAST {
            if key_rect(note, 0).1 {
                self.key(dst, y, note, down.contains(note), keys.contains(note));
            }
        }
    }
}

#[test]
fn wheel_positions_are_distinct_on_each_cabinet() {
    for theme in THEMES {
        let mut wheel = Pixmap::new(400, 300).expect("wheels");
        let art = theme.hardware();
        assert!(Arc::ptr_eq(&art, &theme.hardware()));
        let slots = [[0., 0., 136., 272.], [200., 0., 336., 272.]];
        let mut previous = wheel.clone();
        for i in 0..=32 {
            let v = i as f32 / 32.;
            wheel.fill(Color::BLACK);
            art.wheels(&mut wheel, slots, [v * 2. - 1., v], None);
            for x in [0, 200] {
                let r = tiny_skia::IntRect::from_xywh(x, 0, 136, 272).unwrap();
                assert!(
                    wheel.clone_rect(r).unwrap().data() != previous.clone_rect(r).unwrap().data(),
                    "{} wheel {x} frame {i}",
                    theme.id
                );
            }
            previous.data_mut().copy_from_slice(wheel.data());
        }
    }
}
