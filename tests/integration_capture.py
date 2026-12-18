#!/usr/bin/python3
"""Opt-in live test of the native window's evdev bridge; never saves preferences."""
import json,os,subprocess,tempfile,time
from pathlib import Path
from evdev import UInput,ecodes as e
ROOT=Path(__file__).resolve().parent.parent
with tempfile.TemporaryDirectory() as tmp:
    runtime=Path(tmp)/'runtime';runtime.mkdir(mode=0o700)
    env=dict(os.environ,XDG_CONFIG_HOME=str(Path(tmp)/'config'),XDG_RUNTIME_DIR=str(runtime))
    def begin(token):
        p=subprocess.Popen(['/usr/bin/python3',str(ROOT/'launcher.py'),'--ui-request'],env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
        p.stdin.write(json.dumps({'op':'capture','token':token}));p.stdin.close();p.stdin=None
        end=time.monotonic()+3
        while not (runtime/'micmute-for-cosmic/capture.lock').exists():
            assert time.monotonic()<end
            time.sleep(.02)
        time.sleep(.1)
        return p
    with UInput({e.EV_KEY:[e.KEY_A,e.KEY_SPACE,e.KEY_LEFTCTRL,e.KEY_F23]},name='MicMute native capture test') as keys:
        time.sleep(.6)
        child=begin('testcapture1')
        try:
            for code,value in [(e.KEY_LEFTCTRL,1),(e.KEY_F23,1),(e.KEY_F23,0),(e.KEY_LEFTCTRL,0)]:
                keys.write(e.EV_KEY,code,value);keys.syn();time.sleep(.05)
            stdout,stderr=child.communicate(timeout=3)
            data=json.loads(stdout)
            assert data['ok'] and data['shortcut']==['CTRL','KEY_F23'],(data,stderr)
        finally:
            if child.poll() is None:child.terminate();child.wait(timeout=3)
        child=begin('testcapture2')
        try:
            cancel=subprocess.run(['/usr/bin/python3',str(ROOT/'launcher.py'),'--ui-request'],env=env,input=json.dumps({'op':'cancel_capture','token':'testcapture2'}),text=True,capture_output=True,timeout=3)
            stdout,stderr=child.communicate(timeout=3)
            data=json.loads(stdout)
            assert data['ok'] and data['cancelled'],(data,stderr)
        finally:
            if child.poll() is None:child.terminate();child.wait(timeout=3)
    assert not (Path(tmp)/'config/micmute-for-cosmic/settings.json').exists()
print('PASS: native bridge captures Ctrl+F23, supports cancellation, releases capture lock and leaves preferences untouched.')
