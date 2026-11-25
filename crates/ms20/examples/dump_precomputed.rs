//! Exports the precomputed voice table blob for `Calibration::REFERENCE_2026_11_23` (or
//! `MS20_CALIBRATION`) to a file for `include_bytes!` embedding.
use std::path::PathBuf;

fn main() -> Result<(), String> {
    let out = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .ok_or("usage: dump_precomputed <output.bin>")?;
    let cal = ms20::calibration::from_env()?;
    let bytes = ms20::hi::precomputed::export_for(&cal)?;
    std::fs::write(&out, &bytes).map_err(|e| format!("write {}: {e}", out.display()))?;
    eprintln!(
        "wrote {} bytes for {:?} to {}",
        bytes.len(),
        cal.build,
        out.display()
    );
    Ok(())
}
