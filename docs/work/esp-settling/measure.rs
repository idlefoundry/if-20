//! One CPU-bounded extension of the reviewed 1150 Hz converter deck.
use ms20_lab::{aux, esp, note, power, voice};
use plugin_kit_spice::Ngspice;
use serde_json::json;
use std::{os::unix::fs::PermissionsExt, path::PathBuf, time::Instant};

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().collect();
    if args.len() != 3 {
        return Err("usage: measure <reviewed circuit.cir> <fresh output directory>".into());
    }
    let source = std::fs::read_to_string(&args[1]).map_err(|e| e.to_string())?;
    let deck = source.split_once(".control").ok_or("missing control")?.0;
    if !deck.contains("IKF=4e-1 RB=2e2 RE=3e-1 RC=1e0")
        || !deck.contains("v_fixture_signal esp_input 0 SIN(0 .4 1.150")
    {
        return Err("requires the reviewed D38 1150 Hz deck".into());
    }
    let out = PathBuf::from(&args[2]);
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    let out = out.canonicalize().map_err(|e| e.to_string())?;
    let ng = Ngspice::find().map_err(|e| e.to_string())?;
    let quote =
        |p: &std::path::Path| format!("'{}'", p.display().to_string().replace('\'', "'\\''"));
    let wrapper = out.join("accounting.sh");
    std::fs::write(&wrapper, format!("#!/bin/bash\nTIMEFORMAT='%U %S'\n{{ time {} \"$@\" 2>{}; }} 2>{}\nstatus=$?\ncat {} >&2\nprintf '%s\\n' \"$status\" >{}\nexit \"$status\"\n", quote(&ng.path), quote(&out.join("stderr.txt")), quote(&out.join("child-cpu.txt")), quote(&out.join("stderr.txt")), quote(&out.join("child-status.txt")))).map_err(|e| e.to_string())?;
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o700))
        .map_err(|e| e.to_string())?;
    let accounted = Ngspice {
        path: wrapper,
        version: ng.version.clone(),
    };
    let bounded = voice::bounded(&accounted, &out, 600)?;
    let started = Instant::now();
    let result = bounded.run(deck, &["tran 5u 2 0 5u\nrusage all"], &out);
    let log = std::fs::read_to_string(out.join("ngspice.log")).map_err(|e| e.to_string())?;
    aux::validate_esp_log(&log)?;
    let plots = result.map_err(|e| e.to_string())?;
    if plots.len() != 1 {
        return Err("wrong plot count".into());
    }
    esp::validate_transient(&plots[0], 2.0, 5e-6)?;
    note::write_json(
        &out.join("record.json"),
        &json!({
            "machine": power::machine(), "ngspice": ng.version,
            "reviewed_source": args[1], "duration_seconds": 2.0,
            "maximum_step_seconds": 5e-6, "cpu_limit_seconds": 600,
            "wall_seconds": started.elapsed().as_secs_f64(),
            "child_cpu_user_system": std::fs::read_to_string(out.join("child-cpu.txt")).map_err(|e| e.to_string())?,
            "statistics": note::statistics(&log), "steps": note::time_steps(&plots[0])?
        }),
    )?;
    Ok(())
}
