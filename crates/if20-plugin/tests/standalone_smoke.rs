//! The desktop application without a window, audio or MIDI hardware: what CI's hosted runners
//! can check. Its `--help` answers and exits 0, an unknown argument exits 2, and the settings the
//! editor's device selector offers come from devices described here, not the machine's.
#![cfg(feature = "standalone-production")]

use std::process::Command;

use if20_plugin::standalone_settings::{
    self, buffer_size_choices, next_buffer_size, next_output_device, next_sample_rate,
    summary_lines, toggle_midi_input, Setting,
};
use plugin_kit_standalone::{
    Config, DeviceId, DeviceInfo, Devices, Phase, Snapshot, StreamCapability,
};

fn app() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_if20-standalone"));
    // A session folder of the test's own, should the application ever get as far as opening one.
    command.env(
        "IF20_STANDALONE_STATE_DIR",
        std::env::temp_dir().join("if20-standalone-smoke"),
    );
    command
}

#[test]
fn help_exits_zero_and_describes_the_options() {
    for flag in ["--help", "-h"] {
        let output = app().arg(flag).output().expect("the application runs");
        assert_eq!(output.status.code(), Some(0), "{flag}");
        let text = String::from_utf8_lossy(&output.stdout);
        assert!(text.starts_with("IF-20 standalone"), "{text}");
        for option in [
            "--no-devices",
            "--state-dir DIR",
            "IF20_STANDALONE_STATE_DIR",
        ] {
            assert!(text.contains(option), "{flag} lacks {option}: {text}");
        }
    }
}

#[test]
fn help_wins_over_the_other_options() {
    let output = app()
        .args(["--no-devices", "--state-dir", "elsewhere", "--help"])
        .output()
        .expect("the application runs");
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn an_unknown_or_incomplete_argument_exits_two() {
    for arguments in [
        &["--bogus"][..],
        &["--state-dir"][..],
        &["--state-dir", "--no-devices"][..],
    ] {
        let output = app()
            .args(arguments)
            .output()
            .expect("the application runs");
        assert_eq!(output.status.code(), Some(2), "{arguments:?}");
        let text = String::from_utf8_lossy(&output.stderr);
        assert!(text.contains("Use --help."), "{arguments:?}: {text}");
    }
}

fn devices() -> Devices {
    let capability = |channels| StreamCapability {
        channels,
        min_sample_rate: 44_100,
        max_sample_rate: 192_000,
        buffer_range: Some([32, 4096]),
    };
    let info = |name: &str, outputs: u16, inputs: u16| DeviceInfo {
        id: DeviceId {
            name: name.into(),
            input_channels: inputs,
            output_channels: outputs,
        },
        input_configs: vec![capability(inputs.max(1))],
        output_configs: vec![capability(outputs)],
        sample_rates: vec![44_100, 48_000, 88_200, 96_000, 176_400, 192_000],
        default_sample_rate: 44_100,
    };
    let built_in = info("Built-in", 2, 2);
    Devices {
        backend: "Test".into(),
        default_output: Some(built_in.id.clone()),
        audio: vec![built_in, info("Interface", 4, 2)],
        default_sample_rate: 44_100,
        midi_inputs: vec!["Keyboard".into()],
        unresponsive: Vec::new(),
    }
}

#[test]
fn the_selector_steps_through_the_described_devices() {
    let devices = devices();
    let config = Config::initial();
    let built_in = next_output_device(&config, &devices);
    assert_eq!(
        built_in.output.as_ref().map(|d| d.name.as_str()),
        Some("Built-in")
    );
    let interface = next_output_device(&built_in, &devices);
    assert_eq!(
        interface.output.as_ref().map(|d| d.name.as_str()),
        Some("Interface")
    );
    assert_eq!(next_output_device(&interface, &devices).output, None);
    assert_eq!(next_sample_rate(&config, &devices).sample_rate, 44_100);
    assert_eq!(
        buffer_size_choices(&config, &devices),
        [32, 64, 128, 256, 512, 1024, 2048, 4096, 8192]
    );
    assert_eq!(next_buffer_size(&config, &devices).buffer_frames, 512);
    let keyboard = toggle_midi_input(&config, "Keyboard");
    assert_eq!(keyboard.midi_inputs, ["Keyboard"]);
    for config in [&built_in, &interface, &keyboard] {
        assert_eq!(standalone_settings::validate(config, &devices), Ok(()));
    }
    // Every setting has choices, but the input's channels, until there is an input.
    for setting in Setting::ALL {
        let choices = standalone_settings::choices(setting, &interface, &devices);
        assert_eq!(
            choices.is_empty(),
            setting == Setting::InputChannels,
            "{setting:?}"
        );
    }
}

#[test]
fn the_summary_needs_no_running_host() {
    let snapshot = Snapshot {
        config: Config::initial(),
        devices: Devices::default(),
        phase: Phase::Stopped,
        error: None,
        warning: None,
        actual_sample_rate: 0,
        actual_buffer_frames: 0,
        xruns: 0,
        midi_overflows: 0,
        input_overflows: 0,
        output_frames: 0,
    };
    let lines = summary_lines(&snapshot);
    assert_eq!(lines[0], "Audio: stopped (no audio system)");
    assert!(lines.iter().all(|line| !line.is_empty()));
}
