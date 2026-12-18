# SPDX-License-Identifier: GPL-3.0-or-later
import errno
import fcntl
import struct
from pathlib import Path
from evdev import InputDevice, ecodes, list_devices
from .config import key_token, runtime_dir

class DevicePool:
    def __init__(self):
        self.devices = {}
        self.denied = False

    def refresh(self):
        paths = set(list_devices())
        removed = []
        for fd, device in list(self.devices.items()):
            if device.path not in paths:
                removed.append(fd)
                device.close()
                del self.devices[fd]
        known = {d.path for d in self.devices.values()}
        self.denied = False
        for path in paths - known:
            # Reject switches/consumer-only devices through sysfs before opening
            # them. Closing unrelated evdev nodes can wait on kernel RCU and
            # stall shortcut capture and release-delay handling.
            try:
                words = (Path('/sys/class/input') / Path(path).name / 'device/capabilities/key').read_text().split()
                width = struct.calcsize('L') * 2
                bitmap = int(''.join(word.zfill(width) for word in words), 16)
                if not any(bitmap & (1 << code) for code in (ecodes.KEY_A, ecodes.BTN_MOUSE, ecodes.KEY_F24)):
                    continue
            except (OSError, ValueError):
                pass  # Fall back to evdev on systems without readable sysfs.
            try:
                device = InputDevice(path)
                caps = device.capabilities().get(ecodes.EV_KEY, [])
                if ecodes.KEY_A in caps or ecodes.BTN_MOUSE in caps or ecodes.KEY_F24 in caps:
                    self.devices[device.fd] = device
                else:
                    device.close()
            except OSError as error:
                if error.errno in (errno.EACCES, errno.EPERM):
                    self.denied = True
        return removed

    def read(self, fd):
        try:
            return list(self.devices[fd].read())
        except BlockingIOError:
            return []
        except OSError:
            self.devices.pop(fd).close()
            return None

    def close(self):
        for d in self.devices.values():
            d.close()
        self.devices.clear()

class KeyTracker:
    def __init__(self):
        self.pressed = {}

    def update(self, source, code, value):
        if value == 2:
            return
        token = key_token(code)
        if not token:
            return
        keys = self.pressed.setdefault(source, {})
        if value == 1:
            keys[code] = token
        elif value == 0:
            keys.pop(code, None)

    def tokens(self):
        return {t for keys in self.pressed.values() for t in keys.values()}

    def remove(self, source):
        self.pressed.pop(source, None)

    def clear(self):
        self.pressed.clear()

class CaptureGuard:
    def __init__(self):
        self.handle = None

    def acquire(self):
        self.handle = (runtime_dir() / 'capture.lock').open('a')
        try:
            fcntl.flock(self.handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            self.release()
            return False
        return True

    def release(self):
        if self.handle:
            self.handle.close()
            self.handle = None

    @staticmethod
    def active():
        guard = CaptureGuard()
        acquired = guard.acquire()
        guard.release()
        return not acquired
