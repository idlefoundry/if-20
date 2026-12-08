//! Typing a knob's value, as the CA-72 lets you (its value-entry popover): Ctrl-click (Cmd-click
//! on macOS) a knob and a small popover opens over it with the value as the panel shows it.
//! Type a new one ("5.5", "40 %", "HI", a detent's name), Enter sets it (held within the knob's
//! range, one gesture, so a host records one automation step), Escape or a click elsewhere
//! leaves the knob as it was. Text that is not a value of the knob is refused with the reason in
//! the preset display, and the popover stays open to be corrected.
//!
//! The model here knows nothing of windows: the editor feeds it keys and commits it.

use crate::params::Ms20Params;

/// The most characters a typed value takes.
pub const MAX_CHARS: usize = 24;

/// A value being typed for one knob.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypedEntry {
    /// The parameter's id.
    pub id: String,
    /// The knob's name as the panel prints it.
    pub name: String,
    /// What has been typed.
    pub text: String,
    /// Whether the text is still the value it opened with (the first key typed replaces it).
    pub fresh: bool,
}

/// What a key did to the entry.
#[derive(Clone, Debug, PartialEq)]
pub enum KeyOutcome {
    /// Still typing.
    Typing,
    /// Escape: closed, nothing changed.
    Cancelled,
    /// Enter, and the text is this normalized value: set it, then close.
    Commit(f32),
    /// Enter, and the text is not a value of the knob: say why, keep typing.
    Refused(String),
}

/// A key the entry takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EntryKey {
    Text(String),
    Backspace,
    Enter,
    Escape,
}

impl TypedEntry {
    /// The entry for knob `id` (named `name`), opened on its value now.
    pub fn open(params: &Ms20Params, id: &str, name: &str) -> Option<Self> {
        if !params.has_id(id) {
            return None;
        }
        let text = params
            .text_by_id(id, params.normalized_by_id(id))
            .unwrap_or_default();
        Some(Self {
            id: id.to_string(),
            name: name.to_uppercase(),
            text: clean(&text),
            fresh: true,
        })
    }

    /// Takes one key.
    pub fn key(&mut self, params: &Ms20Params, key: EntryKey) -> KeyOutcome {
        match key {
            EntryKey::Escape => KeyOutcome::Cancelled,
            EntryKey::Backspace => {
                if self.fresh {
                    self.text.clear();
                    self.fresh = false;
                } else {
                    self.text.pop();
                }
                KeyOutcome::Typing
            }
            EntryKey::Text(s) => {
                if self.fresh {
                    self.text.clear();
                    self.fresh = false;
                }
                for c in s.chars() {
                    // A typographic minus is the minus sign, not a character to drop.
                    let c = if c == '\u{2212}' { '-' } else { c };
                    if (' '..='~').contains(&c) && self.text.chars().count() < MAX_CHARS {
                        self.text.push(c);
                    }
                }
                KeyOutcome::Typing
            }
            EntryKey::Enter => match params.normalized_from_text(&self.id, &self.text) {
                Some(v) if v.is_finite() => KeyOutcome::Commit(v.clamp(0.0, 1.0)),
                _ => KeyOutcome::Refused(if self.text.trim().is_empty() {
                    "TYPE A VALUE".to_string()
                } else {
                    format!("NOT A VALUE: {}", self.text.trim()).to_uppercase()
                }),
            },
        }
    }

    /// What the popover shows: the knob's name, and the text with a cursor.
    pub fn shown(&self) -> (String, String) {
        (self.name.clone(), format!("{}_", self.text.to_uppercase()))
    }
}

