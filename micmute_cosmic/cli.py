# SPDX-License-Identifier: GPL-3.0-or-later
import argparse
import datetime
import json
import logging
import os
import shutil
import subprocess
from pathlib import Path
from . import __version__
from .config import DEFAULTS, config_path, save


def migrate():
    if config_path().exists():
        return False
    legacy_root = Path(os.environ.get('XDG_CONFIG_HOME', str(Path.home() / '.config')))
    legacy = legacy_root / 'ptt-mic/config'
    if not legacy.is_file():
        return False
    values = dict(DEFAULTS)
    parsed = {}
    for line in legacy.read_text().splitlines():
        if '=' in line and not line.lstrip().startswith('#'):
            key, value = line.split('=', 1)
            parsed[key.strip()] = value.strip()
    if parsed.get('key'):
        values['shortcut'] = [parsed['key']]
    # Import a Discord selection only from the legacy Discord-specific fork.
    # Generic ptt-mic installations must not inherit this account's old target.
    try:
        legacy_program = (Path.home() / '.local/bin/ptt-mic').read_text()
    except OSError:
        legacy_program = ''
    if ('binary.lower() == "discord"' in legacy_program or
            "binary.lower() == 'discord'" in legacy_program):
        values['applications'] = [dict(kind='binary', value='discord', name='Discord')]
    values['language'] = parsed.get('language', 'auto')
    enabled = subprocess.run(['systemctl', '--user', 'is-enabled', '--quiet', 'ptt-mic.service']).returncode == 0
    values['autostart'] = enabled
    for key in ('close_delay_ms', 'volume'):
        if key in parsed:
            values[key] = int(parsed[key]) if key.endswith('_ms') else float(parsed[key])
    for key in ('sound_open', 'sound_close'):
        if key in parsed:
            values[key] = parsed[key]
    if 'sound_enabled' in parsed:
        values['sound_enabled'] = parsed['sound_enabled'].lower() in ('true', '1', 'yes')
    from .config import validate
    validate(values)  # Never stop the old installation if migration cannot be validated.
    state = Path(os.environ.get('XDG_STATE_HOME', str(Path.home() / '.local/state')))
    stamp = datetime.datetime.now(datetime.timezone.utc).strftime('%Y%m%dT%H%M%S%fZ')
    backup = state / 'micmute-for-cosmic/backups' / stamp
    backup.mkdir(parents=True, mode=0o700)
    shutil.copy2(legacy, backup / 'config')
    for unit in ('ptt-mic.service', 'micmute-panel.service'):
        path = legacy_root / 'systemd/user' / unit
        if path.is_file():
            shutil.copy2(path, backup / unit)
        subprocess.run(['systemctl', '--user', 'disable', unit], capture_output=True)
        try:
            subprocess.run(['systemctl', '--user', 'stop', unit], timeout=8, capture_output=True)
        except subprocess.TimeoutExpired:
            # Handles the legacy exception-based SIGTERM handler getting swallowed.
            subprocess.run(['systemctl', '--user', 'kill', '--signal=SIGKILL', unit], capture_output=True, timeout=3)
            subprocess.run(['systemctl', '--user', 'stop', unit], capture_output=True, timeout=5)
    save(values)
    # Preserve the existing desktop script as a compatibility entry point, if present.
    for desktop in (Path.home() / 'Desktop',):
        script = desktop / 'Scripts/micmute.sh'
        if script.is_file() and 'ptt-mic.service' in script.read_text():
            shutil.copy2(script, backup / 'micmute.sh')
            script.write_text('#!/usr/bin/env bash\nset -euo pipefail\nsystemctl --user start micmute-for-cosmic.service micmute-for-cosmic-indicator.service\n')
            script.chmod(0o755)
    print('Legacy preferences migrated. Backup:', backup)
    return True


def main(argv=None):
    parser = argparse.ArgumentParser(prog='micmute-for-cosmic')
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument('--daemon', action='store_true')
    modes.add_argument('--indicator', action='store_true')
    modes.add_argument('--settings', action='store_true')
    modes.add_argument('--about', action='store_true')
    modes.add_argument('--test-sound', choices=('open', 'close'))
    modes.add_argument('--migrate', action='store_true')
    modes.add_argument('--diagnose', action='store_true')
    modes.add_argument('--ui-request', action='store_true')
    modes.add_argument('--quit-settings', action='store_true')
    parser.add_argument('--version', action='version', version='MicMute for COSMIC ' + __version__)
    args = parser.parse_args(argv)
    logging.basicConfig(level=logging.INFO, format='%(levelname)s: %(message)s')
    if args.quit_settings:
        from .services import close_settings
        close_settings(); return 0
    if args.ui_request:
        from .bridge import run
        return run()
    if args.migrate:
        migrate(); return 0
    if args.diagnose:
        from .input import DevicePool
        from .audio import listing, AudioError
        pool = DevicePool(); pool.refresh()
        data = dict(version=__version__, desktop=os.environ.get('XDG_CURRENT_DESKTOP'),
                    input_devices=len(pool.devices), input_denied=pool.denied)
        pool.close()
        try:
            data['capture_streams'] = len(listing('source-outputs'))
            data['audio_server'] = True
        except AudioError:
            data['audio_server'] = False
        print(json.dumps(data, indent=2)); return 0
    if args.daemon:
        from .engine import run
        run(); return 0
    if args.indicator:
        from .indicator import run
        run(); return 0
    from . import services
    try:
        migrated = migrate()
        from .config import load, ready
        try:
            values = load()
        except (ValueError, OSError):
            values = None  # The native window displays the invalid-file error.
        if values and (migrated or not services.active(services.INDICATOR)):
            services.autostart(values['autostart'])
            if values['autostart'] and ready(values):
                services.control('start', services.ENGINE)
        services.control('start', services.INDICATOR)
    except services.ServiceError:
        logging.warning('Indicator service unavailable; install the user services first')
    root = Path(__file__).resolve().parent.parent
    native = root / 'micmute-cosmic-settings'
    if not native.is_file():
        native = root / 'native-ui/target/release/micmute-cosmic-settings'
    if not native.is_file():
        logging.error('Native COSMIC window is missing. Build it with scripts/build-native.sh and reinstall.')
        return 1
    os.environ['MICMUTE_LAUNCHER'] = str(root / 'launcher.py')
    options = ['--about'] if args.about else ['--test-sound', args.test_sound] if args.test_sound else ['--settings']
    os.execv(str(native), [str(native), *options])
