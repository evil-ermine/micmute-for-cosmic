#!/usr/bin/python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Install for the current account, without root or changing input permissions."""
import os
import argparse
import shlex
import shutil
import subprocess
from pathlib import Path

source = Path(__file__).resolve().parent.parent
parser = argparse.ArgumentParser()
parser.add_argument('--ui-binary', type=Path, default=source / 'native-ui/target/release/micmute-cosmic-settings')
args = parser.parse_args()
if not args.ui_binary.is_file():
    parser.error('Build the native window with scripts/build-native.sh, or pass --ui-binary.')
prefix = Path.home() / '.local'
root = prefix / 'lib/micmute-for-cosmic'
root.mkdir(parents=True, exist_ok=True)
if (root / 'micmute_cosmic').exists():
    shutil.rmtree(root / 'micmute_cosmic')
shutil.copytree(source / 'micmute_cosmic', root / 'micmute_cosmic', dirs_exist_ok=True,
                ignore=shutil.ignore_patterns('__pycache__', '*.pyc'))
shutil.copy2(source / 'launcher.py', root / 'launcher.py')
shutil.copy2(args.ui_binary, root / '.micmute-cosmic-settings.new')
(root / '.micmute-cosmic-settings.new').chmod(0o755)
os.replace(root / '.micmute-cosmic-settings.new', root / 'micmute-cosmic-settings')
shutil.copytree(source / 'docs', root / 'docs', dirs_exist_ok=True)
for item in ('README.md', 'COPYING', 'NOTICE', 'CHANGELOG.md', 'RELEASE.md', 'VALIDATION.md'):
    if (source / item).exists():
        shutil.copy2(source / item, root / item)
launch = prefix / 'bin/micmute-for-cosmic'
launch.parent.mkdir(parents=True, exist_ok=True)
launch.write_text('#!/bin/sh\nexec /usr/bin/python3 ' + shlex.quote(str(root / 'launcher.py')) + ' "$@"\n')
launch.chmod(0o755)
config = Path(os.environ.get('XDG_CONFIG_HOME', str(Path.home() / '.config')))
units = config / 'systemd/user'
units.mkdir(parents=True, exist_ok=True)
for filename in ('micmute-for-cosmic.service', 'micmute-for-cosmic-indicator.service'):
    content = (source / 'data' / filename).read_text().replace('/usr/bin/micmute-for-cosmic', '"' + str(launch).replace('%', '%%').replace('"', '\\"') + '"')
    (units / filename).write_text(content)
apps = prefix / 'share/applications'
apps.mkdir(parents=True, exist_ok=True)
desktop = (source / 'data/org.micmuteforcosmic.MicMute.desktop').read_text()
desktop = desktop.replace('Exec=micmute-for-cosmic', 'Exec="' + str(launch).replace('"', '\\"') + '"')
(apps / 'org.micmuteforcosmic.MicMute.desktop').write_text(desktop)
icons = prefix / 'share/icons/hicolor/scalable/apps'
icons.mkdir(parents=True, exist_ok=True)
shutil.copy2(source / 'data/micmute-for-cosmic.svg', icons)
subprocess.run(['systemctl', '--user', 'daemon-reload'], check=True)
subprocess.run([str(launch), '--migrate'], check=True)
import sys
sys.path.insert(0, str(root))
from micmute_cosmic.config import load
from micmute_cosmic.services import autostart, control, ENGINE, INDICATOR
values = load()
autostart(values['autostart'])
if values['autostart']:
    control('restart', ENGINE, INDICATOR)
subprocess.run(['update-desktop-database', str(apps)], check=False)
print('Installed MicMute for COSMIC. Open it from the application menu.')
