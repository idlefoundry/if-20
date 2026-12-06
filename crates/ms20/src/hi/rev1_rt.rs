//! Zero-allocation real-time filter & VCA parameter updates for [`super::Rev1`]:
//!
//! 1. [`FcStage`]: exact closed-form DC equations for `IC12.a` (HPF) and `IC12.b` (LPF)
//!    computing `fc = k0 + k_eg * eg2_vcf + k_mg * to_vcf` from `(cutoff, eg_depth, mod_depth)`
//!    in ~20 FLOPs with zero allocations (matches [`super::fc`] to `< 1e-12 V`).
//! 2. [`PotBasis`]: exact Schur-complement elimination of variable 3-terminal potentiometers
//!    (`VR19` HP PEAK, `VR22` LP PEAK, `VOLUME_UNNUMBERED`) from pre-reduced linear networks
//!    in hybrid resistance-scaled form `D = diag(r_top, r_bot, ...) - Z_qq`, completely
//!    well-conditioned across the full `[0.0, 1.0]` travel including both endpoints, zero
//!    allocations, matching full [`super::Lin::reduce`] to `< 1e-12` in ~0.3–1.2 us.
//! 3. [`RealtimePots`]: per-rate `PotBasis` pairs (active + alt rate for 2x <-> 4x switching)
//!    plus a process-cached full-range HP pole-pair table so HI rate switching stays accurate
//!    across live HPF sweeps without rebuilding `PairTable` on the audio thread.

use super::*;
use std::sync::{Arc, Mutex, OnceLock};

/// Closed-form DC summing stage for `IC12.a` (HPF) or `IC12.b` (LPF).
#[derive(Debug, Clone, Copy)]
pub(super) struct FcStage {
    r_cut: f64,
    r_cut_sum: f64,
    g_trim: f64,
    i_trim: f64,
    r_eg: f64,
    r_eg_sum: f64,
    r_eg_link: f64,
    r_mg: f64,
    r_mg_sum: f64,
    g_sum_gnd: f64,
    ib: f64,
    vp: f64,
    vn: f64,
    gain: f64,
    bias_out: f64,
}

