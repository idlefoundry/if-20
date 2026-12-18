//! The pattern as the editor shows it (on `arp_contour::View`) and the record edits the pointer
//! gestures make, off the audio thread.
use super::*;

/// What the graph shows and edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArpLayer {
    Pitch,
    Velocity,
}

/// A place in the graph: across the loop and up the chord's range, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct At {
    pub x: f64,
    pub y: f64,
}

/// The chord the display previews with while no key is held: C3 E3 G3 (C4 = 60).
pub const PREVIEW_CHORD: [u8; 3] = [48, 52, 55];

pub(crate) const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// `C4` = MIDI 60.
pub fn note_name(n: u8) -> String {
    format!(
        "{}{}",
        NOTE_NAMES[usize::from(n % 12)],
        i32::from(n / 12) - 1
    )
}

/// What the editor needs to draw and edit: the parameters, the records and the sequence.
#[derive(Clone, Copy, Debug)]
pub struct ArpModel<'a> {
    pub params: &'a ArpParamsValues,
    pub records: &'a Records,
    pub sequence: Sequence,
}

/// The pattern for the chord held (or the preview chord), as `arp_contour::View` computes it.
pub struct ArpView<'a> {
    pub settings: Settings,
    pub records: &'a Records,
    pub pool: Pool,
    /// No key held: the pool is [`PREVIEW_CHORD`].
    pub preview: bool,
}

impl<'a> ArpView<'a> {
    pub fn new(params: &ArpParamsValues, records: &'a Records, keys: KeySet) -> Self {
        let settings = params.to_contour_settings();
        let mut buf = [0u8; MAX_POOL];
        let mut n = 0;
        for k in keys.iter().take(MAX_KEYS) {
            buf[n] = k;
            n += 1;
        }
        let preview = n == 0;
        if preview {
            buf[..PREVIEW_CHORD.len()].copy_from_slice(&PREVIEW_CHORD);
            n = PREVIEW_CHORD.len();
        }
        let mut pool = Pool::default();
        pool.build(&buf[..n], settings.octaves);
        Self {
            settings,
            records,
            pool,
            preview,
        }
    }

    pub fn of(model: &ArpModel<'a>) -> Self {
        Self::new(model.params, model.records, model.sequence.keys)
    }

