//! Byte comparisons against the original tiny-skia drawing operations.
use super::*;

fn differences(a: &[u8], b: &[u8]) -> usize {
    assert_eq!(a.len(), b.len());
    a.chunks_exact(4)
        .zip(b.chunks_exact(4))
        .filter(|(a, b)| a != b)
        .count()
}

fn compare(
    width: u32,
    height: u32,
    draw: impl FnOnce(&mut Pixmap),
    reference: impl FnOnce(&mut Pixmap),
) {
    let mut expected = Pixmap::new(width, height).unwrap();
    expected.fill(Color::from_rgba8(173, 91, 47, 218));
    let mut actual = expected.clone();
    draw(&mut actual);
    reference(&mut expected);
    assert_eq!(differences(actual.data(), expected.data()), 0);
    actual.data_mut()[3] ^= 1;
    assert_eq!(differences(actual.data(), expected.data()), 1);
}

fn fill(dst: &mut Pixmap, path: tiny_skia::Path, col: Color) {
    let mut paint = Paint::default();
    paint.set_color(col);
    dst.fill_path(
        &path,
        &paint,
        tiny_skia::FillRule::Winding,
        Transform::identity(),
        None,
    );
}

fn line(size: [u32; 2], a: [f32; 2], b: [f32; 2], width: f32, col: Color) {
    compare(
        size[0],
        size[1],
        |p| stroke_round_line_aa(p, a, b, width, col),
        |p| {
            let mut path = PathBuilder::new();
            path.move_to(a[0], a[1]);
            path.line_to(b[0], b[1]);
            let mut paint = Paint::default();
            paint.set_color(col);
            let stroke = Stroke {
                width,
                line_cap: LineCap::Round,
                ..Default::default()
            };
            p.stroke_path(
                &path.finish().unwrap(),
                &paint,
                &stroke,
                Transform::identity(),
                None,
            );
        },
    );
}

#[test]
fn brass_orrery_round_caps_match_the_reference() {
    // Preserve absolute device coordinates. Translating either hub can change
    // the low bits of the conic subdivision at these angles.
    for (hub, tip) in [
        ([1641.931, 1212.3218], [1678.0004, 1162.1482]), // frame 143
        ([1029.885, 188.32184], [968.12286, 186.36949]), // frame 219
    ] {
        for (width, col) in [
            (13.535_632, Color::from_rgba8(95, 54, 18, 255)),
            (7.944_827_6, Color::from_rgba8(236, 195, 121, 255)),
        ] {
            line([1700, 1240], hub, tip, width, col);
        }
    }
}

#[test]
fn clipped_and_wide_shapes_match_tiny_skia() {
    let col = Color::from_rgba8(213, 141, 51, 179);
    line([5120, 80], [-21.2, -9.7], [5130.4, 67.5], 12.4, col);
    line(
        [700, 420],
        [695.4474, 267.6553],
        [548.81555, 147.59717],
        8.903_433,
        col,
    );
    line(
        [700, 420],
        [111.42186, 108.237915],
        [5.404114, 251.47928],
        10.609_321,
        col,
    );
    line(
        [700, 420],
        [570.9382, 3.3323402],
        [455.9416, 43.11848],
        6.411_396_5,
        col,
    );
    line([64, 64], [1.2, -2.3], [37.8, 54.1], 0.75, col);
    for (cx, cy, r, color) in [
        (18.3, -2.5, 33.75, col),
        (347.125, 75.5, 342.5, col),
        (
            515.8076,
            251.86661,
            11.191_935,
            Color::from_rgba(1., 0.8, 0.36, 0.999).unwrap(),
        ),
    ] {
        compare(
            700,
            420,
            |p| fill_circle_aa(p, cx, cy, r, color),
            |p| fill(p, PathBuilder::from_circle(cx, cy, r).unwrap(), color),
        );
    }
    for w in [639., 640., 641., 1281., 5120.] {
        compare(
            5120,
            64,
            |p| fill_rrect(p, 0., -8.125, w, 71.75, 23.5, col),
            |p| {
                fill(
                    p,
                    rounded_rect_path(0., -8.125, w, 71.75, 23.5).unwrap(),
                    col,
                )
            },
        );
    }
    let pts = [
        [0., -6.2],
        [5120., 24.7],
        [2559.5, 70.],
        [640.25, 1.],
        [0., 52.9],
    ];
    compare(
        5120,
        64,
        |p| fill_poly_aa(p, &pts, col),
        |p| {
            let mut path = PathBuilder::new();
            path.move_to(pts[0][0], pts[0][1]);
            for &[x, y] in &pts[1..] {
                path.line_to(x, y);
            }
            path.close();
            fill(p, path.finish().unwrap(), col);
        },
    );
}

#[test]
fn a_negative_start_advances_the_edge_before_the_first_visible_sample() {
    let col = Color::WHITE;
    compare(
        64,
        32,
        |p| {
            let mut edges = [
                StackEdge::new_line([0., -8.], [40., 32.], 2).unwrap(),
                StackEdge::new_line([60., 32.], [60., -8.], 2).unwrap(),
            ];
            fill_edges_aa(p, &mut edges, 0, 60, -8, 32, col);
        },
        |p| {
            let mut path = PathBuilder::new();
            path.move_to(0., -8.);
            path.line_to(40., 32.);
            path.line_to(60., 32.);
            path.line_to(60., -8.);
            path.close();
            fill(p, path.finish().unwrap(), col);
        },
    );
}
