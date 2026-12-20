#!/usr/bin/python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Build a .deb without root. No user configuration is copied."""
import argparse
import re
import shutil
import subprocess
import tempfile
from pathlib import Path

ROOT=Path(__file__).resolve().parent.parent
import sys
sys.path.insert(0,str(ROOT))
from micmute_cosmic import __version__
parser=argparse.ArgumentParser()
parser.add_argument('--output',type=Path,default=ROOT/'dist')
parser.add_argument('--ui-binary',type=Path,default=ROOT/'native-ui/target/release/micmute-cosmic-settings')
args=parser.parse_args()
if not args.ui_binary.is_file():
    parser.error('Build the native window with scripts/build-native.sh first, or use --ui-binary.')
architecture=subprocess.check_output(['dpkg','--print-architecture'],text=True).strip()
elf_versions=subprocess.check_output(['readelf','--version-info',str(args.ui_binary)],text=True)
glibc_versions=re.findall(r'GLIBC_(\d+\.\d+)',elf_versions)
glibc_min=max(glibc_versions,key=lambda v:tuple(map(int,v.split('.'))))
args.output.mkdir(parents=True,exist_ok=True)
with tempfile.TemporaryDirectory(prefix='micmute-deb-') as temp:
    stage=Path(temp)
    lib=stage/'usr/lib/micmute-for-cosmic';lib.mkdir(parents=True)
    shutil.copytree(ROOT/'micmute_cosmic',lib/'micmute_cosmic',ignore=shutil.ignore_patterns('__pycache__','*.pyc'))
    shutil.copy2(ROOT/'launcher.py',lib)
    native=lib/'micmute-cosmic-settings'
    shutil.copy2(args.ui_binary,native)
    native.chmod(0o755)
    binary=stage/'usr/bin/micmute-for-cosmic';binary.parent.mkdir(parents=True)
    binary.write_text('#!/bin/sh\nexec /usr/bin/python3 /usr/lib/micmute-for-cosmic/launcher.py "$@"\n');binary.chmod(0o755)
    units=stage/'usr/lib/systemd/user';units.mkdir(parents=True)
    for file in (ROOT/'data').glob('*.service'):shutil.copy2(file,units)
    apps=stage/'usr/share/applications';apps.mkdir(parents=True)
    shutil.copy2(ROOT/'data/org.micmuteforcosmic.MicMute.desktop',apps)
    icons=stage/'usr/share/icons/hicolor/scalable/apps';icons.mkdir(parents=True)
    shutil.copy2(ROOT/'data/micmute-for-cosmic.svg',icons)
    doc=stage/'usr/share/doc/micmute-for-cosmic';doc.mkdir(parents=True)
    for filename in ('README.md','CHANGELOG.md','COPYING','NOTICE','RELEASE.md','VALIDATION.md'):
        if not (ROOT/filename).exists():
            continue
        shutil.copy2(ROOT/filename,doc)
    shutil.copytree(ROOT/'docs',doc/'docs')
    (doc/'copyright').write_text('Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/\nUpstream-Name: MicMute for COSMIC\n\nFiles: *\nCopyright: 2026 evil-ermine\n 2026 Greg Boggs (ptt-mic base design)\nLicense: GPL-3+\n See COPYING for the full license text.\n')
    control=stage/'DEBIAN';control.mkdir()
    (control/'control').write_text(f'''Package: micmute-for-cosmic
Version: {__version__}
Section: sound
Priority: optional
Architecture: {architecture}
Maintainer: evil-ermine <367231079+evil-ermine@users.noreply.github.com>
Homepage: https://github.com/evil-ermine/micmute-for-cosmic
Depends: libc6 (>= {glibc_min}), libgcc-s1, python3, python3-evdev, python3-dbus, python3-gi, pulseaudio-utils, pipewire-bin, sound-theme-freedesktop, libwayland-client0, libxkbcommon0, libfontconfig1, libfreetype6, libegl1, xdg-utils
Recommends: pipewire-pulse
Installed-Size: {sum(p.stat().st_size for p in (stage/'usr').rglob('*') if p.is_file())//1024+1}
Description: System-wide push-to-talk for COSMIC
 Mute all application capture streams by default and open only selected apps
 with Push-to-talk or Open mic toggle. Includes a panel indicator, native
 COSMIC settings, global shortcuts, release delay, sound cues and six languages.
''')
    # The app handles per-user migration at first launch, not as root in postinst.
    (control/'postinst').write_text('''#!/bin/sh
set -e
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database /usr/share/applications || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t /usr/share/icons/hicolor || true
fi
exit 0
''')
    (control/'prerm').write_text('''#!/bin/sh
set -e
# Stop active user-session instances before removing/upgrading the executable.
if command -v loginctl >/dev/null 2>&1 && command -v runuser >/dev/null 2>&1; then
    loginctl list-users --no-legend 2>/dev/null | while read -r uid account rest; do
        if [ -S "/run/user/$uid/bus" ]; then
            runuser -u "$account" -- env XDG_RUNTIME_DIR="/run/user/$uid" DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$uid/bus" \\
                /usr/bin/micmute-for-cosmic --quit-settings || true
            runuser -u "$account" -- env XDG_RUNTIME_DIR="/run/user/$uid" DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$uid/bus" \\
                systemctl --user stop micmute-for-cosmic.service micmute-for-cosmic-indicator.service || true
            if [ "$1" = "remove" ]; then
                runuser -u "$account" -- env XDG_RUNTIME_DIR="/run/user/$uid" DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$uid/bus" \\
                    systemctl --user disable micmute-for-cosmic.service micmute-for-cosmic-indicator.service || true
            fi
        fi
    done
fi
exit 0
''')
    for file in control.iterdir():
        if file.name!='control':file.chmod(0o755)
    # Normalize modes independent of the developer's umask.
    for path in stage.rglob('*'):
        if path.is_dir():path.chmod(0o755)
        elif path not in (binary,native) and path.parent!=control:path.chmod(0o644)
    target=args.output/f'micmute-for-cosmic_{__version__}_{architecture}.deb'
    subprocess.run(['dpkg-deb','--root-owner-group','--build',str(stage),str(target)],check=True)
    print(target)