impl FcStage {
    pub(super) fn from_parts(parts: &Parts, section: Section) -> Result<Self, String> {
        let (
            r_fb_n,
            r_sum_gnd_n,
            r_inv_gnd_n,
            amp_n,
            vr_cut_n,
            r_cut_sum_n,
            vr_trim_n,
            r_trim_sum_n,
            vr_eg_n,
            r_eg_sum_n,
            vr_mg_n,
            r_mg_sum_n,
            link_n,
        ) = if section == Section::HighPass {
            (
                "R93",
                "R96",
                "R98",
                "IC12.a",
                "VR20",
                "R91",
                "VR7",
                "R76",
                "VR17",
                "R78",
                "VR18",
                "R79",
                "J14.normal",
            )
        } else {
            (
                "R94",
                "R95",
                "R97",
                "IC12.b",
                "VR21",
                "R129",
                "VR8",
                "R128",
                "VR24",
                "R130",
                "VR23",
                "R131",
                "J21.normal",
            )
        };

        let r_of = |name: &str| -> Result<f64, String> {
            match parts.get(section, name)?.kind {
                Kind::R(v) | Kind::Link(v) => Ok(v),
                _ => Err(format!("{name} is not a resistor/link")),
            }
        };
        let pot_of = |name: &str| -> Result<(f64, f64), String> {
            match parts.get(section, name)?.kind {
                Kind::Pot { r, pos, .. } | Kind::Trim { r, pos } => Ok((r, pos)),
                _ => Err(format!("{name} is not a pot/trim")),
            }
        };

        let r_fb = r_of(r_fb_n)?;
        let r_sum_gnd = r_of(r_sum_gnd_n)?;
        let r_inv_gnd = r_of(r_inv_gnd_n)?;
        let (r_cut, _) = pot_of(vr_cut_n)?;
        let r_cut_sum = r_of(r_cut_sum_n)?;
        let (r_trim, trim_pos) = pot_of(vr_trim_n)?;
        let r_trim_sum = r_of(r_trim_sum_n)?;
        let (r_eg, _) = pot_of(vr_eg_n)?;
        let r_eg_sum = r_of(r_eg_sum_n)?;
        let r_eg_link = r_of(link_n)?;
        let (r_mg, _) = pot_of(vr_mg_n)?;
        let r_mg_sum = r_of(r_mg_sum_n)?;

        let amp = parts.get(section, amp_n)?;
        let Kind::OpAmp(model) = amp.kind else {
            return Err(format!("{amp_n} is not an op-amp"));
        };
        let card = md::OPAMPS
            .iter()
            .copied()
            .find(|m| m.name == model)
            .ok_or_else(|| format!("no op-amp card {model}"))?;

        let vp = 15.0;
        let vn = -15.0;

        // Precompute fixed trim branch Norton equivalent.
        let (rt_up, rt_lo) = adapt::pot_halves(r_trim, trim_pos)?;
        let g_tw = 1.0 / rt_up + 1.0 / rt_lo;
        let v_tw = (vp / rt_up + vn / rt_lo) / g_tw;
        let g_trim = 1.0 / (1.0 / g_tw + r_trim_sum);
        let i_trim = g_trim * v_tw;

        // Exact DC op-amp non-inverting stage gain & bias offset (matches linear() at c=0).
        let g_fb = 1.0 / r_fb;
        let g_inv_gnd = 1.0 / r_inv_gnd;
        let g_out = 1.0 / card.rout;
        let beta = g_fb / (g_fb + g_inv_gnd);
        let offset_m = card.ib / (g_fb + g_inv_gnd);
        let a_gout = card.a0 * g_out;
        let denom = g_fb + g_out + (a_gout - g_fb) * beta;
        let gain = a_gout / denom;
        let bias_out = (a_gout - g_fb) * offset_m / denom;

        Ok(Self {
            r_cut,
            r_cut_sum,
            g_trim,
            i_trim,
            r_eg,
            r_eg_sum,
            r_eg_link,
            r_mg,
            r_mg_sum,
            g_sum_gnd: 1.0 / r_sum_gnd,
            ib: card.ib,
            vp,
            vn,
            gain,
            bias_out,
        })
    }

    /// Evaluates `[constant, per_eg2_vcf, per_to_vcf]` with zero allocations.
    #[inline]
    pub(super) fn eval(
        &self,
        cutoff: f64,
        eg_depth: f64,
        mod_depth: f64,
    ) -> Result<[f64; 3], String> {
        let (rc_up, rc_lo) = adapt::pot_halves(self.r_cut, cutoff)?;
        let g_cw = 1.0 / rc_up + 1.0 / rc_lo;
        let v_cw = (self.vp / rc_up + self.vn / rc_lo) / g_cw;
        let g_cut = 1.0 / (1.0 / g_cw + self.r_cut_sum);
        let i_cut = g_cut * v_cw;

        let (re_up, re_lo) = adapt::pot_halves(self.r_eg, eg_depth)?;
        let re_hi = re_up + self.r_eg_link;
        let r_ew = (re_hi * re_lo) / (re_hi + re_lo);
        let alpha_eg = re_lo / (re_hi + re_lo);
        let g_eg = 1.0 / (r_ew + self.r_eg_sum);
        let k_eg = g_eg * alpha_eg;

        let (rm_up, rm_lo) = adapt::pot_halves(self.r_mg, mod_depth)?;
        let r_mw = (rm_up * rm_lo) / (rm_up + rm_lo);
        let alpha_mg = rm_lo / (rm_up + rm_lo);
        let g_mg = 1.0 / (r_mw + self.r_mg_sum);
        let k_mg = g_mg * alpha_mg;

        let inv_g_sum = 1.0 / (self.g_sum_gnd + g_cut + self.g_trim + g_eg + g_mg);
        let p0 = (i_cut + self.i_trim - self.ib) * inv_g_sum;
        let p1 = k_eg * inv_g_sum;
        let p2 = k_mg * inv_g_sum;

        Ok([
            self.gain * p0 + self.bias_out,
            self.gain * p1,
            self.gain * p2,
        ])
    }
}

