// SPDX-License-Identifier: GPL-3.0-or-later
// Push-to-talk design derived from ptt-mic, Copyright (C) 2026 Greg Boggs.
//! Timing and mute decisions, independent of Windows so they can be tested.
use crate::config::{Activation, atomic_json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub struct PushToTalk {
    delay: Duration,
    activation: Activation,
    deadline: Option<Instant>,
    held: bool,
    blocked: bool,
    pub open: bool,
}

impl PushToTalk {
    /// Starts blocked: a shortcut that is already held must be pressed again.
    pub fn new(delay_ms: u32, activation: Activation) -> Self {
        Self {
            delay: Duration::from_millis(delay_ms.into()),
            activation,
            deadline: None,
            held: false,
            blocked: true,
            open: false,
        }
    }

    /// Closes at once and waits for a new press.
    pub fn reset(&mut self) {
        self.deadline = None;
        self.held = false;
        self.blocked = true;
        self.open = false;
    }

    /// `any` and `all` tell how much of the shortcut is currently pressed.
    pub fn update(&mut self, any: bool, all: bool, now: Instant) {
        if self.blocked {
            self.blocked = any;
            return;
        }
        match self.activation {
            Activation::Toggle => {
                if all && !self.held {
                    self.open = !self.open;
                }
                self.held = all;
            }
            Activation::Hold if all => {
                self.deadline = None;
                self.open = true;
            }
            Activation::Hold if self.open => {
                let deadline = *self.deadline.get_or_insert(now + self.delay);
                if now >= deadline {
                    self.deadline = None;
                    self.open = false;
                }
            }
            Activation::Hold => {}
        }
    }
}

#[derive(Clone, Debug)]
pub struct Microphone {
    /// Stable for one device, also after it is unplugged and returns.
    pub id: String,
    pub mute: bool,
}

#[derive(Debug)]
pub struct AudioError;

pub trait Backend {
    fn microphones(&mut self) -> Result<Vec<Microphone>, AudioError>;
    /// `index` refers to the last result of `microphones`.
    fn set_mute(&mut self, index: usize, mute: bool) -> Result<(), AudioError>;
}

/// Mutes every microphone except while the shortcut opens them.
///
/// The state seen before MicMute touched a microphone is kept on disk until it
/// can be put back, which may be only after the device is plugged in again.
pub struct MicrophoneController<B> {
    pub backend: B,
    path: PathBuf,
    original: BTreeMap<String, bool>,
}

impl<B: Backend> MicrophoneController<B> {
    pub fn new(backend: B, path: PathBuf) -> Self {
        let original = fs::read(&path)
            .ok()
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default();
        Self { backend, path, original }
    }

    fn persist(&self) {
        let _ = atomic_json(&self.path, &self.original);
    }

    pub fn sync(&mut self, open: bool) -> Result<(), AudioError> {
        let microphones = self.backend.microphones()?;
        let known = self.original.len();
        for microphone in &microphones {
            self.original.entry(microphone.id.clone()).or_insert(microphone.mute);
        }
        if self.original.len() != known {
            // Before muting, so that a crash cannot lose the original state.
            self.persist();
        }
        let mut result = Ok(());
        for (index, microphone) in microphones.iter().enumerate() {
            let mute = !open;
            if microphone.mute != mute {
                // One failing device must not leave the others open.
                result = result.and(self.backend.set_mute(index, mute));
            }
        }
        result
    }

    pub fn restored(&self) -> bool {
        self.original.is_empty()
    }

    /// Restores the devices that are present; the others stay pending.
    pub fn restore(&mut self) -> Result<(), AudioError> {
        if self.original.is_empty() {
            return Ok(());
        }
        let microphones = self.backend.microphones()?;
        let mut result = Ok(());
        let mut done = BTreeSet::new();
        let mut failed = BTreeSet::new();
        for (index, microphone) in microphones.iter().enumerate() {
            let Some(mute) = self.original.get(&microphone.id).copied() else {
                continue;
            };
            let change = if microphone.mute == mute { Ok(()) } else { self.backend.set_mute(index, mute) };
            if change.is_ok() {
                done.insert(microphone.id.clone());
            } else {
                failed.insert(microphone.id.clone());
                result = change;
            }
        }
        let before = self.original.len();
        self.original.retain(|id, _| failed.contains(id) || !done.contains(id));
        if self.original.len() != before {
            self.persist();
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    fn ptt(delay: u32, activation: Activation) -> (PushToTalk, Instant) {
        let mut ptt = PushToTalk::new(delay, activation);
        let now = Instant::now();
        ptt.update(false, false, now);
        (ptt, now)
    }

    #[test]
    fn hold_opens_at_once_and_closes_after_delay() {
        let (mut p, t) = ptt(200, Activation::Hold);
        p.update(true, false, t);
        assert!(!p.open, "part of the shortcut is not enough");
        p.update(true, true, at(t, 100));
        assert!(p.open);
        p.update(true, false, at(t, 200));
        p.update(false, false, at(t, 399));
        assert!(p.open);
        p.update(false, false, at(t, 401));
        assert!(!p.open);
    }

    #[test]
    fn repress_cancels_delay() {
        let (mut p, t) = ptt(200, Activation::Hold);
        p.update(true, true, t);
        p.update(false, false, at(t, 100));
        p.update(true, true, at(t, 200));
        p.update(true, true, at(t, 5000));
        assert!(p.open);
        p.update(false, false, at(t, 6000));
        p.update(false, false, at(t, 6199));
        assert!(p.open);
        p.update(false, false, at(t, 6200));
        assert!(!p.open);
    }

    #[test]
    fn zero_delay_closes_on_release() {
        let (mut p, t) = ptt(0, Activation::Hold);
        p.update(true, true, t);
        p.update(false, false, t);
        assert!(!p.open);
    }

    #[test]
    fn toggle_changes_once_per_press() {
        let (mut p, t) = ptt(0, Activation::Toggle);
        for expected in [true, false] {
            p.update(true, true, t);
            p.update(true, true, t);
            assert_eq!(p.open, expected);
            p.update(false, false, t);
            assert_eq!(p.open, expected);
        }
    }

    #[test]
    fn reset_closes_and_requires_new_press() {
        let (mut p, t) = ptt(500, Activation::Hold);
        p.update(true, true, t);
        p.reset();
        assert!(!p.open);
        p.update(true, true, t);
        assert!(!p.open);
        p.update(false, false, t);
        p.update(true, true, t);
        assert!(p.open);
    }

    #[derive(Default)]
    struct Fake {
        microphones: Vec<Microphone>,
        broken: Option<usize>,
    }
    impl Backend for Fake {
        fn microphones(&mut self) -> Result<Vec<Microphone>, AudioError> {
            Ok(self.microphones.clone())
        }
        fn set_mute(&mut self, index: usize, mute: bool) -> Result<(), AudioError> {
            if self.broken == Some(index) {
                return Err(AudioError);
            }
            self.microphones[index].mute = mute;
            Ok(())
        }
    }
    fn mic(id: &str, mute: bool) -> Microphone {
        Microphone { id: id.into(), mute }
    }
    struct Case {
        c: MicrophoneController<Fake>,
        path: PathBuf,
    }
    impl Case {
        fn new(name: &str, microphones: Vec<Microphone>) -> Self {
            let path = std::env::temp_dir().join(format!("micmute-{}-{name}.json", std::process::id()));
            let _ = fs::remove_file(&path);
            let c = MicrophoneController::new(Fake { microphones, broken: None }, path.clone());
            Self { c, path }
        }
        fn mutes(&self) -> Vec<bool> {
            self.c.backend.microphones.iter().map(|m| m.mute).collect()
        }
        fn restart(&mut self, microphones: Vec<Microphone>) {
            self.c = MicrophoneController::new(Fake { microphones, broken: None }, self.path.clone());
        }
    }
    impl Drop for Case {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.path);
        }
    }

    #[test]
    fn opens_all_and_restores_the_earlier_states() {
        let mut t = Case::new("all", vec![mic("a", false), mic("b", true)]);
        t.c.sync(false).unwrap();
        assert_eq!(t.mutes(), [true, true]);
        t.c.sync(true).unwrap();
        assert_eq!(t.mutes(), [false, false]);
        t.c.restore().unwrap();
        assert_eq!(t.mutes(), [false, true]);
        assert!(t.c.restored());
    }

    #[test]
    fn a_microphone_plugged_in_later_is_muted() {
        let mut t = Case::new("new", vec![]);
        t.c.sync(false).unwrap();
        t.c.backend.microphones.push(mic("usb", false));
        t.c.sync(false).unwrap();
        assert_eq!(t.mutes(), [true]);
    }

    #[test]
    fn original_state_survives_a_crash() {
        let mut t = Case::new("crash", vec![mic("a", false)]);
        t.c.sync(false).unwrap();
        t.restart(vec![mic("a", true)]);
        t.c.sync(false).unwrap();
        t.c.restore().unwrap();
        assert_eq!(t.mutes(), [false]);
    }

    #[test]
    fn unplugged_microphone_is_restored_when_it_returns() {
        let mut t = Case::new("return", vec![mic("a", false), mic("b", false)]);
        t.c.sync(false).unwrap();
        let gone = t.c.backend.microphones.pop().unwrap();
        t.c.restore().unwrap();
        assert!(!t.c.restored());
        t.restart(vec![mic("a", true), gone]);
        t.c.restore().unwrap();
        assert_eq!(t.mutes(), [true, false], "a was already restored and is left alone");
        assert!(t.c.restored());
    }

    #[test]
    fn one_failure_does_not_stop_the_rest() {
        let mut t = Case::new("fail", vec![mic("a", false), mic("b", false)]);
        t.c.backend.broken = Some(0);
        assert!(t.c.sync(false).is_err());
        assert_eq!(t.mutes(), [false, true]);
        t.c.backend.microphones[0].mute = true;
        assert!(t.c.restore().is_err());
        assert_eq!(t.mutes(), [true, false]);
        assert!(!t.c.restored(), "the failed device is retried");
    }
}
