# Release 0.1.0 preview

MicMute for COSMIC source is published at [evil-ermine/micmute-for-cosmic](https://github.com/evil-ermine/micmute-for-cosmic). The [0.1.0 pre-release](https://github.com/evil-ermine/micmute-for-cosmic/releases/tag/v0.1.0) includes the amd64 Debian package, matching source archive and SHA-256 checksums. Clean-system validation remains pending.

## Scope

The first target is Pop!_OS 26.04 LTS / COSMIC Wayland with the PulseAudio interface of PipeWire. The native Rust/libcosmic window follows COSMIC’s glass/frosted and theme preferences. The backend remains Python; the `.deb` is architecture-specific because it includes the native window binary.

The source includes a GPL-3.0-or-later license, upstream attribution, a changelog, unit tests, a live opt-in integration test and a GitHub Actions workflow for tests and `.deb` artifacts. The project is maintained by evil-ermine at https://github.com/evil-ermine/micmute-for-cosmic; package and commit attribution use the GitHub noreply identity. No user-specific path or device mapping is part of the distributed source.

## Validation record

- Core suite: all-app default mute, selected-app opening, stream baseline persistence, Open mic toggle, shortcut combinations, cross-device input state, release delay, repeated presses, reset behavior, selected-stream control, restoration, stream-index reuse, Flatpak identity, clean-install defaults, validation and complete translation catalogs.
- Live audio integration: two selected silent capture streams and an initially unmuted, unselected third stream forced muted; cross-device Ctrl + F23; delay and cancellation; deselection; bounded SIGTERM shutdown and restoration. The hardware microphone is not recorded by this test.
- UI: the initial GTK prototype was replaced with native libcosmic after the visual review. Native startup confirmed frosted_windows=true, theme transparency and Wayland background-effect blur-region requests. Final native layout and bridge checks are recorded in VALIDATION.md.
- Additional installation/indicator/package results are recorded in VALIDATION.md at delivery.

These checks are distinct from a clean OS installation. A root-level `apt install`/remove cycle and multiple physical display scaling configurations need testing in a disposable system before calling the release broadly validated. Source extraction and a per-user installation can be tested without administrator access.

## Reproduce

```sh
/usr/bin/python3 -m unittest discover -s tests -v
/usr/bin/python3 tests/integration_audio.py
./scripts/build-native.sh
/usr/bin/python3 scripts/build-deb.py
```

The live integration test requires a desktop audio server and uinput permissions. CI runs the deterministic core suite and builds the package; it does not pretend to validate a COSMIC session on GitHub's Ubuntu runner.

## Before a stable release

1. Review the version and release contents for evil-ermine/micmute-for-cosmic.
2. Run the clean-OS install, permission onboarding, update and remove checks in a disposable COSMIC installation. Review the documented compatibility limits.
3. Review screenshots and translated text. Add any human translation corrections to the JSON catalogs.
4. Build from the reviewed commit, publish the source and `.deb` together, and include checksums and CHANGELOG.md notes.
5. Declare the versions actually tested. Do not advertise global hardware muting, per-site browser control or preventive blocking of a stream's first sample.

## User-install rollback

Stop the new services, uninstall the development user install with `scripts/uninstall-user.py`, then restore the saved legacy config and units from `$XDG_STATE_HOME/micmute-for-cosmic/backups`. If the old launcher script was migrated, restore its backup as well. Re-enable the legacy services only after the new daemon has stopped. Migration keeps the old executables and external Input Remapper configuration intact.