/// Pre-reduced linear network with `K` extracted pot-branch ports (`K = 2` per 3-terminal pot)
/// enabling exact, zero-allocation Schur-complement pot updates onto [`Block`].
#[derive(Debug, Clone)]
pub(super) struct PotBasis<
    const S: usize,
    const P: usize,
    const U: usize,
    const O: usize,
    const K: usize,
> {
    ap0: [[f64; S]; P],
    bp0: [[f64; U]; P],
    k0: [[f64; P]; P],
    phi0: [[f64; S]; S],
    gam0: [[f64; U]; S],
    psi0: [[f64; P]; S],
    ao0: [[f64; S]; O],
    bo0: [[f64; U]; O],
    ko0: [[f64; P]; O],
    z_pq: [[f64; K]; P],
    z_phi_q: [[f64; K]; S],
    z_oq: [[f64; K]; O],
    q_h: [[f64; S]; K],
    q_u: [[f64; U]; K],
    q_y: [[f64; P]; K],
    z_qq: [[f64; K]; K],
    gcap: [f64; S],
}

impl<const S: usize, const P: usize, const U: usize, const O: usize, const K: usize>
    PotBasis<S, P, U, O, K>
{
    pub(super) fn from_reduced(r: &Reduced) -> Self {
        assert_eq!(r.gcap.len(), S, "PotBasis cap count");
        assert_eq!(r.ap.rows, P + K, "PotBasis port count");
        assert_eq!(r.k.cols, P + K, "PotBasis out count");
        assert_eq!(r.bp.cols, U, "PotBasis input count");
        assert_eq!(r.ao.rows, O, "PotBasis read count");

        let gcap: [f64; S] = std::array::from_fn(|i| r.gcap[i]);
        let ap0 = std::array::from_fn(|i| std::array::from_fn(|j| r.ap[(i, j)]));
        let bp0 = std::array::from_fn(|i| std::array::from_fn(|j| r.bp[(i, j)]));
        let k0 = std::array::from_fn(|i| std::array::from_fn(|j| r.k[(i, j)]));
        let phi0 = std::array::from_fn(|i| {
            std::array::from_fn(|j| 2.0 * gcap[i] * r.ac[(i, j)] - if i == j { 1.0 } else { 0.0 })
        });
        let gam0 = std::array::from_fn(|i| std::array::from_fn(|j| 2.0 * gcap[i] * r.bc[(i, j)]));
        let psi0 = std::array::from_fn(|i| std::array::from_fn(|j| 2.0 * gcap[i] * r.kc[(i, j)]));
        let ao0 = std::array::from_fn(|i| std::array::from_fn(|j| r.ao[(i, j)]));
        let bo0 = std::array::from_fn(|i| std::array::from_fn(|j| r.bo[(i, j)]));
        let ko0 = std::array::from_fn(|i| std::array::from_fn(|j| r.ko[(i, j)]));

        let z_pq = std::array::from_fn(|i| std::array::from_fn(|k| r.k[(i, P + k)]));
        let z_phi_q =
            std::array::from_fn(|i| std::array::from_fn(|k| 2.0 * gcap[i] * r.kc[(i, P + k)]));
        let z_oq = std::array::from_fn(|i| std::array::from_fn(|k| r.ko[(i, P + k)]));
        let q_h = std::array::from_fn(|k| std::array::from_fn(|j| r.ap[(P + k, j)]));
        let q_u = std::array::from_fn(|k| std::array::from_fn(|j| r.bp[(P + k, j)]));
        let q_y = std::array::from_fn(|k| std::array::from_fn(|j| r.k[(P + k, j)]));
        let z_qq = std::array::from_fn(|k| std::array::from_fn(|l| r.k[(P + k, P + l)]));

        Self {
            ap0,
            bp0,
            k0,
            phi0,
            gam0,
            psi0,
            ao0,
            bo0,
            ko0,
            z_pq,
            z_phi_q,
            z_oq,
            q_h,
            q_u,
            q_y,
            z_qq,
            gcap,
        }
    }

    /// Applies exact pot branch resistances `r_diag` (`[r_top, r_bot, ...]`) to `block` in place
    /// with zero allocations and continuous capacitor state rescaling if `gcap` changed.
    pub(super) fn apply(&self, r_diag: &[f64; K], block: &mut Block<S, P, U, O>) {
        // Form D = diag(r_diag) - Z_qq and invert into M (K x K, K is 2 or 4).
        let mut d = [[0.0; K]; K];
        for i in 0..K {
            for j in 0..K {
                d[i][j] = (if i == j { r_diag[i] } else { 0.0 }) - self.z_qq[i][j];
            }
        }
        let m = invert_small(&d);

        // Compute T_h = M * Q_h, T_u = M * Q_u, T_y = M * Q_y.
        let mut t_h = [[0.0; S]; K];
        let mut t_u = [[0.0; U]; K];
        let mut t_y = [[0.0; P]; K];
        for k in 0..K {
            for l in 0..K {
                let mkl = m[k][l];
                if mkl == 0.0 {
                    continue;
                }
                for j in 0..S {
                    t_h[k][j] += mkl * self.q_h[l][j];
                }
                for j in 0..U {
                    t_u[k][j] += mkl * self.q_u[l][j];
                }
                for j in 0..P {
                    t_y[k][j] += mkl * self.q_y[l][j];
                }
            }
        }

        // Update block matrices in place via Schur complement.
        for i in 0..P {
            for j in 0..S {
                let mut v = self.ap0[i][j];
                for k in 0..K {
                    v += self.z_pq[i][k] * t_h[k][j];
                }
                block.ap[i][j] = v;
            }
            for j in 0..U {
                let mut v = self.bp0[i][j];
                for k in 0..K {
                    v += self.z_pq[i][k] * t_u[k][j];
                }
                block.bp[i][j] = v;
            }
            for j in 0..P {
                let mut v = self.k0[i][j];
                for k in 0..K {
                    v += self.z_pq[i][k] * t_y[k][j];
                }
                block.k[i][j] = v;
            }
        }
        for i in 0..S {
            for j in 0..S {
                let mut v = self.phi0[i][j];
                for k in 0..K {
                    v += self.z_phi_q[i][k] * t_h[k][j];
                }
                block.phi[i][j] = v;
            }
            for j in 0..U {
                let mut v = self.gam0[i][j];
                for k in 0..K {
                    v += self.z_phi_q[i][k] * t_u[k][j];
                }
                block.gam[i][j] = v;
            }
            for j in 0..P {
                let mut v = self.psi0[i][j];
                for k in 0..K {
                    v += self.z_phi_q[i][k] * t_y[k][j];
                }
                block.psi[i][j] = v;
            }
        }
        for i in 0..O {
            for j in 0..S {
                let mut v = self.ao0[i][j];
                for k in 0..K {
                    v += self.z_oq[i][k] * t_h[k][j];
                }
                block.ao[i][j] = v;
            }
            for j in 0..U {
                let mut v = self.bo0[i][j];
                for k in 0..K {
                    v += self.z_oq[i][k] * t_u[k][j];
                }
                block.bo[i][j] = v;
            }
            for j in 0..P {
                let mut v = self.ko0[i][j];
                for k in 0..K {
                    v += self.z_oq[i][k] * t_y[k][j];
                }
                block.ko[i][j] = v;
            }
        }

        // Preserve exact capacitor voltage & current if gcap transitioned (e.g., prewarped -> c0).
        for i in 0..S {
            if (block.gcap[i] - self.gcap[i]).abs() > 0.0 {
                let v = (block.h[i] + block.h_prev[i]) / (2.0 * block.gcap[i]);
                let cur = (block.h[i] - block.h_prev[i]) / 2.0;
                block.h[i] = self.gcap[i] * v + cur;
                block.h_prev[i] = self.gcap[i] * v - cur;
                block.gcap[i] = self.gcap[i];
            }
        }
        block.have_lu = false;
    }
}

