//! Compare completed retained rungs only; never start a simulation.
use ms20_lab::{
    convergence::{self, Case, LADDER},
    note,
};
use serde_json::json;
use std::path::Path;
fn main() {
    let ng = plugin_kit_spice::Ngspice::find().expect("ngspice 47");
    let root = Path::new("docs/work/convergence-d32-study");
    let mut runs = vec![];
    for (i, options) in LADDER.into_iter().enumerate() {
        let mut level = vec![];
        for case in Case::ALL {
            let out = root.join(format!("L{i}-{}", case.id()));
            let result = std::fs::read(out.join("settings.json"))
                .map_err(|e| e.to_string())
                .and_then(|s| {
                    serde_json::from_slice::<serde_json::Value>(&s).map_err(|e| e.to_string())
                })
                .and_then(|s| {
                    if s["status"] == "complete" {
                        convergence::retained(&ng, case, options, &out)
                    } else {
                        Err(format!("excluded run: {}", s["status"]))
                    }
                });
            level.push(result);
        }
        runs.push(level);
    }
    let tightest = runs.iter().rposition(|level| {
        level
            .iter()
            .all(|r| r.as_ref().is_ok_and(|r| r.measured.is_ok()))
    });
    let by_case: Vec<_> = (0..3)
        .map(|j| {
            runs.iter()
                .rposition(|level| level[j].as_ref().is_ok_and(|r| r.measured.is_ok()))
        })
        .collect();
    let comparisons: Vec<Vec<_>> =
        runs.iter()
            .map(|level| {
                Case::ALL
                    .into_iter()
                    .enumerate()
                    .map(
                        |(j, case)| match (by_case[j].map(|i| &runs[i][j]), &level[j]) {
                            (Some(Ok(reference)), Ok(candidate)) => {
                                match (&reference.measured, &candidate.measured) {
                                    (Ok(a), Ok(b)) => convergence::compare(a, b, case),
                                    (_, Err(e)) => Err(e.clone()),
                                    _ => Err("reference measure unavailable".into()),
                                }
                            }
                            (_, Err(e)) => Err(e.clone()),
                            (None, Ok(candidate)) => {
                                Err(candidate.measured.as_ref().err().cloned().unwrap_or_else(
                                    || "no completed common comparison rung".into(),
                                ))
                            }
                            _ => Err("no completed common comparison rung".into()),
                        },
                    )
                    .collect()
            })
            .collect();
    note::write_json(
        &root.join("bounded-comparisons.json"),
        &json!({
            "reference_level":tightest,"reference_levels_by_case":by_case,"reference_is_proved":false,
            "status":"retained-data comparison after the bounded simulator stop",
            "comparisons":comparisons
        }),
    )
    .expect("write comparisons");
}
