//! Drawing the drawer: the plate, the caps, the readouts, the contour glass and the steps.
use super::*;

pub(crate) const SHARP: [u8; 7] = [
    0b01010, 0b11111, 0b01010, 0b01010, 0b11111, 0b01010, 0b00000,
];

pub(crate) fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::from_rgba8(r, g, b, (a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

pub(crate) fn text_w(text: &str, cell: f32) -> f32 {
    let n = text.chars().count();
    if n == 0 {
        0.0
    } else {
        (n as f32 - 1.0) * 6.2 * cell + 5.0 * cell
    }
}

/// The panel's 5x7 face with a `#` of its own.
pub(crate) fn text_at(pix: &mut Pixmap, text: &str, x0: f32, y0: f32, cell: f32, col: Color) {
    let mut x = x0;
    let mut buf = [0u8; 4];
    for ch in text.chars() {
        if ch == '#' {
            let mut paint = Paint::default();
            paint.set_color(col);
            for (ry, bits) in SHARP.iter().enumerate() {
                for rx in 0..5 {
                    if (bits >> (4 - rx)) & 1 != 0 {
                        if let Some(r) = tiny_skia::Rect::from_xywh(
                            x + rx as f32 * cell,
                            y0 + ry as f32 * cell,
                            cell * 0.94,
                            cell * 0.94,
                        ) {
                            pix.fill_rect(r, &paint, Transform::identity(), None);
                        }
                    }
                }
            }
        } else if ch != ' ' {
            draw_text_5x7(pix, ch.encode_utf8(&mut buf), x, y0, cell, 6.0 * cell, col);
        }
        x += 6.2 * cell;
    }
}

pub(crate) fn text_centered(pix: &mut Pixmap, text: &str, cx: f32, cy: f32, cell: f32, col: Color) {
    text_at(
        pix,
        text,
        cx - text_w(text, cell) * 0.5,
        cy - 3.5 * cell,
        cell,
        col,
    );
}

pub(crate) fn text_right(pix: &mut Pixmap, text: &str, right: f32, cy: f32, cell: f32, col: Color) {
    text_at(
        pix,
        text,
        right - text_w(text, cell),
        cy - 3.5 * cell,
        cell,
        col,
    );
}

/// The largest cell up to `max` that fits `text` in `width`.
pub(crate) fn fit_cell(text: &str, width: f32, max: f32) -> f32 {
    let n = text.chars().count().max(1) as f32;
    max.min(width / ((n - 1.0) * 6.2 + 5.0))
}

pub(crate) fn fill_rect(pix: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, col: Color) {
    if let Some(r) = tiny_skia::Rect::from_xywh(x, y, w.max(0.5), h.max(0.5)) {
        let mut paint = Paint::default();
        paint.set_color(col);
        paint.anti_alias = true;
        pix.fill_rect(r, &paint, Transform::identity(), None);
    }
}

pub(crate) fn stroke_line(pix: &mut Pixmap, pts: &[(f32, f32)], width: f32, col: Color) {
    if pts.len() < 2 {
        return;
    }
    let mut pb = PathBuilder::new();
    pb.move_to(pts[0].0, pts[0].1);
    for p in &pts[1..] {
        pb.line_to(p.0, p.1);
    }
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.set_color(col);
        let stroke = Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        pix.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}

pub(crate) fn fill_poly(pix: &mut Pixmap, pts: &[(f32, f32)], col: Color) {
    if pts.len() < 3 {
        return;
    }
    let mut pb = PathBuilder::new();
    pb.move_to(pts[0].0, pts[0].1);
    for p in &pts[1..] {
        pb.line_to(p.0, p.1);
    }
    pb.close();
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.set_color(col);
        pix.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}

pub(crate) fn circle(
    pix: &mut Pixmap,
    cx: f32,
    cy: f32,
    r: f32,
    fill: Option<Color>,
    stroke: Option<(Color, f32)>,
) {
    let Some(path) = PathBuilder::from_circle(cx, cy, r) else {
        return;
    };
    let mut paint = Paint::default();
    paint.anti_alias = true;
    if let Some(c) = fill {
        paint.set_color(c);
        pix.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
    if let Some((c, w)) = stroke {
        paint.set_color(c);
        let s = Stroke {
            width: w,
            ..Stroke::default()
        };
        pix.stroke_path(&path, &paint, &s, Transform::identity(), None);
    }
}

// The CRT's palette: amber phosphor on smoked glass; ivory for velocity.
pub(crate) const AMBER: (u8, u8, u8) = (255, 168, 58);
pub(crate) const HOT: (u8, u8, u8) = (255, 220, 150);
pub(crate) const GRID: (u8, u8, u8) = (168, 112, 52);
pub(crate) const IVORY: (u8, u8, u8) = (238, 228, 206);
pub(crate) const DIM: (u8, u8, u8) = (196, 150, 92);

pub(crate) fn c3(c: (u8, u8, u8), a: f32) -> Color {
    rgba(c.0, c.1, c.2, a)
}

/// Whether each button's lamp is lit.
pub fn eval_arp_button(b: ArpButton, ui: &ArpUiState, params: &ArpParamsValues) -> bool {
    let pitch = ui.layer == ArpLayer::Pitch;
    match b {
        ArpButton::On => params.on,
        ArpButton::LayerPitch => pitch,
        ArpButton::LayerVelocity => !pitch,
        ArpButton::Draw => ui.draw,
        ArpButton::Invert => {
            if pitch {
                params.pitch_invert
            } else {
                params.vel_invert
            }
        }
        ArpButton::Reverse => {
            if pitch {
                params.pitch_reverse
            } else {
                params.vel_reverse
            }
        }
        ArpButton::Auto => params.auto_steps,
        ArpButton::Skip => !params.rests_ties,
        ArpButton::Wait => params.rests_ties,
        ArpButton::Hold => params.hold,
        ArpButton::Retrigger | ArpButton::AllNotes => false,
    }
}

/// The LED text of each well: `(text, lit)`.
pub fn eval_arp_well(w: ArpWell, view: &ArpView<'_>, model: &ArpModel<'_>) -> (String, bool) {
    let p = model.params;
    let r = model.records;
    match w {
        ArpWell::Shape => {
            let edited = if view.drawn() {
                r.pitch_edited
            } else {
                r.pitch_edits.iter().any(Option::is_some)
            };
            let name = SHAPE_NAMES[p.shape.min(7)];
            (
                if edited {
                    format!("{name}*")
                } else {
                    name.to_owned()
                },
                true,
            )
        }
        ArpWell::Octaves => (format!("{}", p.octaves.clamp(1, 4)), true),
        ArpWell::Rate => (RATE_NAMES[p.rate.min(8)].to_owned(), true),
        ArpWell::Steps => {
            let auto = !view.drawn() && p.auto_steps;
            (format!("{}", view.total()), !auto)
        }
        ArpWell::Gate => (format!("{:.0}%", p.gate), true),
        ArpWell::Swing => (format!("{:.0}%", p.swing), true),
        ArpWell::Pattern => {
            let name = r.pitch_preset.to_ascii_uppercase();
            let name = if name.is_empty() {
                "DRAWN".to_owned()
            } else {
                name
            };
            (
                if r.pitch_edited {
                    format!("{name}*")
                } else {
                    name
                },
                view.drawn(),
            )
        }
        ArpWell::Loop => {
            let beats = view.loop_beats();
            let b = format!("{beats:.2}");
            let b = b.trim_end_matches('0').trim_end_matches('.');
            let unit = if (beats - 1.0).abs() < 1e-9 {
                "BEAT"
            } else {
                "BEATS"
            };
            let seq = model.sequence;
            match seq.step.filter(|_| seq.running && p.on) {
                Some(s) => (format!("STEP {}/{}  {b} {unit}", s + 1, view.total()), true),
                None => (format!("{} STEPS  {b} {unit}", view.total()), p.on),
            }
        }
    }
}

/// Draws the whole arp tab at `ui.origin`: the Cycles plate, the lamps, the LED wells, the
/// contour display and the step tiles. `sk` is the panel's scale (`face.w / 2400`, 1.6 at 4K).
pub fn draw_arp_panel(
    pixmap: &mut Pixmap,
    assets: &ArpPanelAssets,
    ui: &ArpUiState,
    model: &ArpModel<'_>,
    sk: f32,
) {
    draw_drawer(None, None, pixmap, assets, ui, model, sk, None)
}

/// The selector artwork is independent of the moving trace and step lamps.
#[derive(PartialEq)]
pub(crate) struct Selectors {
    lights: u16,
    drawn: bool,
    hover: Option<ArpButton>,
}

/// What a cached plate was drawn for: the stock face's selectors, or a cabinet's fixed
/// hardware (everything but the glass, the steps and the LOOP readout).
#[derive(PartialEq)]
pub(crate) enum PlateKey {
    Stock(Selectors),
    Cabinet(cabinet::Key),
}

pub(crate) struct StockPlate {
    key: PlateKey,
    image: Pixmap,
}

/// Which of the wells to draw: all, all but the LOOP readout, or the LOOP readout alone.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Wells {
    All,
    Fixed,
    Live,
}

/// Which of the glass's layers to paint. The cabinets' drawer is painted in two: what holds
/// still while the arpeggiator runs, then over it the playing step's own marks (the playhead,
/// its bar, its lane column and its tile). Only the second is repainted as the step moves.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Layer {
    All,
    Still,
    Live,
}

impl Layer {
    /// The step to paint as playing: none in the still layer.
    pub(crate) fn playing(self, model: &ArpModel<'_>, total: usize) -> Option<usize> {
        let seq = model.sequence;
        seq.step
            .filter(|_| self != Layer::Still && seq.running && model.params.on)
            .map(|s| s as usize)
            .filter(|s| *s < total)
    }
}

fn keep(cache: &mut Option<StockPlate>, pixmap: &Pixmap, key: PlateKey, oy: f32, size: [u32; 2]) {
    let image = pixmap
        .clone_rect(tiny_skia::IntRect::from_xywh(0, oy as i32, size[0], size[1]).expect("plate"))
        .expect("drawer");
    *cache = Some(StockPlate { key, image });
}

pub(crate) fn draw_drawer(
    stock: Option<&mut Option<StockPlate>>,
    still: Option<&mut Option<Pixmap>>,
    pixmap: &mut Pixmap,
    assets: &ArpPanelAssets,
    ui: &ArpUiState,
    model: &ArpModel<'_>,
    sk: f32,
    cabinet: Option<&crate::panel::wave4::Pack>,
) {
    let (ox, oy) = (ui.origin[0], ui.origin[1]);
    let over = PixmapPaint::default();
    let finish = cabinet.map(|p| p.finish);
    let view = ArpView::of(model);
    let standalone = stock.is_none() && finish.is_none();
    let size = [assets.face.width(), assets.face.height()];
    if let Some(pack) = cabinet {
        // The knobs, caps and readouts hold still while the playhead runs: draw them only
        // when they change, and restore them under each new frame of the glass.
        let fixed = |pixmap: &mut Pixmap| {
            crate::panel::wave4::Pack::restore_drawer(pixmap, pack.arp_plate(assets), oy);
            draw_arp_buttons(pixmap, assets, ui, model, &view, sk, finish);
            draw_arp_wells(pixmap, assets, ui, model, &view, sk, finish, Wells::Fixed);
            cabinet::draw_hardware(pixmap, pack, assets, ui, model, &view);
        };
        match stock {
            Some(cache) => {
                let key = PlateKey::Cabinet(cabinet::Key::of(pack, assets, ui, model, &view));
                if let Some(plate) = cache.as_ref().filter(|p| p.key == key) {
                    crate::panel::wave4::Pack::restore_drawer(pixmap, &plate.image, oy);
                } else {
                    fixed(pixmap);
                    keep(cache, pixmap, key, oy, size);
                }
            }
            None => fixed(pixmap),
        }
        cabinet::draw_lane(
            pixmap,
            assets,
            ui,
            model,
            &view,
            sk,
            pack.finish,
            Layer::Still,
        );
        draw_arp_display(
            pixmap,
            assets,
            ui,
            model,
            &view,
            sk,
            finish,
            false,
            Layer::Still,
        );
        draw_arp_steps(pixmap, assets, ui, model, &view, sk, finish, Layer::Still);
        if let Some(still) = still {
            keep_still(still, pixmap, oy, size);
        }
        draw_live(pixmap, assets, ui, model, sk, pack, true, true);
        return;
    } else {
        if let Some(cache) = stock {
            // Render once at the editor's actual origin. Fractional scan
            // lines would round differently if translated after rasterizing.
            let key = PlateKey::Stock(Selectors {
                lights: assets
                    .buttons
                    .iter()
                    .enumerate()
                    .fold(0, |mask, (i, (button, _))| {
                        mask | (u16::from(eval_arp_button(*button, ui, model.params)) << i)
                    }),
                drawn: view.drawn(),
                hover: match ui.visual_hover() {
                    Some(ArpHover::Button(b)) => Some(b),
                    _ => None,
                },
            });
            if let Some(plate) = cache.as_ref().filter(|p| p.key == key) {
                crate::panel::wave4::Pack::restore_drawer(pixmap, &plate.image, oy);
            } else {
                crate::panel::wave4::Pack::restore_drawer(pixmap, &assets.face, oy);
                let [l, t, r, b] = assets.manifest.plot;
                draw_glass(
                    pixmap,
                    [l, t + oy, r, b + oy],
                    sk,
                    rgba(255, 140, 40, 0.025),
                );
                draw_arp_buttons(pixmap, assets, ui, model, &view, sk, finish);
                keep(cache, pixmap, key, oy, size);
            }
        } else {
            pixmap.draw_pixmap(
                ox.round() as i32,
                oy.round() as i32,
                assets.face.as_ref(),
                &over,
                Transform::identity(),
                None,
            );
            draw_arp_buttons(pixmap, assets, ui, model, &view, sk, finish);
        }
        draw_arp_wells(pixmap, assets, ui, model, &view, sk, finish, Wells::All);
    }
    draw_arp_display(
        pixmap,
        assets,
        ui,
        model,
        &view,
        sk,
        finish,
        standalone,
        Layer::All,
    );
    draw_arp_steps(pixmap, assets, ui, model, &view, sk, finish, Layer::All);
}

/// Keeps the cabinet drawer's still layer (the drawer's full rows) in `still`, reusing its
/// allocation while the size holds.
fn keep_still(still: &mut Option<Pixmap>, pixmap: &Pixmap, oy: f32, size: [u32; 2]) {
    let start = (oy.round() as usize) * pixmap.width() as usize * 4;
    let rows = &pixmap.data()[start..start + (size[0] * size[1]) as usize * 4];
    match still {
        Some(image) if image.width() == size[0] && image.height() == size[1] => {
            image.data_mut().copy_from_slice(rows);
        }
        _ => {
            let mut image = Pixmap::new(size[0], size[1]).expect("still layer");
            image.data_mut().copy_from_slice(rows);
            *still = Some(image);
        }
    }
}

/// Paints a cabinet drawer's live layer over its still one: the LOOP readout (`well`) and
/// the playing step's column through the glass, the lane and the tiles (`column`). Each
/// stays inside its rectangle in [`live_bounds`].
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_live(
    pixmap: &mut Pixmap,
    assets: &ArpPanelAssets,
    ui: &ArpUiState,
    model: &ArpModel<'_>,
    sk: f32,
    pack: &crate::panel::wave4::Pack,
    column: bool,
    well: bool,
) {
    let view = ArpView::of(model);
    let finish = Some(pack.finish);
    if well {
        draw_arp_wells(pixmap, assets, ui, model, &view, sk, finish, Wells::Live);
    }
    if column {
        cabinet::draw_lane(
            pixmap,
            assets,
            ui,
            model,
            &view,
            sk,
            pack.finish,
            Layer::Live,
        );
        draw_arp_display(
            pixmap,
            assets,
            ui,
            model,
            &view,
            sk,
            finish,
            false,
            Layer::Live,
        );
        draw_arp_steps(pixmap, assets, ui, model, &view, sk, finish, Layer::Live);
    }
}

/// Where [`draw_live`] paints, in the frame's pixels: the playing step's column (empty when
/// no step plays) and the LOOP readout.
pub(crate) fn live_bounds(
    assets: &ArpPanelAssets,
    ui: &ArpUiState,
    model: &ArpModel<'_>,
    sk: f32,
) -> [[u32; 4]; 2] {
    let (ox, oy) = (ui.origin[0], ui.origin[1]);
    let m = &assets.manifest;
    let out = |r: [f32; 4]| -> [u32; 4] {
        // Anti-aliased edges reach into the pixel they cross; three more for safety.
        let lo = |v: f32| (v.floor() - 3.0).max(0.0) as u32;
        let hi = |v: f32| (v.ceil() + 3.0).max(0.0) as u32;
        [lo(r[0]), lo(r[1]), hi(r[2]), hi(r[3])]
    };
    let well = assets
        .wells
        .iter()
        .find(|(w, _)| *w == ArpWell::Loop)
        .map_or([0; 4], |(_, i)| {
            let r = m.wells[*i].rect;
            out([r[0] + ox, r[1] + oy, r[2] + ox, r[3] + oy])
        });
    let view = ArpView::of(model);
    let Some(s) = Layer::Live.playing(model, view.total()) else {
        return [[0; 4], well];
    };
    let span = |l: f32, r: f32, pad: f32| {
        let px = |x: f64| l + x as f32 * (r - l);
        let x0 = px(view.phase(s));
        // A note's bar runs to its end (ties reach past the cell) and is at least 3 sk.
        let x1 = px(view.cell_end(s)).max(px(view.end(s)).max(x0 + 3.0 * sk) + pad);
        (x0 - pad, x1)
    };
    let p = [
        m.plot[0] + ox,
        m.plot[1] + oy,
        m.plot[2] + ox,
        m.plot[3] + oy,
    ];
    // The glass: the playhead's 6 sk glow (round caps) and the bar's 7 sk halo.
    let (x0, x1) = span(p[0], p[2], 3.0 * sk);
    let mut r = [x0, p[1] - 7.0 * sk, x1, p[3] + 7.0 * sk];
    // The tile, inside the trough.
    r[1] = r[1].min(m.steps[1] + oy);
    r[3] = r[3].max(m.steps[3] + oy);
    if let Some(lane) = m.lane {
        let (x0, x1) = span(lane[0] + ox, lane[2] + ox, 2.0 * sk);
        r = [
            r[0].min(x0),
            r[1].min(lane[1] + oy - 2.0 * sk),
            r[2].max(x1),
            r[3].max(lane[3] + oy + 2.0 * sk),
        ];
    }
    [out(r), well]
}

pub(crate) fn draw_arp_buttons(
    pixmap: &mut Pixmap,
    assets: &ArpPanelAssets,
    ui: &ArpUiState,
    model: &ArpModel<'_>,
    view: &ArpView<'_>,
    sk: f32,
    finish: Option<crate::panel::wave4::Finish>,
) {
    let (ox, oy) = (ui.origin[0], ui.origin[1]);
    let over = PixmapPaint {
        blend_mode: BlendMode::SourceOver,
        ..PixmapPaint::default()
    };
    let drawn = view.drawn();
    let hover = ui.visual_hover();
    let bs = assets.button_scale();
    let scaled = PixmapPaint {
        blend_mode: BlendMode::SourceOver,
        quality: tiny_skia::FilterQuality::Bicubic,
        ..PixmapPaint::default()
    };
    for (b, i) in &assets.buttons {
        let s = &assets.manifest.buttons[*i];
        let lit = eval_arp_button(*b, ui, model.params);
        if let Some(f) = finish {
            let (x, y, w, h) = (s.pos[0] + ox, s.pos[1] + oy, s.w * 0.5, s.h * 0.5);
            let idle = drawn && matches!(b, ArpButton::Auto | ArpButton::Skip | ArpButton::Wait);
            // Long legends (VELOCITY, ALL NOTES) keep well clear of the cap's bevel.
            let chars = s.label.chars().count().max(1) as f32;
            let cell = f32::min(if s.small { 3. } else { 3.55 }, s.w * 0.72 / (6.2 * chars));
            f.selector(
                pixmap,
                [x - w, y - h, x + w, y + h],
                &s.label,
                [lit, hover == Some(ArpHover::Button(*b)), idle],
                cell,
            );
            continue;
        }
        let (frames, anc) = if s.small {
            (&assets.illum_btn_sm, assets.btn_sm_anchor)
        } else {
            (&assets.illum_btn, assets.btn_anchor)
        };
        let (cx, cy) = (ox + s.pos[0], oy + s.pos[1]);
        if let Some(frame) = frames.get(usize::from(lit)) {
            if (bs - 1.0).abs() < 1e-3 {
                pixmap.draw_pixmap(
                    (cx - anc[0]).round() as i32,
                    (cy - anc[1]).round() as i32,
                    frame.as_ref(),
                    &over,
                    Transform::identity(),
                    None,
                );
            } else {
                // Larger than the atlas cell: scaled about the anchor, filtered.
                let t = Transform::from_row(
                    bs,
                    0.0,
                    0.0,
                    bs,
                    (cx - anc[0] * bs).round(),
                    (cy - anc[1] * bs).round(),
                );
                pixmap.draw_pixmap(0, 0, frame.as_ref(), &scaled, t, None);
            }
        }
        // AUTO and RESTS & TIES do nothing to a drawn shape, so they are dimmed.
        let idle = drawn && matches!(b, ArpButton::Auto | ArpButton::Skip | ArpButton::Wait);
        // The atlases' caps are 80 and 148 px wide: the legend keeps clear of their edges.
        let cap = if s.small { 80.0 } else { 148.0 } * bs;
        let cell = fit_cell(
            &s.label,
            cap - 22.0 * bs,
            if s.small { 1.78 } else { 2.02 } * sk * bs,
        );
        let col = match (lit, idle) {
            (true, false) => rgba(24, 11, 4, 0.95),
            (true, true) => rgba(60, 30, 12, 0.75),
            (false, false) => rgba(216, 178, 138, 0.85),
            (false, true) => rgba(130, 100, 76, 0.55),
        };
        text_centered(pixmap, &s.label, cx, cy, cell, col);
        if hover == Some(ArpHover::Button(*b)) {
            stroke_rrect(
                pixmap,
                cx - s.w * 0.5 - 1.0,
                cy - s.h * 0.5 + 1.0,
                s.w + 2.0,
                s.h - 2.0,
                4.0 * sk,
                1.2 * sk,
                rgba(255, 214, 150, 0.45),
            );
        }
    }
}

pub(crate) fn draw_arp_wells(
    pixmap: &mut Pixmap,
    assets: &ArpPanelAssets,
    ui: &ArpUiState,
    model: &ArpModel<'_>,
    view: &ArpView<'_>,
    sk: f32,
    finish: Option<crate::panel::wave4::Finish>,
    which: Wells,
) {
    let (ox, oy) = (ui.origin[0], ui.origin[1]);
    let hover = ui.visual_hover();
    for (w, i) in &assets.wells {
        let s = &assets.manifest.wells[*i];
        let live = *w == ArpWell::Loop;
        if (which == Wells::Fixed && live) || (which == Wells::Live && !live) {
            continue;
        }
        if s.knob.is_some() {
            // A knob and its seven-segment readout (`cabinet::draw_hardware`).
            continue;
        }
        let r = [
            s.rect[0] + ox,
            s.rect[1] + oy,
            s.rect[2] + ox,
            s.rect[3] + oy,
        ];
        let (cx, cy) = ((r[0] + r[2]) * 0.5, (r[1] + r[3]) * 0.5);
        let width = r[2] - r[0];
        let hovered = hover == Some(ArpHover::Well(*w));
        if hovered {
            fill_rrect(
                pixmap,
                r[0] + 2.0,
                r[1] + 2.0,
                width - 4.0,
                r[3] - r[1] - 4.0,
                3.0 * sk,
                rgba(48, 40, 30, 0.5),
            );
            stroke_rrect(
                pixmap,
                r[0] + 2.0,
                r[1] + 2.0,
                width - 4.0,
                r[3] - r[1] - 4.0,
                3.0 * sk,
                1.2 * sk,
                finish.map_or(rgba(242, 174, 72, 0.6), |f| {
                    crate::panel::wave4::paint(f.trim)
                }),
            );
        }
        let (text, lit) = eval_arp_well(*w, view, model);
        let select = s.kind == "select";
        let room = match s.kind.as_str() {
            // Clear of the chevrons (their inner tips sit ~18 sk in from each edge).
            "select" => width - 2.0 * 24.0 * sk,
            "readout" => width - 36.0 * sk,
            _ => width - 16.0 * sk,
        };
        // As tall as the 72 px wells allow (7 rows of 3.1 sk cells, ~35 px).
        let cell = fit_cell(&text, room, 3.1 * sk);
        let col = if lit {
            finish.map_or(rgba(255, 182, 72, 1.0), |f| {
                crate::panel::wave4::paint(f.lamp)
            })
        } else {
            finish.map_or(rgba(122, 82, 48, 0.7), |f| {
                crate::panel::wave4::paint(f.muted())
            })
        };
        if lit && finish.is_none() {
            text_centered(pixmap, &text, cx, cy, cell, rgba(255, 140, 32, 0.3));
        }
        text_centered(pixmap, &text, cx, cy, cell, col);
        if select {
            let chev = if hovered {
                finish.map_or(rgba(255, 198, 96, 1.0), |f| {
                    crate::panel::wave4::paint(f.text)
                })
            } else {
                finish.map_or(rgba(190, 140, 80, 0.75), |f| {
                    crate::panel::wave4::paint(f.muted())
                })
            };
            draw_chevron(pixmap, r[0] + 14.0 * sk, cy, 8.5 * sk, -1, chev, 2.1 * sk);
            draw_chevron(pixmap, r[2] - 14.0 * sk, cy, 8.5 * sk, 1, chev, 2.1 * sk);
        }
        if s.kind == "drag" {
            // A thin LED bar along the well's floor: where the value sits in its range.
            if let Some(param) = w.param() {
                let (lo, hi, _) = param.range();
                let f = ((model.params.get(param) - lo) / (hi - lo)).clamp(0.0, 1.0);
                let (bx, by, bw) = (r[0] + 6.0 * sk, r[3] - 5.0 * sk, width - 12.0 * sk);
                fill_rect(pixmap, bx, by, bw, 1.5 * sk, rgba(90, 60, 30, 0.45));
                // Nothing at 0 %; at least 2 px otherwise (a sub-pixel AA rect straddling a
                // pixel edge trips tiny-skia's hairline debug assertion).
                if f > 0.0 {
                    fill_rect(
                        pixmap,
                        bx,
                        by,
                        (bw * f).max(2.0),
                        1.5 * sk,
                        finish.map_or(rgba(255, 170, 60, 0.85), |f| {
                            crate::panel::wave4::paint(f.lamp)
                        }),
                    );
                }
            }
        }
    }
}

pub(crate) fn draw_glass(pixmap: &mut Pixmap, p: [f32; 4], sk: f32, wash: Color) {
    let (pw, ph) = (p[2] - p[0], p[3] - p[1]);
    // Faint phosphor wash and scanlines on the glass.
    fill_rect(pixmap, p[0], p[1], pw, ph, wash);
    let mut yy = p[1];
    while yy < p[3] {
        fill_rect(pixmap, p[0], yy, pw, 1.0, rgba(0, 0, 0, 0.18));
        yy += 4.0 * sk * 0.75;
    }
}
pub(crate) fn draw_arp_display(
    pixmap: &mut Pixmap,
    assets: &ArpPanelAssets,
    ui: &ArpUiState,
    model: &ArpModel<'_>,
    view: &ArpView<'_>,
    sk: f32,
    finish: Option<crate::panel::wave4::Finish>,
    needs_glass: bool,
    layer: Layer,
) {
    let still = layer != Layer::Live;
    let amber_ink = finish.map_or(AMBER, |f| f.lamp.into());
    let dim_ink = finish.map_or(DIM, |f| f.muted().into());
    let ivory_ink = finish.map_or(IVORY, |f| f.text.into());
    let hot_ink = finish.map_or(HOT, |f| {
        crate::panel::wave4::blend(f.lamp, [255; 3], 0.6).into()
    });
    let grid_ink = finish.map_or(GRID, |f| {
        crate::panel::wave4::blend(f.glass, f.lamp, 0.65).into()
    });
    let (ox, oy) = (ui.origin[0], ui.origin[1]);
    let m = &assets.manifest;
    let p = [
        m.plot[0] + ox,
        m.plot[1] + oy,
        m.plot[2] + ox,
        m.plot[3] + oy,
    ];
    let (pw, ph) = (p[2] - p[0], p[3] - p[1]);
    let px = |x: f64| p[0] + x as f32 * pw;
    let py = |y: f64| p[1] + (1.0 - y as f32) * ph;
    let v = view.view();
    let (n, total) = (view.tones(), view.total());
    let velocity = ui.layer == ArpLayer::Velocity;
    let hover = ui.visual_hover();
    // Off, or previewing without a chord: the trace is dimmer.
    let live = if model.params.on && !view.preview {
        1.0
    } else {
        0.62
    };
    let rail_cell = 2.0 * sk;
    // The rail between the glass's edge and the plot: labels shrink to fit it.
    let rail_right = p[0] - 14.0 * sk;
    let rail_room = rail_right - (m.display[0] + ox + 6.0 * sk);

    // The still layer: the glass, its guides and the step grid.
    if still {
        if needs_glass {
            draw_glass(pixmap, p, sk, rgba(255, 140, 40, 0.025));
        }

        // Horizontal pitch guide lines:
        // - When real keys are held, show the exact held pitch collection (sorted bottom-to-top).
        // - When no keys are held, show clean relative contour range (LOW / MID / HIGH) — never fake fixed pitches.
        if view.preview && !velocity {
            for (frac, lbl) in [
                (1.0f64, Some("HIGH")),
                (0.75, None),
                (0.50, Some("MID")),
                (0.25, None),
                (0.0, Some("LOW")),
            ] {
                let y = py(frac);
                let major = lbl.is_some();
                stroke_line(
                    pixmap,
                    &[(p[0], y), (p[2], y)],
                    if major { 1.5 * sk } else { 1.0 * sk },
                    c3(grid_ink, if major { 0.36 } else { 0.18 }),
                );
                if let Some(name) = lbl {
                    let cell = fit_cell(name, rail_room, rail_cell * 0.9);
                    text_right(pixmap, name, rail_right, y, cell, c3(dim_ink, 0.78));
                }
            }
        } else if !velocity {
            let low = view.pool.pitch[0];
            let room = if n > 1 { ph / (n - 1) as f32 } else { ph };
            for i in 0..n {
                let y = py(view.level(i as i32));
                let pitch = view.pool.pitch[i];
                let octave = i > 0 && (pitch - low).is_multiple_of(12);
                stroke_line(
                    pixmap,
                    &[(p[0], y), (p[2], y)],
                    if octave { 1.8 * sk } else { 1.2 * sk },
                    c3(grid_ink, if octave { 0.55 } else { 0.28 } * live),
                );
                if octave || i == 0 || i == n - 1 || room >= 8.5 * rail_cell {
                    let name = note_name(pitch);
                    let cell = fit_cell(&name, rail_room, rail_cell);
                    text_right(pixmap, &name, rail_right, y, cell, c3(dim_ink, 0.92));
                }
            }
        }
        if velocity {
            for pct in [100.0f64, 50.0, 0.0] {
                let y = py(pct / 100.0);
                stroke_line(
                    pixmap,
                    &[(p[0], y), (p[2], y)],
                    1.2 * sk,
                    c3(ivory_ink, 0.16),
                );
                let t = format!("{pct:.0}%");
                text_right(
                    pixmap,
                    &t,
                    rail_right,
                    y,
                    fit_cell(&t, rail_room, rail_cell),
                    c3(ivory_ink, 0.8),
                );
            }
        }

        // Where each step starts; the beats stronger.
        let (num, den) = RATE_BEATS[view.settings.rate.min(8)];
        let beats = f64::from(num) / f64::from(den);
        for i in 0..total {
            let x = px(view.phase(i));
            let b = i as f64 * beats;
            let beat = (b - b.round()).abs() < 1e-6;
            stroke_line(
                pixmap,
                &[(x, p[1]), (x, p[3])],
                if beat { 1.5 * sk } else { 1.0 * sk },
                c3(grid_ink, if beat { 0.42 } else { 0.18 } * live),
            );
        }
    }

    // The playhead: the column of the step sounding.
    let playing = layer.playing(model, total);
    if let Some(s) = playing {
        let (x0, x1) = (px(view.phase(s)), px(view.cell_end(s)));
        fill_rect(
            pixmap,
            x0,
            p[1],
            x1 - x0,
            ph,
            finish.map_or(rgba(255, 150, 40, 0.10), |f| f.glow(26)),
        );
        stroke_line(
            pixmap,
            &[(x0, p[1]), (x0, p[3])],
            6.0 * sk,
            finish.map_or(rgba(255, 150, 40, 0.22), |f| f.glow(56)),
        );
        stroke_line(
            pixmap,
            &[(x0, p[1]), (x0, p[3])],
            2.0 * sk,
            c3(hot_ink, 0.95),
        );
    }
    let corners = view.vertices();
    let quiet = if velocity { 0.45 } else { 1.0 } * live;
    if still {
        if let Some(h) = ui.hovered_step.filter(|h| *h < total) {
            let (x0, x1) = (px(view.phase(h)), px(view.cell_end(h)));
            fill_rect(
                pixmap,
                x0,
                p[1],
                x1 - x0,
                ph,
                finish.map_or(rgba(255, 230, 190, 0.04), |f| c3(f.text.into(), 0.04)),
            );
        }

        // The contour: the drawn points, or the algorithm's corners.
        let contour: Vec<(f64, f64)> = if view.drawn() {
            let mut shown: Vec<At> = model
                .records
                .pitch_points
                .iter()
                .map(|q| view.shown(ArpLayer::Pitch, q))
                .collect();
            shown.sort_by(|a, b| a.x.total_cmp(&b.x));
            shown.iter().map(|a| (a.x, a.y)).collect()
        } else {
            corners.iter().map(|c| (c.1, c.2)).collect()
        };
        if !contour.is_empty() {
            let pts: Vec<(f32, f32)> = contour.iter().map(|(x, y)| (px(*x), py(*y))).collect();
            let mut area = pts.clone();
            area.push((p[2], p[3]));
            area.push((p[0], p[3]));
            if let (Some(first), Some(last)) = (pts.first().copied(), pts.last().copied()) {
                // Hold the ends flat to the plot's edges.
                area.insert(0, (p[0], first.1));
                area.insert(area.len() - 2, (p[2], last.1));
            }
            fill_poly(pixmap, &area, c3(amber_ink, 0.07 * quiet));
            stroke_line(pixmap, &pts, 11.0 * sk, c3(amber_ink, 0.12 * quiet));
            stroke_line(pixmap, &pts, 5.5 * sk, c3(amber_ink, 0.22 * quiet));
            stroke_line(pixmap, &pts, 2.2 * sk, c3(amber_ink, 0.95 * quiet));
        }

        // What plays: when keys are held, glowing quantized bars on the live pitch collection;
        // when no keys are held, subtle sampling ticks along the continuous curve.
    }
    if view.preview {
        if !velocity && still {
            for i in 0..total {
                if v.kind(i as i64) != StepKind::Note {
                    continue;
                }
                let x_phase = view.phase(i);
                let y_val = if view.drawn() {
                    let gx = i as f64 / total as f64;
                    let sx = if view.settings.pitch_reverse {
                        1.0 - gx
                    } else {
                        gx
                    };
                    let mut raw = 0.5;
                    let pts = &model.records.pitch_points;
                    if let Some(last) = pts.last() {
                        raw = last.y;
                        for w in pts.windows(2) {
                            if sx <= w[1].x {
                                let dx = w[1].x - w[0].x;
                                raw = if dx.abs() < 1e-12 {
                                    w[1].y
                                } else {
                                    w[0].y + (w[1].y - w[0].y) * (sx - w[0].x) / dx
                                };
                                break;
                            }
                        }
                    }
                    if view.settings.pitch_invert {
                        1.0 - raw
                    } else {
                        raw
                    }
                } else {
                    view.level(v.rank_for(i as i64).max(0))
                };
                circle(
                    pixmap,
                    px(x_phase),
                    py(y_val.clamp(0.0, 1.0)),
                    3.2 * sk,
                    Some(c3(amber_ink, 0.55)),
                    None,
                );
            }
        }
    } else {
        for i in 0..total {
            // The live layer repaints the playing step's bar alone, lit.
            if v.kind(i as i64) != StepKind::Note || (!still && playing != Some(i)) {
                continue;
            }
            let rank = v.rank_for(i as i64);
            if rank < 0 {
                continue;
            }
            let (start, end) = (view.phase(i), view.end(i));
            let (x0, x1) = (px(start), px(end).max(px(start) + 3.0 * sk));
            let y = py(view.level(rank));
            let hot = playing == Some(i);
            let hovered = ui.hovered_step == Some(i);
            let strength = (0.35 + 0.65 * v.velocity_at(i as i64) as f32 / 100.0) * quiet;
            let core = if hot || hovered { hot_ink } else { amber_ink };
            fill_rrect(
                pixmap,
                x0 - 2.0 * sk,
                y - 7.0 * sk,
                x1 - x0 + 4.0 * sk,
                14.0 * sk,
                6.0 * sk,
                c3(amber_ink, if hot { 0.35 } else { 0.14 } * strength),
            );
            fill_rrect(
                pixmap,
                x0,
                y - 3.5 * sk,
                x1 - x0,
                7.0 * sk,
                3.0 * sk,
                c3(core, if hot { 1.0 } else { strength }),
            );
        }
    }

    if !still {
        return;
    }
    let handle = |pix: &mut Pixmap, at: At, on: bool, filled: bool, ink: (u8, u8, u8)| {
        let r = if on { 8.5 } else { 6.5 } * sk;
        let (x, y) = (px(at.x), py(at.y));
        circle(
            pix,
            x,
            y,
            r + 5.0 * sk,
            Some(c3(ink, if on { 0.25 } else { 0.10 })),
            None,
        );
        circle(
            pix,
            x,
            y,
            r,
            Some(if filled {
                c3(ink, 1.0)
            } else {
                rgba(10, 9, 8, 1.0)
            }),
            Some((c3(ink, 1.0), 2.4 * sk)),
        );
    };
    if velocity {
        // Each step's velocity, the contour that gives them, and its points.
        for i in 0..total {
            let rest = v.kind(i as i64) != StepKind::Note;
            circle(
                pixmap,
                px(view.phase(i)),
                py(f64::from(v.velocity_at(i as i64)) / 100.0),
                if rest { 3.0 } else { 4.6 } * sk,
                Some(c3(ivory_ink, if rest { 0.4 } else { 1.0 })),
                None,
            );
        }
        let mut shown: Vec<(i64, At)> = model
            .records
            .velocity_points
            .iter()
            .map(|q| (q.id, view.shown(ArpLayer::Velocity, q)))
            .collect();
        shown.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
        let flat = if view.settings.velocity_invert {
            0.01
        } else {
            1.0
        };
        let curve: Vec<(f32, f32)> = if shown.is_empty() {
            vec![(px(0.0), py(flat)), (px(1.0), py(flat))]
        } else {
            shown.iter().map(|(_, a)| (px(a.x), py(a.y))).collect()
        };
        stroke_line(pixmap, &curve, 7.0 * sk, c3(ivory_ink, 0.12));
        stroke_line(pixmap, &curve, 2.4 * sk, c3(ivory_ink, 0.95));
        for (id, at) in shown {
            let on = ui.point == Some(id) || hover == Some(ArpHover::Point(id));
            handle(pixmap, at, on, on, ivory_ink);
        }
    } else if view.drawn() {
        for q in &model.records.pitch_points {
            let at = view.shown(ArpLayer::Pitch, q);
            let on = ui.point == Some(q.id) || hover == Some(ArpHover::Point(q.id));
            handle(pixmap, at, on, on, amber_ink);
        }
    } else {
        // The algorithm's corners; a step whose pitch was set by hand is filled.
        for (step, x, level) in &corners {
            let Some(i) = *step else { continue };
            let source = v.source_step(i as i64);
            let edited = model.records.pitch_edits[source].is_some();
            handle(
                pixmap,
                At { x: *x, y: *level },
                ui.step == Some(source),
                edited,
                amber_ink,
            );
        }
        for i in 0..total {
            let source = v.source_step(i as i64);
            let rank = v.rank_for(i as i64);
            let corner = corners.iter().any(|c| c.0 == Some(i));
            if model.records.pitch_edits[source].is_some() && !corner && rank >= 0 {
                handle(
                    pixmap,
                    At {
                        x: view.phase(i),
                        y: view.level(rank),
                    },
                    ui.step == Some(source),
                    true,
                    amber_ink,
                );
            }
        }
    }

    // Corner legends, on the glass strip above the plot.
    let legend = 1.55 * sk;
    let ly = m.legend_y.map_or(p[1] - 12.0 * sk, |y| y + oy);
    let mode = match (ui.layer, ui.draw) {
        (ArpLayer::Pitch, false) => "PITCH",
        (ArpLayer::Pitch, true) => "PITCH  DRAW",
        (ArpLayer::Velocity, false) => "VELOCITY",
        (ArpLayer::Velocity, true) => "VELOCITY  DRAW",
    };
    text_at(
        pixmap,
        mode,
        p[0] + 16.0 * sk,
        ly - 3.5 * legend,
        legend,
        c3(dim_ink, 0.7),
    );
    if view.preview {
        let t = if ui.draw {
            "HOLD KEYS TO PLAY - FREEHAND CONTOUR"
        } else {
            "HOLD KEYS TO PLAY - FREE CONTOUR"
        };
        text_right(pixmap, t, p[2] - 16.0 * sk, ly, legend, c3(dim_ink, 0.78));
    } else if !model.params.on {
        text_right(
            pixmap,
            "ARP OFF (HOLDING LIVE KEYS)",
            p[2] - 16.0 * sk,
            ly,
            legend,
            c3(dim_ink, 0.78),
        );
    }
}

pub(crate) fn draw_arp_steps(
    pixmap: &mut Pixmap,
    assets: &ArpPanelAssets,
    ui: &ArpUiState,
    model: &ArpModel<'_>,
    view: &ArpView<'_>,
    sk: f32,
    finish: Option<crate::panel::wave4::Finish>,
    layer: Layer,
) {
    let amber_ink = finish.map_or(AMBER, |f| f.lamp.into());
    let dim_ink = finish.map_or(DIM, |f| f.muted().into());
    let hot_ink = finish.map_or(HOT, |f| {
        crate::panel::wave4::blend(f.lamp, [255; 3], 0.6).into()
    });
    // A step's note name: the cabinet's readout lamp softened by its lettering (the stock
    // face keeps its warm tan).
    let note_ink = finish.map_or(rgba(236, 196, 140, 0.92), |f| {
        c3(
            crate::panel::wave4::blend(f.text, f.lamp, 0.55).into(),
            0.95,
        )
    });
    let (ox, oy) = (ui.origin[0], ui.origin[1]);
    let m = &assets.manifest;
    let p = [m.plot[0] + ox, m.plot[2] + ox];
    let s = [m.steps[1] + oy, m.steps[3] + oy];
    let pw = p[1] - p[0];
    let v = view.view();
    let total = view.total();
    let playing = layer.playing(model, total);
    let gap = if total > 32 { 1.5 } else { 3.0 } * sk;
    let (y, h) = (s[0] + 6.0 * sk, s[1] - s[0] - 12.0 * sk);
    for i in 0..total {
        // The live layer repaints the playing step's tile alone, lit.
        if layer == Layer::Live && playing != Some(i) {
            continue;
        }
        let x0 = p[0] + view.phase(i) as f32 * pw;
        let x1 = p[0] + view.cell_end(i) as f32 * pw;
        let (x, w) = (x0 + gap, (x1 - x0 - 2.0 * gap).max(2.0));
        let hot = playing == Some(i);
        let hovered = ui.hovered_step == Some(i);
        let kind = v.kind(i as i64);
        fill_rrect(
            pixmap,
            x,
            y,
            w,
            h,
            3.0 * sk,
            if hot {
                finish.map_or(rgba(84, 52, 18, 0.95), |f| f.row(true))
            } else {
                finish.map_or(rgba(20, 19, 18, 0.92), |f| {
                    crate::panel::wave4::paint(f.glass)
                })
            },
        );
        stroke_rrect(
            pixmap,
            x,
            y,
            w,
            h,
            3.0 * sk,
            if hot { 2.0 } else { 1.3 } * sk,
            if hot {
                c3(hot_ink, 1.0)
            } else if hovered {
                c3(dim_ink, 0.8)
            } else {
                finish.map_or(rgba(84, 72, 58, 0.75), |f| c3(f.trim.into(), 0.75))
            },
        );
        if hot {
            fill_rrect(
                pixmap,
                x + 3.0 * sk,
                y + h - 4.5 * sk,
                w - 6.0 * sk,
                2.5 * sk,
                1.2 * sk,
                c3(amber_ink, 1.0),
            );
        }
        let (cx, cy) = (x + w * 0.5, y + h * 0.5);
        let ink = if hot {
            c3(hot_ink, 1.0)
        } else {
            c3(dim_ink, 0.85)
        };
        match kind {
            StepKind::Note => {
                if view.preview {
                    let lbl = format!("{}", i + 1);
                    let cell = fit_cell(&lbl, w - 6.0 * sk, 2.2 * sk);
                    if cell >= 0.9 * sk {
                        text_centered(pixmap, &lbl, cx, cy, cell, c3(dim_ink, 0.65));
                    }
                } else if let Some(note) = view.sounding(i) {
                    let name = note_name(note);
                    // 7 rows of 2.6 sk cells: ~29 px names in the 63 px tiles.
                    let cell = fit_cell(&name, w - 6.0 * sk, 2.6 * sk);
                    if cell >= 0.9 * sk {
                        let col = if hot { c3(hot_ink, 1.0) } else { note_ink };
                        text_centered(pixmap, &name, cx, cy, cell, col);
                    }
                }
            }
            StepKind::Rest => {
                let d = (w * 0.18).min(9.0 * sk);
                stroke_line(pixmap, &[(cx - d, cy - d), (cx + d, cy + d)], 2.2 * sk, ink);
                stroke_line(pixmap, &[(cx - d, cy + d), (cx + d, cy - d)], 2.2 * sk, ink);
            }
            StepKind::Tie => {
                let half = (w * 0.5 - 4.0 * sk).min(20.0 * sk).max(2.0);
                let mut pb = PathBuilder::new();
                pb.move_to(cx - half, cy + 4.5 * sk);
                pb.quad_to(cx, cy - 10.0 * sk, cx + half, cy + 4.5 * sk);
                if let Some(path) = pb.finish() {
                    let mut paint = Paint::default();
                    paint.anti_alias = true;
                    paint.set_color(ink);
                    let st = Stroke {
                        width: 2.2 * sk,
                        line_cap: LineCap::Round,
                        ..Stroke::default()
                    };
                    pixmap.stroke_path(&path, &paint, &st, Transform::identity(), None);
                }
            }
        }
    }
}
