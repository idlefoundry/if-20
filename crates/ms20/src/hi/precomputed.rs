//! Bit-exact binary export and instant install of the deterministic per-calibration voice tables:
//! `mg::Grid`, both VCO `CoreMap`s, all 8 `vco_expo::Table`s (ranges 1/2/4/8), and `ring::Character`.
//!
//! Embedding the blob produced by [`export_for`] via `include_bytes!` and calling [`install`] at
//! plug-in startup eliminates ~15 s of cold device-level table preparation, reducing `Voice::new`
//! to ~0.3 s with bit-for-bit identical physics.

use super::{mg, rev1, rev2, ring, vco_core::CoreMap, vco_expo::Table, vco_prep::Boundary};
use crate::calibration::Calibration;
use ms20_circuit::{circuit::Filters, part::Section};
use std::sync::Arc;

const MAGIC: &[u8; 8] = b"MS20PRE1";
const VERSION: u32 = 2;
const RANGES: [usize; 4] = [1, 2, 4, 8];

fn cal_tag(cal: &Calibration) -> Result<u32, String> {
    if *cal == Calibration::DRAWING {
        Ok(0)
    } else if *cal == Calibration::REFERENCE_2026_11_06 {
        Ok(1)
    } else if *cal == Calibration::REFERENCE_2026_11_23 {
        Ok(2)
    } else {
        Err("precomputed export only supports built-in calibrations".into())
    }
}

