//! Optional limits for an explicitly authorised continuation from cached history.
use super::*;

const CONFIG: &str = "pitch-candidate-limits.json";
const PROGRESS: &str = "pitch-candidates.json";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Limits {
    resume_at: Trims,
    cached_predecessors: Vec<Trims>,
    maximum_candidates: usize,
    minimum_end_distance: f64,
}

#[derive(Serialize, Deserialize)]
struct Progress {
    limits: Limits,
    candidates: Vec<Value>,
    finding: Option<Value>,
}

pub(super) struct CandidateWatch {
    progress: Progress,
    active: bool,
}

impl CandidateWatch {
    pub(super) fn load(root: &Path) -> Result<Option<Self>, String> {
        if !root.join(CONFIG).exists() {
            return Ok(None);
        }
        let limits: Limits =
            serde_json::from_slice(&std::fs::read(root.join(CONFIG)).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        if !(1..=8).contains(&limits.maximum_candidates)
            || !limits.minimum_end_distance.is_finite()
            || !(0.0..0.5).contains(&limits.minimum_end_distance)
        {
            return Err("invalid pitch candidate limits".into());
        }
        let progress = if root.join(PROGRESS).exists() {
            let previous: Progress = serde_json::from_slice(
                &std::fs::read(root.join(PROGRESS)).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            if previous.limits != limits || previous.finding.is_some() {
                return Err(
                    "pitch candidate limits changed or a retained finding blocks resumption".into(),
                );
            }
            previous
        } else {
            Progress {
                limits,
                candidates: Vec::new(),
                finding: None,
            }
        };
        Ok(Some(Self {
            progress,
            active: false,
        }))
    }

    fn save(&self, root: &Path) -> Result<(), String> {
        save(root, PROGRESS, &json!(self.progress))
    }

    fn finding(&mut self, root: &Path, finding: Value) -> Result<(), String> {
        let message = finding.to_string();
        self.progress.finding = Some(finding);
        self.save(root)?;
        Err(format!(
            "pitch candidate finding: {message}; inspect {PROGRESS}"
        ))
    }

    pub(super) fn begin(
        &mut self,
        root: &Path,
        procedure: Procedure,
        trims: &Trims,
    ) -> Result<Option<usize>, String> {
        if !self.active {
            if procedure != Procedure::One || *trims != self.progress.limits.resume_at {
                if procedure == Procedure::One
                    && self.progress.limits.cached_predecessors.contains(trims)
                {
                    return Ok(None);
                }
                self.finding(root, json!({"reason":"unexpected candidate before the authorised resume position", "procedure":procedure, "trims":trims}))?;
            }
            self.active = true;
        }
        let positions = json!(trims);
        let margin = self.progress.limits.minimum_end_distance;
        let near_end = positions
            .as_object()
            .ok_or("invalid trim positions")?
            .iter()
            .filter(|(_, value)| {
                value
                    .as_f64()
                    .is_none_or(|x| !x.is_finite() || x <= margin || x >= 1.0 - margin)
            })
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect::<serde_json::Map<_, _>>();
        if !near_end.is_empty() {
            self.finding(root, json!({"reason":"trim at or within the allowed end distance, or beyond travel", "procedure":procedure, "trims":trims, "near_end":near_end}))?;
        }
        if procedure != Procedure::One {
            return Ok(None);
        }
        if let Some(index) = self
            .progress
            .candidates
            .iter()
            .position(|c| c["trims"] == positions)
        {
            return Ok(Some(index));
        }
        if self.progress.candidates.len() >= self.progress.limits.maximum_candidates {
            self.finding(
                root,
                json!({"reason":"native VCO1 candidate count exhausted", "unrun_trims":trims}),
            )?;
        }
        let index = self.progress.candidates.len();
        self.progress.candidates.push(json!({"number":index+1,"trims":trims,"status":"measuring; all four Cs and three halves required"}));
        self.save(root)?;
        eprintln!(
            "Bounded VCO1 candidate {} of {}: {:?}",
            index + 1,
            self.progress.limits.maximum_candidates,
            trims
        );
        Ok(Some(index))
    }

    pub(super) fn measured(
        &mut self,
        root: &Path,
        index: usize,
        errors: &[f64],
    ) -> Result<(), String> {
        if errors.len() != 7 || errors.iter().any(|e| !e.is_finite()) {
            return Err("incomplete or nonfinite pitch candidate readings".into());
        }
        let record = self
            .progress
            .candidates
            .get_mut(index)
            .ok_or("missing pitch candidate")?;
        record["pitch_cents"] = json!(
            errors[..4]
                .iter()
                .map(|e| e * PITCH_CENTS)
                .collect::<Vec<_>>()
        );
        record["halving_relative_errors"] = json!(
            errors[4..]
                .iter()
                .map(|e| e * HALVING_RELATIVE)
                .collect::<Vec<_>>()
        );
        record["status"] = json!(if errors.iter().all(|e| e.abs() <= 1.0) {
            "targets met"
        } else {
            "targets not yet met"
        });
        self.save(root)
    }

    pub(super) fn require_remaining(&mut self, root: &Path, index: usize) -> Result<(), String> {
        if index + 1 >= self.progress.limits.maximum_candidates {
            self.finding(root, json!({"reason":"native VCO1 candidate count exhausted without meeting all four Cs and halves", "maximum_candidates":self.progress.limits.maximum_candidates}))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn configured(root: &Path, maximum_candidates: usize) -> CandidateWatch {
        save(
            root,
            CONFIG,
            &json!(Limits {
                resume_at: Trims::MIDPOINT,
                cached_predecessors: Vec::new(),
                maximum_candidates,
                minimum_end_distance: 0.02
            }),
        )
        .unwrap();
        CandidateWatch::load(root).unwrap().unwrap()
    }

    #[test]
    fn resume_marker_accepts_only_named_cached_history_and_round_trips_real_positions() {
        let root = tempfile::tempdir().unwrap();
        let resume = Trims {
            one_pitch: 0.16177672336273563,
            one_null: 0.03423242149996813,
            two_pitch: 0.045931389071339764,
            two_null: 0.0853540621061285,
            keyboard_null: 0.482733340726496,
            ..Trims::MIDPOINT
        };
        save(
            root.path(),
            CONFIG,
            &json!(Limits {
                resume_at: resume,
                cached_predecessors: vec![Trims::MIDPOINT],
                maximum_candidates: 4,
                minimum_end_distance: 0.02,
            }),
        )
        .unwrap();
        let mut w = CandidateWatch::load(root.path()).unwrap().unwrap();
        assert_eq!(
            w.begin(root.path(), Procedure::One, &Trims::MIDPOINT)
                .unwrap(),
            None
        );
        assert_eq!(
            w.begin(root.path(), Procedure::One, &resume).unwrap(),
            Some(0)
        );
        let mut w = CandidateWatch::load(root.path()).unwrap().unwrap();
        let unknown = Trims {
            one_null: 0.3,
            ..Trims::MIDPOINT
        };
        assert!(w.begin(root.path(), Procedure::One, &unknown).is_err());
    }

    #[test]
    fn resumed_candidates_stop_before_end_travel_and_keep_the_budget_across_restarts() {
        let root = tempfile::tempdir().unwrap();
        let mut w = configured(root.path(), 2);
        let mut trims = Trims::MIDPOINT;
        trims.one_null = 0.03423242149996813;
        trims.keyboard_null = 0.482733340726496;
        let round_trip: Trims = serde_json::from_value(json!(trims)).unwrap();
        assert_eq!(round_trip, trims);
        let mut trims = Trims::MIDPOINT;
        let first = w
            .begin(root.path(), Procedure::One, &trims)
            .unwrap()
            .unwrap();
        assert_eq!(first, 0);
        assert!(w.measured(root.path(), first, &[0.0; 6]).is_err());
        assert!(w.measured(root.path(), first, &[f64::NAN; 7]).is_err());
        w.measured(root.path(), first, &[1.1; 7]).unwrap();
        w.require_remaining(root.path(), first).unwrap();
        let mut w = CandidateWatch::load(root.path()).unwrap().unwrap();
        assert_eq!(
            w.begin(root.path(), Procedure::One, &trims).unwrap(),
            Some(0)
        );
        trims.one_null = 0.03;
        let second = w
            .begin(root.path(), Procedure::One, &trims)
            .unwrap()
            .unwrap();
        assert_eq!(second, 1);
        w.measured(root.path(), second, &[0.0; 7]).unwrap();
        assert!(w.require_remaining(root.path(), second).is_err());
        assert!(CandidateWatch::load(root.path()).is_err());
        let retained = "Retained native measurements.\n";
        std::fs::write(root.path().join("measurements.jsonl"), retained).unwrap();
        let missing = Ngspice {
            path: root.path().join("missing"),
            version: plugin_kit_spice::REFERENCE.into(),
        };
        assert!(execute_from(&missing, root.path(), "pitch-chain", Trims::MIDPOINT).is_err());
        assert_eq!(
            std::fs::read_to_string(root.path().join("measurements.jsonl")).unwrap(),
            retained
        );

        for endpoint in [-0.1, 0.0, 0.019, 0.02, 0.98, 1.0, 1.1, f64::NAN] {
            let root = tempfile::tempdir().unwrap();
            let mut w = configured(root.path(), 4);
            w.begin(root.path(), Procedure::One, &Trims::MIDPOINT)
                .unwrap();
            let mut trims = Trims::MIDPOINT;
            trims.two_pitch = endpoint;
            assert!(
                w.begin(root.path(), Procedure::One, &trims).is_err(),
                "{endpoint}"
            );
            assert_eq!(
                w.progress.candidates.len(),
                1,
                "an unsafe candidate must not be measured"
            );
        }
    }
}
