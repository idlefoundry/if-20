//! The editor's own state of the drawer, what is under the pointer and what a gesture does.
use super::*;

/// What is under the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ArpHit {
    Button(ArpButton),
    /// A well; `right` is its right half (select wells step up there, down on the left).
    Well {
        well: ArpWell,
        right: bool,
    },
    /// A contour point of the layer showing.
    Point(i64),
    /// The plot, at a place of the graph as shown.
    Plot(At),
    /// A step tile.
    Step(usize),
}

/// Pointer highlights that affect the ARP panel's pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ArpHover {
    Button(ArpButton),
    Well(ArpWell),
    Point(i64),
}

/// What the coordinator does after a pointer event.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq)]
pub enum ArpAction {
    /// Flip a toggle (send `params.stepped(p, 1)`).
    ToggleParam(ArpParam),
    /// Set a plain value (radio buttons: SKIP / WAIT).
    SetParam {
        param: ArpParam,
        value: f32,
    },
    /// Step a choice or count by clicks (send `params.stepped(param, delta)`).
    StepParam {
        param: ArpParam,
        delta: i32,
    },
    /// A drag's new plain value (GATE / SWING), between `BeginGesture` and `EndGesture`.
    DragParam {
        param: ArpParam,
        value: f32,
    },
    BeginGesture(ArpParam),
    EndGesture(ArpParam),
    /// Store these records (`PersistedArpRecords::set_records`).
    UpdateRecords(Records),
    /// Atomically set a parameter (e.g. switch SHAPE -> DRAWN) and update records in one gesture.
    SetParamAndRecords {
        param: ArpParam,
        value: f32,
        records: Records,
    },
    /// Only the editor's own view changed (layer, DRAW, hover): redraw.
    Ui,
}

/// Modifier keys and buttons with a press.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArpModifiers {
    /// A step press ties; a well steps by 4 (STEPS) and GATE/SWING drag finely.
    pub shift: bool,
    /// Takes a point away / clears a step's pitch edit.
    pub alt: bool,
    /// The right button: as `alt` on the graph, as `shift` on the steps.
    pub right: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Drag {
    Param {
        param: ArpParam,
        start: f32,
        start_y: f32,
    },
    Point(i64),
    Sketch(At),
}

/// The editor's own state of the arp tab.
#[derive(Clone, Debug)]
pub struct ArpUiState {
    /// Where the panel's top-left sits in the editor's 4K frame.
    pub origin: [f32; 2],
    pub layer: ArpLayer,
    pub draw: bool,
    pub hover: Option<ArpHit>,
    /// The step column under the pointer (plot or tiles).
    pub hovered_step: Option<usize>,
    /// The point in hand (or last taken) of the layer showing.
    pub point: Option<i64>,
    /// The source step whose pitch was last set.
    pub step: Option<usize>,
    pub(super) drag: Option<Drag>,
    pub(super) last_point_click: Option<(Instant, i64)>,
}

impl Default for ArpUiState {
    fn default() -> Self {
        Self {
            origin: [0.0, 0.0],
            layer: ArpLayer::Pitch,
            draw: false,
            hover: None,
            hovered_step: None,
            point: None,
            step: None,
            drag: None,
            last_point_click: None,
        }
    }
}

impl ArpUiState {
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub(crate) fn visual_hover(&self) -> Option<ArpHover> {
        match self.hover {
            Some(ArpHit::Button(button)) if !self.dragging() => Some(ArpHover::Button(button)),
            Some(ArpHit::Well { well, .. }) => Some(ArpHover::Well(well)),
            Some(ArpHit::Point(id)) if self.point != Some(id) => Some(ArpHover::Point(id)),
            _ => None,
        }
    }
}

/// How near (4K px) a press must land to take a contour point.
pub(crate) const REACH: f32 = 22.0;

pub(crate) fn inside(r: [f32; 4], x: f32, y: f32) -> bool {
    x >= r[0] && x <= r[2] && y >= r[1] && y <= r[3]
}

pub(crate) fn plot_at(plot: [f32; 4], x: f32, y: f32) -> At {
    At {
        x: f64::from((x - plot[0]) / (plot[2] - plot[0])).clamp(0.0, 1.0),
        y: f64::from(1.0 - (y - plot[1]) / (plot[3] - plot[1])).clamp(0.0, 1.0),
    }
}

