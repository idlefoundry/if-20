//! Validate the retained revised L2 result without starting another simulation.
use ms20_lab::{convergence::Case, measurements, voice};
use serde_json::json;
use std::{fs, path::Path};

fn main() {
    let directory = Path::new("docs/work/jfet/l2-after");
    let mut plots = plugin_kit_spice::parse_raw(
        &fs::read(directory.join("plot0.raw")).expect("retained rawfile"),
    )
    .expect("valid rawfile");
    assert_eq!(plots.len(), 1);
    let plot = plots.remove(0);
    voice::validate_with_step(&plot, 0.3, 2e-6).expect("finite full L2 coverage");
    let log = fs::read_to_string(directory.join("ngspice.log")).expect("simulator log");
    let homotopy = voice::validate_log(&log).expect("accepted exact homotopy diagnostics");
    let setup = Case::DrivenLowPass.setup();
    let readiness =
        measurements::readiness(&plot, setup.key_on_seconds).expect("pre-key startup measurements");
    let hold = measurements::voltage_at(&plot, "keyboard_key_storage", 0.020)
        .expect("coverage at previous key release");
    let result = json!({
        "machine": "lab-linux",
        "simulator": "ngspice 47",
        "requested_seconds": 0.3,
        "maximum_step_seconds": 2e-6,
        "homotopy": homotopy,
        "hold_voltage_at_20_ms": hold,
        "readiness": readiness,
    });
    fs::write(
        directory.join("validation.json"),
        serde_json::to_string_pretty(&result).expect("finite JSON") + "\n",
    )
    .expect("write validation evidence");
}