/// Exact small `K x K` matrix inverse (closed form for `K = 2`, partial-pivoting Gauss-Jordan
/// for general `K`, zero allocations).
#[inline]
fn invert_small<const K: usize>(a: &[[f64; K]; K]) -> [[f64; K]; K] {
    if K == 2 {
        let det = a[0][0] * a[1][1] - a[0][1] * a[1][0];
        let inv_det = 1.0 / det;
        let mut out = [[0.0; K]; K];
        out[0][0] = a[1][1] * inv_det;
        out[0][1] = -a[0][1] * inv_det;
        out[1][0] = -a[1][0] * inv_det;
        out[1][1] = a[0][0] * inv_det;
        return out;
    }
    let mut aug_l = *a;
    let mut aug_r = [[0.0; K]; K];
    for (i, row) in aug_r.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    for col in 0..K {
        let mut piv = col;
        let mut best = aug_l[col][col].abs();
        for (r, row) in aug_l.iter().enumerate().skip(col + 1) {
            let v = row[col].abs();
            if v > best {
                best = v;
                piv = r;
            }
        }
        if piv != col {
            aug_l.swap(col, piv);
            aug_r.swap(col, piv);
        }
        let inv_p = 1.0 / aug_l[col][col];
        for j in col..K {
            aug_l[col][j] *= inv_p;
        }
        for j in 0..K {
            aug_r[col][j] *= inv_p;
        }
        for r in 0..K {
            if r == col {
                continue;
            }
            let f = aug_l[r][col];
            if f == 0.0 {
                continue;
            }
            for j in col..K {
                aug_l[r][j] -= f * aug_l[col][j];
            }
            for j in 0..K {
                aug_r[r][j] -= f * aug_r[col][j];
            }
        }
    }
    aug_r
}

