// SPDX-License-Identifier: GPL-3.0-or-later
use crate::audio::Wasapi;
use crate::config::{Settings, baseline_path};
use crate::control::{PushToTalk, MicrophoneController};
use crate::input::Shortcut;
use crate::sound;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Stopped = 1,
    Muted,
    Open,
    Capture,
    AudioUnavailable,
}

impl State {
    pub fn from_code(code: usize) -> Option<Self> {
        [Self::Stopped, Self::Muted, Self::Open, Self::Capture, Self::AudioUnavailable]
            .into_iter()
            .find(|state| *state as usize == code)
    }

    /// Catalog key.
    pub fn key(self) -> &'static str {
        match self {
            Self::Stopped => "stopped",
            Self::Muted => "muted",
            Self::Open => "open",
            Self::Capture => "capture",
            Self::AudioUnavailable => "audio_unavailable",
        }
    }
}

pub enum Command {
    Start,
    Stop,
    Settings(Box<Settings>),
    /// The settings window is recording a shortcut; repeated while it does.
    Capturing,
    Quit,
}

pub struct Engine {
    commands: Sender<Command>,
    thread: Option<JoinHandle<()>>,
}

impl Engine {
    pub fn start(values: Settings, changed: impl Fn(State) + Send + 'static) -> Self {
        let (commands, receiver) = channel();
        let thread = std::thread::spawn(move || run(values, &receiver, changed));
        Self { commands, thread: Some(thread) }
    }

    pub fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    /// Restores the microphones' states before returning.
    pub fn quit(&mut self) {
        self.send(Command::Quit);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run(mut values: Settings, commands: &Receiver<Command>, changed: impl Fn(State)) {
    let mut audio: Option<MicrophoneController<Wasapi>> = None;
    let mut ptt = PushToTalk::new(values.close_delay_ms, values.activation);
    let mut shortcut = Shortcut::new(&values.shortcut);
    let mut running = false;
    let mut healthy = true;
    let mut was_open = false;
    let mut capture_until: Option<Instant> = None;
    let mut next_audio = Instant::now();
    let mut last_state = None;
    let mut quitting = false;

    while !quitting {
        let wait = Duration::from_millis(if running { 8 } else { 250 });
        let command = match commands.recv_timeout(wait) {
            Ok(command) => Some(command),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => Some(Command::Quit),
        };
        let now = Instant::now();
        if command.is_some() {
            next_audio = now;
        }
        match command {
            Some(Command::Start) => {
                running = values.ready();
                ptt.reset();
            }
            Some(Command::Stop) => running = false,
            Some(Command::Settings(new)) => {
                values = *new;
                ptt = PushToTalk::new(values.close_delay_ms, values.activation);
                shortcut = Shortcut::new(&values.shortcut);
                running &= values.ready();
            }
            Some(Command::Capturing) => capture_until = Some(now + Duration::from_secs(1)),
            Some(Command::Quit) => {
                running = false;
                quitting = true;
            }
            None => {}
        }

        let capturing = capture_until.is_some_and(|until| now < until);
        if !running || capturing {
            ptt.reset();
        } else {
            let (any, all) = shortcut.pressed();
            ptt.update(any, all, now);
        }
        let open = ptt.open;
        if open != was_open || now >= next_audio {
            next_audio = now + Duration::from_millis(if running { 200 } else { 1000 });
            if audio.is_none() {
                // Retried here, for example while the audio service restarts.
                audio = Wasapi::new().ok().map(|w| MicrophoneController::new(w, baseline_path()));
            }
            healthy = audio.as_mut().is_some_and(|audio| {
                if running {
                    audio.sync(open).is_ok()
                } else {
                    // Also puts back devices that were unplugged when control stopped.
                    audio.restored() || audio.restore().is_ok()
                }
            });
        }
        if open != was_open {
            was_open = open;
            sound::cue(&values, open);
        }
        let state = if !running {
            State::Stopped
        } else if capturing {
            State::Capture
        } else if !healthy {
            State::AudioUnavailable
        } else if open {
            State::Open
        } else {
            State::Muted
        };
        if last_state != Some(state) {
            last_state = Some(state);
            changed(state);
        }
    }
}