    pub fn view(&self) -> View<'_> {
        View::new(&self.settings, self.records, &self.pool)
    }

    pub fn tones(&self) -> usize {
        self.pool.len
    }

    pub fn drawn(&self) -> bool {
        self.settings.shape == Shape::Drawn
    }

    pub fn total(&self) -> usize {
        self.view().total()
    }

    /// Where step `i` starts in the loop, 0 to 1 (swing delays the odd steps).
    pub fn phase(&self, i: usize) -> f64 {
        let total = self.total();
        let swing = if i % total % 2 == 1 {
            self.settings.swing / 100.0
        } else {
            0.0
        };
        (i as f64 + swing) / total as f64
    }

    /// Where step `i`'s cell ends (the next step's start, or the loop's end).
    pub fn cell_end(&self, i: usize) -> f64 {
        if i + 1 < self.total() {
            self.phase(i + 1)
        } else {
            1.0
        }
    }

    /// Where step `i`'s note ends, 0 to 1: a run of ties' end, else its gate.
    pub fn end(&self, i: usize) -> f64 {
        let v = self.view();
        let total = self.total();
        let mut next = i + 1;
        while next - i < total && v.kind(next as i64) == StepKind::Tie {
            next += 1;
        }
        let after = if next < total {
            self.phase(next)
        } else {
            1.0 + (next - total) as f64 / total as f64
        };
        let span = after - self.phase(i);
        let tied = next > i + 1;
        let mut length = if tied {
            span
        } else {
            self.settings.gate / 100.0 / total as f64
        };
        if tied || v.kind(next as i64) == StepKind::Rest {
            length = length.min(span);
        }
        (self.phase(i) + length).min(1.0)
    }

    /// A rank's height: 0 at the chord's lowest tone, 1 at its highest.
    pub fn level(&self, rank: i32) -> f64 {
        if self.pool.len < 2 {
            0.5
        } else {
            f64::from(rank) / (self.pool.len - 1) as f64
        }
    }

    /// The step whose start is nearest `x`.
    pub fn step_at(&self, x: f64) -> usize {
        let total = self.total();
        let centre = ((x * total as f64).round().max(0.0) as usize).min(total - 1);
        let mut best = centre;
        for i in centre.saturating_sub(1)..=(centre + 1).min(total - 1) {
            if (self.phase(i) - x).abs() < (self.phase(best) - x).abs() {
                best = i;
            }
        }
        best
    }

    /// The step whose cell `x` is in.
    pub fn cell_at(&self, x: f64) -> usize {
        let total = self.total();
        (0..total).rev().find(|i| self.phase(*i) <= x).unwrap_or(0)
    }

    /// The MIDI note a step sounds (a tie: the note it holds), if any.
    pub fn sounding(&self, i: usize) -> Option<u8> {
        let rank = self.view().effective_rank(i as i64);
        (rank >= 0).then(|| self.pool.pitch[rank as usize])
    }

    /// A place in the graph as the layer's records keep it (Invert and Reverse are shown,
    /// not stored).
    pub fn source(&self, layer: ArpLayer, at: At) -> At {
        let s = &self.settings;
        match layer {
            ArpLayer::Pitch => At {
                x: if s.pitch_reverse { 1.0 - at.x } else { at.x },
                y: if s.pitch_invert { 1.0 - at.y } else { at.y },
            },
            ArpLayer::Velocity => {
                let y = at.y.clamp(VELOCITY_MIN_Y, 1.0);
                At {
                    x: if s.velocity_reverse { 1.0 - at.x } else { at.x },
                    y: if s.velocity_invert { 1.01 - y } else { y },
                }
            }
        }
    }

    /// A stored point as the graph shows it.
    pub fn shown(&self, layer: ArpLayer, p: &Point) -> At {
        let s = &self.settings;
        match layer {
            ArpLayer::Pitch => At {
                x: if s.pitch_reverse { 1.0 - p.x } else { p.x },
                y: if s.pitch_invert { 1.0 - p.y } else { p.y },
            },
            ArpLayer::Velocity => At {
                x: if s.velocity_reverse { 1.0 - p.x } else { p.x },
                y: if s.velocity_invert { 1.01 - p.y } else { p.y },
            },
        }
    }

    /// The points the pointer edits on a layer (the pitch contour's only when drawn).
    pub fn points(&self, layer: ArpLayer) -> Option<&'a [Point]> {
        match layer {
            ArpLayer::Velocity => Some(&self.records.velocity_points),
            ArpLayer::Pitch if self.drawn() => Some(&self.records.pitch_points),
            ArpLayer::Pitch => None,
        }
    }

    /// The algorithm's line through its steps, corners only: (step, x, level).
    pub fn vertices(&self) -> Vec<(Option<usize>, f64, f64)> {
        let v = self.view();
        let total = self.total();
        let mut all: Vec<(Option<usize>, f64, f64)> = (0..total)
            .map(|i| (Some(i), self.phase(i), self.level(v.rank_for(i as i64))))
            .collect();
        if let Some(last) = all.last().copied() {
            all.push((None, 1.0, last.2));
        }
        let mut out: Vec<(Option<usize>, f64, f64)> = Vec::with_capacity(all.len());
        for vertex in all {
            while out.len() > 1 {
                let (a, b) = (out[out.len() - 2], out[out.len() - 1]);
                let turn = (b.1 - a.1) * (vertex.2 - b.2) - (b.2 - a.2) * (vertex.1 - b.1);
                if turn.abs() > 1e-10 {
                    break;
                }
                out.pop();
            }
            out.push(vertex);
        }
        out
    }

    /// Steps' total length in beats.
    pub fn loop_beats(&self) -> f64 {
        let (n, d) = RATE_BEATS[self.settings.rate.min(8)];
        self.total() as f64 * f64::from(n) / f64::from(d)
    }
}