fn add_pot_ports(l: &mut Lin, p: &Part) -> Result<f64, String> {
    let Kind::Pot { r, .. } = p.kind else {
        return Err(format!("{} is not a pot", p.refdes));
    };
    let n = &p.nodes;
    // Branch 0: top -> wiper (`v(top) - v(wiper) = r_top * i_0`).
    l.port(&n[0], &n[1]);
    l.out(&[(&n[0], -1.0), (&n[1], 1.0)]);
    // Branch 1: wiper -> bot (`v(wiper) - v(bot) = r_bot * i_1`).
    l.port(&n[1], &n[2]);
    l.out(&[(&n[1], -1.0), (&n[2], 1.0)]);
    Ok(r)
}

#[derive(Debug, Clone)]
pub(super) struct PotRateBasis {
    pub(super) c0: f64,
    pub(super) hp: Box<PotBasis<8, 6, 4, 2, 2>>,
    pub(super) lp: Option<Box<PotBasis<8, 6, 4, 2, 2>>>,
    pub(super) vca: Option<Box<PotBasis<4, 2, 3, 1, 2>>>,
    pub(super) klm307: Option<Box<PotBasis<12, 10, 5, 3, 4>>>,
}

impl PotRateBasis {
    fn build(
        parts: &Parts,
        point: &Point,
        rate: f64,
        o: Options,
    ) -> Result<(Self, f64, f64, f64), String> {
        let c0 = 2.0 * rate;

        // HP without VR19, with VR19's 2 branch ports appended.
        let mut hl = Lin::new(&HP.inputs);
        let _ = korg35_into_ex(
            &mut hl,
            parts,
            &HP,
            point,
            c0,
            o.charges,
            o.current_guess,
            o.current_limit,
            Some("VR19"),
        )?;
        let r_hp_peak = add_pot_ports(&mut hl, parts.get(Section::HighPass, "VR19")?)?;
        let hr = hl.reduce(c0).map_err(|e| format!("rt high-pass: {e}"))?;
        let hp = Box::new(PotBasis::from_reduced(&hr));

        let (lp, vca, klm307, r_lp_peak, r_volume) = if parts.vca == Vca::Klm307 {
            let mut l = Lin::new(&["hp_out", "lp_fc", "filter_negative", "eg2_vca"]);
            let _ = korg35_into_ex(
                &mut l,
                parts,
                &LP,
                point,
                c0,
                o.charges,
                o.current_guess,
                o.current_limit,
                Some("VR22"),
            )?;
            for name in KLM307_LINEAR {
                if name == "VOLUME_UNNUMBERED" {
                    continue;
                }
                linear(&mut l, parts.get(Section::VcaOutput, name)?)?;
            }
            let _ = bjt_port(&mut l, parts.get(Section::VcaOutput, KLM307_DEVICES[0])?)?;
            let _ = bjt_port(&mut l, parts.get(Section::VcaOutput, KLM307_DEVICES[1])?)?;
            l.read(&[("signal_output", 1.0)]);
            let r_lp_peak = add_pot_ports(&mut l, parts.get(Section::LowPass, "VR22")?)?;
            let r_volume =
                add_pot_ports(&mut l, parts.get(Section::VcaOutput, "VOLUME_UNNUMBERED")?)?;
            let kr = l.reduce(c0).map_err(|e| format!("rt klm307: {e}"))?;
            (
                None,
                None,
                Some(Box::new(PotBasis::from_reduced(&kr))),
                r_lp_peak,
                r_volume,
            )
        } else {
            let mut ll = Lin::new(&LP.inputs);
            let _ = korg35_into_ex(
                &mut ll,
                parts,
                &LP,
                point,
                c0,
                o.charges,
                o.current_guess,
                o.current_limit,
                Some("VR22"),
            )?;
            let r_lp_peak = add_pot_ports(&mut ll, parts.get(Section::LowPass, "VR22")?)?;
            let lr = ll.reduce(c0).map_err(|e| format!("rt low-pass: {e}"))?;

            let mut vl = Lin::new(&["lp_out", "eg2_vca"]);
            vl.fixed("vp", 15.0);
            vl.fixed("vn", -15.0);
            for name in VCA_LINEAR {
                if name == "VOLUME_UNNUMBERED" {
                    continue;
                }
                linear(&mut vl, parts.get(Section::VcaOutput, name)?)?;
            }
            let _ = bjt_port(&mut vl, parts.get(Section::VcaOutput, "Q19")?)?;
            vl.read(&[("signal_output", 1.0)]);
            let r_volume =
                add_pot_ports(&mut vl, parts.get(Section::VcaOutput, "VOLUME_UNNUMBERED")?)?;
            let vr = vl.reduce(c0).map_err(|e| format!("rt vca: {e}"))?;
            (
                Some(Box::new(PotBasis::from_reduced(&lr))),
                Some(Box::new(PotBasis::from_reduced(&vr))),
                None,
                r_lp_peak,
                r_volume,
            )
        };

        Ok((
            Self {
                c0,
                hp,
                lp,
                vca,
                klm307,
            },
            r_hp_peak,
            r_lp_peak,
            r_volume,
        ))
    }
}

