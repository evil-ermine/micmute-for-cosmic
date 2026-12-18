# SPDX-License-Identifier: GPL-3.0-or-later
"""Control capture streams only; never mute the hardware source."""
import json
import os
import subprocess
from pathlib import Path

class AudioError(Exception):
    pass

def command(*args):
    try:
        result = subprocess.run(args, capture_output=True, text=True, timeout=2)
        if result.returncode:
            raise AudioError(result.stderr.strip() or 'audio_unavailable')
        return result.stdout
    except (OSError, subprocess.TimeoutExpired) as error:
        raise AudioError(str(error)) from error

def listing(kind):
    try:
        return json.loads(command('pactl', '-f', 'json', 'list', kind))
    except ValueError as error:
        raise AudioError('audio_unavailable') from error

def properties(stream, clients):
    result = dict(clients.get(stream.get('client'), {}).get('properties', {}))
    result.update(stream.get('properties', {}))
    return result

def identity(props):
    app_id = props.get('pipewire.access.portal.app_id') or props.get('flatpak.app-id')
    if app_id:
        return ('flatpak', app_id)
    binary = props.get('application.process.binary')
    return ('binary', binary) if binary else None

def matches(app, props):
    if app['kind'] == 'flatpak':
        return identity(props) == ('flatpak', app['value'])
    return props.get('application.process.binary', '').casefold() == app['value'].casefold()

def discover(saved=()):
    clients = listing('clients')
    streams = listing('source-outputs')
    by_id = {c['index']: c for c in clients}
    active = set()
    candidates = [dict(a, active=False) for a in saved]
    for stream in streams:
        props = properties(stream, by_id)
        ident = identity(props)
        if ident:
            active.add(ident)
            candidates.append(dict(kind=ident[0], value=ident[1],
                                   name=props.get('application.name') or ident[1]))
    for client in clients:
        props = client.get('properties', {})
        ident = identity(props)
        if ident and props.get('application.process.binary') not in ('pactl', 'pipewire', 'wireplumber'):
            candidates.append(dict(kind=ident[0], value=ident[1], name=props.get('application.name') or ident[1]))
    # Installed Flatpak applications have stable app IDs even before first recording.
    try:
        from gi.repository import Gio
        for app in Gio.AppInfo.get_all():
            if hasattr(app, 'get_string'):
                app_id = app.get_string('X-Flatpak')
                if app_id:
                    candidates.append(dict(kind='flatpak', value=app_id, name=app.get_display_name()))
    except (ImportError, ValueError):
        pass
    result = {}
    saved_ids = {(a['kind'], a['value']) for a in saved}
    for app in candidates:
        ident = (app['kind'], app['value'])
        if app['kind'] == 'binary' and app['value'].startswith(('cosmic-', 'xdg-', 'pipewire', 'wireplumber')) and ident not in saved_ids:
            continue
        app = dict(app)
        if app['name'].lower().endswith(' input') and app['kind'] == 'binary':
            app['name'] = app['value']
        result.setdefault(ident, dict(app, active=ident in active))
    return sorted(result.values(), key=lambda a: ((a['kind'], a['value']) not in saved_ids, not a.get('active', False), a['name'].casefold()))

class StreamController:
    """Mute every capture stream; only selected apps may open via the shortcut."""
    def __init__(self, apps, query=listing, execute=command, baseline_path=None):
        self.apps = apps
        self.query = query
        self.execute = execute
        self.baseline_path = baseline_path
        self.original = {}
        self.error = None
        self.count = 0
        if baseline_path:
            try:
                saved = json.loads(Path(baseline_path).read_text())
                for index, item in saved.items():
                    if type(item.get('mute')) is bool and isinstance(item.get('fingerprint'), list):
                        self.original[int(index)] = (tuple(item['fingerprint']), item['mute'])
            except (OSError, ValueError, AttributeError, TypeError):
                pass

    @staticmethod
    def fingerprint(stream, props):
        ident = identity(props) or (None, None)
        return (stream.get('client'), props.get('application.process.id'), *ident, props.get('node.name'))

    def persist(self):
        if self.baseline_path:
            from .config import atomic_json
            atomic_json(Path(self.baseline_path), {str(index): dict(fingerprint=list(item[0]), mute=item[1])
                        for index, item in self.original.items()})

    def sync(self, muted):
        streams = self.query('source-outputs')
        clients = {c['index']: c for c in self.query('clients')}
        present = set()
        for stream in streams:
            idx = stream['index']
            props = properties(stream, clients)
            fingerprint = self.fingerprint(stream, props)
            present.add(idx)
            prior = self.original.get(idx)
            if prior is None or prior[0] != fingerprint:
                self.original[idx] = (fingerprint, bool(stream.get('mute')))
                self.persist()
            selected = any(matches(app, props) for app in self.apps)
            target = muted or not selected
            if bool(stream.get('mute')) != target:
                self.execute('pactl', 'set-source-output-mute', str(idx), '1' if target else '0')
        removed = set(self.original) - present
        for idx in removed:
            self.original.pop(idx)
        if removed:
            self.persist()
        self.count = len(streams)
        self.error = None

    def restore(self):
        streams = {s['index']: s for s in self.query('source-outputs')}
        clients = {c['index']: c for c in self.query('clients')}
        errors = []
        for idx, (fingerprint, muted) in list(self.original.items()):
            stream = streams.get(idx)
            if stream and self.fingerprint(stream, properties(stream, clients)) == fingerprint:
                try:
                    self.execute('pactl', 'set-source-output-mute', str(idx), '1' if muted else '0')
                except AudioError as error:
                    errors.append(error)
                    continue
            self.original.pop(idx)
        self.persist()
        if errors:
            raise errors[0]

