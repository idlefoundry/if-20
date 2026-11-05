//! Export isolated qualification cards; never select them in the voice library.
use ms20_circuit::devices as dv;
use ms20_lab::models;
use serde_json::json;

fn main() -> Result<(), String> {
    let phase = std::env::args().nth(1).ok_or("expected baseline")?;
    if phase != "baseline" {
        return Err("uncommitted candidate selection".into());
    }
    println!(
        "{}",
        json!({"phase":phase,"cards":{"4007":models::cmos(&dv::CD4007),
            "4069":models::cmos(&dv::CD4069)},
            "names":{"4007":dv::CD4007.name,"4069":dv::CD4069.name}})
    );
    Ok(())
}