// -----------------------------------------------------------------------------------------
// Record edits (off the audio thread; pointer gestures on arp_contour's rules)

pub(crate) const CLOSE: f64 = 0.012;
pub(crate) const SKETCH: (f64, f64) = (0.008, 0.04);

pub(crate) fn points_of(records: &mut Records, layer: ArpLayer) -> &mut Vec<Point> {
    match layer {
        ArpLayer::Pitch => &mut records.pitch_points,
        ArpLayer::Velocity => &mut records.velocity_points,
    }
}

pub(crate) fn floor_of(layer: ArpLayer) -> f64 {
    match layer {
        ArpLayer::Pitch => PITCH_MIN_Y,
        ArpLayer::Velocity => VELOCITY_MIN_Y,
    }
}

/// A velocity contour with no points is a flat 100 %: an edit starts from that line's ends.
pub(crate) fn begin(records: &mut Records, layer: ArpLayer) {
    if layer == ArpLayer::Velocity && records.velocity_points.is_empty() {
        for x in [0.0, 1.0] {
            let _ = edit_points(
                &mut records.velocity_points,
                PointEdit::Add { x, y: 1.0 },
                VELOCITY_MIN_Y,
            );
        }
    }
}

/// A press on the graph with the point tool: the point pressed is taken; a press near one
/// in x moves that one; else a new one is added. Returns the point in hand.
pub fn press_point(records: &mut Records, layer: ArpLayer, on: Option<i64>, at: At) -> Option<i64> {
    begin(records, layer);
    let floor = floor_of(layer);
    let points = points_of(records, layer);
    let y = at.y.clamp(floor, 1.0);
    let id = match on {
        Some(id) => Some(id),
        None => match points.iter().find(|q| (q.x - at.x).abs() < CLOSE) {
            Some(q) => {
                let id = q.id;
                let _ = edit_points(
                    points,
                    PointEdit::Move {
                        id,
                        x: None,
                        y: Some(y),
                    },
                    floor,
                );
                Some(id)
            }
            None => edit_points(
                points,
                PointEdit::Add {
                    x: at.x.clamp(0.0, 1.0),
                    y,
                },
                floor,
            )
            .ok()
            .flatten(),
        },
    };
    if layer == ArpLayer::Pitch && on.is_none() {
        records.pitch_edited = true;
    }
    id
}

/// The point in hand dragged (an interior point stays between its neighbours; an end keeps
/// its x).
pub fn drag_point(records: &mut Records, layer: ArpLayer, id: i64, at: At) -> bool {
    let floor = floor_of(layer);
    let moved = edit_points(
        points_of(records, layer),
        PointEdit::Move {
            id,
            x: Some(at.x.clamp(0.0, 1.0)),
            y: Some(at.y.clamp(floor, 1.0)),
        },
        floor,
    )
    .is_ok();
    if moved && layer == ArpLayer::Pitch {
        records.pitch_edited = true;
    }
    moved
}

/// Takes a point away (the ends stay).
pub fn remove_point(records: &mut Records, layer: ArpLayer, id: i64) -> bool {
    let floor = floor_of(layer);
    let gone = edit_points(points_of(records, layer), PointEdit::Remove { id }, floor).is_ok();
    if gone && layer == ArpLayer::Pitch {
        records.pitch_edited = true;
    }
    gone
}

