//! The matrix exponential and the exponential integrator's phi-functions, for building a block's
//! exact discretisation (never on the audio thread).

use plugin_kit_circuit::la::Mat;

/// `e^m` by scaling and squaring a Taylor series (degree 24 on a matrix of norm under 1/2,
/// which leaves a relative error under 1e-17 before the squarings).
pub fn expm(m: &Mat) -> Mat {
    let n = m.rows;
    let norm = (0..n)
        .map(|i| (0..n).map(|j| m[(i, j)].abs()).sum::<f64>())
        .fold(0.0f64, f64::max);
    let s = if norm > 0.5 {
        (norm / 0.5).log2().ceil() as i32
    } else {
        0
    };
    let a = m.scale(0.5f64.powi(s));
    let mut sum = Mat::eye(n);
    let mut term = Mat::eye(n);
    for k in 1..=24 {
        term = term.mul(&a).scale(1.0 / k as f64);
        sum = sum.add(&term);
    }
    for _ in 0..s {
        sum = sum.mul(&sum);
    }
    sum
}

/// `[e^A, phi_1(A), ..., phi_4(A)]` for `A` (already times the step), with
/// `phi_k(A) = sum_j A^j / (j + k)!`, from the exponential of the augmented matrix
/// `[[A, I, 0, ...], [0, 0, I, ...], ..., [0, ...]]`.
pub fn phis(a: &Mat) -> [Mat; 5] {
    let n = a.rows;
    let mut big = Mat::zeros(5 * n, 5 * n);
    for i in 0..n {
        for j in 0..n {
            big[(i, j)] = a[(i, j)];
        }
        for b in 0..4 {
            big[(b * n + i, (b + 1) * n + i)] = 1.0;
        }
    }
    let e = expm(&big);
    std::array::from_fn(|b| {
        let mut r = Mat::zeros(n, n);
        for i in 0..n {
            for j in 0..n {
                r[(i, j)] = e[(i, b * n + j)];
            }
        }
        r
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A rotation and a decay against their closed forms, and phi_1 to phi_3 of a scalar.
    #[test]
    fn exponential_and_phis_match_closed_forms() {
        let (w, d) = (1.3, -0.4);
        let m = Mat {
            rows: 2,
            cols: 2,
            a: vec![d, -w, w, d],
        };
        let e = expm(&m);
        let r = d.exp();
        let want = [r * w.cos(), -r * w.sin(), r * w.sin(), r * w.cos()];
        for (k, v) in want.iter().enumerate() {
            assert!((e.a[k] - v).abs() < 1e-14, "{k}: {} {v}", e.a[k]);
        }
        for z in [-30.0f64, -1.0, 0.3, 2.0] {
            let p = phis(&Mat {
                rows: 1,
                cols: 1,
                a: vec![z],
            });
            let p1 = (z.exp() - 1.0) / z;
            let p2 = (z.exp() - 1.0 - z) / (z * z);
            let p3 = (z.exp() - 1.0 - z - z * z / 2.0) / (z * z * z);
            for (k, v) in [z.exp(), p1, p2, p3].iter().enumerate() {
                let rel = (p[k].a[0] - v).abs() / v.abs();
                assert!(rel < 1e-10, "z {z} phi_{k}: {} {v}", p[k].a[0]);
            }
        }
    }
}
