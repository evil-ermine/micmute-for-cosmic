# SPDX-License-Identifier: GPL-3.0-or-later
"""JSON bridge used by the native libcosmic window. No GTK UI is created."""
import json
import copy
import select
import sys
import time
from pathlib import Path
from evdev import ecodes
from .config import load, save, validate, ready, runtime_dir, shortcut_label, sort_shortcut, DEFAULTS
from .audio import discover, SoundPlayer, AudioError
from .input import DevicePool, KeyTracker, CaptureGuard
from .i18n import Translator, LANGUAGE_NAMES
from . import services


def snapshot():
    error = None
    try:
        values = load()
    except (ValueError, OSError):
        values = copy.deepcopy(DEFAULTS)
        error = 'config_invalid'
    t = Translator(values['language'])
    return dict(values=values, config_error=error, catalog=t.catalog, languages=LANGUAGE_NAMES,
                label=shortcut_label(values['shortcut']), **status())


def status():
    data = services.state()
    active = services.active()
    if not active:
        data['state'] = 'stopped'
    return dict(status=data, active=active)


def capture(token):
    if not token.isalnum() or len(token) > 40:
        raise ValueError('capture_failed')
    cancel = runtime_dir() / ('capture-' + token + '.cancel')
    guard = CaptureGuard()
    if not guard.acquire():
        raise ValueError('capture_failed')
    pool = DevicePool()
    tracker = KeyTracker()
    best = set()
    released = None
    end = time.monotonic() + 15
    next_scan = time.monotonic() + .5
    try:
        pool.refresh()
        if pool.denied or not pool.devices:
            raise ValueError('capture_failed')
        while time.monotonic() < end:
            if cancel.exists():
                return dict(cancelled=True)
            if time.monotonic() >= next_scan:
                for removed in pool.refresh():
                    tracker.remove(removed)
                next_scan = time.monotonic() + .5
            fds, _, _ = select.select(list(pool.devices), [], [], .025)
            for fd in fds:
                events = pool.read(fd)
                if events is None:
                    raise ValueError('capture_failed')
                for event in events:
                    if event.type == ecodes.EV_KEY:
                        tracker.update(fd, event.code, event.value)
                        pressed = tracker.tokens()
                        if pressed == {'KEY_ESC'}:
                            return dict(cancelled=True)
                        if pressed:
                            released = None
                            if len(pressed) >= len(best):
                                best = set(pressed)
                        elif best:
                            released = time.monotonic()
            if released and time.monotonic() - released >= .15:
                keys = sort_shortcut(best)
                validate(dict(DEFAULTS, shortcut=keys))
                return dict(shortcut=keys, label=shortcut_label(keys))
        raise ValueError('capture_timeout')
    finally:
        pool.close()
        guard.release()
        cancel.unlink(missing_ok=True)


def dispatch(request):
    op = request['op']
    if op == 'snapshot':
        return snapshot()
    if op == 'status':
        return status()
    if op == 'apps':
        return dict(apps=discover(request.get('applications', [])))
    if op == 'capture':
        return capture(request['token'])
    if op == 'cancel_capture':
        token = request['token']
        if token.isalnum() and len(token) <= 40:
            (runtime_dir() / ('capture-' + token + '.cancel')).touch(mode=0o600)
        return {}
    if op == 'save':
        values = validate(request['values'])
        if values['sound_enabled']:
            for which in ('open', 'close'):
                try:
                    with open(values['sound_' + which], 'rb'):
                        pass
                except OSError:
                    raise ValueError('sound_missing')
        previous = load()
        save(values)
        try:
            services.autostart(values['autostart'])
        except services.ServiceError:
            save(previous)
            raise
        services.control('start', services.INDICATOR)
        if services.active():
            services.control('kill', '--signal=SIGUSR1', services.ENGINE)
        elif ready(values):
            services.control('start', services.ENGINE)
        return snapshot()
    if op == 'toggle':
        active = services.active()
        if not active and not ready(load()):
            raise ValueError('setup')
        services.control('stop' if active else 'start', services.ENGINE)
        return status()
    if op == 'test':
        values = validate(request['values'])
        values['sound_enabled'] = True
        child = SoundPlayer().play(values, request['which'])
        try:
            if child.wait(timeout=20):
                raise ValueError('sound_failed')
        except __import__('subprocess').TimeoutExpired:
            child.terminate(); child.wait(timeout=2)
            raise ValueError('sound_failed')
        return {}
    raise ValueError('config_invalid')


def run():
    try:
        request = json.loads(sys.stdin.read())
        result = dict(ok=True, **dispatch(request))
    except services.ServiceError:
        result = dict(ok=False, error='service_failed')
    except AudioError as error:
        code = str(error)
        result = dict(ok=False, error=code if code in ('sound_failed', 'sound_missing') else 'audio_unavailable')
    except ValueError as error:
        code = str(error)
        result = dict(ok=False, error=code if code in Translator('en').catalog else 'config_invalid')
    except OSError:
        result = dict(ok=False, error='save_failed')
    print(json.dumps(result, ensure_ascii=False))
    return 0 if result['ok'] else 1
