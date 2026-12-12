//! Pre-clip in floating point, before converting to the rasterizer's 26.6 grid.
//! Clipping already rounded edges would move intersections by a subpixel.
use super::StackEdge;
use tiny_skia::{Pixmap, Point};
use tiny_skia_path::path_geometry::{
    chop_quad_at, find_unit_quad_roots, new_t_values, valid_unit_divide,
};

type Pt = [f32; 2];
type Quad = [Pt; 3];

// At most 64 conic pieces, plus axis splits, boundary segments and two sides.
// A clipped line contributes at most three edges.
pub(super) const CAPACITY: usize = 96;

pub(super) struct Edges {
    pub data: [StackEdge; CAPACITY],
    pub len: usize,
    limit: Pt,
    clip: bool,
}

impl Edges {
    pub fn new(dst: &Pixmap, [l, t, r, b]: [f32; 4]) -> Self {
        let limit = [dst.width() as f32, dst.height() as f32];
        Self {
            data: [StackEdge::default(); CAPACITY],
            len: 0,
            limit,
            clip: l < 0. || t < 0. || r > limit[0] || b > limit[1],
        }
    }

    fn push(&mut self, edge: Option<StackEdge>) {
        if let Some(e) = edge {
            self.data[self.len] = e;
            self.len += 1;
        }
    }

    fn vertical(&mut self, x: f32, a: f32, b: f32) {
        self.push(StackEdge::new_line([x, a], [x, b], 2));
    }

    pub fn line(&mut self, mut a: Pt, mut b: Pt) {
        if self.clip {
            let [w, h] = self.limit;
            if a[1].max(b[1]) <= 0. || a[1].min(b[1]) >= h {
                return;
            }
            // Both intersections on an axis must use the original endpoints.
            let (p, q) = (a, b);
            for pt in [&mut a, &mut b] {
                let y = pt[1].clamp(0., h);
                if pt[1] != y {
                    *pt = [intersect(p, q, 1, y), y];
                }
            }
            let (p, q) = (a, b);
            for (pt, start) in [(&mut a, true), (&mut b, false)] {
                let x = pt[0].clamp(0., w);
                if pt[0] != x {
                    if (p[0].max(q[0]) <= 0.) || (p[0].min(q[0]) >= w) {
                        pt[0] = x;
                    } else {
                        let y = intersect(p, q, 0, x);
                        let old = pt[1];
                        if start {
                            self.vertical(x, old, y)
                        } else {
                            self.vertical(x, y, old)
                        }
                        *pt = [x, y];
                    }
                }
            }
        }
        self.push(StackEdge::new_line(a, b, 2));
    }

    pub fn quad(&mut self, a: Pt, b: Pt, c: Pt) {
        split_extremum([a, b, c], 1, |q| {
            if self.clip {
                split_extremum(q, 0, |part| self.clip_quad(part));
            } else {
                self.push(StackEdge::new_quad(q[0], q[1], q[2], 2));
            }
        });
    }

    // Each piece is monotone in both axes. Preserve winding when replacing
    // off-screen portions with vertical segments along the side of the clip.
    fn clip_quad(&mut self, mut q: Quad) {
        if q[0][1].max(q[2][1]) <= 0. || q[0][1].min(q[2][1]) >= self.limit[1] {
            return;
        }
        let mut reverse = false;
        for axis in [1, 0] {
            if q[0][axis] > q[2][axis] {
                q.reverse();
                reverse = !reverse;
            }
            if axis == 0 && (q[2][0] <= 0. || q[0][0] >= self.limit[0]) {
                let x = q[0][0].clamp(0., self.limit[0]);
                if reverse {
                    q.reverse();
                }
                self.vertical(x, q[0][1], q[2][1]);
                return;
            }
            for (end, bound) in [(0, 0.), (2, self.limit[axis])] {
                if (end == 0 && q[0][axis] >= bound) || (end == 2 && q[2][axis] <= bound) {
                    continue;
                }
                let [a, b, c] = q.map(|p| p[axis]);
                let mut roots = new_t_values();
                let count =
                    find_unit_quad_roots(a - b - b + c, 2. * (b - a), a - bound, &mut roots);
                if count == 0 {
                    for pt in &mut q {
                        pt[axis] = pt[axis].clamp(0., self.limit[axis]);
                    }
                    continue;
                }
                let mut parts = [Point::zero(); 5];
                chop_quad_at(&q.map(point), roots[0], &mut parts);
                if axis == 0 {
                    let (a, b) = (q[end][1], parts[2].y);
                    if reverse == (end == 0) {
                        self.vertical(bound, b, a)
                    } else {
                        self.vertical(bound, a, b)
                    }
                }
                let start = 2 - end;
                for i in 0..3 {
                    q[i] = [parts[start + i].x, parts[start + i].y];
                }
                q[end][axis] = bound;
                q[1][axis] = if end == 0 {
                    q[1][axis].max(bound)
                } else {
                    q[1][axis].min(bound)
                };
            }
        }
        if reverse {
            q.reverse();
        }
        self.push(StackEdge::new_quad(q[0], q[1], q[2], 2));
    }
}

fn intersect(p: Pt, q: Pt, axis: usize, at: f32) -> f32 {
    let (a, b) = (p[axis], q[axis]);
    let (u, v) = (p[1 - axis], q[1 - axis]);
    if (a - b).abs() <= 1. / 4096. {
        return (u + v) * 0.5;
    }
    let t = f64::from(u)
        + (f64::from(at) - f64::from(a)) * (f64::from(v) - f64::from(u))
            / (f64::from(b) - f64::from(a));
    (t as f32).clamp(u.min(v), u.max(v))
}

fn point([x, y]: Pt) -> Point {
    Point::from_xy(x, y)
}

fn split_extremum(mut q: Quad, axis: usize, mut emit: impl FnMut(Quad)) {
    let [a, b, c] = q.map(|p| p[axis]);
    if b < a.min(c) || b > a.max(c) {
        if let Some(t) = valid_unit_divide(a - b, a - b - b + c) {
            let mut parts = [Point::zero(); 5];
            chop_quad_at(&q.map(point), t, &mut parts);
            let [p0, mut p1, mid, mut p3, p4] = parts.map(|p| [p.x, p.y]);
            p1[axis] = mid[axis];
            p3[axis] = mid[axis];
            emit([p0, p1, mid]);
            emit([mid, p3, p4]);
            return;
        }
        q[1][axis] = b.clamp(a.min(c), a.max(c));
    }
    emit(q);
}