class SourceController:
    """Legacy source controller, retained only for recovery of pre-upgrade mute state."""
    def __init__(self, query=listing, execute=command, baseline_path=None):
        self.query = query
        self.execute = execute
        self.baseline_path = baseline_path
        self.original = {}
        self.error = None
        self.count = 0
        if baseline_path:
            try:
                saved = json.loads(Path(baseline_path).read_text())
                for name, item in saved.items():
                    if isinstance(name, str) and isinstance(item, dict) and type(item.get('mute')) is bool and isinstance(item.get('fingerprint'), list):
                        self.original[name] = (tuple(item['fingerprint']), item['mute'])
            except (OSError, ValueError, AttributeError):
                pass

    @staticmethod
    def is_microphone(source):
        props = source.get('properties', {})
        # PulseAudio's JSON monitor_of_sink field may be null even for monitors
        # on PipeWire. device.class/name are checked as well.
        monitor = source.get('monitor_of_sink')
        return (props.get('device.class') != 'monitor' and
                not source['name'].endswith('.monitor') and
                monitor in (None, -1, 4294967295))

    @staticmethod
    def fingerprint(source):
        props = source.get('properties', {})
        return (source.get('index'), props.get('object.serial'),
                props.get('node.name'), props.get('device.serial'))

    def persist(self):
        if self.baseline_path:
            from .config import atomic_json
            atomic_json(Path(self.baseline_path), {name:dict(fingerprint=list(item[0]), mute=item[1]) for name,item in self.original.items()})

    def sync(self, muted):
        sources = self.query('sources')
        present = set()
        count = 0
        for source in sources:
            if not self.is_microphone(source):
                continue
            name = source['name']
            present.add(name)
            count += 1
            fingerprint = self.fingerprint(source)
            prior = self.original.get(name)
            if prior is None or prior[0] != fingerprint:
                self.original[name] = (fingerprint, bool(source.get('mute')))
                # Persist before muting so an unexpected process restart does not
                # forget that the microphone was originally unmuted.
                self.persist()
            if bool(source.get('mute')) != muted:
                self.execute('pactl', 'set-source-mute', name, '1' if muted else '0')
        removed = set(self.original) - present
        for name in removed:
            self.original.pop(name)
        if removed:
            self.persist()
        self.count = count
        self.error = None

    def restore(self):
        sources = {s['name']:s for s in self.query('sources')}
        errors = []
        for name, (fingerprint, muted) in list(self.original.items()):
            source = sources.get(name)
            if source and self.fingerprint(source) == fingerprint:
                try:
                    self.execute('pactl', 'set-source-mute', name, '1' if muted else '0')
                except AudioError as error:
                    errors.append(error)
                    continue
            self.original.pop(name)
        self.persist()
        if errors:
            raise errors[0]


class SoundPlayer:
    def __init__(self):
        self.children = []

    def reap(self):
        self.children = [p for p in self.children if p.poll() is None]

    def play(self, values, which):
        self.reap()
        if not values['sound_enabled']:
            return None
        path = values['sound_' + which]
        if not path or not Path(path).is_file():
            raise AudioError('sound_missing')
        try:
            child = subprocess.Popen(['pw-play', '--volume', str(values['volume']), path],
                                     stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        except OSError as error:
            raise AudioError('sound_failed') from error
        self.children.append(child)
        return child
