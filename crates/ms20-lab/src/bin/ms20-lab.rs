use ms20_circuit::circuit::power::{C23, parts};
use ms20_circuit::{Panel, Trims, circuit, part::Section};
use ms20_lab::{esp, netlist, power, voice};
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
        ["block-chain-uniform",phase,out] => ms20_lab::block_chain::continuation::execute(phase,std::path::Path::new(out))?,
        ["block-chain-analyse", out] => ms20_lab::block_chain::analyse_available(std::path::Path::new(out))?,
        ["block-chain-whole-l1", out] => {
            let ng=plugin_kit_spice::Ngspice::find().map_err(|e|e.to_string())?;
            for case in [ms20_lab::convergence::Case::Plain,ms20_lab::convergence::Case::SingleVco] {
                ms20_lab::convergence::run(&ng,case,ms20_lab::convergence::LADDER[1],&std::path::Path::new(out).join(format!("whole-L1-{}",case.id())))?;
            }
        },
        ["block-chain-group-study", group, out] => {
            let group=ms20_lab::block_chain::Group::ALL.into_iter().find(|g|g.id()==*group).ok_or("unknown block group")?;
            ms20_lab::block_chain::execute_group_study(group,std::path::Path::new(out))?;
        },
        ["block-chain-study", out] => ms20_lab::block_chain::execute_study(std::path::Path::new(out))?,
        ["block-chain-l1", out] => ms20_lab::block_chain::execute_l1(std::path::Path::new(out))?,
        ["jacks"] => print!("{}", ms20_lab::patches::jack_table()),
        ["manual-patches"] => println!("{}", serde_json::to_string_pretty(&ms20_lab::patches::manual()?).map_err(|e| e.to_string())?),
        ["patch-gates", out] => ms20_lab::patches::gate_all(std::path::Path::new(out))?,
        ["parts", "power"] => print!("{}", netlist::parts_table(&parts(C23::Drawing))?),
        ["parts", name] => {
            let section = Section::ALL
                .into_iter()
                .find(|s| s.id() == *name)
                .ok_or_else(|| format!("unknown section {name}"))?;
            let parts = circuit::section(section, &Panel::default(), &Trims::MIDPOINT)?;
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
        // The plain voice's default note; --reference builds D87's calibrated filters.
        ["voice-netlist"] => print!("{}", voice::deck(&voice::Setup::default())?),
        // FILTER TYPE REV 2 (D97), its VCA switch on with --klm307-vca.
        ["voice-netlist", "--reference-rev2", rest @ ..] if rest.is_empty() || rest == ["--klm307-vca"] => print!(
            "{}",
            voice::deck(&voice::Setup {
                build: circuit::Build {
                    vca: if rest.is_empty() {
                        circuit::Vca::Early
                    } else {
                        circuit::Vca::Klm307
                    },
                    ..circuit::Build::REFERENCE_2026_11_06_REV2
                },
                trims: Trims::REFERENCE_2026_11_06,
                ..Default::default()
            })?
        ),
        ["voice-netlist", "--reference"] => print!(
            "{}",
            voice::deck(&voice::Setup {
                build: circuit::Build::REFERENCE_2026_11_06,
                trims: Trims::REFERENCE_2026_11_06,
                ..Default::default()
            })?
        ),
        ["note-prefix", out] => ms20_lab::note::prefix(std::path::Path::new(out))?,
        ["note", out] => ms20_lab::note::execute(std::path::Path::new(out))?,
        ["note-preview", out] => ms20_lab::note::execute_preview(std::path::Path::new(out))?,
        ["convergence", out] => ms20_lab::convergence::execute(std::path::Path::new(out))?,
        ["convergence-from", level, out] => ms20_lab::convergence::execute_from(
            std::path::Path::new(out),
            level.parse::<usize>().map_err(|e| e.to_string())?,
        )?,
        ["note-analyse", out] => ms20_lab::note::analyse(std::path::Path::new(out))?,
        ["calibration-sample", procedure, key, nominal, out] => {
            use ms20_lab::calibrate::{self, Procedure};
            let procedure = match *procedure {
                "one" => Procedure::One,
                "two" => Procedure::Two,
                "keyboard" => Procedure::Keyboard,
                "hp" => Procedure::HighPass,
                "lp" => Procedure::LowPass,
                _ => return Err("unknown calibration procedure".into()),
            };
            let ng = plugin_kit_spice::Ngspice::find().map_err(|e| e.to_string())?;
            let p = calibrate::panel(procedure);
            let key = key.parse().map_err(|e: std::num::ParseIntError| e.to_string())?;
            let root = std::path::Path::new(out);
            if procedure == Procedure::Keyboard {
                println!("{}", calibrate::keyboard_voltage(&ng, &p, &Trims::default(), key, root)?);
            } else {
                let nominal = nominal.parse().map_err(|e: std::num::ParseFloatError| e.to_string())?;
                println!("{}", serde_json::to_string_pretty(&calibrate::measure(&ng, &p, &Trims::default(), key, nominal, root)?).map_err(|e| e.to_string())?);
            }
        }
        ["calibration-from", procedure, trims, out] => {
            let ng = plugin_kit_spice::Ngspice::find().map_err(|e|e.to_string())?;
            let trims = serde_json::from_str(&std::fs::read_to_string(trims).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
            println!("{}",serde_json::to_string_pretty(&ms20_lab::calibrate::execute_from(&ng,std::path::Path::new(out),procedure,trims)?).map_err(|e|e.to_string())?);
        }
        ["calibration-finish", trims, out] => {
            let ng = plugin_kit_spice::Ngspice::find().map_err(|e|e.to_string())?;
            let trims = serde_json::from_str(&std::fs::read_to_string(trims).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
            println!("{}",serde_json::to_string_pretty(&ms20_lab::calibrate::execute_from(&ng,std::path::Path::new(out),"all",trims)?).map_err(|e|e.to_string())?);
        }
        ["calibration-joint", vco, trims, out] => {
            let ng = plugin_kit_spice::Ngspice::find().map_err(|e| e.to_string())?;
            let procedure=match *vco {"one"=>ms20_lab::calibrate::Procedure::One,"two"=>ms20_lab::calibrate::Procedure::Two,_=>return Err("joint pitch requires one or two".into())};
            let trims=serde_json::from_str(&std::fs::read_to_string(trims).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
            println!("{}",serde_json::to_string_pretty(&ms20_lab::calibrate::joint_candidate(&ng,std::path::Path::new(out),trims,procedure)?).map_err(|e|e.to_string())?);
        }
        ["calibration-check", trims, out] => {
            let ng = plugin_kit_spice::Ngspice::find().map_err(|e| e.to_string())?;
            let trims = serde_json::from_str(&std::fs::read_to_string(trims).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            println!("{}", serde_json::to_string_pretty(&ms20_lab::calibrate::confirm(&ng, &trims, std::path::Path::new(out))?).map_err(|e| e.to_string())?);
        }
        ["calibrate", procedure, out] => {
            let ng = plugin_kit_spice::Ngspice::find().map_err(|e| e.to_string())?;
            let trims = ms20_lab::calibrate::execute(&ng, std::path::Path::new(out), procedure)?;
            println!("{}", serde_json::to_string_pretty(&trims).map_err(|e| e.to_string())?);
        }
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
        _ => return Err("usage: ms20-lab block-chain-uniform <local-control|local-filter-control|inputs|control-proof|filters|output|local-mixer|local-audio|note-control|note> <out-dir> | block-chain-l1 <out-dir> | block-chain-study <out-dir> | block-chain-group-study <control|oscillators|filters|output> <out-dir> | block-chain-whole-l1 <out-dir> | block-chain-analyse <out-dir> | jacks | manual-patches | patch-gates <new-out-dir> | parts <section> | power-netlist | power | esp | esp-converter <Hz> | note <new-out-dir> | note-preview <new-out-dir> | note-prefix <new-out-dir> | note-analyse <out-dir> | convergence <new-out-dir> | isolate <new-out-dir> | calibrate <all|pitch-chain|keyboard|hp|lp> <absolute-out-dir> | calibration-finish <trims-json> <absolute-out-dir> | calibration-joint <one|two> <trims-json> <absolute-out-dir> | calibration-check <trims-json> <absolute-out-dir> | calibration-sample <one|two|keyboard|hp|lp> <key> <nominal-Hz> <absolute-cache-dir>".into()),

    }
    Ok(())
}
