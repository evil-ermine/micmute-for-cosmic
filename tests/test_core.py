# SPDX-License-Identifier: GPL-3.0-or-later
import copy
import os
import tempfile
import unittest
from unittest.mock import patch
from micmute_cosmic.config import DEFAULTS, config_path, load, save, key_token
from micmute_cosmic.engine import PushToTalk
from micmute_cosmic.input import KeyTracker
from micmute_cosmic.audio import StreamController
from micmute_cosmic.i18n import Translator
from evdev import ecodes as e

class TimingTests(unittest.TestCase):
    def setUp(self):
        self.changes=[]
        self.ptt=PushToTalk(['CTRL','KEY_SPACE'],200,self.changes.append)

    def test_all_components_and_release_any(self):
        self.ptt.update({'CTRL'},0)
        self.assertEqual(self.changes,[])
        self.ptt.update({'CTRL','KEY_SPACE'},.1)
        self.assertEqual(self.changes,[True])
        self.ptt.update({'KEY_SPACE'},.2)
        self.ptt.tick(.399)
        self.assertTrue(self.ptt.open)
        self.ptt.tick(.401)
        self.assertEqual(self.changes,[True,False])

    def test_repress_cancels_delay_and_no_duplicate_sound(self):
        self.ptt.update({'CTRL','KEY_SPACE'},0)
        self.ptt.update(set(),.1)
        self.ptt.update({'CTRL','KEY_SPACE'},.2)
        self.ptt.tick(5)
        self.assertEqual(self.changes,[True])
        self.ptt.update(set(),6)
        self.ptt.update(set(),6.1)
        self.ptt.tick(6.21)
        self.assertEqual(self.changes,[True,False])

    def test_reset_closes_and_requires_new_press(self):
        self.ptt.update({'CTRL','KEY_SPACE'},0)
        self.ptt.reset()
        self.ptt.update({'CTRL','KEY_SPACE'},.1)
        self.assertEqual(self.changes,[True,False])
        self.ptt.update(set(),.2)
        self.ptt.update({'KEY_SPACE','CTRL'},.3)
        self.assertEqual(self.changes,[True,False,True])

    def test_zero_delay_mouse(self):
        ptt=PushToTalk(['BTN_SIDE'],0,self.changes.append)
        ptt.update({'BTN_SIDE'},0);ptt.update(set(),0)
        self.assertEqual(self.changes,[True,False])

class DeviceTests(unittest.TestCase):
    def test_union_modifiers_mouse_and_repeat(self):
        keys=KeyTracker()
        keys.update('physical',e.KEY_LEFTCTRL,1)
        keys.update('virtual',e.KEY_F24,1)
        keys.update('virtual',e.KEY_F24,2)
        self.assertEqual(keys.tokens(),{'CTRL','KEY_F24'})
        keys.update('second',e.KEY_RIGHTCTRL,1)
        keys.update('physical',e.KEY_LEFTCTRL,0)
        self.assertEqual(keys.tokens(),{'CTRL','KEY_F24'})
        keys.remove('virtual')
        self.assertEqual(keys.tokens(),{'CTRL'})
        self.assertEqual(key_token(e.BTN_SIDE),'BTN_SIDE')

