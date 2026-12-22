// SPDX-License-Identifier: GPL-3.0-or-later
use crate::keys;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::{env, fs, io};

pub const LANGUAGES: [(&str, &str); 7] = [
    ("auto", ""),
    ("pt_BR", "Português (Brasil)"),
    ("en", "English"),
    ("es", "Español"),
    ("fr", "Français"),
    ("de", "Deutsch"),
    ("ru", "Русский"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Activation {
    #[default]
    Hold,
    Toggle,
}

/// Which apps the shortcut may open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    #[default]
    Selected,
    /// Every app, including those that start recording later.
    All,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct App {
    /// Executable file name, such as `Discord.exe`.
    pub value: String,
    pub name: String,
}

impl App {
    pub fn is(&self, exe: &str) -> bool {
        self.value.to_lowercase() == exe.to_lowercase()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub schema_version: u32,
    pub activation: Activation,
    pub shortcut: Vec<String>,
    pub scope: Scope,
    /// Kept while the scope is `All`, so switching back loses nothing.
    pub applications: Vec<App>,
    pub close_delay_ms: u32,
    pub sound_enabled: bool,
    pub volume: f32,
    pub language: String,
    pub autostart: bool,
    /// An empty path selects the built-in cue.
    pub sound_open: String,
    pub sound_close: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: 1,
            activation: Activation::Hold,
            shortcut: vec![],
            scope: Scope::Selected,
            applications: vec![],
            close_delay_ms: 0,
            sound_enabled: true,
            volume: 0.4,
            language: "auto".into(),
            autostart: false,
            sound_open: String::new(),
            sound_close: String::new(),
        }
    }
}

impl Settings {
    /// Errors are catalog keys, ready to be translated.
    pub fn validate(mut self) -> Result<Self, &'static str> {
        if self.schema_version != 1 {
            return Err("config_version");
        }
        let mouse = self.shortcut.iter().any(|k| k.starts_with("BTN_"));
        if self.shortcut.len() > 8
            || self.shortcut.iter().any(|k| keys::codes(k).is_empty())
            || (mouse && self.shortcut.len() > 1)
        {
            return Err("shortcut_invalid");
        }
        keys::sort(&mut self.shortcut);
        if self.close_delay_ms > 5000 {
            return Err("delay_invalid");
        }
        if !(0.0..=1.0).contains(&self.volume) {
            return Err("volume_invalid");
        }
        if !LANGUAGES.iter().any(|(code, _)| *code == self.language)
            || self.applications.len() > 256
            || self.applications.iter().any(|a| a.value.is_empty())
        {
            return Err("config_invalid");
        }
        Ok(self)
    }

    /// `exe` is empty when Windows does not reveal the program.
    pub fn allows(&self, exe: &str) -> bool {
        self.scope == Scope::All || (!exe.is_empty() && self.applications.iter().any(|a| a.is(exe)))
    }

    pub fn ready(&self) -> bool {
        !self.shortcut.is_empty()
    }

    pub fn load() -> Result<Self, &'static str> {
        Self::load_from(&settings_path())
    }

    fn load_from(path: &Path) -> Result<Self, &'static str> {
        match fs::read(path) {
            Ok(data) => serde_json::from_slice::<Self>(&data)
                .map_err(|_| "config_invalid")?
                .validate(),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(_) => Err("config_invalid"),
        }
    }

    pub fn save(self) -> Result<Self, &'static str> {
        self.save_to(&settings_path())
    }

    fn save_to(self, path: &Path) -> Result<Self, &'static str> {
        let values = self.validate()?;
        if values.sound_enabled {
            for sound in [&values.sound_open, &values.sound_close] {
                if !sound.is_empty() && fs::File::open(sound).is_err() {
                    return Err("sound_missing");
                }
            }
        }
        atomic_json(path, &values).map_err(|_| "save_failed")?;
        Ok(values)
    }
}

fn folder(variable: &str) -> PathBuf {
    env::var_os(variable)
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir)
        .join("MicMute")
}

pub fn settings_path() -> PathBuf {
    env::var_os("MICMUTE_SETTINGS_FILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| folder("APPDATA").join("settings.json"))
}

pub fn baseline_path() -> PathBuf {
    folder("LOCALAPPDATA").join("streams-baseline.json")
}

/// A crash or power loss leaves either the old or the new file, never half of one.
pub fn atomic_json(path: &Path, data: &impl Serialize) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let result = (|| {
        let mut file = fs::File::create(&temp)?;
        serde_json::to_writer_pretty(&mut file, data)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        env::temp_dir().join(format!("micmute-{}-{name}.json", std::process::id()))
    }

    #[test]
    fn defaults_and_roundtrip() {
        let path = temp("roundtrip");
        let fresh = Settings::load_from(&path).unwrap();
        assert!(!fresh.ready() && !fresh.autostart && fresh.applications.is_empty());
        let values = Settings {
            shortcut: vec!["KEY_SPACE".into(), "CTRL".into()],
            close_delay_ms: 250,
            ..fresh
        };
        values.save_to(&path).unwrap();
        let loaded = Settings::load_from(&path).unwrap();
        fs::remove_file(&path).unwrap();
        assert_eq!(loaded.shortcut, ["CTRL", "KEY_SPACE"]);
        assert_eq!(loaded.close_delay_ms, 250);
    }

    #[test]
    fn bad_settings_do_not_replace_existing() {
        let path = temp("bad");
        Settings::default().save_to(&path).unwrap();
        let before = fs::read(&path).unwrap();
        let bad = [
            Settings { close_delay_ms: 5001, ..Default::default() },
            Settings { volume: 5.0, ..Default::default() },
            Settings { volume: f32::NAN, ..Default::default() },
            Settings { shortcut: vec!["KEY_NOPE".into()], ..Default::default() },
            Settings { shortcut: vec!["CTRL".into(), "BTN_SIDE".into()], ..Default::default() },
            Settings { language: "xx".into(), ..Default::default() },
            Settings { sound_open: "/does/not/exist.wav".into(), ..Default::default() },
        ];
        for values in bad {
            assert!(values.save_to(&path).is_err());
            assert_eq!(fs::read(&path).unwrap(), before);
        }
        fs::write(&path, "{broken").unwrap();
        assert_eq!(Settings::load_from(&path), Err("config_invalid"));
        fs::remove_file(&path).unwrap();
    }
}
