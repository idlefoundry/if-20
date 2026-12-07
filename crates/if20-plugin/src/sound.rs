//! COPY SOUND and PASTE SOUND (SETTINGS): the sound on the clipboard as text, in the presets'
//! own TOML schema ([`UserPreset`]) behind a marker line, so it can be pasted into another
//! IF-20 (another track, another host, another computer) or kept in a message.
//!
//! A paste is checked strictly before anything changes: the marker (`if20_sound = 1`) and the
//! preset schema's version must be there, every key at every depth must be one the schema
//! knows (a key the preset loader would quietly skip is refused here), the knobs must be there,
//! every knob, detent and switch must be one of the panel's and within its range, every cable
//! must join a real output jack to a real input jack, every MACRO within its own. Anything else (a sentence, half a sound, a sound from a newer schema) is refused
//! with a reason and the sound is left as it was. A sound that passes is applied as a preset is,
//! on the editor's thread through the host's parameters: the audio thread only sees parameters
//! move, as when a preset loads.

use crate::lfo::LfoModTarget;
use crate::macros::{assignable, MACROS};
use crate::params::Ms20Params;
use crate::presets::{DETENT_IDS, DIAL_IDS, SWITCH_IDS};
use crate::user_presets::{
    capture_user_preset, clean_display_name, UserPreset, DEFAULT_CATEGORY, USER_PRESET_VERSION,
};

/// The marker key and the value this version writes.
pub const MARKER: &str = "if20_sound";
pub const MARKER_VERSION: i64 = 1;

/// The longest text read as a sound.
pub const MAX_BYTES: usize = 256 << 10;

/// The keys a sound may hold (the marker and [`UserPreset`]'s).
const KNOWN: [&str; 15] = [
    MARKER,
    "version",
    "name",
    "category",
    "description",
    "tags",
    "knobs",
    "detents",
    "switches",
    "cables",
    "lfo_patch",
    "lfo_slots",
    "arp",
    "output",
    "macros",
];

/// The sound `params` plays, as clipboard text.
pub fn copy_text(params: &Ms20Params, name: &str) -> Result<String, String> {
    let preset = capture_user_preset(params, name);
    let body = toml::to_string_pretty(&preset).map_err(|e| format!("cannot write: {e}"))?;
    Ok(format!(
        "# IF-20 sound: SETTINGS > PASTE SOUND in IF-20 plays it.\n{MARKER} = {MARKER_VERSION}\n{body}"
    ))
}

/// Why a paste was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused(pub String);

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

fn refuse<T>(why: impl Into<String>) -> Result<T, Refused> {
    Err(Refused(why.into()))
}

/// The sound pasted `text` holds, checked (see the module docs).
pub fn parse(text: &str) -> Result<UserPreset, Refused> {
    if text.trim().is_empty() {
        return refuse("the clipboard is empty");
    }
    if text.len() > MAX_BYTES {
        return refuse("the clipboard holds too much to be a sound");
    }
    let table: toml::Table = match toml::from_str(text) {
        Ok(t) => t,
        Err(_) => return refuse("the clipboard holds no IF-20 sound"),
    };
    match table.get(MARKER) {
        Some(toml::Value::Integer(v)) if *v == MARKER_VERSION => {}
        Some(toml::Value::Integer(v)) if *v > MARKER_VERSION => {
            return refuse("the sound is from a newer IF-20")
        }
        _ => return refuse("the clipboard holds no IF-20 sound"),
    }
    match table.get("version") {
        Some(toml::Value::Integer(v)) if *v == i64::from(USER_PRESET_VERSION) => {}
        Some(toml::Value::Integer(v)) if *v > i64::from(USER_PRESET_VERSION) => {
            return refuse("the sound is from a newer IF-20")
        }
        _ => return refuse("the sound has no version this IF-20 reads"),
    }
    if let Some(k) = table.keys().find(|k| !KNOWN.contains(&k.as_str())) {
        return refuse(format!("the sound has an unknown part: {k}"));
    }
    check_numbers(&table, "knobs", &DIAL_IDS, 0.0, 10.0)?;
    check_numbers(&table, "detents", &DETENT_IDS, 0.0, 3.0)?;
    if let Some(v) = table.get("detents") {
        if let Some(t) = v.as_table() {
            if t.values().any(|x| !x.is_integer()) {
                return refuse("a detent is not a whole number");
            }
        }
    }
    if let Some(v) = table.get("switches") {
        let Some(t) = v.as_table() else {
            return refuse("the switches are not a table");
        };
        for (k, x) in t {
            if !SWITCH_IDS.contains(&k.as_str()) {
                return refuse(format!("unknown switch: {k}"));
            }
            if !x.is_bool() {
                return refuse(format!("the switch {k} is neither on nor off"));
            }
        }
    }
    if !table
        .get("knobs")
        .and_then(toml::Value::as_table)
        .is_some_and(|t| !t.is_empty())
    {
        return refuse("the sound has no knobs");
    }
    let mut table = table;
    table.remove(MARKER);
    let given = toml::Value::Table(table);
    let mut preset: UserPreset = match given.clone().try_into() {
        Ok(p) => p,
        Err(e) => return refuse(format!("the sound is malformed: {e}")),
    };
    // Every key given must be one the preset keeps: written back out, the preset must hold each
    // (the loader is lenient and skips what it does not know; a paste is not).
    let kept = match toml::Value::try_from(&preset) {
        Ok(v) => v,
        Err(e) => return refuse(format!("the sound is malformed: {e}")),
    };
    if let Some(path) = unknown_key(&given, &kept, String::new()) {
        return refuse(format!("the sound has an unknown part: {path}"));
    }
    check_cables(&preset)?;
    check_macros(&preset)?;
    preset.name = clean_display_name(&preset.name);
    if preset.category.trim().is_empty() {
        preset.category = DEFAULT_CATEGORY.to_string();
    }
    Ok(preset)
}

