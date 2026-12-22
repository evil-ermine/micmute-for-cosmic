# MicMute for COSMIC

A system-wide push-to-talk system for COSMIC / Wayland, with native COSMIC settings.

Using Windows? Get [MicMute for Windows](https://github.com/evil-ermine/micmute-for-windows).

## Features

- Start with every app muted, then use one global shortcut to speak in selected apps.
- Choose **Push-to-talk** (hold to speak) or **Open mic** (press to open, press again to close).
- Keep unselected apps muted, including apps that start recording later.
- Use a keyboard key, key combination or mouse button.
- Open the microphone instantly and configure a release delay in Push-to-talk mode.
- Customize opening/closing sounds, volume and sound previews.
- Access settings and microphone status from the panel indicator.
- Use native COSMIC controls with the system's glass/frosted theme, blur and scaling.
- Choose Portuguese, English, Spanish, French, German or Russian, or follow the system language.
- Enable optional session startup and preserve preferences between updates.

## Screenshots

Running on COSMIC with native libcosmic controls and the desktop's frosted-glass theme.

| Selected applications | Release delay |
| --- | --- |
| [![Selected applications with the COSMIC frosted-glass theme](docs/screenshots/applications.png)](docs/screenshots/applications.png) | [![Release delay settings](docs/screenshots/release-delay.png)](docs/screenshots/release-delay.png) |
| Sound settings | Language and session startup |
| [![Sound settings](docs/screenshots/sound.png)](docs/screenshots/sound.png) | [![Language and session startup settings](docs/screenshots/language.png)](docs/screenshots/language.png) |

## Install

[Download the .deb](https://github.com/evil-ermine/micmute-for-cosmic/releases/download/v0.1.0/micmute-for-cosmic_0.1.0_amd64.deb) · [Release notes and checksums](https://github.com/evil-ermine/micmute-for-cosmic/releases/tag/v0.1.0)

The initial preview targets **Pop!_OS 26.04 with COSMIC, amd64**.

```sh
sudo apt install ./micmute-for-cosmic_0.1.0_amd64.deb
```

Open **MicMute for COSMIC**, select your apps, capture a shortcut and save. All apps start muted.
Global shortcuts require input-device access; see [setup instructions](docs/SETUP.md).

Open mic also starts muted. Stopping control restores the previous mute states. Selecting a browser includes all its microphone-using tabs.

[Build and test](docs/DEVELOPMENT.md) · [Release notes](CHANGELOG.md) · [Validation](VALIDATION.md)

By [evil-ermine](https://github.com/evil-ermine). GPL-3.0-or-later.
Based on [Greg Boggs' ptt-mic](https://github.com/Greg-Boggs/ptt-mic); see [NOTICE](NOTICE).
