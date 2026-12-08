//! What's New, as the CA-72 has it (decisions.md R-WHATS-NEW there): each release's highlights
//! built into the plug-in from `docs/releases/notes.toml`, shown in the settings card the first
//! time an editor opens after an update (every release newer than the last one shown on this
//! computer, `settings::claim_whats_new`), and again whenever SETTINGS > WHAT'S NEW is chosen
//! (the current release's alone). Nothing is fetched: the notes are part of the build, so this
//! works offline and never touches the audio thread.

use serde::Deserialize;

/// The notes, built in.
pub const NOTES_TOML: &str = include_str!("../../../docs/releases/notes.toml");

/// The version this build is.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    release: Vec<Release>,
}

/// One release's highlights.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Release {
    pub version: String,
    pub features: Vec<String>,
    pub performance_improvements: Vec<String>,
    pub bug_fixes: Vec<String>,
}

/// What's New to show: the releases after `previous` up to `installed`, newest first.
#[derive(Clone, Debug, PartialEq)]
pub struct Notes {
    pub installed: String,
    pub previous: Option<String>,
    pub releases: Vec<Release>,
}

impl Notes {
    /// The lines the settings card shows: a heading per release, then its highlights, each as
    /// `(label, text)` (`NEW`, `FASTER`, `FIXED`), every text in capitals and at most `width`
    /// characters a line (longer ones wrapped).
    pub fn lines(&self, width: usize) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for r in &self.releases {
            out.push((format!("IF-20 {}", r.version), String::new()));
            for (label, list) in [
                ("NEW", &r.features),
                ("FASTER", &r.performance_improvements),
                ("FIXED", &r.bug_fixes),
            ] {
                for item in list {
                    for (k, line) in wrap(&item.to_uppercase(), width).into_iter().enumerate() {
                        out.push((if k == 0 { label.into() } else { String::new() }, line));
                    }
                }
            }
        }
        out
    }
}

/// `text` in lines of at most `width` characters, broken between words where it can be.
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(8);
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let mut word = word.to_string();
        while word.chars().count() > width {
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            let head: String = word.chars().take(width).collect();
            word = word.chars().skip(width).collect();
            lines.push(head);
        }
        let need = line.chars().count() + usize::from(!line.is_empty()) + word.chars().count();
        if need > width && !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(&word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// Every release in the notes, oldest first (empty if the built-in file were ever broken: the
/// tests make sure it is not).
pub fn releases() -> Vec<Release> {
    toml::from_str::<File>(NOTES_TOML)
        .map(|f| f.release)
        .unwrap_or_default()
}

fn numbers(v: &str) -> Option<(u64, u64, u64)> {
    plugin_kit_update::numbers(v)
}

/// The current release's highlights (SETTINGS > WHAT'S NEW).
pub fn current() -> Notes {
    let releases = releases()
        .into_iter()
        .filter(|r| numbers(&r.version) == numbers(VERSION))
        .collect();
    Notes {
        installed: VERSION.to_string(),
        previous: None,
        releases,
    }
}

/// The notes to show when `installed` opens after `previous` was last shown: every release in
/// `(previous, installed]`, newest first; with no previous version (or one that does not read),
/// the installed release's alone. `None` when `installed` is not newer than `previous` or the
/// notes have no entry for it.
pub fn assemble(previous: Option<&str>, installed: &str) -> Option<Notes> {
    let now = numbers(installed)?;
    let all = releases();
    all.iter().find(|r| numbers(&r.version) == Some(now))?;
    let before = previous.and_then(numbers);
    if let Some(b) = before {
        if b >= now {
            return None;
        }
    }
    let mut releases: Vec<Release> = all
        .into_iter()
        .filter(|r| match (numbers(&r.version), before) {
            (Some(v), Some(b)) => v > b && v <= now,
            (Some(v), None) => v == now,
            (None, _) => false,
        })
        .collect();
    releases.sort_by_key(|r| std::cmp::Reverse(numbers(&r.version)));
    Some(Notes {
        installed: installed.to_string(),
        previous: previous.map(str::to_string),
        releases,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_notes_read_and_cover_this_version() {
        let all: File = toml::from_str(NOTES_TOML).expect("docs/releases/notes.toml");
        assert!(!all.release.is_empty());
        let mut last = None;
        for r in &all.release {
            let v = numbers(&r.version).unwrap_or_else(|| panic!("{} is not x.y.z", r.version));
            assert!(last < Some(v), "releases out of order at {}", r.version);
            last = Some(v);
            assert!(!r.features.is_empty(), "{} has no features", r.version);
            for line in r
                .features
                .iter()
                .chain(&r.performance_improvements)
                .chain(&r.bug_fixes)
            {
                assert!(line.is_ascii(), "{line}: the dot-matrix font is ASCII");
                assert!(line.len() <= 120, "{line}: too long");
            }
        }
        let c = current();
        assert_eq!(c.releases.len(), 1, "no notes for {VERSION}");
        assert!(!c.lines(60).is_empty());
    }

    #[test]
    fn notes_are_assembled_for_an_update_only() {
        let first = assemble(None, VERSION).expect("a first opening");
        assert_eq!(first.releases.len(), 1);
        assert_eq!(first.releases[0].version, VERSION);
        assert!(assemble(Some(VERSION), VERSION).is_none(), "same version");
        assert!(assemble(Some("99.0.0"), VERSION).is_none(), "a downgrade");
        assert!(assemble(Some("0.0.1"), VERSION).is_some(), "an update");
        assert!(assemble(Some("not a version"), VERSION).is_some());
        assert!(assemble(None, "98.7.6").is_none(), "no entry for it");
        assert!(assemble(None, "nonsense").is_none());
    }

    #[test]
    fn lines_are_labelled_capitalised_and_wrapped() {
        let notes = Notes {
            installed: "1.0.0".into(),
            previous: None,
            releases: vec![Release {
                version: "1.0.0".into(),
                features: vec!["a long feature that has to wrap onto two lines".into()],
                performance_improvements: vec![],
                bug_fixes: vec!["fixed".into()],
            }],
        };
        let lines = notes.lines(24);
        assert_eq!(lines[0].0, "IF-20 1.0.0");
        assert_eq!(lines[1].0, "NEW");
        assert!(lines[1].1.chars().count() <= 24);
        assert_eq!(lines[2].0, "");
        assert_eq!(
            lines.last().unwrap(),
            &("FIXED".to_string(), "FIXED".to_string())
        );
        assert!(lines.iter().all(|(_, t)| t == &t.to_uppercase()));
        assert_eq!(wrap("abcdefghijklmnop", 8), vec!["abcdefgh", "ijklmnop"]);
        assert!(wrap("", 8).is_empty());
    }
}
