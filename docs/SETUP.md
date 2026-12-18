# MicMute for COSMIC

System-wide microphone control with a panel indicator and native settings for COSMIC on Wayland. Both voice modes start muted: Push-to-talk opens while the shortcut is held; Open mic toggles open/closed on successive shortcut presses.

While control is running, every application capture stream on the PipeWire/PulseAudio server is muted by default. The global shortcut opens only the selected applications; unselected applications remain muted in both voice modes. An empty selection keeps all applications muted. Hardware microphone sources and speaker output are not toggled. If a hardware source is separately muted in the system settings, it must be enabled there before selected applications can receive audio. Selecting a browser includes its microphone-using tabs, not individual websites.

## Install

The first release targets Pop!_OS 26.04 LTS with COSMIC and PipeWire's PulseAudio interface. Other distributions and desktop versions need validation.

Download the `.deb`, open a terminal in its folder, and run:

```sh
sudo apt install ./micmute-for-cosmic_0.1.0_amd64.deb
```

Then open **MicMute for COSMIC** in the application menu. The installer does not activate microphone control until a shortcut has been configured. Session startup is off for a new account.

On first use:

1. Under **Selected applications**, mark the applications allowed to open with the shortcut. Open an application and use **Refresh** if it is missing. Saved applications remain available when closed. Flatpak applications with known IDs can be listed before they record audio; native applications may need to connect to the audio server first. **Add program** accepts an exact executable name for applications that cannot be detected automatically.
2. Use **Capture shortcut**, press a key or keyboard combination, and release every key. One mouse button is also supported. Escape cancels capture. Review the result before saving.
3. Set the release delay and sound cues, then **Save**. All application capture streams start muted once control starts. Only the selected applications can open; with no applications selected, all stay muted. Choose Push-to-talk or Open mic in the shortcut page.
4. In your calling application, select **Voice Activity** rather than its own push-to-talk mode, and adjust its sensitivity as needed.

Use the microphone icon in COSMIC's status area to open settings, stop/restart control, test the sound or quit. Stopping restores each controlled stream's original mute state. **Start with the session** is optional.

### Input permissions on Wayland

This release reads keyboard/mouse events with evdev to detect the shortcut while other windows have focus. Your account must have access to the corresponding `/dev/input/event*` devices. It never runs the app as root or changes those devices to mode `0666`.

On Pop!_OS, if first use reports missing input permissions:

```sh
sudo usermod -aG input "$USER"
```

Sign out and sign back in, then reopen the app. The `input` group grants access to input devices beyond this app; the program reads shortcut events locally and does not record typed text or send input data anywhere. Membership is not silently added by the package and is not removed on uninstall, since other programs may rely on it.

## Preferences

| Setting | Clean installation |
| --- | --- |
| Voice mode | Push-to-talk; Open mic is optional |
| Shortcut | Unset until captured |
| Applications | None selected; all apps stay muted until selected and opened with the shortcut |
| Release delay | 0 ms; configurable from 0 to 5000 ms |
| Sound | Enabled, freedesktop cues, 40% volume |
| Language | Automatic, based on the desktop session; English fallback |
| Session startup | Off |
| Appearance | Desktop theme, icons, font and scale |

Languages: Português (Brasil), English, Español, Français, Deutsch, Русский. Translations apply to settings, the indicator menu, status text and errors; application and file names remain unchanged.

Keyboard combinations work in either press order, with Ctrl/Alt/Shift/Super accepted from either side. In Push-to-talk, releasing any component starts the close delay. Completing the shortcut again cancels a pending close without playing a second opening cue. In Open mic, a completed shortcut toggles the microphone once, releasing it does not close the mic, and the next completed press closes it immediately. Key repeats do not toggle repeatedly; release delay is not used in Open mic. Extra keys do not interrupt an otherwise complete shortcut. The focused application also receives these keys. Combinations of keyboard and mouse are not included in version 0.1.0.

Sounds are played on actual state transitions. Testing a sound does not change the microphone state. Missing or unplayable files produce an error in the preview. Muting and preview use the system audio tools, so supported formats depend on `pw-play`.

The settings window is a native Rust/libcosmic application. It uses COSMIC navigation, controls and file-selection portal, and follows the system’s glass/frosted, transparency, blur, colors, fonts and scale preferences. It does not ship a separate GTK theme or force transparency when the system disables it.