/// Process-wide cache of the full-range HP pole-pair table (`hp_fc in [-14, +14] V` at resonant
/// `hp_peak = 0.85`), keyed by [`Calibration`]. Built at most once per process (~15 ms).
type HpPairEntries = Vec<(Calibration, Arc<PairTable>)>;

fn hp_pair_cache() -> &'static Mutex<HpPairEntries> {
    static CACHE: OnceLock<Mutex<HpPairEntries>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(Vec::new()))
}

pub(super) fn install_hp_pair_full(cal: &Calibration, table: Arc<PairTable>) -> Result<(), String> {
    let mut guard = hp_pair_cache()
        .lock()
        .map_err(|_| "hp pair cache poisoned")?;
    if let Some(slot) = guard.iter_mut().find(|(c, _)| c == cal) {
        slot.1 = table;
    } else {
        guard.push((*cal, table));
    }
    Ok(())
}

pub(super) fn cached_hp_pair_full(cal: &Calibration) -> Result<Arc<PairTable>, String> {
    let mu = hp_pair_cache();
    {
        let guard = mu.lock().map_err(|_| "hp pair cache poisoned")?;
        if let Some((_, t)) = guard.iter().find(|(c, _)| c == cal) {
            return Ok(Arc::clone(t));
        }
    }

    // Build a 25-row HP pair table spanning the full reachable hp_fc range [-14, +14] V.
    let mut panel = Panel::default();
    panel.high_pass.cutoff = 0.5;
    panel.high_pass.peak = 0.85;
    panel.high_pass.eg_depth = 1.0;
    panel.high_pass.modulation_depth = 1.0;
    let typed = cal.parts(&SECTIONS, &panel)?;
    let parts = Parts {
        all: &typed,
        vca: cal.build.vca,
    };
    let f = fc(&parts, Section::HighPass, &HP_CONTROL)?;
    let c0 = 2.0 * 192_000.0;
    let mut hp_rows = Vec::with_capacity(PAIR_ROWS);
    for j in 0..PAIR_ROWS {
        let target_fc = -14.0 + 28.0 * j as f64 / (PAIR_ROWS - 1) as f64;
        let mut ctrl = Controls::default();
        if f[1].abs() >= f[2].abs() && f[1].abs() > 1e-9 {
            ctrl.eg2_vcf = (target_fc - f[0]) / f[1];
        } else if f[2].abs() > 1e-9 {
            ctrl.to_vcf = (target_fc - f[0]) / f[2];
        }
        let point = Point::new(&typed, ctrl, 0.0)?;
        let (l, mut d) = korg35_lin(&parts, &HP, &point, c0, Charges::Full, false, false)?;
        let r = l.reduce(c0)?;
        let mut b = Korg35Block::new(&r);
        start(&mut b, &mut d, &l, &r, &point)?;
        let sys = b.linearised(&mut d, 1, 0, c0);
        let p = least_damped_pair(&sys.0, c0, |_, _| true);
        hp_rows.push((target_fc, p.map_or(f64::NAN, f64::ln)));
    }
    let table = Arc::new(PairTable {
        rows: [hp_rows, Vec::new()],
    });
    let mut guard = mu.lock().map_err(|_| "hp pair cache poisoned")?;
    if let Some((_, existing)) = guard.iter().find(|(c, _)| c == cal) {
        return Ok(Arc::clone(existing));
    }
    guard.push((*cal, Arc::clone(&table)));
    Ok(table)
}

