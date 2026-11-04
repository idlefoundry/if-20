//! D48's two proved groups, using the block chain's own decks and cache.
use super::*;
use block_chain::{Group, Run};

fn guarded(run: Run, before: f64) -> Result<Run, String> {
    let guard = block_chain::readiness(run.group, &run.plot, before);
    save(
        &run.work,
        "calibration-start-guard.json",
        &json!({"run":run.record,"guard":guard}),
    )?;
    guard?;
    Ok(run)
}

pub(super) fn chain_control(
    ng: &Ngspice,
    setup: &voice::Setup,
    duration: f64,
    root: &Path,
) -> Result<Run, String> {
    guarded(
        block_chain::run_calibration(
            ng,
            Group::Control,
            setup,
            duration,
            block_chain::RUNGS[0].options,
            &[],
            root,
        )?,
        setup.key_on_seconds,
    )
}

pub(super) fn chain_note(
    ng: &Ngspice,
    setup: &voice::Setup,
    duration: f64,
    root: &Path,
) -> Result<[Run; 2], String> {
    let control = chain_control(ng, setup, duration, root)?;
    let oscillators = guarded(
        block_chain::run_calibration(
            ng,
            Group::Oscillators,
            setup,
            duration,
            block_chain::RUNGS[1].options,
            std::slice::from_ref(&control),
            root,
        )?,
        setup.key_on_seconds,
    )?;
    Ok([control, oscillators])
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run_source(
    source: Source,
    ng: &Ngspice,
    p: &Panel,
    trims: &Trims,
    key: usize,
    duration: f64,
    root: &Path,
) -> Result<Plot, String> {
    if source == Source::Voice {
        return run(ng, p, trims, key, duration, root);
    }
    let setup = setup(p, trims, key);
    let [_, mut oscillators] = chain_note(ng, &setup, duration, root)?;
    // The filters and output group are not in this procedure. The selected
    // oscillator reaches the native mixer output, whose periods are measured.
    let mixed = oscillators
        .plot
        .get("mixed")
        .ok_or("missing mixer output")?
        .to_vec();
    oscillators.plot.names.push("v(signal_output)".into());
    oscillators.plot.real.push(mixed);
    Ok(oscillators.plot)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_trim_changes_invalidate_control_decks_but_vco_screws_reuse_them() {
        let mut setup = setup(&panel(Procedure::One), &Trims::MIDPOINT, 36);
        let deck = |setup: &voice::Setup| {
            block_chain::deck(
                Group::Control,
                setup,
                0.2,
                block_chain::RUNGS[0].options,
                &[],
            )
            .expect("control deck")
        };
        let initial = deck(&setup);
        setup.trims.one_pitch = 0.2;
        setup.trims.two_null = 0.3;
        assert_eq!(initial, deck(&setup));
        setup.trims.keyboard_null = 0.4;
        assert_ne!(initial, deck(&setup));
        setup.trims.keyboard_null = Trims::MIDPOINT.keyboard_null;
        setup.trims.keyboard_ratio = 0.4;
        assert_ne!(initial, deck(&setup));
    }
}