/// A freehand sketch between two places (source coordinates): the interior points it
/// passes are replaced, the ends stay. False when the pointer has not travelled far enough.
pub fn sketch(records: &mut Records, layer: ArpLayer, from: At, to: At, first: bool) -> bool {
    if !first && (to.x - from.x).abs() < SKETCH.0 && (to.y - from.y).abs() < SKETCH.1 {
        return false;
    }
    begin(records, layer);
    let floor = floor_of(layer);
    let points = points_of(records, layer);
    let (lo, hi) = (from.x.min(to.x), from.x.max(to.x));
    let last = points.len().saturating_sub(1);
    let passed: Vec<i64> = points
        .iter()
        .enumerate()
        .filter(|(i, q)| {
            *i != 0
                && *i != last
                && q.x >= lo - arp_contour::POINT_GAP
                && q.x <= hi + arp_contour::POINT_GAP
        })
        .map(|(_, q)| q.id)
        .collect();
    for id in passed {
        let _ = edit_points(points, PointEdit::Remove { id }, floor);
    }
    for end in [from, to] {
        let y = end.y.clamp(floor, 1.0);
        let x = end.x.clamp(0.0, 1.0);
        match points.iter().find(|q| (q.x - x).abs() < CLOSE) {
            Some(q) => {
                let id = q.id;
                let _ = edit_points(
                    points,
                    PointEdit::Move {
                        id,
                        x: None,
                        y: Some(y),
                    },
                    floor,
                );
            }
            None => {
                if points.len() >= MAX_POINTS && points.len() > 2 {
                    let middle = points[1 + (points.len() - 2) / 2].id;
                    let _ = edit_points(points, PointEdit::Remove { id: middle }, floor);
                }
                let _ = edit_points(points, PointEdit::Add { x, y }, floor);
            }
        }
    }
    if layer == ArpLayer::Pitch {
        records.pitch_edited = true;
    }
    true
}

/// Sets the pitch of a shown step to a height (an algorithmic shape's steps, one by one).
pub fn edit_pitch(view: &ArpView<'_>, records: &mut Records, step: usize, y: f64) -> usize {
    let source = view.view().source_step(step as i64);
    let level = if view.settings.pitch_invert {
        1.0 - y
    } else {
        y
    };
    if source < MAX_STEPS {
        records.pitch_edits[source] = Some(level.clamp(0.0, 1.0));
    }
    source
}

/// DRAW over an algorithmic shape: each step between two places takes the line's height.
pub fn paint(view: &ArpView<'_>, records: &mut Records, from: At, to: At) {
    let (first, last) = (view.step_at(from.x), view.step_at(to.x));
    for i in first.min(last)..=first.max(last) {
        let t = if (to.x - from.x).abs() < 1e-12 {
            1.0
        } else {
            ((view.phase(i) - from.x) / (to.x - from.x)).clamp(0.0, 1.0)
        };
        edit_pitch(view, records, i, from.y + (to.y - from.y) * t);
    }
}

/// A press on a step tile: a note becomes a rest and a rest a note; with `tie` a tie, and a
/// tie a note again.
pub fn press_step(view: &ArpView<'_>, records: &mut Records, step: usize, tie: bool) {
    let v = view.view();
    let source = v.source_step(step as i64);
    let old = v.kind(step as i64);
    records.step_states[source] = match (tie, old) {
        (true, StepKind::Tie) => StepKind::Note,
        (true, _) => StepKind::Tie,
        (false, StepKind::Note) => StepKind::Rest,
        (false, _) => StepKind::Note,
    };
}

/// The next (or previous) drawn preset: its points, its name, no longer edited.
pub fn step_preset(records: &Records, delta: i32) -> Records {
    let presets = arp_contour::PRESETS;
    let n = presets.len() as i32;
    let at = presets
        .iter()
        .position(|(name, _)| *name == records.pitch_preset)
        .map_or(if delta > 0 { -1 } else { 0 }, |i| i as i32);
    let mut r = records.clone();
    let _ = r.set_pitch_preset(presets[(at + delta).rem_euclid(n) as usize].0);
    r
}
