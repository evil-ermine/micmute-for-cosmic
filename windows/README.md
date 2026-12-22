# MicMute for Windows

System-wide push-to-talk for Windows 10 and 11 (64-bit). It brings
[MicMute for COSMIC](../README.md) to Windows as one portable `.exe`.

## Features

- Every app starts muted; one global shortcut opens the microphone for all of them.
- Apps that start recording later, and microphones plugged in later, are muted too.
- **Push-to-talk** (hold) with a release delay, or **Open mic** (press to open, press again to close).
- A keyboard key, a key combination or a mouse button as the shortcut.
- Built-in sound cues, or your own WAV, MP3, OGG or FLAC files.
- Notification-area icon with the microphone state and a menu.
- Light and dark themes that follow Windows, with its accent colour.
- Portuguese, English, Spanish, French, German and Russian.

## Use

Run `MicMute.exe`, capture a shortcut and save. Keep the file in a
permanent folder before turning on **Start with the session**, which stores its path.

Closing the window leaves MicMute in the notification area. **Quit** in the icon's
menu stops it and restores the earlier state of each microphone.

The program is not signed, so SmartScreen may warn on the first run.

## How it works

MicMute uses the mute control that Windows has for each recording device. It uses no
driver and no keyboard hook: it only checks whether the keys of your shortcut are pressed.

- **There is no per-app selection as in the COSMIC version.** Windows shares one mute state
  between all apps that record from a microphone: muting one app's session mutes the others.
- Every recording device is muted, including line-in and virtual cables.
- If MicMute is ended by force while the microphone is closed, the microphone stays muted.
  Open MicMute again, or unmute it in the Windows sound settings.
- Some apps notice that the microphone is muted in Windows and show a warning.
- If the shortcut does not work while a program running as administrator is focused, run
  MicMute as administrator too.

Settings are in `%APPDATA%\MicMute\settings.json`. Command-line options: `--background`,
`--settings`, `--start`, `--stop`, `--quit` and `--diagnose` (redirect its output to read it).

## Build and test

```powershell
cd windows
cargo test
cargo build --release
```

The Windows workflow also renders each settings page and runs
`scripts/integration-audio.ps1`, which records a test tone from several programs over a
virtual audio cable to check when the microphone is muted and open.

By [evil-ermine](https://github.com/evil-ermine). GPL-3.0-or-later. The push-to-talk
design is derived from [Greg Boggs' ptt-mic](https://github.com/Greg-Boggs/ptt-mic);
see [NOTICE](../NOTICE).
