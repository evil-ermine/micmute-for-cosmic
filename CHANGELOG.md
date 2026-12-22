# Changelog

## Unreleased

- Add a Windows version in `windows/`. Its shortcut controls the microphone for all apps.

## 0.1.0

- Mute every application capture stream at startup; only selected apps may open with the global shortcut.
- Choose Push-to-talk or Open mic toggle mode; both start closed.
- Remove the scope selector; mute unselected/new apps and preserve stream baselines across restarts.
- Configure keyboard combinations or one mouse button, with release delay.
- Restore each capture stream's earlier mute state when control is removed.
- Add a COSMIC status-area menu and native libcosmic settings on Wayland.
- Configure audio cues, volume and separate open/close files, with preview.
- Add Portuguese (Brazil), English, Spanish, French, German and Russian.
- Follow the desktop language and theme on clean installations.
- Add explicit first-use setup, optional session startup and legacy migration.
- Prepare a Debian package, source distribution, tests and GitHub workflow.
