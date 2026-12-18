# SPDX-License-Identifier: GPL-3.0-or-later
import copy
import tempfile
import unittest
from pathlib import Path
from micmute_cosmic.audio import SourceController
from micmute_cosmic.config import DEFAULTS, ready

class LegacySourceRecoveryTests(unittest.TestCase):
    def setUp(self):
        self.sources=[self.source(1,'headset',False),self.source(2,'virtual-mic',True),self.source(3,'speakers.monitor',False,'monitor')]
        self.commands=[]
    def source(self,index,name,mute,device_class=None):
        return dict(index=index,name=name,mute=mute,monitor_of_sink=None,properties={'device.class':device_class,'object.serial':str(index)})
    def query(self,kind):
        self.assertEqual(kind,'sources')
        return copy.deepcopy(self.sources)
    def execute(self,*args):
        self.commands.append(args)
        self.assertEqual(args[:2],('pactl','set-source-mute'))
        next(s for s in self.sources if s['name']==args[2])['mute']=args[3]=='1'

    def test_start_is_muted_every_microphone_but_not_speakers(self):
        audio=SourceController(self.query,self.execute)
        audio.sync(True)
        self.assertTrue(self.sources[0]['mute']);self.assertTrue(self.sources[1]['mute'])
        self.assertFalse(self.sources[2]['mute'])
        self.assertEqual(audio.count,2)
        audio.sync(False)
        self.assertFalse(self.sources[0]['mute']);self.assertFalse(self.sources[1]['mute'])
        self.assertFalse(self.sources[2]['mute'])
        audio.restore()
        self.assertFalse(self.sources[0]['mute']);self.assertTrue(self.sources[1]['mute'])

    def test_new_microphones_are_muted_and_disconnected_sources_are_forgotten(self):
        audio=SourceController(self.query,self.execute);audio.sync(True)
        self.sources.append(self.source(4,'new-mic',False));audio.sync(True)
        self.assertTrue(self.sources[3]['mute'])
        self.sources=self.sources[1:];audio.sync(True)
        self.assertNotIn('headset',audio.original)
        audio.restore();self.assertFalse(self.sources[-1]['mute'])

    def test_baseline_survives_an_unexpected_restart(self):
        with tempfile.TemporaryDirectory() as tmp:
            path=Path(tmp)/'baseline.json'
            first=SourceController(self.query,self.execute,path);first.sync(True)
            second=SourceController(self.query,self.execute,path);second.sync(True);second.restore()
            self.assertFalse(self.sources[0]['mute']);self.assertTrue(self.sources[1]['mute'])

    def test_reused_source_name_does_not_restore_a_different_device(self):
        audio=SourceController(self.query,self.execute);audio.sync(True)
        self.sources[0]=self.source(8,'headset',True)
        audio.restore();self.assertTrue(self.sources[0]['mute'])

    def test_ready_with_empty_selection_and_legacy_scope_is_discarded(self):
        from micmute_cosmic.config import validate
        self.assertNotIn('mode', DEFAULTS)
        self.assertFalse(ready(DEFAULTS))
        for legacy in ('system', 'applications'):
            values=validate(dict(DEFAULTS, mode=legacy, shortcut=['KEY_F24']))
            self.assertTrue(ready(values))
            self.assertNotIn('mode', values)



class ToggleTests(unittest.TestCase):
    def test_press_opens_release_keeps_open_next_press_closes(self):
        from micmute_cosmic.engine import PushToTalk
        events=[];ptt=PushToTalk(['KEY_F24'],500,events.append,'toggle')
        self.assertFalse(ptt.open)
        ptt.update({'KEY_F24'},0);self.assertEqual(events,[True])
        ptt.update(set(),.1);ptt.tick(2);self.assertEqual(events,[True])
        ptt.update({'KEY_F24'},3);self.assertEqual(events,[True,False])
        self.assertFalse(ptt.open)

    def test_held_shortcut_and_extra_keys_do_not_toggle_repeatedly(self):
        from micmute_cosmic.engine import PushToTalk
        events=[];ptt=PushToTalk(['CTRL','KEY_SPACE'],0,events.append,'toggle')
        ptt.update({'CTRL','KEY_SPACE'},0)
        for i in range(10):ptt.update({'CTRL','KEY_SPACE','KEY_A'},i+1)
        self.assertEqual(events,[True])
        ptt.update({'CTRL'},20);ptt.update({'CTRL','KEY_SPACE'},21)
        self.assertEqual(events,[True,False])

    def test_save_or_capture_reset_closes_toggle_and_requires_release(self):
        from micmute_cosmic.engine import PushToTalk
        events=[];ptt=PushToTalk(['KEY_F24'],0,events.append,'toggle')
        ptt.update({'KEY_F24'},0);ptt.reset();ptt.update({'KEY_F24'},1)
        self.assertEqual(events,[True,False])
        ptt.update(set(),2);ptt.update({'KEY_F24'},3)
        self.assertEqual(events,[True,False,True])

if __name__=='__main__':unittest.main()
