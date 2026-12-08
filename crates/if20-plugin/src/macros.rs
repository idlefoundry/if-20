//! The six MACROs, as the CA-72 has them (its `lfo::macro_param` and modulation sources): each
//! an automatable `0..100 %` parameter (`macro1` .. `macro6`, after every earlier parameter so
//! none moves) that moves the knobs assigned to it, each by its own depth (-100 % .. 100 % of
//! the knob's travel; negative turns it down). A macro is unipolar: at 0 % it moves nothing, at
//! 100 % its targets move by their whole depth.
//!
//! The assignments live in a [`MacroPatch`], the LFOs' lock-free matrix ([`ModPatch`]) with one
//! source per macro: each slot one `AtomicU64`, so the audio thread copies them once a block
//! without a lock or an allocation. A macro may move the 32 front-panel and output-stage knobs
//! (never a patchbay jack: those take the LFOs' voltages), at most
//! [`MAX_ASSIGNS_PER_LFO`] each. The editor's MACROS card assigns them (SETTINGS > MACROS).
//!
//! They are kept in the session (`macro_patch`) and in a preset's `[macros]` table; a session or
//! preset from before them has every macro at 0 % and assigned to nothing.

use crate::lfo::{
    AssignError, LfoModTarget, ModPatch, ModRouting, SavedLfoAssign, SavedLfoPatch,
    MAX_ASSIGNS_PER_LFO,
};
use nih_plug::params::persist::PersistentField;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// How many macros there are (the CA-72's six).
pub const MACROS: usize = 6;

/// The macros' parameter ids, in order.
pub const MACRO_IDS: [&str; MACROS] = ["macro1", "macro2", "macro3", "macro4", "macro5", "macro6"];

/// The depth a new assignment gets (the LFOs' 25 %).
pub const DEFAULT_DEPTH: f32 = 0.25;

/// The macro (0-based) a parameter id names.
pub fn macro_of_id(id: &str) -> Option<usize> {
    MACRO_IDS.iter().position(|m| *m == id)
}

/// Whether a macro may move `target`: a knob the voices read continuously, never a patchbay
/// jack, and never EG2's HOLD (a new HOLD is a new envelope generation, made off the audio
/// thread when the knob settles, so an offset on it would move nothing).
pub fn assignable(target: LfoModTarget) -> bool {
    !target.is_patch_jack() && target != LfoModTarget::Eg2Hold
}

/// The macros' assignments, one source per macro.
pub type MacroRouting = ModRouting<MACROS>;

/// The macros' matrix (see the module docs).
#[derive(Debug, Default)]
pub struct MacroPatch {
    patch: ModPatch<MACROS>,
}

impl MacroPatch {
    pub fn new() -> Self {
        Self::default()
    }

    /// `m` moves `target` by `depth`: changed in place when already assigned, else added.
    /// A patchbay jack is refused (as [`AssignError::NoLfo`]).
    pub fn assign(&self, m: usize, target: LfoModTarget, depth: f32) -> Result<(), AssignError> {
        if !assignable(target) {
            return Err(AssignError::NoLfo);
        }
        self.patch.assign(m, target, depth)
    }

    /// Changes an existing assignment's depth (false when there is none).
    pub fn set_depth(&self, m: usize, target: LfoModTarget, depth: f32) -> bool {
        self.patch.set_depth(m, target, depth)
    }

    /// Removes `m`'s assignment to `target` (false when there is none).
    pub fn remove(&self, m: usize, target: LfoModTarget) -> bool {
        self.patch.remove(m, target)
    }

    /// `m`'s assignments, in the order they were made.
    pub fn assignments(&self, m: usize) -> Vec<(LfoModTarget, f32)> {
        self.patch
            .assignments(m)
            .into_iter()
            .flatten()
            .map(|a| (a.target, a.depth))
            .collect()
    }

    /// `m`'s depth on `target`.
    pub fn depth(&self, m: usize, target: LfoModTarget) -> Option<f32> {
        self.patch.depth(m, target)
    }

    /// Removes every assignment.
    pub fn clear_all(&self) {
        self.patch.clear_all();
    }

    /// Counts every change.
    pub fn generation(&self) -> u64 {
        self.patch.generation()
    }

    /// Every assignment at once (the audio thread, once a block: copies, never allocates).
    pub fn routing(&self) -> MacroRouting {
        self.patch.routing()
    }

    /// The serde form (presets and sessions).
    pub fn saved(&self) -> SavedMacroPatch {
        SavedMacroPatch {
            macros: self.patch.saved().lfos,
        }
    }

    /// Replaces every assignment with `saved`'s (unknown targets, patchbay jacks and macros past
    /// six skipped; depths held within -1..1).
    pub fn load(&self, saved: &SavedMacroPatch) {
        let lists = saved
            .macros
            .iter()
            .map(|list| {
                list.iter()
                    .filter(|a| LfoModTarget::from_id(&a.target).is_some_and(assignable))
                    .take(MAX_ASSIGNS_PER_LFO)
                    .cloned()
                    .collect()
            })
            .collect();
        self.patch.load(&SavedLfoPatch { lfos: lists });
    }
}

