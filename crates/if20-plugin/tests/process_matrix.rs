use if20_plugin::If20Test;
use nih_plug::context::process::TestProcessContext;
use nih_plug::prelude::{
    AuxiliaryBuffers, Buffer, BufferConfig, InitContext, NoteEvent, ParamPtr, Plugin, PluginApi,
    ProcessMode, ProcessStatus,
};

struct HeadlessInit;

impl InitContext<If20Test> for HeadlessInit {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Standalone
    }

    fn execute(&self, _task: ()) {}

    fn set_latency_samples(&self, _samples: u32) {}

    fn set_current_voice_capacity(&self, _capacity: u32) {}
}

fn check_process(sample_rate: u32, frames: usize) {
    let case = format!("{sample_rate} Hz, {frames} frames");
    let config = BufferConfig {
        sample_rate: sample_rate as f32,
        min_buffer_size: None,
        max_buffer_size: 1024,
        process_mode: ProcessMode::Realtime,
    };
    let mut plugin = If20Test::default();
    let params = plugin.params();
    // The host wrapper normally seeds the continuous controls before calling initialize.
    for (_, param, _) in params.param_map() {
        if let ParamPtr::FloatParam(param) = param {
            // SAFETY: The parameter belongs to the live `params` object.
            let param = unsafe { &*param };
            param.smoothed.reset(param.value());
        }
    }
    assert!(
        plugin.initialize(&If20Test::AUDIO_IO_LAYOUTS[0], &config, &mut HeadlessInit),
        "{case}: initialize failed"
    );
    plugin.reset();
    let mut context = TestProcessContext::new(params, config.sample_rate, config.process_mode);
    let mut aux = AuxiliaryBuffers {
        inputs: &mut [],
        outputs: &mut [],
    };
    let [mut left, mut right] = std::array::from_fn(|_| vec![f32::NAN; frames]);
    let mut buffer = Buffer::default();
    // SAFETY: Both separate slices have exactly `frames` samples and outlive the buffer.
    unsafe {
        buffer.set_slices(frames, |channels| {
            channels.extend([left.as_mut_slice(), right.as_mut_slice()])
        });
    }
    let mut process = |context: &mut TestProcessContext<If20Test>, phase, block| {
        for channel in buffer.as_slice() {
            channel.fill(f32::NAN);
        }
        let status = plugin.process(&mut buffer, &mut aux, context);
        assert!(
            !matches!(status, ProcessStatus::Error(_)),
            "{case}: {phase} block {block}: {status:?}"
        );
        let mut peak = 0.0_f32;
        let mut energy = 0.0;
        for (index, channel) in buffer.as_slice_immutable().iter().enumerate() {
            for (frame, &sample) in channel.iter().enumerate() {
                assert!(
                    sample.is_finite(),
                    "{case}: {phase} block {block}, channel {index}, frame {frame}: {sample}"
                );
                peak = peak.max(sample.abs());
                energy += f64::from(sample).powi(2);
            }
        }
        (peak, energy)
    };

    for block in 0..3 {
        let (peak, _) = process(&mut context, "idle", block);
        // The modeled VCA has off-state feedthrough. Use the CLAP smoke test's silence limit.
        assert!(
            peak < 0.005,
            "{case}: idle block {block} peak {peak} reached 0.005"
        );
    }

    context.push_event(NoteEvent::NoteOn {
        timing: 0,
        voice_id: None,
        channel: 0,
        note: 60,
        velocity: 1.0,
    });
    // Allow the attack to settle, then measure the held note over at least 25 ms.
    let blocks = (sample_rate as usize).div_ceil(40 * frames);
    for block in 0..blocks {
        process(&mut context, "attack", block);
    }
    let energy: f64 = (0..blocks)
        .map(|block| process(&mut context, "held", block).1)
        .sum();
    let rms = (energy / (2 * blocks * frames) as f64).sqrt();
    assert!(
        rms > 0.01,
        "{case}: held note RMS {rms} did not exceed 0.01"
    );
}

macro_rules! process_cases {
    ($rate:literal; $($name:ident: $frames:literal),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                check_process($rate, $frames);
            }
        )+
    };
}

process_cases!(44_100;
    at_44100_hz_64_frames: 64,
    at_44100_hz_128_frames: 128,
    at_44100_hz_255_frames: 255,
    at_44100_hz_256_frames: 256,
    at_44100_hz_512_frames: 512,
    at_44100_hz_1024_frames: 1024,
);
process_cases!(48_000;
    at_48000_hz_64_frames: 64,
    at_48000_hz_128_frames: 128,
    at_48000_hz_255_frames: 255,
    at_48000_hz_256_frames: 256,
    at_48000_hz_512_frames: 512,
    at_48000_hz_1024_frames: 1024,
);
process_cases!(96_000;
    at_96000_hz_64_frames: 64,
    at_96000_hz_128_frames: 128,
    at_96000_hz_255_frames: 255,
    at_96000_hz_256_frames: 256,
    at_96000_hz_512_frames: 512,
    at_96000_hz_1024_frames: 1024,
);