/// `table[key]`, when there, is a table of numbers keyed by `ids`, each within `lo..=hi`.
fn check_numbers(
    table: &toml::Table,
    key: &str,
    ids: &[&str],
    lo: f64,
    hi: f64,
) -> Result<(), Refused> {
    let Some(v) = table.get(key) else {
        return Ok(());
    };
    let Some(t) = v.as_table() else {
        return refuse(format!("the {key} are not a table"));
    };
    for (k, x) in t {
        if !ids.contains(&k.as_str()) {
            return refuse(format!("unknown {key} entry: {k}"));
        }
        let n = match x {
            toml::Value::Integer(i) => *i as f64,
            toml::Value::Float(f) => *f,
            _ => return refuse(format!("{k} is not a number")),
        };
        if !n.is_finite() || n < lo || n > hi {
            return refuse(format!("{k} is outside {lo}..{hi}"));
        }
    }
    Ok(())
}

/// The first key in `given` (at any depth) that `kept` has no place for, as a dotted path.
fn unknown_key(given: &toml::Value, kept: &toml::Value, at: String) -> Option<String> {
    match (given, kept) {
        (toml::Value::Table(g), toml::Value::Table(k)) => g.iter().find_map(|(key, gv)| {
            let path = if at.is_empty() {
                key.clone()
            } else {
                format!("{at}.{key}")
            };
            match k.get(key) {
                None => Some(path),
                Some(kv) => unknown_key(gv, kv, path),
            }
        }),
        (toml::Value::Array(g), toml::Value::Array(k)) => {
            if g.len() > k.len() {
                return Some(format!("{at}[{}]", k.len()));
            }
            g.iter()
                .zip(k)
                .enumerate()
                .find_map(|(i, (gv, kv))| unknown_key(gv, kv, format!("{at}[{i}]")))
        }
        // A table where the preset keeps a plain value (or the other way round) is malformed.
        (toml::Value::Table(_), _) | (toml::Value::Array(_), _) => Some(at),
        _ => None,
    }
}

/// Every cable joins one of the patchbay's output jacks to one of its input jacks (either way
/// round, as the loader takes them), in one of the six colours.
fn check_cables(preset: &UserPreset) -> Result<(), Refused> {
    for c in &preset.cables {
        let mut m = ms20::hi::patchbay::PatchMatrix::new();
        if !m.connect_ids(&c.from, &c.to) {
            return refuse(format!(
                "a cable does not join an output jack to an input jack (unknown jacks: {} to {})",
                c.from, c.to
            ));
        }
        if c.color_idx > 5 {
            return refuse("a cable has no such colour");
        }
    }
    Ok(())
}

