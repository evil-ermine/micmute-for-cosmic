#!/usr/bin/python3
# SPDX-License-Identifier: GPL-3.0-or-later
import os
import shutil
import subprocess
from pathlib import Path

prefix = Path.home() / '.local'
config = Path(os.environ.get('XDG_CONFIG_HOME', str(Path.home() / '.config')))
launcher = prefix / 'bin/micmute-for-cosmic'
if launcher.exists():
    subprocess.run([str(launcher), '--quit-settings'], check=False, timeout=5)
for name in ('micmute-for-cosmic.service', 'micmute-for-cosmic-indicator.service'):
    subprocess.run(['systemctl', '--user', 'disable', '--now', name], check=False)
    (config / 'systemd/user' / name).unlink(missing_ok=True)
shutil.rmtree(prefix / 'lib/micmute-for-cosmic', ignore_errors=True)
for path in ('bin/micmute-for-cosmic', 'share/applications/org.micmuteforcosmic.MicMute.desktop', 'share/icons/hicolor/scalable/apps/micmute-for-cosmic.svg'):
    (prefix / path).unlink(missing_ok=True)
subprocess.run(['systemctl', '--user', 'daemon-reload'], check=False)
print('Removed. Preferences and migration backups were kept. Input-group membership was not changed.')