/// The macros' assignments as saved: one list per macro, each `{ target, depth }`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SavedMacroPatch {
    #[serde(default)]
    pub macros: Vec<Vec<SavedLfoAssign>>,
}

impl SavedMacroPatch {
    pub fn is_empty(&self) -> bool {
        self.macros.iter().all(Vec::is_empty)
    }
}

/// The session's macro assignments (`#[persist = "macro_patch"]`).
#[derive(Debug, Default)]
pub struct PersistedMacroPatch {
    pub patch: Arc<MacroPatch>,
}

impl<'a> PersistentField<'a, SavedMacroPatch> for PersistedMacroPatch {
    fn set(&self, new_value: SavedMacroPatch) {
        self.patch.load(&new_value);
    }

    fn map<F, R>(&self, f: F) -> R
    where
        F: Fn(&SavedMacroPatch) -> R,
    {
        f(&self.patch.saved())
    }
}

/// Adds each macro's pull to `offs` (a share of each knob's travel): `depth * value` for every
/// assignment, `values` each macro's `0..1`. Allocates nothing.
#[inline]
pub fn add_offsets(
    routing: &MacroRouting,
    values: &[f32; MACROS],
    offs: &mut [f32; LfoModTarget::COUNT],
) {
    for (list, &v) in routing.to.iter().zip(values) {
        if v == 0.0 || !v.is_finite() {
            continue;
        }
        let v = v.clamp(0.0, 1.0);
        for a in list.iter().flatten() {
            offs[a.target.index()] += a.depth * v;
        }
    }
}

/// Whether any macro moves anything at `values` (the engine's shortcut when none does).
#[inline]
pub fn any_active(routing: &MacroRouting, values: &[f32; MACROS]) -> bool {
    routing
        .to
        .iter()
        .zip(values)
        .any(|(list, &v)| v > 0.0 && list.iter().any(Option::is_some))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macros_assign_move_their_knobs_by_depth_times_value_and_refuse_jacks() {
        let p = MacroPatch::new();
        p.assign(0, LfoModTarget::LpCut, 0.5).unwrap();
        p.assign(0, LfoModTarget::Pw, -0.25).unwrap();
        p.assign(2, LfoModTarget::LpCut, 0.1).unwrap();
        let jack = LfoModTarget::ALL
            .into_iter()
            .find(|t| t.is_patch_jack())
            .unwrap();
        assert_eq!(p.assign(1, jack, 0.5), Err(AssignError::NoLfo));
        assert_eq!(
            p.assign(MACROS, LfoModTarget::Pw, 0.5),
            Err(AssignError::NoLfo)
        );

        let r = p.routing();
        let mut offs = [0.0; LfoModTarget::COUNT];
        add_offsets(&r, &[0.0; MACROS], &mut offs);
        assert!(offs.iter().all(|&o| o == 0.0));
        assert!(!any_active(&r, &[0.0; MACROS]));

        let values = [1.0, 1.0, 0.5, 0.0, 0.0, 0.0];
        assert!(any_active(&r, &values));
        add_offsets(&r, &values, &mut offs);
        assert!((offs[LfoModTarget::LpCut.index()] - 0.55).abs() < 1e-6);
        assert!((offs[LfoModTarget::Pw.index()] + 0.25).abs() < 1e-6);
        // Out-of-range values are held within 0..1; non-finite ones move nothing.
        let mut offs = [0.0; LfoModTarget::COUNT];
        add_offsets(&r, &[2.0, f32::NAN, 0.0, 0.0, 0.0, 0.0], &mut offs);
        assert!((offs[LfoModTarget::LpCut.index()] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn saved_macros_round_trip_and_skip_what_they_cannot_hold() {
        let p = MacroPatch::new();
        p.assign(0, LfoModTarget::LpCut, 0.5).unwrap();
        p.assign(5, LfoModTarget::Drive, -1.0).unwrap();
        let saved = p.saved();
        assert!(!saved.is_empty());
        let q = MacroPatch::new();
        q.load(&saved);
        assert_eq!(q.saved(), saved);
        assert_eq!(q.depth(5, LfoModTarget::Drive), Some(-1.0));

        let jack = LfoModTarget::ALL
            .into_iter()
            .find(|t| t.is_patch_jack())
            .unwrap();
        let odd = SavedMacroPatch {
            macros: vec![
                vec![
                    SavedLfoAssign {
                        target: "no_such_knob".into(),
                        depth: 0.5,
                    },
                    SavedLfoAssign {
                        target: jack.id().into(),
                        depth: 0.5,
                    },
                    SavedLfoAssign {
                        target: "lp_cut".into(),
                        depth: 9.0,
                    },
                ],
                vec![],
                vec![],
                vec![],
                vec![],
                vec![],
                vec![SavedLfoAssign {
                    target: "pw".into(),
                    depth: 0.5,
                }],
            ],
        };
        q.load(&odd);
        assert_eq!(q.assignments(0), vec![(LfoModTarget::LpCut, 1.0)]);
        assert!(q.assignments(5).is_empty());
        q.load(&SavedMacroPatch::default());
        assert!(q.saved().is_empty());
    }
}
