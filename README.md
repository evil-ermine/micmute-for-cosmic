# MicMute for COSMIC

Native push-to-talk for selected applications on COSMIC / Wayland.

## Features

- Control multiple applications with one shortcut, without muting the hardware microphone.
- Use a keyboard key, key combination or mouse button.
- Open the microphone instantly and configure a delay after releasing the shortcut.
- Customize opening/closing sounds, volume and sound previews.
- Access settings and microphone status from the panel indicator.
- Use native COSMIC controls with the system's glass/frosted theme, blur and scaling.
- Choose Portuguese, English, Spanish, French, German or Russian, or follow the system language.
- Enable optional session startup and preserve preferences between updates.

## Install

The initial package targets **Pop!_OS 26.04 with COSMIC, amd64**.

```sh
sudo apt install ./micmute-for-cosmic_0.1.0_amd64.deb
```

Open **MicMute for COSMIC**, select applications, capture a shortcut and save.
Global shortcuts require input-device access; see [setup instructions](docs/SETUP.md).

Selecting a browser controls all its microphone-using tabs. Stopping control restores each application's previous microphone state.

[Build and test](docs/DEVELOPMENT.md) · [Release notes](CHANGELOG.md) · [Validation](VALIDATION.md)

By [evil-ermine](https://github.com/evil-ermine). GPL-3.0-or-later.
Based on [Greg Boggs' ptt-mic](https://github.com/Greg-Boggs/ptt-mic); see [NOTICE](NOTICE).
