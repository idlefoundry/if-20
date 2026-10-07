use ms20_circuit::circuit::power::{C23, parts};
use ms20_circuit::{Panel, Trims, circuit, part::Section};
use ms20_lab::{esp, netlist, power};
use std::path::PathBuf;

fn main() {
    if let Err(e) = execute() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
fn execute() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["parts", "power"] => print!("{}", netlist::parts_table(&parts(C23::Drawing))?),
        ["parts", name] => {
            let section = Section::ALL
                .into_iter()
                .find(|s| s.id() == *name)
                .ok_or_else(|| format!("unknown section {name}"))?;
            let parts = circuit::section(section, &Panel::default(), &Trims::default())?;
            print!("{}", netlist::parts_table(&parts)?);
        }
        ["esp"] => {
            let ng = plugin_kit_spice::Ngspice::find().map_err(|e| e.to_string())?;
            let root = std::env::var_os("MS20_AUX_CACHE")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("target/aux-runs"));
            println!(
                "{}",
                serde_json::to_string_pretty(&esp::measure(&ng, &root)?)
                    .map_err(|e| e.to_string())?
            );
        }
        ["esp-converter", frequency] => {
            let hz = frequency.parse::<f64>().map_err(|e| e.to_string())?;
            let ng = plugin_kit_spice::Ngspice::find().map_err(|e| e.to_string())?;
            let root = std::env::var_os("MS20_AUX_CACHE")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("target/aux-runs"));
            println!(
                "{}",
                serde_json::to_string_pretty(&esp::converter_frequency(&ng, hz, &root)?)
                    .map_err(|e| e.to_string())?
            );
        }
        ["power-netlist"] => print!("{}", power::netlist(power::Setup::default())?),
        ["note-prefix", out] => ms20_lab::note::prefix(std::path::Path::new(out))?,
        ["note", out] => ms20_lab::note::execute(std::path::Path::new(out))?,
        ["convergence", out] => ms20_lab::convergence::execute(std::path::Path::new(out))?,
        ["convergence-from", level, out] => ms20_lab::convergence::execute_from(
            std::path::Path::new(out),
            level.parse::<usize>().map_err(|e| e.to_string())?,
        )?,
        ["note-analyse", out] => ms20_lab::note::analyse(std::path::Path::new(out))?,
        ["isolate", out] => ms20_lab::isolate::execute(std::path::Path::new(out))?,
        ["power"] => {
            let ng = plugin_kit_spice::Ngspice::find().map_err(|e| e.to_string())?;
            let root = std::env::var_os("MS20_POWER_CACHE")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("target/power-runs"));
            let mut results = Vec::new();
            for frequency_hz in [50.0, 60.0] {
                for c23 in [C23::Drawing, C23::PartsList] {
                    results.push(power::run(
                        &ng,
                        power::Setup {
                            frequency_hz,
                            c23,
                            ..Default::default()
                        },
                        &root,
                    )?);
                }
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&results).map_err(|e| e.to_string())?
            );
        }
        _ => return Err("usage: ms20-lab parts <section> | power-netlist | power | esp | esp-converter <Hz> | note <new-out-dir> | note-prefix <new-out-dir> | note-analyse <out-dir> | convergence <new-out-dir> | isolate <new-out-dir>".into()),
    }
    Ok(())
}