/// Real-time filter & VCA pot update state attached to [`Rev1`].
#[derive(Debug, Clone)]
pub(super) struct RealtimePots {
    pub(super) fc_hp: FcStage,
    pub(super) fc_lp: FcStage,
    pub(super) r_hp_peak: f64,
    pub(super) r_lp_peak: f64,
    pub(super) r_volume: f64,
    pub(super) active: PotRateBasis,
    pub(super) alt: Option<PotRateBasis>,
    pub(super) hp_peak: f64,
    pub(super) lp_peak: f64,
    pub(super) volume: f64,
    pub(super) hp_cutoff: f64,
    pub(super) lp_cutoff: f64,
    pub(super) hp_dirty: bool,
    pub(super) lp_dirty: bool,
    pub(super) hp_pair_full: Option<Arc<PairTable>>,
}

impl RealtimePots {
    pub(super) fn build(rev1: &Rev1, panel: &Panel) -> Result<Self, String> {
        let typed = rev1.cal.parts(&SECTIONS, panel)?;
        let parts = Parts {
            all: &typed,
            vca: rev1.cal.build.vca,
        };
        let point = Point::new(&typed, rev1.controls, 0.0)?;
        let fc_hp = FcStage::from_parts(&parts, Section::HighPass)?;
        let fc_lp = FcStage::from_parts(&parts, Section::LowPass)?;
        let (active, r_hp_peak, r_lp_peak, r_volume) =
            PotRateBasis::build(&parts, &point, rev1.rate, rev1.options)?;
        let alt = match &rev1.alt {
            Some(a) => Some(PotRateBasis::build(&parts, &point, a.rate, rev1.options)?.0),
            None => None,
        };
        let hp_pair_full = if rev1.alt.is_some() {
            Some(cached_hp_pair_full(&rev1.cal)?)
        } else {
            None
        };
        Ok(Self {
            fc_hp,
            fc_lp,
            r_hp_peak,
            r_lp_peak,
            r_volume,
            active,
            alt,
            hp_peak: panel.high_pass.peak,
            lp_peak: panel.low_pass.peak,
            volume: panel.volume,
            hp_cutoff: panel.high_pass.cutoff,
            lp_cutoff: panel.low_pass.cutoff,
            hp_dirty: false,
            lp_dirty: false,
            hp_pair_full,
        })
    }

