# Validation record — 0.1.0

## Environment and scope

The application was run in the existing Pop!_OS 26.04 LTS / COSMIC Wayland session with PipeWire's PulseAudio interface. The native window is Rust/libcosmic, pinned by Cargo.lock. The microphone service, indicator, settings persistence and migration use Python.

The local release ELF targets amd64 and requires glibc 2.43. The package declares its actual ELF glibc requirement. It must not be described as supporting older Pop!_OS releases without a separate build and validation.

## Passed checks

- **29 deterministic tests:** chord completion/release, mixed input devices, modifier normalization, mouse buttons, delay/cancellation/reset, app-specific capture control, restoration, stream-index reuse, Flatpak matching, configuration defaults/validation, all six complete translation catalogs, native JSON bridge, isolated install/upgrade/remove and legacy migration.
- **Default application mute:** selected and unselected capture streams start muted. The shortcut opens only selected apps; an empty selection keeps every app muted. Deterministic checks also cover unknown app identities, new unselected apps, deselection while open, baseline recovery after restart, and discarding both older scope preferences. Hardware-source control remains only for recovery of old versions' saved baselines; it is not a selectable mode.
- **Open mic live audio:** silent virtual capture streams verified first-press opening of selected apps, release staying open, next-press closing, unselected/new apps staying muted, live deselection, empty selection, and restoration after simulated restart. No physical microphone was recorded.
- **Push-to-talk live audio:** synthetic Ctrl + F23 from separate devices controlled two silent selected capture streams while an initially unmuted third app was forced muted. A 200 ms release delay, repress cancellation, deselection and SIGTERM restoration passed. Stopping restored the unselected app too.
- **Live shortcut bridge:** capture returned Ctrl + F23, cancellation released the guard, and neither action saved preferences. The device scan was corrected to avoid delays caused by opening and closing unrelated evdev nodes.
- **Native COSMIC:** the actual window opened on Wayland. Audit output reported `frosted_windows=true` and the system theme's background alpha; protocol tracing showed `ext_background_effect_surface_v1.set_blur_region`. The window process did not load GTK.
- **Instance and panel:** repeated launches and the status-area Settings action reused the native application instance. The panel exposed Settings, Stop control, Restart, Test, About and Quit in the chosen language.
- **Service lifecycle:** installed user-service restarts completed in under 0.2 seconds in the observed checks. The old services were disabled, and migration backed up the previous configuration.
- **Native layouts:** all six languages and all five settings pages were covered across view exports. A Russian layout was additionally exercised with the application scale override set to 1.5. The system theme was retained by isolating only the app's preferences. The initial GTK prototype and its earlier theme tests are not counted as native-window validation.
- **Distribution privacy:** the release is compiled with source-path remapping. No developer home path remains in its ELF. The source/package do not ship the personal keyboard/Input Remapper preset, selected programs, user home or preferences.

The first multi-process layout-export run ended early without a diagnostic for one locale; targeted reruns completed. Later exports cover the native window; after removing the scope selector, its application page was exported again to verify the selected-app-only layout. Exported renderer images contain the app's own surfaces, not the compositor's blurred wallpaper; the actual blur protocol was checked separately.

## Package checks

The .deb is built without root, extracted for inspection, and its package metadata, executable modes, desktop entry, user units and maintainer-script syntax are checked. Its extracted launcher and native binary are exercised without installing the package as root. The source bundle and .deb are accompanied by SHA-256 checksums.

An isolated-account install test uses a session-manager stub. It verifies clean defaults, migration, backup, upgrade persistence and file removal, but is not a substitute for a clean COSMIC operating system.

## Remaining release validation

Administrator access is unavailable in this execution environment, so a real `apt install`/upgrade/remove cycle was not performed. Run that lifecycle and first-use input-permission setup in a disposable clean COSMIC system before a stable release. The existing account already has input access; the new-account permission path was checked in code and messages, not by changing this account's groups.

The current desktop's enabled frosted theme was tested. Separate physical-monitor scale changes, a full native light-theme switch, and manual file selection through the portal remain release-review checks. The native chooser uses libcosmic's XDG file-chooser integration and compiles against the pinned API.

The source and the 0.1.0 preview package are published on GitHub. The pre-release label reflects the remaining clean-system and manual desktop checks. The repository and author are evil-ermine/micmute-for-cosmic and evil-ermine; attribution uses the verified GitHub account’s noreply identity. See RELEASE.md.