fn check_macros(preset: &UserPreset) -> Result<(), Refused> {
    let m = &preset.macros;
    if m.values.len() > MACROS {
        return refuse("the sound has more than six macros");
    }
    if m.values
        .iter()
        .any(|v| !v.is_finite() || !(0.0..=100.0).contains(v))
    {
        return refuse("a macro is outside 0..100 %");
    }
    for a in &m.assign {
        if !(1..=MACROS).contains(&a.which) {
            return refuse(format!("there is no macro {}", a.which));
        }
        if !LfoModTarget::from_id(&a.target).is_some_and(assignable) {
            return refuse(format!("a macro cannot move {}", a.target));
        }
        if !a.depth.is_finite() || !(-100.0..=100.0).contains(&a.depth) {
            return refuse("a macro's depth is outside -100..100 %");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::RecordingSink;
    use crate::user_presets::apply_user_preset_with;

    fn moved_params() -> Ms20Params {
        let p = Ms20Params::default();
        let mut sink = RecordingSink::default();
        let mut preset = capture_user_preset(&p, "x");
        preset.knobs.insert("lp_cut".into(), 3.25);
        preset.detents.insert("wave1".into(), 2);
        preset.switches.insert("ftype".into(), true);
        preset.macros.values = vec![40.0, 0.0, 0.0, 0.0, 0.0, 100.0];
        preset
            .macros
            .assign
            .push(crate::user_presets::SavedMacroAssign {
                which: 1,
                target: "lp_cut".into(),
                depth: 50.0,
            });
        apply_user_preset_with(&preset, &p, &mut sink);
        p
    }

    #[test]
    fn a_copied_sound_pastes_back_as_the_same_preset() {
        let p = moved_params();
        let text = copy_text(&p, "My Sound").unwrap();
        assert!(text.starts_with("# IF-20 sound"));
        assert!(text.contains("if20_sound = 1"));
        let back = parse(&text).unwrap();
        assert_eq!(back, capture_user_preset(&p, "My Sound"));
        assert_eq!(back.name, "My Sound");
        assert_eq!(back.macros.assign.len(), 1);
        assert!((back.macros.assign[0].depth - 50.0).abs() < 1e-4);
    }

    #[test]
    fn garbage_and_foreign_text_are_refused_with_a_reason() {
        let p = Ms20Params::default();
        let good = copy_text(&p, "ok").unwrap();
        let cases: Vec<(String, &str)> = vec![
            (String::new(), "empty"),
            ("   \n".into(), "empty"),
            ("hello, world".into(), "no IF-20 sound"),
            ("[[[".into(), "no IF-20 sound"),
            ("a = 1\n".into(), "no IF-20 sound"),
            ("if20_sound = \"1\"\nversion = 1\n[knobs]\n".into(), "no IF-20 sound"),
            ("if20_sound = 2\nversion = 1\n[knobs]\n".into(), "newer"),
            ("if20_sound = 1\n[knobs]\n".into(), "version"),
            ("if20_sound = 1\nversion = 99\n[knobs]\n".into(), "newer"),
            ("if20_sound = 1\nversion = 1\n".into(), "no knobs"),
            ("if20_sound = 1\nversion = 1\nevil = 3\n[knobs]\n".into(), "unknown part"),
            ("if20_sound = 1\nversion = 1\n[knobs]\nlp_cut = 11\n".into(), "outside"),
            ("if20_sound = 1\nversion = 1\n[knobs]\nlp_cut = nan\n".into(), "outside"),
            ("if20_sound = 1\nversion = 1\n[knobs]\nnope = 1\n".into(), "unknown knobs"),
            ("if20_sound = 1\nversion = 1\n[knobs]\nlp_cut = \"x\"\n".into(), "not a number"),
            ("if20_sound = 1\nversion = 1\n[knobs]\n[detents]\nwave1 = 1.5\n".into(), "whole"),
            ("if20_sound = 1\nversion = 1\n[knobs]\n[detents]\nwave1 = 9\n".into(), "outside"),
            ("if20_sound = 1\nversion = 1\n[knobs]\n[switches]\nsync = 1\n".into(), "neither"),
            ("if20_sound = 1\nversion = 1\n[knobs]\n[switches]\nzap = true\n".into(), "unknown switch"),
            ("if20_sound = 1\nversion = 1\n[knobs]\nlp_cut = 4\n[macros]\nvalues = [120.0]\n".into(), "macro"),
            (
                "if20_sound = 1\nversion = 1\n[knobs]\nlp_cut = 4\n[[macros.assign]]\nmacro = 7\ntarget = \"pw\"\ndepth = 1.0\n".into(),
                "no macro 7",
            ),
            (
                "if20_sound = 1\nversion = 1\n[knobs]\nlp_cut = 4\n[[macros.assign]]\nmacro = 1\ntarget = \"jack_total\"\ndepth = 1.0\n".into(),
                "cannot move",
            ),
            ("if20_sound = 1\nversion = 1\noutput = 4\n[knobs]\nlp_cut = 4\n".into(), "malformed"),
            ("if20_sound = 1\nversion = 1\n[knobs]\n".into(), "no knobs"),
            (
                "if20_sound = 1\nversion = 1\n[knobs]\nlp_cut = 4\n[[cables]]\nfrom = \"nowhere\"\nto = \"total\"\ncolor_idx = 0\n"
                    .into(),
                "unknown jacks",
            ),
            (
                "if20_sound = 1\nversion = 1\n[knobs]\nlp_cut = 4\n[[cables]]\nfrom = \"total\"\nto = \"lp_cv\"\ncolor_idx = 0\n"
                    .into(),
                "unknown jacks",
            ),
            (
                "if20_sound = 1\nversion = 1\n[knobs]\nlp_cut = 4\n[output]\nvoices = 4\nturbo = true\n".into(),
                "unknown part: output.turbo",
            ),
            (
                "if20_sound = 1\nversion = 1\n[knobs]\nlp_cut = 4\n[arp.params]\nsparkle = 1\n".into(),
                "unknown part: arp.params.sparkle",
            ),
            ("x".repeat(MAX_BYTES + 1), "too much"),
            (good.replace("if20_sound = 1", ""), "no IF-20 sound"),
        ];
        for (text, why) in cases {
            let err = parse(&text).expect_err(&text[..text.len().min(80)]);
            assert!(
                err.0.contains(why),
                "{:?}: {err} (wanted {why})",
                &text[..text.len().min(80)]
            );
        }
    }

    #[test]
    fn a_refused_paste_leaves_the_sound_as_it_was() {
        // The check is whole before anything is applied: parse refuses, so nothing reaches the
        // parameters (the editor applies only what parse returns).
        for text in [
            "if20_sound = 1\nversion = 1\n[knobs]\n",
            "if20_sound = 1\nversion = 1\n[knobs]\nlp_cut = 4\n[output]\nturbo = 1\n",
        ] {
            assert!(parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn ultra_survives_copy_and_paste_and_an_older_sound_turns_it_off() {
        use crate::presets::RecordingSink;
        // Copied from an instance at ULTRA ...
        let from = Ms20Params::default();
        let mut sink = RecordingSink::default();
        let mut ultra = capture_user_preset(&from, "u");
        ultra.output.quality_hi = Some(true);
        ultra.output.quality_ultra = Some(true);
        apply_user_preset_with(&ultra, &from, &mut sink);
        assert_eq!(sink.normalized["quality_ultra"], 1.0);
        let text = toml::to_string_pretty(&ultra).unwrap();
        let text = format!("{MARKER} = {MARKER_VERSION}\n{text}");
        let back = parse(&text).unwrap();
        assert_eq!(back.output.quality_ultra, Some(true));
        // ... pasted into one that is not: ULTRA arrives.
        let to = Ms20Params::default();
        let mut sink = RecordingSink::default();
        apply_user_preset_with(&back, &to, &mut sink);
        assert_eq!(sink.normalized["quality_ultra"], 1.0);
        assert_eq!(sink.normalized["quality_hi"], 1.0);
        // A sound copied at HI (not ULTRA) turns a destination's ULTRA off.
        let mut hi = back.clone();
        hi.output.quality_ultra = Some(false);
        let mut sink = RecordingSink::default();
        apply_user_preset_with(&hi, &to, &mut sink);
        assert_eq!(sink.normalized["quality_ultra"], 0.0);
        // A sound from before ULTRA names only LO or HI: not ULTRA either.
        let mut old = back.clone();
        old.output.quality_ultra = None;
        old.output.quality_hi = Some(false);
        let mut sink = RecordingSink::default();
        apply_user_preset_with(&old, &to, &mut sink);
        assert_eq!(sink.normalized["quality_ultra"], 0.0);
        assert_eq!(sink.normalized["quality_hi"], 0.0);
        // A capture always records it.
        assert_eq!(
            capture_user_preset(&to, "x").output.quality_ultra,
            Some(false)
        );
    }

    #[test]
    fn a_minimal_sound_fills_the_rest_with_defaults() {
        let p = parse("if20_sound = 1\nversion = 1\n[knobs]\nlp_cut = 4\n").unwrap();
        assert_eq!(p.knobs.get("lp_cut"), Some(&4.0));
        assert_eq!(p.category, DEFAULT_CATEGORY);
        assert!(p.macros.is_rest());
    }
}
