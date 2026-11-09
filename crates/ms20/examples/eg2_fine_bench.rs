//! Runs the EG2 1 us edge bench (`ms20_lab::eg2_hi`) through the lab's ngspice runner and
//! leaves its decks, logs and native vectors in a work directory.
//! Usage: eg2_fine_bench <work> <hold> <attack> <decay> <sustain> <release> <stop> <on:off>...

use ms20_circuit::Panel;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 8 {
        return Err("usage: work hold attack decay sustain release stop on:off...".into());
    }
    let num = |s: &str| s.parse::<f64>().map_err(|e| format!("{s}: {e}"));
    let mut panel = Panel::default();
    panel.eg2.hold = num(&a[1])?;
    panel.eg2.attack = num(&a[2])?;
    panel.eg2.decay = num(&a[3])?;
    panel.eg2.sustain = num(&a[4])?;
    panel.eg2.release = num(&a[5])?;
    let stop = num(&a[6])?;
    let notes = a[7..]
        .iter()
        .map(|n| {
            let (on, off) = n.split_once(':').ok_or("note on:off")?;
            Ok((num(on)?, num(off)?))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let ng = plugin_kit_spice::Ngspice::find().map_err(|e| e.to_string())?;
    let work = std::path::PathBuf::from(&a[0]);
    let step = std::env::var("MS20_EG2_STEP")
        .ok()
        .map(|v| v.parse::<f64>().map_err(|e| e.to_string()))
        .transpose()?
        .unwrap_or(100e-6);
    let options = std::env::var("MS20_EG2_OPTIONS").unwrap_or_default();
    let (_, windows) =
        ms20_lab::eg2_hi::run_with_options(&ng, &panel, &notes, stop, &work, step, &options)?;
    println!("{} fine windows in {}", windows.len(), work.display());
    Ok(())
}