class AudioTests(unittest.TestCase):
    def setUp(self):
        self.streams=[self.stream(1,'voice-app',False),self.stream(2,'recorder',False)]
        self.calls=[]
        self.controller=StreamController([dict(kind='binary',value='voice-app',name='Voice')],self.query,self.execute)

    def stream(self,index,binary,mute):
        return dict(index=index,client=index,mute=mute,properties={'application.process.binary':binary,'application.process.id':str(index)})

    def query(self,kind):
        return copy.deepcopy(self.streams) if kind=='source-outputs' else []

    def execute(self,*args):
        self.calls.append(args)
        next(s for s in self.streams if s['index']==int(args[2]))['mute']=args[3]=='1'

    def test_all_apps_muted_only_selected_open_and_restore(self):
        self.controller.sync(True)
        self.assertTrue(self.streams[0]['mute'])
        self.controller.sync(False)
        self.assertFalse(self.streams[0]['mute']);self.assertTrue(self.streams[1]['mute'])
        self.controller.restore()
        self.assertFalse(self.streams[0]['mute']);self.assertFalse(self.streams[1]['mute'])
        self.assertTrue(all(c[:2]==('pactl','set-source-output-mute') for c in self.calls))

    def test_original_muted_state(self):
        self.streams[0]['mute']=True
        self.controller.sync(False)
        self.controller.restore()
        self.assertTrue(self.streams[0]['mute'])

    def test_new_stream_and_deselect(self):
        self.controller.sync(True)
        self.streams.append(self.stream(3,'voice-app',False))
        self.controller.sync(True)
        self.assertTrue(self.streams[2]['mute'])
        self.controller.apps=[]
        self.controller.sync(True)
        self.assertTrue(self.streams[0]['mute']);self.assertTrue(self.streams[2]['mute'])

    def test_reused_index_not_restored_to_another_program(self):
        self.controller.sync(True)
        self.streams[0]=self.stream(1,'unrelated-app',True)
        self.controller.restore()
        self.assertTrue(self.streams[0]['mute'])

    def test_flatpak_identity_from_client(self):
        self.streams[0]['properties']={}
        self.controller.query=lambda kind:copy.deepcopy(self.streams) if kind=='source-outputs' else [dict(index=1,properties={'pipewire.access.portal.app_id':'org.example.Voice'})]
        self.controller.apps=[dict(kind='flatpak',value='org.example.Voice',name='Voice')]
        self.controller.sync(True)
        self.assertTrue(self.streams[0]['mute'])

    def test_empty_selection_unknown_and_new_unselected_stream_stay_muted(self):
        self.controller.apps=[]
        self.streams.append(dict(index=3, client=3, mute=False, properties={}))
        self.controller.sync(False)
        self.assertTrue(all(s['mute'] for s in self.streams))
        self.streams.append(self.stream(4, 'new-app', False))
        self.controller.sync(False)
        self.assertTrue(all(s['mute'] for s in self.streams))
        self.controller.restore()
        self.assertFalse(any(s['mute'] for s in self.streams))

    def test_deselection_closes_an_open_stream(self):
        self.controller.sync(False)
        self.assertFalse(self.streams[0]['mute'])
        self.controller.apps=[]
        self.controller.sync(False)
        self.assertTrue(all(s['mute'] for s in self.streams))

    def test_stream_baseline_survives_restart(self):
        from pathlib import Path
        with tempfile.TemporaryDirectory() as tmp:
            baseline=Path(tmp)/'streams.json'
            first=StreamController(self.controller.apps,self.query,self.execute,baseline)
            first.sync(True)
            second=StreamController(self.controller.apps,self.query,self.execute,baseline)
            second.sync(True);second.restore()
            self.assertFalse(any(s['mute'] for s in self.streams))

class ConfigTests(unittest.TestCase):
    def test_clean_defaults_and_roundtrip(self):
        with tempfile.TemporaryDirectory() as tmp,patch.dict(os.environ,{'XDG_CONFIG_HOME':tmp}):
            fresh=load()
            self.assertFalse(fresh['shortcut']);self.assertFalse(fresh['applications']);self.assertFalse(fresh['autostart'])
            self.assertEqual(fresh['language'],'auto')
            fresh.update(shortcut=['KEY_SPACE','KEY_LEFTCTRL'],language='ru',close_delay_ms=250)
            save(fresh)
            self.assertEqual(load()['shortcut'],['CTRL','KEY_SPACE'])
            self.assertEqual(load()['language'],'ru')
            self.assertEqual(config_path().stat().st_mode & 0o777,0o600)

    def test_bad_settings_do_not_replace_existing(self):
        with tempfile.TemporaryDirectory() as tmp,patch.dict(os.environ,{'XDG_CONFIG_HOME':tmp}):
            save(DEFAULTS)
            before=config_path().read_bytes()
            for fields in [dict(close_delay_ms=-1),dict(volume=5),dict(shortcut=['KEY_DOES_NOT_EXIST']),dict(shortcut=['CTRL','BTN_SIDE'])]:
                with self.assertRaises(ValueError):save(dict(DEFAULTS,**fields))
                self.assertEqual(config_path().read_bytes(),before)

    def test_complete_six_catalogs(self):
        catalogs=[Translator(lang).catalog for lang in ('en','pt_BR','es','fr','de','ru')]
        for catalog in catalogs:
            self.assertEqual(set(catalog),set(catalogs[0]))
            self.assertTrue(all(isinstance(v,str) and v.strip() for v in catalog.values()))

if __name__=='__main__':unittest.main()
