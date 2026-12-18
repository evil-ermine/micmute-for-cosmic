#!/usr/bin/python3
"""Live Open mic check: silent app streams only, no hardware microphone."""
import copy
import json
import subprocess
import sys
import tempfile
import time
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from micmute_cosmic.audio import StreamController, listing, command
from micmute_cosmic.engine import PushToTalk

def cmd(*args):
    return subprocess.check_output(args, text=True, stderr=subprocess.PIPE).strip()

def wait_for(predicate):
    end = time.monotonic() + 5
    while time.monotonic() < end:
        if predicate(): return
        time.sleep(.025)
    raise AssertionError('Timed out waiting for capture streams')

captures = []
module = None
audio = None
original_sink = cmd('pactl', 'get-default-sink')
try:
    module = cmd('pactl', 'load-module', 'module-null-sink', 'sink_name=micmute_toggle_test')
    def spawn(name):
        captures.append(subprocess.Popen(['parec', '--device=micmute_toggle_test.monitor', '--raw',
            '--property=application.process.binary=micmute-toggle-'+name],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL))
    def query(kind):
        data = listing(kind)
        if kind == 'source-outputs':
            return [s for s in data if s['properties'].get('application.process.binary', '').startswith('micmute-toggle-')]
        return data
    def current():
        return {s['properties']['application.process.binary']: s['mute'] for s in query('source-outputs')}
    for name in ('one', 'two', 'other'): spawn(name)
    wait_for(lambda: len(current()) == 3)
    selected = [dict(kind='binary', value='micmute-toggle-'+name, name=name) for name in ('one', 'two')]
    with tempfile.TemporaryDirectory() as tmp:
        audio = StreamController(selected, query, command, Path(tmp)/'baseline.json')
        baseline = current()
        assert not any(baseline.values())
        audio.sync(True)
        assert all(current().values())
        ptt = PushToTalk(['KEY_F23'], 200, lambda opened: audio.sync(not opened), 'toggle')
        ptt.update({'KEY_F23'}, 0)
        assert not current()['micmute-toggle-one'] and not current()['micmute-toggle-two']
        assert current()['micmute-toggle-other']
        ptt.update(set(), .1); ptt.tick(4)
        assert not current()['micmute-toggle-one'] and current()['micmute-toggle-other']
        spawn('new-unselected'); wait_for(lambda: len(current()) == 4)
        audio.sync(False)
        assert current()['micmute-toggle-new-unselected']
        audio.apps = selected[:1]; audio.sync(False)
        assert not current()['micmute-toggle-one'] and current()['micmute-toggle-two']
        ptt.update({'KEY_F23'}, 5)
        assert all(current().values())
        audio.apps = []; audio.sync(False)
        assert all(current().values())
        # Simulate a crash and recover the original state from the journal.
        recovered = StreamController([], query, command, Path(tmp)/'baseline.json')
        recovered.sync(True); recovered.restore()
        assert not any(current().values())
        audio = None
    print('PASS: all apps start muted; Open mic opens only selected apps, stays open on release, mutes new/deselected apps, closes on next press, and restores all app baselines after restart.')
finally:
    if audio: audio.restore()
    for capture in captures:
        capture.terminate(); capture.wait(timeout=3)
    if module: cmd('pactl', 'unload-module', module)
    if cmd('pactl', 'get-default-sink') != original_sink:
        cmd('pactl', 'set-default-sink', original_sink)