/// What is at editor point `(x, y)` (the editor's 4K frame).
pub fn hit_test_arp(
    ui: &ArpUiState,
    assets: &ArpPanelAssets,
    model: &ArpModel<'_>,
    x: f32,
    y: f32,
) -> Option<ArpHit> {
    let (lx, ly) = (x - ui.origin[0], y - ui.origin[1]);
    let m = &assets.manifest;
    for (b, i) in &assets.buttons {
        let s = &m.buttons[*i];
        if (lx - s.pos[0]).abs() <= s.w * 0.5 && (ly - s.pos[1]).abs() <= s.h * 0.5 {
            return Some(ArpHit::Button(*b));
        }
    }
    for (w, i) in &assets.wells {
        let s = &m.wells[*i];
        if *w != ArpWell::Loop && inside(s.rect, lx, ly) {
            return Some(ArpHit::Well {
                well: *w,
                right: lx > (s.rect[0] + s.rect[2]) * 0.5,
            });
        }
    }
    // The other layer's lane, under the plot: a press there edits that layer.
    if m.lane.is_some_and(|lane| inside(lane, lx, ly)) {
        return Some(ArpHit::Button(match ui.layer {
            ArpLayer::Pitch => ArpButton::LayerVelocity,
            ArpLayer::Velocity => ArpButton::LayerPitch,
        }));
    }
    let p = m.plot;
    let grab = [p[0] - REACH, p[1] - REACH, p[2] + REACH, p[3] + REACH];
    if inside(grab, lx, ly) && inside(m.display, lx, ly) {
        let view = ArpView::of(model);
        if let Some(points) = view.points(ui.layer) {
            let (pw, ph) = (p[2] - p[0], p[3] - p[1]);
            let near = points
                .iter()
                .map(|q| {
                    let at = view.shown(ui.layer, q);
                    let px = p[0] + at.x as f32 * pw;
                    let py = p[1] + (1.0 - at.y as f32) * ph;
                    (q.id, (px - lx).hypot(py - ly))
                })
                .filter(|(_, d)| *d <= REACH)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((id, _)) = near {
                return Some(ArpHit::Point(id));
            }
        }
        return Some(ArpHit::Plot(plot_at(p, lx, ly)));
    }
    let s = m.steps;
    if inside(s, lx, ly) && lx >= p[0] && lx <= p[2] {
        let view = ArpView::of(model);
        let at = plot_at(p, lx, ly);
        return Some(ArpHit::Step(view.cell_at(at.x)));
    }
    None
}

/// Seeds `r.pitch_points` from the currently visible algorithmic curve when promoting to `Drawn`,
/// guaranteeing endpoints at `x = 0.0` and `x = 1.0` so points move completely freely afterwards.
pub(crate) fn promote_pitch_to_drawn(view: &ArpView<'_>, r: &mut Records) {
    let mut pts: Vec<Point> = Vec::new();
    let corners = view.vertices();
    let mut next_id = 1i64;
    for &(_, x, y) in &corners {
        let src = view.source(ArpLayer::Pitch, At { x, y });
        let sx = src.x.clamp(0.0, 1.0);
        let sy = src.y.clamp(PITCH_MIN_Y, 1.0);
        if pts.iter().all(|q| (q.x - sx).abs() > 1e-4) && pts.len() < MAX_POINTS {
            pts.push(Point {
                id: next_id,
                x: sx,
                y: sy,
            });
            next_id += 1;
        }
    }
    pts.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.id.cmp(&b.id)));
    if pts.is_empty() {
        pts = arp_contour::preset_points("rise").unwrap_or_default();
    } else {
        if pts.first().is_some_and(|p| p.x > 1e-4) {
            let y0 = pts[0].y;
            pts.insert(
                0,
                Point {
                    id: next_id,
                    x: 0.0,
                    y: y0,
                },
            );
            next_id += 1;
        }
        if pts.last().is_some_and(|p| p.x < 1.0 - 1e-4) {
            let y1 = pts[pts.len() - 1].y;
            pts.push(Point {
                id: next_id,
                x: 1.0,
                y: y1,
            });
        }
        if let Some(f) = pts.first_mut() {
            f.x = 0.0;
        }
        if let Some(l) = pts.last_mut() {
            l.x = 1.0;
        }
    }
    r.pitch_points = pts;
    r.pitch_edited = true;
}

/// RETRIG and ALL NOTES: `arp_contour`'s one-shot actions for the chord held (or the
/// preview chord the glass shows). Nothing to change is no change.
fn repeats(model: &ArpModel<'_>, action: Repeats) -> ArpAction {
    let view = ArpView::of(model);
    // The pool repeats the chord over octaves; the action rebuilds it from the chord.
    let chord: Vec<u8> = if view.preview {
        PREVIEW_CHORD.to_vec()
    } else {
        model.sequence.keys.iter().collect()
    };
    match apply_repeats(&view.settings, model.records, &chord, action) {
        Ok((records, _)) => ArpAction::UpdateRecords(records),
        Err(_) => ArpAction::Ui,
    }
}

