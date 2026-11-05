//! Export isolated qualification cards; never select them in the voice library.
use ms20_circuit::devices as dv;
use ms20_lab::models;
use serde_json::json;

fn main() -> Result<(), String> {
    let phase = std::env::args()
        .nth(1)
        .ok_or("expected baseline or candidate1")?;
    let (array, inverter) = match phase.as_str() {
        "baseline" => (&dv::CD4007, &dv::CD4069),
        "candidate1" => (&dv::MC14007_CANDIDATE1, &dv::MC14069_CANDIDATE1),
        _ => return Err("uncommitted candidate selection".into()),
    };
    println!(
        "{}",
        json!({"phase":phase,"cards":{"4007":models::cmos(array),
            "4069":models::cmos(inverter)},
            "names":{"4007":array.name,"4069":inverter.name}})
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn candidate_changes_only_source_anchored_kp_and_cin_and_preserves_six_devices() {
        for (baseline, candidate, current) in [
            (dv::CD4007, dv::MC14007_CANDIDATE1, 0.010),
            (dv::CD4069, dv::MC14069_CANDIDATE1, 0.0088),
        ] {
            assert_eq!(candidate.kp, current / 19.411875);
            assert_eq!(candidate.cin, 5e-12);
            assert_eq!(
                dv::Cmos {
                    name: baseline.name,
                    kp: baseline.kp,
                    cin: baseline.cin,
                    ..candidate
                },
                baseline
            );
            assert!(!dv::CMOS.contains(&&candidate));
            assert!(!models::library().contains(candidate.name));
        }
        let baseline = models::cmos(&dv::CD4007);
        let candidate = models::cmos(&dv::MC14007_CANDIDATE1);
        let elements = |text: &str| {
            text.lines()
                .filter(|line| !line.starts_with('.'))
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        let normalized = candidate
            .replace(dv::MC14007_CANDIDATE1.name, dv::CD4007.name)
            .replace("5e-12", "1e-11");
        assert_eq!(elements(&baseline), elements(&normalized));
        assert_eq!(
            candidate
                .lines()
                .filter(|line| line.starts_with("Mn") || line.starts_with("Mp"))
                .count(),
            6
        );
    }
}
