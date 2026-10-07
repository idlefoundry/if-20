//! The pinned kit launches on Windows; the wrapper supplies its CPU bound and accounting.
use std::path::{Path, PathBuf};
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().collect();
    if args.len() != 3 {
        return Err("usage: native-runner directory maximum-step".into());
    }
    let work = Path::new(&args[1]);
    let step = args[2].parse::<f64>().map_err(|e| e.to_string())?;
    if !step.is_finite() || step <= 0. {
        return Err("invalid step".into());
    }
    let actual = plugin_kit_spice::Ngspice::find().map_err(|e| e.to_string())?;
    if actual.version != plugin_kit_spice::REFERENCE
        || actual.path != PathBuf::from(r"C:\Spice64\bin\ngspice_con.exe")
    {
        return Err("the study requires Windows ngspice 47 at its recorded path".into());
    }
    if std::env::var_os("NGSPICE_SLOTS_DIR").is_none() {
        return Err("the machine-wide Windows slots must be supplied".into());
    }
    let deck = std::fs::read_to_string(work.join("input.cir")).map_err(|e| e.to_string())?;
    let ng = plugin_kit_spice::Ngspice {
        path: work.join("accounted.cmd"),
        version: actual.version,
    };
    let start = std::time::Instant::now();
    let analysis = format!("tran {step:.12e} 3.000000000000e-1 0 {step:.12e}\nrusage all");
    let result = ng.run(&deck, &[&analysis], work);
    std::fs::write(
        work.join("native-kit-result.txt"),
        format!(
            "{:?}\nwall_seconds={}\n",
            result.as_ref().map(|p| p.len()),
            start.elapsed().as_secs_f64()
        ),
    )
    .map_err(|e| e.to_string())?;
    // The Linux collector applies the lab's exact D31 and collapse classification.
    Ok(())
}