    /// Re-applies active `PotBasis` for HP (`VR19`) onto `rev1.hp`.
    pub(super) fn apply_hp(
        active: &PotRateBasis,
        r_hp_peak: f64,
        hp_peak: f64,
        hp: &mut Korg35Block,
        hpd: &mut Korg35Devices,
        c0_slot: &mut f64,
    ) -> Result<(), String> {
        let (rt, rb) = adapt::pot_halves(r_hp_peak, hp_peak)?;
        active.hp.apply(&[rt, rb], hp);
        if (*c0_slot - active.c0).abs() > 0.0 {
            hpd.recompanion(active.c0);
            *c0_slot = active.c0;
        }
        Ok(())
    }

    /// Re-applies active `PotBasis` for LP (`VR22`) + VCA (`VOLUME`) onto `rev1`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_lp_vca(
        active: &PotRateBasis,
        r_lp_peak: f64,
        r_volume: f64,
        lp_peak: f64,
        volume: f64,
        fc_lp: f64,
        eg2_vca: f64,
        lp: &mut Korg35Block,
        lpd: &mut Korg35Devices,
        vca: &mut Option<VcaStage>,
        klm307: &mut Option<Box<Klm307Stage>>,
        c: &mut [f64; 3],
    ) -> Result<(), String> {
        let (rt_lp, rb_lp) = adapt::pot_halves(r_lp_peak, lp_peak)?;
        let (rt_vol, rb_vol) = adapt::pot_halves(r_volume, volume)?;
        if let (Some(k), Some(basis)) = (klm307.as_mut(), active.klm307.as_ref()) {
            basis.apply(&[rt_lp, rb_lp, rt_vol, rb_vol], &mut k.block);
            if (c[1] - active.c0).abs() > 0.0 || (c[2] - active.c0).abs() > 0.0 {
                k.d.recompanion_each(active.c0, active.c0);
                c[1] = active.c0;
                c[2] = active.c0;
            }
            k.set_ctrl(fc_lp, eg2_vca);
        } else {
            if let Some(basis) = active.lp.as_ref() {
                basis.apply(&[rt_lp, rb_lp], lp);
                if (c[1] - active.c0).abs() > 0.0 {
                    lpd.recompanion(active.c0);
                    c[1] = active.c0;
                }
            }
            if let (Some(vs), Some(basis)) = (vca.as_mut(), active.vca.as_ref()) {
                basis.apply(&[rt_vol, rb_vol], &mut vs.block);
                if (c[2] - active.c0).abs() > 0.0 {
                    vs.d.recompanion(active.c0);
                    c[2] = active.c0;
                }
            }
        }
        Ok(())
    }
}
