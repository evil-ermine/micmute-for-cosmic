// SPDX-License-Identifier: GPL-3.0-or-later
//! Helper for scripts/integration-audio.ps1. It plays a tone, records the
//! level of the default microphone to a file, or holds the F24 key.
#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    use rodio::cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;
    use windows::Win32::UI::Input::KeyboardAndMouse::*;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let seconds = |index: usize| Duration::from_millis(args[index].parse().expect("milliseconds"));
    match args[0].as_str() {
        "tone" => {
            let output = rodio::OutputStreamBuilder::open_default_stream().expect("output");
            output.mixer().add(rodio::source::SineWave::new(440.0));
            std::thread::sleep(seconds(1));
        }
        "key" => unsafe {
            let event = |flags| INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_F24, dwFlags: flags, ..Default::default() } },
            };
            let size = size_of::<INPUT>() as i32;
            assert_eq!(SendInput(&[event(KEYBD_EVENT_FLAGS(0))], size), 1);
            std::thread::sleep(seconds(1));
            assert_eq!(SendInput(&[event(KEYEVENTF_KEYUP)], size), 1);
        },
        // Rewrites the file four times a second with the latest peak level.
        "listen" => {
            let device = rodio::cpal::default_host().default_input_device().expect("microphone");
            let config = device.default_input_config().expect("format");
            assert_eq!(config.sample_format(), rodio::cpal::SampleFormat::F32);
            let peak = Arc::new(Mutex::new(0f32));
            let writer = peak.clone();
            let stream = device
                .build_input_stream(
                    &config.into(),
                    move |data: &[f32], _: &_| {
                        let mut peak = writer.lock().unwrap();
                        *peak = data.iter().fold(*peak, |peak, sample| peak.max(sample.abs()));
                    },
                    |error| eprintln!("{error}"),
                    None,
                )
                .expect("stream");
            stream.play().expect("record");
            let temp = format!("{}.tmp", args[1]);
            for _ in 0..seconds(2).as_millis() / 250 {
                std::thread::sleep(Duration::from_millis(250));
                let level = std::mem::take(&mut *peak.lock().unwrap());
                std::fs::write(&temp, format!("{level:.4}")).unwrap();
                let _ = std::fs::rename(&temp, &args[1]);
            }
        }
        _ => panic!("unknown action"),
    }
}
