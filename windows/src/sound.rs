// SPDX-License-Identifier: GPL-3.0-or-later
use crate::config::Settings;
use rodio::buffer::SamplesBuffer;
use rodio::{Decoder, OutputStreamBuilder, Sink};
use std::f32::consts::TAU;
use std::fs::File;

const RATE: u32 = 48_000;

/// Two short soft notes: rising when the microphone opens, falling when it closes.
fn builtin(opening: bool) -> SamplesBuffer {
    let notes = if opening { [587.33, 880.0] } else { [880.0, 587.33] };
    let note = RATE as usize * 80 / 1000;
    let samples: Vec<f32> = (0..note * 3)
        .map(|i| {
            let index = (i / note).min(1);
            let t = (i - index * note) as f32 / RATE as f32;
            let attack = (t / 0.004).min(1.0);
            let end = if index == 0 { ((0.08 - t) / 0.01).clamp(0.0, 1.0) } else { 1.0 };
            (TAU * notes[index] * t).sin() * attack * end * (-t * 28.0).exp() * 0.7
        })
        .collect();
    SamplesBuffer::new(1, RATE, samples)
}

/// Blocks until the cue ends.
pub fn play(values: &Settings, opening: bool) -> Result<(), &'static str> {
    let path = if opening { &values.sound_open } else { &values.sound_close };
    let file = if path.is_empty() {
        None
    } else {
        let file = File::open(path).map_err(|_| "sound_missing")?;
        Some(Decoder::try_from(file).map_err(|_| "sound_failed")?)
    };
    let mut output = OutputStreamBuilder::open_default_stream().map_err(|_| "sound_failed")?;
    output.log_on_drop(false);
    let sink = Sink::connect_new(output.mixer());
    sink.set_volume(values.volume);
    match file {
        Some(file) => sink.append(file),
        None => sink.append(builtin(opening)),
    }
    sink.sleep_until_end();
    Ok(())
}

pub fn cue(values: &Settings, opening: bool) {
    if values.sound_enabled {
        let values = values.clone();
        std::thread::spawn(move || play(&values, opening));
    }
}
