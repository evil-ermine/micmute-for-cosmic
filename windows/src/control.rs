// SPDX-License-Identifier: GPL-3.0-or-later
// Push-to-talk design derived from ptt-mic, Copyright (C) 2026 Greg Boggs.
//! Timing and mute decisions, independent of Windows so they can be tested.
use crate::config::{Activation, Settings, atomic_json};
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
pub struct Stream {
    /// Stable for one app on one device, also after the app restarts.
    pub id: String,
    /// Executable name; empty when Windows does not reveal it.
    pub exe: String,
    pub mute: bool,
    pub active: bool,
}

#[derive(Debug)]
pub struct AudioError;

pub trait Backend {
    fn streams(&mut self) -> Result<Vec<Stream>, AudioError>;
    /// `index` refers to the last result of `streams`.
    fn set_mute(&mut self, index: usize, mute: bool) -> Result<(), AudioError>;
}

/// Mutes every capture stream; only allowed apps may open via the shortcut.
///
/// Windows remembers an app's mute state even after the app closes. The state
/// seen before MicMute touched it is kept on disk until it can be put back,
/// which may be only when the app next uses the microphone.
pub struct StreamController<B> {
    pub backend: B,
    path: PathBuf,
    original: BTreeMap<String, bool>,
}

impl<B: Backend> StreamController<B> {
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

    pub fn sync(&mut self, open: bool, values: &Settings) -> Result<(), AudioError> {
        let streams = self.backend.streams()?;
        let known = self.original.len();
        for stream in &streams {
            self.original.entry(stream.id.clone()).or_insert(stream.mute);
        }
        if self.original.len() != known {
            // Before muting, so that a crash cannot lose the original state.
            self.persist();
        }
        let mut result = Ok(());
        for (index, stream) in streams.iter().enumerate() {
            let mute = !(open && values.allows(&stream.exe));
            if stream.mute != mute {
                // One failing stream must not leave the others open.
                result = result.and(self.backend.set_mute(index, mute));
            }
        }
        result
    }

    pub fn restored(&self) -> bool {
        self.original.is_empty()
    }

    /// Restores the apps that are present; the others stay pending.
    pub fn restore(&mut self) -> Result<(), AudioError> {
        if self.original.is_empty() {
            return Ok(());
        }
        let streams = self.backend.streams()?;
        let mut result = Ok(());
        let mut done = BTreeSet::new();
        let mut failed = BTreeSet::new();
        for (index, stream) in streams.iter().enumerate() {
            let Some(mute) = self.original.get(&stream.id).copied() else {
                continue;
            };
            let change = if stream.mute == mute { Ok(()) } else { self.backend.set_mute(index, mute) };
            if change.is_ok() {
                done.insert(stream.id.clone());
            } else {
                failed.insert(stream.id.clone());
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
    use crate::config::{App, Scope};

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
        streams: Vec<Stream>,
        broken: Option<usize>,
    }
    impl Backend for Fake {
        fn streams(&mut self) -> Result<Vec<Stream>, AudioError> {
            Ok(self.streams.clone())
        }
        fn set_mute(&mut self, index: usize, mute: bool) -> Result<(), AudioError> {
            if self.broken == Some(index) {
                return Err(AudioError);
            }
            self.streams[index].mute = mute;
            Ok(())
        }
    }
    fn stream(exe: &str, mute: bool) -> Stream {
        Stream { id: format!("mic|{exe}"), exe: exe.into(), mute, active: true }
    }
    struct Case {
        c: StreamController<Fake>,
        values: Settings,
        path: PathBuf,
    }
    impl Case {
        fn new(name: &str, streams: Vec<Stream>) -> Self {
            let path = std::env::temp_dir().join(format!("micmute-{}-{name}.json", std::process::id()));
            let _ = fs::remove_file(&path);
            Self {
                c: StreamController::new(Fake { streams, broken: None }, path.clone()),
                values: Settings {
                    applications: vec![App { value: "Voice.exe".into(), name: "Voice".into() }],
                    ..Default::default()
                },
                path,
            }
        }
        fn mutes(&self) -> Vec<bool> {
            self.c.backend.streams.iter().map(|s| s.mute).collect()
        }
        fn restart(&mut self, streams: Vec<Stream>) {
            self.c = StreamController::new(Fake { streams, broken: None }, self.path.clone());
        }
    }
    impl Drop for Case {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.path);
        }
    }

    #[test]
    fn only_selected_apps_open_and_all_are_restored() {
        let mut t = Case::new("select", vec![stream("voice.EXE", false), stream("rec.exe", false), stream("off.exe", true), stream("", false)]);
        t.c.sync(false, &t.values).unwrap();
        assert_eq!(t.mutes(), [true; 4]);
        t.c.sync(true, &t.values).unwrap();
        assert_eq!(t.mutes(), [false, true, true, true]);
        t.c.sync(true, &Settings::default()).unwrap();
        assert_eq!(t.mutes(), [true; 4]);
        t.c.restore().unwrap();
        assert_eq!(t.mutes(), [false, false, true, false]);
        assert!(t.c.restored());
    }

    #[test]
    fn all_apps_scope_includes_new_and_unknown_apps() {
        let mut t = Case::new("all", vec![stream("rec.exe", false), stream("", false)]);
        t.values.scope = Scope::All;
        t.c.sync(false, &t.values).unwrap();
        assert_eq!(t.mutes(), [true, true]);
        t.c.backend.streams.push(stream("late.exe", true));
        t.c.sync(true, &t.values).unwrap();
        assert_eq!(t.mutes(), [false; 3]);
        t.c.sync(false, &t.values).unwrap();
        assert_eq!(t.mutes(), [true; 3]);
    }

    #[test]
    fn new_streams_are_muted() {
        let mut t = Case::new("new", vec![]);
        t.c.sync(true, &t.values).unwrap();
        t.c.backend.streams.push(stream("late.exe", false));
        t.c.sync(true, &t.values).unwrap();
        assert_eq!(t.mutes(), [true]);
    }

    #[test]
    fn original_state_survives_a_crash() {
        let mut t = Case::new("crash", vec![stream("a.exe", false)]);
        t.c.sync(false, &t.values).unwrap();
        t.restart(vec![stream("a.exe", true)]);
        t.c.sync(false, &t.values).unwrap();
        t.c.restore().unwrap();
        assert_eq!(t.mutes(), [false]);
    }

    #[test]
    fn closed_app_is_restored_when_it_returns() {
        let mut t = Case::new("return", vec![stream("a.exe", false), stream("b.exe", false)]);
        t.c.sync(false, &t.values).unwrap();
        let gone = t.c.backend.streams.pop().unwrap();
        t.c.restore().unwrap();
        assert!(!t.c.restored());
        t.restart(vec![stream("a.exe", true), gone]);
        t.c.restore().unwrap();
        assert_eq!(t.mutes(), [true, false], "a.exe was already restored and is left alone");
        assert!(t.c.restored());
    }

    #[test]
    fn one_failure_does_not_stop_the_rest() {
        let mut t = Case::new("fail", vec![stream("a.exe", false), stream("b.exe", false)]);
        t.c.backend.broken = Some(0);
        assert!(t.c.sync(false, &t.values).is_err());
        assert_eq!(t.mutes(), [false, true]);
        t.c.backend.streams[0].mute = true;
        assert!(t.c.restore().is_err());
        assert_eq!(t.mutes(), [true, false]);
        assert!(!t.c.restored(), "the failed app is retried");
    }
}
