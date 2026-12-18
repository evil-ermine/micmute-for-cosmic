#!/usr/bin/python3
"""Live opt-in check: synthetic input and silent capture streams, no hardware mic."""
import json
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from evdev import UInput, ecodes as e

ROOT=Path(__file__).resolve().parent.parent

def cmd(*args):
    return subprocess.check_output(args,text=True,stderr=subprocess.PIPE).strip()

def wait_for(predicate,timeout=6):
    end=time.monotonic()+timeout
    while time.monotonic()<end:
        value=predicate()
        if value:return value
        time.sleep(.025)
    raise AssertionError('Timed out')

with tempfile.TemporaryDirectory(prefix='micmute-integration-') as temp:
    root=Path(temp)
    config=root/'config/micmute-for-cosmic/settings.json'
    config.parent.mkdir(parents=True)
    sys.path.insert(0,str(ROOT))
    from micmute_cosmic.config import DEFAULTS
    values=dict(DEFAULTS,shortcut=['CTRL','KEY_F23'],close_delay_ms=200,sound_enabled=False,
                applications=[dict(kind='binary',value='micmute-test-one',name='One'),dict(kind='binary',value='micmute-test-two',name='Two')])
    config.write_text(json.dumps(values))
    runtime=root/'runtime';runtime.mkdir(mode=0o700)
    pulse=os.environ.get('PULSE_SERVER',f'unix:/run/user/{os.getuid()}/pulse/native')
    env=dict(os.environ,XDG_CONFIG_HOME=str(root/'config'),XDG_RUNTIME_DIR=str(runtime),PULSE_SERVER=pulse)
    captures=[];engine=None;module=None
    original_sink=cmd('pactl','get-default-sink')
    try:
        module=cmd('pactl','load-module','module-null-sink','sink_name=micmute_test','sink_properties=device.description=MicMuteTest')
        for name in ('one','two','other'):
            captures.append(subprocess.Popen(['parec','--device=micmute_test.monitor','--raw',
                '--property=application.process.binary=micmute-test-'+name,
                '--property=application.name=MicMuteTest-'+name],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL))
        def streams():
            data=json.loads(cmd('pactl','-f','json','list','source-outputs'))
            return {s['properties'].get('application.process.binary'):s for s in data if s['properties'].get('application.process.binary','').startswith('micmute-test-')}
        current=wait_for(lambda:streams() if len(streams())==3 else None)
        # WirePlumber may remember a test app's previous mute state.
        for name in ('one','two','other'):
            cmd('pactl','set-source-output-mute',str(current['micmute-test-'+name]['index']),'1' if name=='two' else '0')
        wait_for(lambda: not streams()['micmute-test-one']['mute'] and not streams()['micmute-test-other']['mute'])
        with (root/'engine.log').open('w') as log:
            engine=subprocess.Popen(['/usr/bin/python3',str(ROOT/'launcher.py'),'--daemon'],env=env,stdout=log,stderr=log)
            wait_for(lambda: streams()['micmute-test-one']['mute'])
            assert streams()['micmute-test-two']['mute']
            assert streams()['micmute-test-other']['mute']
            with UInput({e.EV_KEY:[e.KEY_A,e.KEY_SPACE,e.KEY_LEFTCTRL]},name='MicMute test modifiers') as ctrl, UInput({e.EV_KEY:[e.KEY_A,e.KEY_SPACE,e.KEY_F23]},name='MicMute test key') as key:
                time.sleep(1.25)
                ctrl.write(e.EV_KEY,e.KEY_LEFTCTRL,1);ctrl.syn()
                time.sleep(.1)
                assert streams()['micmute-test-one']['mute']
                key.write(e.EV_KEY,e.KEY_F23,1);key.syn()
                wait_for(lambda:not streams()['micmute-test-one']['mute'])
                assert not streams()['micmute-test-two']['mute']
                assert streams()['micmute-test-other']['mute']
                key.write(e.EV_KEY,e.KEY_F23,0);key.syn()
                time.sleep(.07)
                assert not streams()['micmute-test-one']['mute'], 'closed before delay'
                key.write(e.EV_KEY,e.KEY_F23,1);key.syn()
                time.sleep(.27)
                assert not streams()['micmute-test-one']['mute'], 'repress did not cancel close'
                key.write(e.EV_KEY,e.KEY_F23,0);key.syn()
                wait_for(lambda: streams()['micmute-test-one']['mute'])
                # Remove one selection while both streams are closed.
                values['applications']=values['applications'][:1]
                config.write_text(json.dumps(values))
                # Give the reload a full scan; Two must stay muted after deselection.
                time.sleep(1.2)
                assert streams()['micmute-test-two']['mute']
                ctrl.write(e.EV_KEY,e.KEY_LEFTCTRL,0);ctrl.syn()
                time.sleep(.1)
                ctrl.write(e.EV_KEY,e.KEY_LEFTCTRL,1);ctrl.syn()
                key.write(e.EV_KEY,e.KEY_F23,1);key.syn()
                wait_for(lambda:not streams()['micmute-test-one']['mute'])
                assert streams()['micmute-test-two']['mute']
                started=time.monotonic()
                engine.terminate();engine.wait(timeout=6)
                assert engine.returncode==0
                assert time.monotonic()-started<3
                current=streams()
                assert not current['micmute-test-one']['mute'], 'did not restore original unmuted state'
                assert current['micmute-test-two']['mute']
                assert not current['micmute-test-other']['mute']
                key.write(e.EV_KEY,e.KEY_F23,0);key.syn()
                ctrl.write(e.EV_KEY,e.KEY_LEFTCTRL,0);ctrl.syn()
            print('PASS: two selected programs, unselected program muted by default, cross-device combo, 200 ms delay, repress cancellation, deselection and SIGTERM restore.')
    finally:
        if engine and engine.poll() is None:
            engine.terminate()
            try:engine.wait(timeout=6)
            except subprocess.TimeoutExpired:engine.kill();engine.wait()
        for process in captures:
            process.terminate();process.wait(timeout=3)
        if module:cmd('pactl','unload-module',module)
        if cmd('pactl','get-default-sink')!=original_sink:
            cmd('pactl','set-default-sink',original_sink)
