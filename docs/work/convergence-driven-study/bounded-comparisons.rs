//! Compare completed retained rungs; start no simulation and exclude the short run.
use ms20_lab::{
    convergence::{self, Case, LADDER},
    note,
};
use serde_json::json;
use std::path::Path;
fn main() {
    let ng = plugin_kit_spice::Ngspice::find().unwrap();
    let root = Path::new("docs/work/convergence-driven-study");
    let reference: Vec<_> = Case::ALL
        .into_iter()
        .map(|c| {
            convergence::retained(&ng, c, LADDER[1], &root.join(format!("L1-{}", c.id()))).unwrap()
        })
        .collect();
    let mut levels = vec![];
    for (i, options) in LADDER.iter().copied().enumerate().take(3) {
        let mut level = vec![];
        for (j, c) in Case::ALL.into_iter().enumerate() {
            if i == 2 && c == Case::DrivenLowPass {
                level.push(Err(
                    "simulator failure; partial trace is not an accepted study run".to_string(),
                ));
                continue;
            }
            let run =
                convergence::retained(&ng, c, options, &root.join(format!("L{i}-{}", c.id())))
                    .unwrap();
            let result = convergence::compare(
                reference[j].measured.as_ref().unwrap(),
                run.measured.as_ref().unwrap(),
                c,
            );
            level.push(result);
        }
        levels.push(level);
    }
    note::write_json(
        &root.join("bounded-comparisons.json"),
        &json!({"reference_level":1,"reference_options":LADDER[1],"reference_is_proved":false,
        "status":"bounded comparison after simulator stop","comparisons":levels}),
    )
    .unwrap();
}
