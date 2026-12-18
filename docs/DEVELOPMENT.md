# Development

The native window uses Rust/libcosmic. Python handles the global shortcut, all application capture streams with a selected-app allowlist, session indicator and preferences. The UI communicates with the backend through a local JSON subprocess bridge.

Build dependencies include Rust/Cargo, Python 3, evdev, DBus/PyGObject and the Wayland, xkbcommon, fontconfig, freetype and EGL development packages. The exact libcosmic source revision and Rust dependencies are pinned in native-ui/Cargo.lock.

```sh
/usr/bin/python3 -m unittest discover -s tests -v
./scripts/build-native.sh
/usr/bin/python3 scripts/build-deb.py
```

The build remaps the developer home/workspace in release source locations. To use a custom Cargo target directory, pass its resulting native binary to `scripts/build-deb.py --ui-binary /path/to/micmute-cosmic-settings`.

For a user-level development installation:

```sh
/usr/bin/python3 scripts/install-user.py
~/.local/bin/micmute-for-cosmic
```

The installer also accepts `--ui-binary`. Uninstall with `scripts/uninstall-user.py`; preferences and migration backups are preserved.

Optional live checks require an audio session and uinput access:

```sh
/usr/bin/python3 tests/integration_audio.py
/usr/bin/python3 tests/integration_capture.py
/usr/bin/python3 tests/integration_system.py
```

The audio test uses silent virtual streams and does not record the hardware microphone. None of the integration tests save the user's preferences. Native layout export can use `MICMUTE_UI_SNAPSHOT`, `MICMUTE_UI_SNAPSHOT_EXIT` and `MICMUTE_UI_PAGE`; `MICMUTE_SETTINGS_FILE` isolates app preferences without changing the desktop theme.

See [VALIDATION.md](../VALIDATION.md) for the checks actually performed and [RELEASE.md](../RELEASE.md) before publishing.