/// A press. Returns what to do; `ArpAction::Ui` when only the view changed.
pub fn on_arp_pointer_down(
    ui: &mut ArpUiState,
    assets: &ArpPanelAssets,
    model: &ArpModel<'_>,
    x: f32,
    y: f32,
    mods: ArpModifiers,
) -> Option<ArpAction> {
    let hit = hit_test_arp(ui, assets, model, x, y)?;
    ui.hover = Some(hit);
    let params = model.params;
    let layer_param = |pitch: ArpParam, velocity: ArpParam| match ui.layer {
        ArpLayer::Pitch => pitch,
        ArpLayer::Velocity => velocity,
    };
    match hit {
        ArpHit::Button(b) => Some(match b {
            ArpButton::On => ArpAction::ToggleParam(ArpParam::On),
            ArpButton::LayerPitch => {
                ui.layer = ArpLayer::Pitch;
                ui.point = None;
                ArpAction::Ui
            }
            ArpButton::LayerVelocity => {
                ui.layer = ArpLayer::Velocity;
                ui.point = None;
                ArpAction::Ui
            }
            ArpButton::Draw => {
                ui.draw = !ui.draw;
                if ui.draw && ui.layer == ArpLayer::Pitch && params.shape != Shape::Drawn as usize {
                    ArpAction::SetParam {
                        param: ArpParam::Shape,
                        value: Shape::Drawn as usize as f32,
                    }
                } else {
                    ArpAction::Ui
                }
            }
            ArpButton::Invert => {
                ArpAction::ToggleParam(layer_param(ArpParam::PitchInvert, ArpParam::VelInvert))
            }
            ArpButton::Reverse => {
                ArpAction::ToggleParam(layer_param(ArpParam::PitchReverse, ArpParam::VelReverse))
            }
            ArpButton::Auto => ArpAction::ToggleParam(ArpParam::AutoSteps),
            ArpButton::Skip => ArpAction::SetParam {
                param: ArpParam::RestsTies,
                value: 0.0,
            },
            ArpButton::Wait => ArpAction::SetParam {
                param: ArpParam::RestsTies,
                value: 1.0,
            },
            ArpButton::Hold => ArpAction::ToggleParam(ArpParam::Hold),
            ArpButton::Retrigger => repeats(model, Repeats::Retrigger),
            ArpButton::AllNotes => repeats(model, Repeats::AllNotes),
        }),
        ArpHit::Well { well, right } => {
            let sign = if right { 1 } else { -1 };
            match well {
                ArpWell::Gate | ArpWell::Swing => {
                    let param = well.param()?;
                    ui.drag = Some(Drag::Param {
                        param,
                        start: params.get(param),
                        start_y: y,
                    });
                    Some(ArpAction::BeginGesture(param))
                }
                ArpWell::Pattern => {
                    let next = step_preset(model.records, sign);
                    if params.shape != Shape::Drawn as usize {
                        Some(ArpAction::SetParamAndRecords {
                            param: ArpParam::Shape,
                            value: Shape::Drawn as usize as f32,
                            records: next,
                        })
                    } else {
                        Some(ArpAction::UpdateRecords(next))
                    }
                }
                ArpWell::Loop => None,
                _ => {
                    let param = well.param()?;
                    let delta = if well == ArpWell::Steps && mods.shift {
                        4 * sign
                    } else {
                        sign
                    };
                    Some(ArpAction::StepParam { param, delta })
                }
            }
        }
        ArpHit::Point(id) => {
            let view = ArpView::of(model);
            let mut r = model.records.clone();
            if mods.alt || mods.right {
                ui.point = None;
                ui.last_point_click = None;
                return remove_point(&mut r, ui.layer, id).then_some(ArpAction::UpdateRecords(r));
            }
            let now = Instant::now();
            if !ui.draw
                && ui.last_point_click.is_some_and(|(t, prev)| {
                    prev == id && now.duration_since(t) < Duration::from_millis(380)
                })
            {
                ui.point = None;
                ui.last_point_click = None;
                return remove_point(&mut r, ui.layer, id).then_some(ArpAction::UpdateRecords(r));
            }
            ui.last_point_click = Some((now, id));
            if ui.draw {
                let p = assets.manifest.plot;
                let at = view.source(ui.layer, plot_at(p, x - ui.origin[0], y - ui.origin[1]));
                sketch(&mut r, ui.layer, at, at, true);
                ui.drag = Some(Drag::Sketch(at));
                return Some(ArpAction::UpdateRecords(r));
            }
            ui.point = Some(id);
            ui.drag = Some(Drag::Point(id));
            Some(ArpAction::Ui)
        }
        ArpHit::Plot(shown) => {
            // Freeform continuous contour editing on the graph (zero grid or pitch snapping).
            // If currently on an algorithmic shape, promote seamlessly to Shape::Drawn so points
            // can always be placed and moved freely anywhere in (x, y).
            let view = ArpView::of(model);
            let mut r = model.records.clone();
            let promoted = ui.layer == ArpLayer::Pitch && !view.drawn();
            if promoted {
                promote_pitch_to_drawn(&view, &mut r);
            }
            let at = view.source(ui.layer, shown);
            if ui.draw {
                sketch(&mut r, ui.layer, at, at, true);
                ui.drag = Some(Drag::Sketch(at));
            } else {
                let id = press_point(&mut r, ui.layer, None, at)?;
                ui.point = Some(id);
                ui.drag = Some(Drag::Point(id));
                ui.last_point_click = Some((Instant::now(), id));
            }
            if promoted {
                Some(ArpAction::SetParamAndRecords {
                    param: ArpParam::Shape,
                    value: Shape::Drawn as usize as f32,
                    records: r,
                })
            } else {
                Some(ArpAction::UpdateRecords(r))
            }
        }
        ArpHit::Step(i) => {
            let view = ArpView::of(model);
            let mut r = model.records.clone();
            press_step(&view, &mut r, i, mods.shift || mods.right);
            Some(ArpAction::UpdateRecords(r))
        }
    }
}

