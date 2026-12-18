# SPDX-License-Identifier: GPL-3.0-or-later
# Push-to-talk design derived from ptt-mic, Copyright (C) 2026 Greg Boggs.
import fcntl
import json
import logging
import select
import signal
import time
from evdev import ecodes
from . import __version__
from .config import atomic_json, config_path, load, ready, runtime_dir
from .audio import AudioError, SoundPlayer, StreamController, SourceController
from .input import CaptureGuard, DevicePool, KeyTracker

class PushToTalk:
    """Timing is independent of devices and audio, so transitions are testable."""
    def __init__(self, shortcut, delay, change, activation='hold'):
        self.shortcut = set(shortcut)
        self.delay = delay / 1000
        self.change = change
        self.open = False
        self.deadline = None
        self.blocked = False
        self.activation = activation
        self.active = False

    def reset(self):
        self.deadline = None
        self.blocked = True
        self.active = False
        if self.open:
            self.open = False
            self.change(False)

    def update(self, pressed, now):
        if self.blocked:
            if not (self.shortcut & pressed):
                self.blocked = False
            else:
                return
        active = bool(self.shortcut) and self.shortcut <= pressed
        if self.activation == 'toggle':
            if active and not self.active:
                self.open = not self.open
                self.change(self.open)
            self.active = active
            return
        if active:
            self.deadline = None
            if not self.open:
                self.open = True
                self.change(True)
        elif self.open and self.deadline is None:
            self.deadline = now + self.delay
        self.tick(now)

    def tick(self, now):
        if self.deadline is not None and now >= self.deadline:
            self.deadline = None
            self.open = False
            self.change(False)

class Engine:
    def __init__(self):
        self.running = True
        self.values = load()
        self.audio = self.make_audio(self.values)
        self.sound = SoundPlayer()
        self.pool = DevicePool()
        self.keys = KeyTracker()
        self.error = None
        self.capturing = False
        self.controller = PushToTalk(self.values['shortcut'], self.values['close_delay_ms'], self.changed, self.values['activation'])
        self.reload_requested = False
        self.last_state = None
        self.enabled = ready(self.values)

    def make_audio(self, values):
        if values['mode'] == 'system':
            return SourceController(baseline_path=runtime_dir() / 'global-baseline.json')
        return StreamController(values['applications'])

    def sync_audio(self):
        try:
            if self.enabled:
                self.audio.sync(not self.controller.open)
            elif self.audio.original:
                self.audio.restore()
            self.error = None
        except AudioError:
            self.error = 'audio_unavailable'

    def changed(self, opened):
        self.sync_audio()
        try:
            self.sound.play(self.values, 'open' if opened else 'close')
        except AudioError as error:
            logging.warning('Sound: %s', error)
        self.write_state()

    def write_state(self, stopped=False):
        state = ('stopped' if stopped else 'setup' if not self.enabled else
                 'permissions' if self.pool.denied or not self.pool.devices else
                 'capture' if self.capturing else 'open' if self.controller.open else 'muted')
        data = dict(state=state, mode=self.values['mode'], error=self.error, streams=self.audio.count,
                    shortcut=self.values['shortcut'], version=__version__)
        if data != self.last_state:
            atomic_json(runtime_dir() / 'state.json', data)
            self.last_state = data

    def stop(self, *_):
        # Do not raise in a signal handler: evdev destructors can swallow exceptions.
        self.running = False

    def reload(self, *_):
        self.reload_requested = True

    def run(self):
        lock = (runtime_dir() / 'daemon.lock').open('a')
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            return
        signal.signal(signal.SIGTERM, self.stop)
        signal.signal(signal.SIGINT, self.stop)
        signal.signal(signal.SIGUSR1, self.reload)
        next_scan = next_audio = 0
        try:
            # Enforce the closed state before scanning input devices or waiting
            # for the first shortcut event.
            self.sync_audio()
            while self.running:
                now = time.monotonic()
                force_reload = self.reload_requested
                if force_reload:
                    self.reload_requested = False
                    next_scan = 0
                if now >= next_scan:
                    next_scan = now + 1
                    removed = self.pool.refresh()
                    if removed:
                        self.controller.reset()
                        for fd in removed:
                            self.keys.remove(fd)
                    try:
                        values = load()
                        if values != self.values or force_reload:
                            self.controller.reset()
                            if values['mode'] != self.values['mode']:
                                new_audio = self.make_audio(values)
                                try:
                                    if ready(values):
                                        new_audio.sync(True)
                                    self.audio.restore()
                                except AudioError:
                                    try:
                                        new_audio.restore()
                                    except AudioError:
                                        logging.warning('Could not roll back an unavailable audio target')
                                    raise
                                self.audio = new_audio
                            elif values['mode'] == 'applications':
                                self.audio.apps = values['applications']
                            self.values = values
                            self.enabled = ready(values)
                            self.controller = PushToTalk(values['shortcut'], values['close_delay_ms'], self.changed, values['activation'])
                            self.controller.blocked = True
                            self.sync_audio()
                    except (ValueError, OSError, json.JSONDecodeError):
                        logging.warning('Invalid settings ignored; keeping last valid settings')
                    except AudioError:
                        self.error = 'audio_unavailable'
                        logging.warning('Audio mode change deferred while the server is unavailable')
                capturing = CaptureGuard.active()
                if capturing:
                    self.controller.reset()
                self.capturing = capturing
                timeout = .05
                if self.controller.deadline is not None:
                    timeout = min(timeout, max(0, self.controller.deadline - now))
                fds, _, _ = select.select(list(self.pool.devices), [], [], timeout)
                for fd in fds:
                    events = self.pool.read(fd)
                    if events is None:
                        self.controller.reset()
                        self.keys.remove(fd)
                        continue
                    for event in events:
                        if event.type == ecodes.EV_SYN and event.code == ecodes.SYN_DROPPED:
                            self.keys.remove(fd)
                            self.controller.reset()
                        elif event.type == ecodes.EV_KEY:
                            self.keys.update(fd, event.code, event.value)
                            if self.enabled and not capturing:
                                self.controller.update(self.keys.tokens(), time.monotonic())
                if self.enabled and not capturing:
                    self.controller.update(self.keys.tokens(), time.monotonic())
                if now >= next_audio:
                    next_audio = now + .2
                    self.sync_audio()
                    self.sound.reap()
                self.write_state()
        finally:
            try:
                self.audio.restore()
            except AudioError:
                logging.warning('Audio server unavailable during restore')
            self.pool.close()
            self.write_state(stopped=True)
            lock.close()

def run():
    Engine().run()