fn tag_cal(tag: u32) -> Result<Calibration, String> {
    match tag {
        0 => Ok(Calibration::DRAWING),
        1 => Ok(Calibration::REFERENCE_2026_11_06),
        2 => Ok(Calibration::REFERENCE_2026_11_23),
        _ => Err(format!("unknown precomputed calibration tag {tag}")),
    }
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

pub(super) fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

pub(super) fn put_f64(out: &mut Vec<u8>, v: f64) {
    out.extend_from_slice(&v.to_le_bytes());
}

pub(super) fn put_f64_slice(out: &mut Vec<u8>, xs: &[f64]) {
    put_u32(out, xs.len() as u32);
    for &v in xs {
        put_f64(out, v);
    }
}

pub(super) fn get_u32(cur: &mut &[u8]) -> Result<u32, String> {
    if cur.len() < 4 {
        return Err("truncated precomputed u32".into());
    }
    let (head, tail) = cur.split_at(4);
    *cur = tail;
    let arr: [u8; 4] = head.try_into().map_err(|_| "truncated precomputed u32")?;
    Ok(u32::from_le_bytes(arr))
}

pub(super) fn get_f64(cur: &mut &[u8]) -> Result<f64, String> {
    if cur.len() < 8 {
        return Err("truncated precomputed f64".into());
    }
    let (head, tail) = cur.split_at(8);
    *cur = tail;
    let arr: [u8; 8] = head.try_into().map_err(|_| "truncated precomputed f64")?;
    Ok(f64::from_le_bytes(arr))
}

pub(super) fn get_f64_vec(cur: &mut &[u8]) -> Result<Vec<f64>, String> {
    let n = get_u32(cur)? as usize;
    if cur.len() < n.saturating_mul(8) {
        return Err("truncated precomputed f64 vec".into());
    }
    let mut v = Vec::with_capacity(n);
    for _ in 0..n {
        v.push(get_f64(cur)?);
    }
    Ok(v)
}

fn encode_ring(c: &ring::Character, out: &mut Vec<u8>) {
    for row in c.thresholds {
        for v in row {
            put_f64(out, v);
        }
    }
    for a in c.delays {
        for b in a {
            for v in b {
                put_f64(out, v);
            }
        }
    }
    for row in c.rails {
        for v in row {
            put_f64(out, v);
        }
    }
    for v in c.slew {
        put_f64(out, v);
    }
}

fn decode_ring(cur: &mut &[u8]) -> Result<ring::Character, String> {
    let mut thresholds = [[0.0; 2]; 2];
    for row in &mut thresholds {
        for v in row {
            *v = get_f64(cur)?;
        }
    }
    let mut delays = [[[0.0; 2]; 2]; 2];
    for a in &mut delays {
        for b in a {
            for v in b {
                *v = get_f64(cur)?;
            }
        }
    }
    let mut rails = [[0.0; 2]; 2];
    for row in &mut rails {
        for v in row {
            *v = get_f64(cur)?;
        }
    }
    let slew = [get_f64(cur)?, get_f64(cur)?];
    Ok(ring::Character {
        thresholds,
        delays,
        rails,
        slew,
    })
}

/// Computes (or fetches from cache) all deterministic voice tables for `cal` and serializes them
/// into a self-checked little-endian binary blob.
pub fn export_for(cal: &Calibration) -> Result<Vec<u8>, String> {
    let tag = cal_tag(cal)?;
    let grid = mg::Grid::shared(cal)?;
    let core1 = CoreMap::shared_at(Section::Vco1, cal, Boundary::Core)?;
    let core2 = CoreMap::shared_at(Section::Vco2, cal, Boundary::Loaded)?;
    let mut t1 = Vec::with_capacity(4);
    let mut t2 = Vec::with_capacity(4);
    for range in RANGES {
        t1.push(Table::shared(Section::Vco1, range, cal)?);
        t2.push(Table::shared(Section::Vco2, range, cal)?);
    }
    let ring_ch = ring::Character::of(cal)?;
    let hp_pair = rev1::shared_hp_pair_full(cal)?;
    let rev2_cal = cal.with_filters(Filters::Klm307);
    let rev2_hp = rev2::shared_expo_tables(&rev2_cal, Section::HighPass)?;
    let rev2_lp = rev2::shared_expo_tables(&rev2_cal, Section::LowPass)?;

    let mut out = Vec::with_capacity(850_000);
    out.extend_from_slice(MAGIC);
    put_u32(&mut out, VERSION);
    put_u32(&mut out, tag);
    grid.encode(&mut out);
    core1.encode(&mut out);
    core2.encode(&mut out);
    for t in &t1 {
        t.encode(&mut out);
    }
    for t in &t2 {
        t.encode(&mut out);
    }
    encode_ring(&ring_ch, &mut out);
    for rows in &hp_pair.rows {
        put_u32(&mut out, rows.len() as u32);
        for &(x, y) in rows {
            put_f64(&mut out, x);
            put_f64(&mut out, y);
        }
    }
    rev2_hp.encode(&mut out);
    rev2_lp.encode(&mut out);
    let hash = fnv1a64(&out);
    out.extend_from_slice(&hash.to_le_bytes());
    Ok(out)
}

/// Validates and installs a binary blob produced by [`export_for`] into all process-wide caches
/// (takes < 1 ms). Returns the calibration installed.
pub fn install(bytes: &[u8]) -> Result<Calibration, String> {
    if bytes.len() < MAGIC.len() + 16 {
        return Err("precomputed blob too short".into());
    }
    let (payload, tail) = bytes.split_at(bytes.len() - 8);
    let tail_arr: [u8; 8] = tail
        .try_into()
        .map_err(|_| "precomputed checksum truncated")?;
    let expected_hash = u64::from_le_bytes(tail_arr);
    let actual_hash = fnv1a64(payload);
    if actual_hash != expected_hash {
        return Err(format!(
            "precomputed blob checksum mismatch ({actual_hash:016x} != {expected_hash:016x})"
        ));
    }
    let mut cur = payload;
    if &cur[..MAGIC.len()] != MAGIC {
        return Err("invalid precomputed blob magic".into());
    }
    cur = &cur[MAGIC.len()..];
    let version = get_u32(&mut cur)?;
    if version != 1 && version != VERSION {
        return Err(format!("unsupported precomputed blob version {version}"));
    }
    let cal = tag_cal(get_u32(&mut cur)?)?;

    let grid = Arc::new(mg::Grid::decode(&mut cur)?);
    let core1 = Arc::new(CoreMap::decode(Section::Vco1, Boundary::Core, &mut cur)?);
    let core2 = Arc::new(CoreMap::decode(Section::Vco2, Boundary::Loaded, &mut cur)?);
    let mut t1 = Vec::with_capacity(4);
    for _ in RANGES {
        t1.push(Arc::new(Table::decode(&mut cur)?));
    }
    let mut t2 = Vec::with_capacity(4);
    for _ in RANGES {
        t2.push(Arc::new(Table::decode(&mut cur)?));
    }
    let ring_ch = decode_ring(&mut cur)?;
    let v2_extras = if version >= 2 {
        let mut rows: [Vec<(f64, f64)>; 2] = [Vec::new(), Vec::new()];
        for r in &mut rows {
            let n = get_u32(&mut cur)? as usize;
            r.reserve(n);
            for _ in 0..n {
                let x = get_f64(&mut cur)?;
                let y = get_f64(&mut cur)?;
                r.push((x, y));
            }
        }
        let hp_pair = Arc::new(rev1::PairTable { rows });
        let rev2_hp = Arc::new(rev2::ExpoTables::decode(&mut cur)?);
        let rev2_lp = Arc::new(rev2::ExpoTables::decode(&mut cur)?);
        Some((hp_pair, rev2_hp, rev2_lp))
    } else {
        None
    };
    if !cur.is_empty() {
        return Err(format!("{} trailing bytes in precomputed blob", cur.len()));
    }

    mg::Grid::install_shared(&cal, grid)?;
    CoreMap::install_shared_at(Section::Vco1, &cal, Boundary::Core, core1)?;
    CoreMap::install_shared_at(Section::Vco2, &cal, Boundary::Loaded, core2)?;
    for (range, t) in RANGES.into_iter().zip(t1) {
        Table::install_shared(Section::Vco1, range, &cal, t)?;
    }
    for (range, t) in RANGES.into_iter().zip(t2) {
        Table::install_shared(Section::Vco2, range, &cal, t)?;
    }
    ring::Character::install(&cal, ring_ch)?;
    if let Some((hp_pair, rev2_hp, rev2_lp)) = v2_extras {
        rev1::install_hp_pair_full(&cal, hp_pair)?;
        let rev2_cal = cal.with_filters(Filters::Klm307);
        rev2::install_expo_tables(&rev2_cal, Section::HighPass, rev2_hp)?;
        rev2::install_expo_tables(&rev2_cal, Section::LowPass, rev2_lp)?;
    }
    Ok(cal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precomputed_round_trip_is_bit_identical() {
        let cal = Calibration::REFERENCE_2026_11_23;
        let bytes1 = export_for(&cal).unwrap();
        assert!(bytes1.len() > 100_000, "unexpected size {}", bytes1.len());
        let installed = install(&bytes1).unwrap();
        assert_eq!(installed, cal);
        let bytes2 = export_for(&cal).unwrap();
        assert_eq!(bytes1, bytes2, "round-trip bytes must be bit-identical");
        // Verify checksum guard catches corruption.
        let mut bad = bytes1;
        bad[32] ^= 0x01;
        assert!(install(&bad).is_err());
    }
}