/// The value as the dot-matrix font draws it (ASCII, no control characters, not too long).
fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| (' '..='~').contains(c))
        .take(MAX_CHARS)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params() -> Ms20Params {
        Ms20Params::default()
    }

    #[test]
    fn a_typed_value_is_parsed_held_within_range_and_committed() {
        let p = params();
        let mut e = TypedEntry::open(&p, "lp_cut", "Cutoff").unwrap();
        assert!(e.fresh);
        assert!(!e.text.is_empty());
        // The first key replaces the value shown.
        assert_eq!(e.key(&p, EntryKey::Text("5".into())), KeyOutcome::Typing);
        assert_eq!(e.text, "5");
        let KeyOutcome::Commit(v) = e.key(&p, EntryKey::Enter) else {
            panic!("5 is a value")
        };
        assert!((v - p.normalized_from_text("lp_cut", "5").unwrap()).abs() < 1e-6);
        // Past the end of the range: held at it.
        e.key(&p, EntryKey::Backspace);
        e.key(&p, EntryKey::Text("99".into()));
        assert_eq!(e.key(&p, EntryKey::Enter), KeyOutcome::Commit(1.0));
        e.text = "-40".into();
        assert_eq!(e.key(&p, EntryKey::Enter), KeyOutcome::Commit(0.0));
    }

    #[test]
    fn nonsense_is_refused_and_escape_cancels() {
        let p = params();
        let mut e = TypedEntry::open(&p, "lp_cut", "Cutoff").unwrap();
        e.key(&p, EntryKey::Text("loud".into()));
        assert!(matches!(e.key(&p, EntryKey::Enter), KeyOutcome::Refused(r) if r.contains("LOUD")));
        e.key(&p, EntryKey::Backspace);
        e.text.clear();
        assert_eq!(
            e.key(&p, EntryKey::Enter),
            KeyOutcome::Refused("TYPE A VALUE".into())
        );
        assert_eq!(e.key(&p, EntryKey::Escape), KeyOutcome::Cancelled);
        // Control characters and anything past the limit are not taken.
        e.key(&p, EntryKey::Text("\u{7}é".into()));
        assert!(e.text.is_empty());
        e.key(&p, EntryKey::Text("1".repeat(100)));
        assert_eq!(e.text.len(), MAX_CHARS);
        assert!(TypedEntry::open(&p, "no_such_knob", "X").is_none());
    }

    #[test]
    fn numbers_that_are_not_finite_or_have_junk_after_them_are_refused() {
        let p = params();
        let mut e = TypedEntry::open(&p, "lp_cut", "Cutoff").unwrap();
        for text in [
            "inf",
            "Inf",
            "-Infinity",
            "+inf",
            "NaN",
            "nan",
            "1e999",
            "-1e999",
            "inf %",
            "5 junk",
            "5junk",
            "5 5",
        ] {
            e.text = text.into();
            e.fresh = false;
            assert!(
                matches!(e.key(&p, EntryKey::Enter), KeyOutcome::Refused(_)),
                "{text:?} was taken"
            );
        }
        // A value with a percent sign, or the knob's own unit, still is one.
        e.text = "40 %".into();
        assert!(matches!(e.key(&p, EntryKey::Enter), KeyOutcome::Commit(_)));
        e.text = "1e2".into();
        assert_eq!(e.key(&p, EntryKey::Enter), KeyOutcome::Commit(1.0));
    }

    #[test]
    fn a_typographic_minus_is_a_minus() {
        let p = params();
        let mut e = TypedEntry::open(&p, "lp_cut", "Cutoff").unwrap();
        e.key(&p, EntryKey::Text("\u{2212}40".into()));
        assert_eq!(e.text, "-40");
        assert_eq!(e.key(&p, EntryKey::Enter), KeyOutcome::Commit(0.0));
        // The same through the parameter's text, as a host or the agent sends it.
        assert_eq!(p.normalized_from_text("lp_cut", "\u{2212}40"), Some(0.0));
        let minus = p.normalized_from_text("eg1_delay", "\u{2212}0").unwrap();
        assert_eq!(Some(minus), p.normalized_from_text("eg1_delay", "-0"));
    }

    #[test]
    fn a_switch_takes_its_names() {
        let p = params();
        let mut e = TypedEntry::open(&p, "quality_hi", "Quality").unwrap();
        e.key(&p, EntryKey::Text("hi".into()));
        assert_eq!(e.key(&p, EntryKey::Enter), KeyOutcome::Commit(1.0));
        let (name, text) = e.shown();
        assert_eq!(name, "QUALITY");
        assert_eq!(text, "HI_");
    }
}
