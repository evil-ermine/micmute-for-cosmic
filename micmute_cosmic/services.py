# SPDX-License-Identifier: GPL-3.0-or-later
import json
import subprocess
import sys
from pathlib import Path
from .config import runtime_dir

ENGINE = 'micmute-for-cosmic.service'
INDICATOR = 'micmute-for-cosmic-indicator.service'

class ServiceError(Exception):
    pass

def control(action, *units):
    try:
        result = subprocess.run(['systemctl', '--user', action, *units], capture_output=True, text=True, timeout=10)
        if result.returncode:
            raise ServiceError(result.stderr.strip())
    except (OSError, subprocess.TimeoutExpired) as error:
        raise ServiceError(str(error)) from error

def active(unit=ENGINE):
    try:
        return subprocess.run(['systemctl', '--user', 'is-active', '--quiet', unit],
                              timeout=1).returncode == 0
    except (OSError, subprocess.TimeoutExpired):
        return False

def autostart(enabled):
    control('enable' if enabled else 'disable', ENGINE, INDICATOR)

def state():
    try:
        return json.loads((runtime_dir() / 'state.json').read_text())
    except (OSError, ValueError):
        return {'state': 'stopped', 'error': None, 'streams': 0}

def launch(*args):
    path = Path(__file__).resolve().parent.parent / 'launcher.py'
    return subprocess.Popen(['/usr/bin/python3', str(path), *args])

def close_settings():
    import dbus
    from . import APP_ID
    try:
        bus = dbus.SessionBus()
        if bus.name_has_owner(APP_ID):
            interface = dbus.Interface(bus.get_object(APP_ID, '/' + APP_ID.replace('.', '/')),
                                       'org.freedesktop.Application')
            interface.ActivateAction('quit', dbus.Array([], signature='v'),
                                     dbus.Dictionary({}, signature='sv'), timeout=2)
    except dbus.DBusException:
        pass