/// A move (dragging or hovering).
pub fn on_arp_pointer_move(
    ui: &mut ArpUiState,
    assets: &ArpPanelAssets,
    model: &ArpModel<'_>,
    x: f32,
    y: f32,
    mods: ArpModifiers,
) -> Option<ArpAction> {
    let p = assets.manifest.plot;
    let (lx, ly) = (x - ui.origin[0], y - ui.origin[1]);
    match ui.drag {
        Some(Drag::Param {
            param,
            start,
            start_y,
        }) => {
            let (lo, hi, _) = param.range();
            let travel = if mods.shift { 1600.0 } else { 320.0 };
            let value = (start + (start_y - y) * (hi - lo) / travel).clamp(lo, hi);
            let value = (value * 2.0).round() / 2.0;
            if (value - model.params.get(param)).abs() < 1e-6 {
                return None;
            }
            Some(ArpAction::DragParam { param, value })
        }
        Some(Drag::Point(id)) => {
            let view = ArpView::of(model);
            let mut r = model.records.clone();
            let at = view.source(ui.layer, plot_at(p, lx, ly));
            (drag_point(&mut r, ui.layer, id, at) && r != *model.records)
                .then_some(ArpAction::UpdateRecords(r))
        }
        Some(Drag::Sketch(last)) => {
            let view = ArpView::of(model);
            let mut r = model.records.clone();
            let at = view.source(ui.layer, plot_at(p, lx, ly));
            if sketch(&mut r, ui.layer, last, at, false) {
                ui.drag = Some(Drag::Sketch(at));
                return Some(ArpAction::UpdateRecords(r));
            }
            None
        }

        None => {
            let hit = hit_test_arp(ui, assets, model, x, y);
            let step = match hit {
                Some(ArpHit::Step(i)) => Some(i),
                Some(ArpHit::Plot(at)) => Some(ArpView::of(model).cell_at(at.x)),
                _ => None,
            };
            if hit != ui.hover || step != ui.hovered_step {
                ui.hover = hit;
                ui.hovered_step = step;
                return Some(ArpAction::Ui);
            }
            None
        }
    }
}

/// A release.
pub fn on_arp_pointer_up(ui: &mut ArpUiState) -> Option<ArpAction> {
    match ui.drag.take() {
        Some(Drag::Param { param, .. }) => Some(ArpAction::EndGesture(param)),
        Some(_) => Some(ArpAction::Ui),
        None => None,
    }
}

/// The wheel over a well: select wells step, GATE / SWING move by 1 % a notch.
pub fn on_arp_scroll(
    ui: &ArpUiState,
    assets: &ArpPanelAssets,
    model: &ArpModel<'_>,
    x: f32,
    y: f32,
    notches: f32,
) -> Option<ArpAction> {
    let Some(ArpHit::Well { well, .. }) = hit_test_arp(ui, assets, model, x, y) else {
        return None;
    };
    let delta = if notches > 0.0 {
        1
    } else if notches < 0.0 {
        -1
    } else {
        return None;
    };
    match well {
        ArpWell::Pattern => Some(ArpAction::UpdateRecords(step_preset(model.records, delta))),
        ArpWell::Gate | ArpWell::Swing => {
            let param = well.param()?;
            Some(ArpAction::DragParam {
                param,
                value: model.params.stepped(param, delta),
            })
        }
        ArpWell::Loop => None,
        _ => Some(ArpAction::StepParam {
            param: well.param()?,
            delta,
        }),
    }
}