## Migration from ptt-mic

At first launch, if the new settings file does not exist, an existing `~/.config/ptt-mic/config` is migrated. The old key (including F24), sound/delay choices and enabled session startup are preserved. A Discord selection is imported only from the Discord-specific legacy fork; generic legacy installs do not receive that target. Explicit language preferences are kept; otherwise language follows the system. Push-to-talk is the default; the saved application selection is preserved. Older MicMute scope preferences are discarded, with selected-application control now the only behavior. The old services are stopped and disabled to prevent competing control. Backups of the legacy config and user units are stored under `$XDG_STATE_HOME/micmute-for-cosmic/backups` (normally `~/.local/state`). Existing external Input Remapper presets are left in place and are not shipped to other users.

A recognized legacy `Desktop/Scripts/micmute.sh` launcher is backed up and redirected to the new services. Legacy files are kept, so rollback can be performed from the backup. New installs contain no personal key remapping, device IDs, user paths or selected applications.

Settings are stored in `$XDG_CONFIG_HOME/micmute-for-cosmic/settings.json`, normally `~/.config/micmute-for-cosmic/settings.json`. Saving settings closes the current push-to-talk state and requires a new shortcut press before opening again.

## Troubleshooting

- **No tray icon:** enable COSMIC's Status Area panel applet. Settings remain accessible from the application menu.
- **No keyboard response:** check input-device permissions, capture the shortcut again and verify any external remapping is active. The daemon redetects devices after hotplug.
- **Microphone not controlled:** control requires capture streams on the PulseAudio-compatible server. Direct ALSA or unrelated capture paths are not covered. Check the program selection and whether its executable/app ID matches. Some wrappers/helpers require a separately detected entry.
- **Browser calls:** selection affects all microphone-using tabs in the browser.
- **New capture stream:** all new application capture streams are checked approximately every 200 ms, plus command execution time. This does not guarantee preventive blocking of the first samples from a newly connected input or newly created capture stream.
- **No audio server:** start a normal desktop session with PipeWire/PulseAudio support.
- **Invalid settings file:** the UI refuses to overwrite invalid or unsupported settings. Restore a backup, or move the invalid file aside before launching again.

```sh
micmute-for-cosmic --diagnose
journalctl --user -u micmute-for-cosmic -u micmute-for-cosmic-indicator
```

## Update and remove

Install a newer `.deb` with `sudo apt install ./package.deb`. Preferences are kept. Reopen the app after a package upgrade to restart the updated session components.

```sh
sudo apt remove micmute-for-cosmic
```

The removal script requests that active session services stop and restore stream state. Preferences and migration backups remain. To delete preferences separately, remove only `~/.config/micmute-for-cosmic` after stopping the app. The package does not modify unrelated input permissions or remapping profiles.

If a development user installation was previously used, remove it before switching to the system package so `~/.local/bin` and user units do not shadow the package:

```sh
python3 scripts/uninstall-user.py
```

## Develop and build

System dependencies: Python 3, python3-evdev, python3-dbus, python3-gi, pulseaudio-utils, pipewire-bin and sound-theme-freedesktop. No Python package download is required. Building the native window requires Rust (at least the version required by the pinned libcosmic revision), Cargo and the standard Wayland/xkbcommon/fontconfig/freetype development packages.

```sh
/usr/bin/python3 -m unittest discover -s tests -v
./scripts/build-native.sh
/usr/bin/python3 scripts/build-deb.py
```

For a development install in the current account:

```sh
/usr/bin/python3 scripts/install-user.py
~/.local/bin/micmute-for-cosmic
```

The optional live integration test uses temporary silent audio streams and synthetic input devices. It needs a working PulseAudio interface and `/dev/uinput` access. It does not record the hardware microphone:

```sh
/usr/bin/python3 tests/integration_audio.py
```

See [RELEASE.md](../RELEASE.md) for the release checklist and validation limits. The repository and artifacts are prepared locally; no GitHub repository is published by the build scripts.

## License and credits

GPL-3.0-or-later. Derived from [Greg Boggs' ptt-mic](https://github.com/Greg-Boggs/ptt-mic). See [COPYING](../COPYING) and [NOTICE](../NOTICE). MicMute for COSMIC is an independent project and does not claim affiliation with System76, COSMIC or Discord.
