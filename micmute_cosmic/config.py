# SPDX-License-Identifier: GPL-3.0-or-later
import copy
import json
import os
import tempfile
from pathlib import Path
from evdev import ecodes

NAME = 'micmute-for-cosmic'
LANGUAGES = ('auto', 'pt_BR', 'en', 'es', 'fr', 'de', 'ru')
SOUNDS = Path('/usr/share/sounds/freedesktop/stereo')
DEFAULTS = dict(schema_version=1, mode='system', activation='hold', shortcut=[], applications=[], close_delay_ms=0,
                sound_enabled=True, volume=0.4, language='auto', autostart=False,
                sound_open=str(SOUNDS / 'device-added.oga'),
                sound_close=str(SOUNDS / 'device-removed.oga'))
MODIFIERS = {'KEY_LEFTCTRL': 'CTRL', 'KEY_RIGHTCTRL': 'CTRL',
             'KEY_LEFTSHIFT': 'SHIFT', 'KEY_RIGHTSHIFT': 'SHIFT',
             'KEY_LEFTALT': 'ALT', 'KEY_RIGHTALT': 'ALT',
             'KEY_LEFTMETA': 'SUPER', 'KEY_RIGHTMETA': 'SUPER'}
ORDER = ['CTRL', 'ALT', 'SHIFT', 'SUPER']

def config_path():
    if os.environ.get('MICMUTE_SETTINGS_FILE'):
        return Path(os.environ['MICMUTE_SETTINGS_FILE'])
    return Path(os.environ.get('XDG_CONFIG_HOME', str(Path.home() / '.config'))) / NAME / 'settings.json'

def runtime_dir():
    path = Path(os.environ.get('XDG_RUNTIME_DIR', f'/run/user/{os.getuid()}')) / NAME
    path.mkdir(mode=0o700, parents=True, exist_ok=True)
    return path

def normalize(token):
    return MODIFIERS.get(token, token)

def sort_shortcut(tokens):
    return sorted(set(map(normalize, tokens)), key=lambda t: (ORDER.index(t) if t in ORDER else 9, t))

def key_token(code):
    name = ecodes.KEY.get(code) or ecodes.BTN.get(code)
    if isinstance(name, (list, tuple)):
        name = name[0]
    return normalize(name) if name else None

def shortcut_label(tokens):
    labels = {'CTRL': 'Ctrl', 'SHIFT': 'Shift', 'ALT': 'Alt', 'SUPER': 'Super',
              'KEY_SPACE': 'Space', 'BTN_LEFT': 'Mouse 1', 'BTN_RIGHT': 'Mouse 2',
              'BTN_MIDDLE': 'Mouse 3', 'BTN_SIDE': 'Mouse 4', 'BTN_EXTRA': 'Mouse 5'}
    return ' + '.join(labels.get(t, t.removeprefix('KEY_').removeprefix('BTN_')) for t in sort_shortcut(tokens))

def validate(data):
    if not isinstance(data, dict):
        raise ValueError('config_invalid')
    result = copy.deepcopy(DEFAULTS)
    result.update({k: v for k, v in data.items() if k in DEFAULTS})
    if result['schema_version'] != 1:
        raise ValueError('config_version')
    if result['mode'] not in ('system', 'applications'):
        raise ValueError('config_invalid')
    if result['activation'] not in ('hold', 'toggle'):
        raise ValueError('config_invalid')
    keys = result['shortcut']
    if not isinstance(keys, list) or len(keys) > 8:
        raise ValueError('shortcut_invalid')
    for token in keys:
        if not isinstance(token, str) or (token not in ORDER and
            (not token.startswith(('KEY_', 'BTN_')) or token not in ecodes.ecodes)):
            raise ValueError('shortcut_invalid')
    result['shortcut'] = sort_shortcut(keys)
    if len(keys) > 1 and any(t.startswith('BTN_') for t in keys):
        raise ValueError('shortcut_invalid')
    delay = result['close_delay_ms']
    if type(delay) is not int or not 0 <= delay <= 5000:
        raise ValueError('delay_invalid')
    if type(result['volume']) not in (int, float) or not 0 <= result['volume'] <= 1:
        raise ValueError('volume_invalid')
    for field in ('sound_enabled', 'autostart'):
        if not isinstance(result[field], bool):
            raise ValueError('config_invalid')
    if result['language'] not in LANGUAGES:
        raise ValueError('config_invalid')
    for field in ('sound_open', 'sound_close'):
        if not isinstance(result[field], str) or '\x00' in result[field]:
            raise ValueError('config_invalid')
    apps = result['applications']
    if not isinstance(apps, list) or len(apps) > 256:
        raise ValueError('config_invalid')
    ids = set()
    for app in apps:
        if (not isinstance(app, dict) or app.get('kind') not in ('flatpak', 'binary') or
            not isinstance(app.get('value'), str) or not app['value'] or
            not isinstance(app.get('name'), str)):
            raise ValueError('config_invalid')
        ident = (app['kind'], app['value'])
        if ident in ids:
            raise ValueError('config_invalid')
        ids.add(ident)
    return result

def load():
    try:
        return validate(json.loads(config_path().read_text()))
    except FileNotFoundError:
        return copy.deepcopy(DEFAULTS)

def atomic_json(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, temp = tempfile.mkstemp(prefix='.' + path.name, dir=path.parent)
    try:
        with os.fdopen(fd, 'w') as handle:
            json.dump(data, handle, ensure_ascii=False, indent=2)
            handle.write('\n')
            handle.flush()
            os.fsync(handle.fileno())
        os.replace(temp, path)
    finally:
        if os.path.exists(temp):
            os.unlink(temp)

def save(values):
    result = validate(values)
    atomic_json(config_path(), result)
    return result

def ready(values):
    return bool(values['shortcut'] and (values['mode'] == 'system' or values['applications']))
