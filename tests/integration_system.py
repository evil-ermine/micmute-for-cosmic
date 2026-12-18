#!/usr/bin/python3
"""Live global-controller check on two silent virtual microphones only."""
import json,subprocess,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent.parent))
from micmute_cosmic.audio import SourceController,listing,command
from micmute_cosmic.engine import PushToTalk
modules=[]
def cmd(*args):return subprocess.check_output(args,text=True,stderr=subprocess.PIPE).strip()
original_source=cmd('pactl','get-default-source');original_sink=cmd('pactl','get-default-sink')
try:
    modules.append(cmd('pactl','load-module','module-null-sink','sink_name=micmute_system_test'))
    for letter in ('a','b'):
        modules.append(cmd('pactl','load-module','module-remap-source','master=micmute_system_test.monitor','source_name=micmute_system_test_'+letter))
    names={'micmute_system_test_a','micmute_system_test_b'}
    def query(kind):
        return [s for s in listing(kind) if s['name'] in names or s['name'].endswith('.monitor')]
    def current():return {s['name']:s['mute'] for s in query('sources') if s['name'] in names}
    assert len(current())==2,current()
    for name in names:command('pactl','set-source-mute',name,'0')
    audio=SourceController(query,command)
    audio.sync(True)
    assert all(current().values()),current()
    ptt=PushToTalk(['KEY_F23'],200,lambda opened:audio.sync(not opened),'toggle')
    ptt.update({'KEY_F23'},0);assert not any(current().values())
    ptt.update(set(),.1);ptt.tick(4);assert not any(current().values())
    ptt.update({'KEY_F23'},5);assert all(current().values())
    audio.restore();assert not any(current().values())
    print('PASS: both virtual microphones start muted; Open mic opens on one press, stays open on release, closes on the next press; stop restores baseline.')
finally:
    for module in reversed(modules):
        subprocess.run(['pactl','unload-module',module],capture_output=True)
    if cmd('pactl','get-default-source')!=original_source:cmd('pactl','set-default-source',original_source)
    if cmd('pactl','get-default-sink')!=original_sink:cmd('pactl','set-default-sink',original_sink)
