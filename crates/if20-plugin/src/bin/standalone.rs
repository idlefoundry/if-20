//! The shipped IF-20 desktop application: the plug-in's own editor in a window of its own,
//! playing through the computer's audio and MIDI devices, as the CA-72's application does.
//! Audio and MIDI settings (the output, the ESP's input, the sample rate, the buffer size and
//! the MIDI inputs) and the instrument's state are kept in a session folder between runs.
#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

use std::path::PathBuf;

const HELP: &str = "IF-20 standalone

Usage: if20-standalone [--no-devices] [--state-dir DIR]

Audio and MIDI settings are kept with the session and chosen in the editor.
--no-devices     Open the editor without accessing audio or MIDI hardware
--state-dir DIR  Keep this session in a separate directory
-h, --help       Show this help and exit

IF20_STANDALONE_STATE_DIR names the session directory when --state-dir is not given.";

/// What the command line asks for.
#[derive(Debug, PartialEq)]
enum Command {
    Help,
    Run {
        device_access: bool,
        state_dir: Option<PathBuf>,
    },
}

fn parse(arguments: impl IntoIterator<Item = String>) -> Result<Command, String> {
    let mut device_access = true;
    let mut state_dir = None;
    let mut arguments = arguments.into_iter();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--no-devices" => device_access = false,
            "--state-dir" => match arguments.next().filter(|path| !path.starts_with("--")) {
                Some(path) => state_dir = Some(PathBuf::from(path)),
                None => return Err("--state-dir requires a directory. Use --help.".into()),
            },
            "--help" | "-h" => return Ok(Command::Help),
            _ => return Err(format!("Unknown argument: {argument}. Use --help.")),
        }
    }
    Ok(Command::Run {
        device_access,
        state_dir,
    })
}

fn main() {
    // The X11 window class, which the desktop entry's StartupWMClass matches (other systems
    // ignore it), set before any window opens.
    baseview::set_application_class("IF-20");
    let (device_access, state_dir) = match parse(std::env::args().skip(1)) {
        Ok(Command::Help) => {
            println!("{HELP}");
            return;
        }
        Ok(Command::Run {
            device_access,
            state_dir,
        }) => (device_access, state_dir),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    };
    let Some(state_dir) = state_dir.or_else(if20_plugin::user_presets::standalone_state_dir) else {
        eprintln!(
            "IF-20: no home folder to keep the session in (HOME or APPDATA is unset). Use --state-dir."
        );
        std::process::exit(1);
    };
    let options = plugin_kit_standalone::AppOptions {
        // This identifies saved sessions and MIDI clients, not a window.
        app_id: "com.idlefoundry.if-20".into(),
        state_dir,
        device_access,
    };
    // No transient parameters: the IF-20's pitch bend, mod wheel, pressure and timbre are MIDI
    // state, never parameters (the parameters named after them are routings, which a session
    // keeps). The reset scope is global, as in a plug-in host: the IF-20 is an omni instrument
    // whose own note tracker answers All Notes Off (CC 123) and Reset All Controllers (CC 121)
    // across its MPE zones, and its arpeggiator must hear CC 123 to let go of held notes; a
    // per-channel reset would turn CC 123 into note-offs the arpeggiator never sees.
    let result = nih_plug::wrapper::production::run_with_midi_reset_scope::<if20_plugin::If20Test>(
        options,
        &[],
        plugin_kit_standalone::MidiResetScope::Global,
    );
    if let Err(error) = result {
        eprintln!("IF-20: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(arguments: &[&str]) -> Result<Command, String> {
        parse(arguments.iter().map(|a| (*a).to_owned()))
    }

    #[test]
    fn arguments_are_parsed_as_the_help_describes() {
        assert_eq!(
            run(&[]),
            Ok(Command::Run {
                device_access: true,
                state_dir: None
            })
        );
        assert_eq!(
            run(&["--no-devices", "--state-dir", "session"]),
            Ok(Command::Run {
                device_access: false,
                state_dir: Some(PathBuf::from("session"))
            })
        );
        assert_eq!(run(&["--no-devices", "-h"]), Ok(Command::Help));
        assert!(run(&["--state-dir"]).is_err());
        assert!(run(&["--state-dir", "--no-devices"]).is_err());
        assert!(run(&["--bogus"]).is_err_and(|e| e.contains("--bogus")));
    }
}
