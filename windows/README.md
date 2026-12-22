# MicMute for Windows

System-wide push-to-talk for Windows 10 and 11 (64-bit). It has the features of
[MicMute for COSMIC](../README.md), written again for Windows as one portable `.exe`.

## Features

- Every app starts muted; one global shortcut opens the microphone.
- **Selected apps** opens only the apps you choose. **All apps** opens every app, including those that start recording later.
- **Push-to-talk** (hold) with a release delay, or **Open mic** (press to open, press again to close).
- A keyboard key, a key combination or a mouse button as the shortcut.
- Built-in sound cues, or your own WAV, MP3, OGG or FLAC files.
- Notification-area icon with the microphone state and a menu.
- Light and dark themes that follow Windows, with its accent colour.
- Portuguese, English, Spanish, French, German and Russian.

## Use

Run `MicMute.exe`, capture a shortcut, choose the apps and save. Keep the file in a
permanent folder before turning on **Start with the session**, which stores its path.

Closing the window leaves MicMute in the notification area. **Quit** in the icon's
menu stops it and restores the earlier microphone state of each app.

The program is not signed, so SmartScreen may warn on the first run.

## How it works

MicMute mutes each app's own capture session in Windows, never the microphone itself.
It uses no driver and no keyboard hook: it only checks whether the keys of your
shortcut are pressed.

- Windows remembers an app's mute state after the app closes. If an app was closed while
  muted, MicMute restores it when the app next uses the microphone and MicMute is
  running, even with control stopped. If MicMute never runs again, unmute that app in a
  mixer that lists recording apps.
- Apps that take the microphone in exclusive mode or through ASIO bypass these sessions
  and cannot be controlled.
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
virtual audio cable to check that each one is muted and opened as expected.

By [evil-ermine](https://github.com/evil-ermine). GPL-3.0-or-later. The push-to-talk
design is derived from [Greg Boggs' ptt-mic](https://github.com/Greg-Boggs/ptt-mic);
see [NOTICE](../NOTICE).
