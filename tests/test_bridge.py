# SPDX-License-Identifier: GPL-3.0-or-later
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
from micmute_cosmic import bridge
from micmute_cosmic.config import DEFAULTS, config_path, save, load

class BridgeTests(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory()
        self.env=patch.dict(os.environ,{'XDG_CONFIG_HOME':self.temp.name})
        self.env.start()
    def tearDown(self):self.env.stop();self.temp.cleanup()

    def test_invalid_file_is_displayed_without_overwriting_it(self):
        path=config_path();path.parent.mkdir(parents=True)
        path.write_text('not JSON')
        with patch.object(bridge,'status',return_value={'status':{'state':'stopped'},'active':False}):
            snapshot=bridge.snapshot()
        self.assertEqual(snapshot['config_error'],'config_invalid')
        self.assertEqual(path.read_text(),'not JSON')
        with self.assertRaises(ValueError):bridge.dispatch({'op':'save','values':DEFAULTS})
        self.assertEqual(path.read_text(),'not JSON')

    def test_native_save_persists_and_restarts_control(self):
        save(DEFAULTS)
        values=dict(DEFAULTS,mode='applications',language='de',shortcut=['CTRL','KEY_SPACE'],
                    applications=[dict(kind='binary',value='voice-app',name='Voice')],sound_enabled=False)
        with patch.object(bridge.services,'control') as control,patch.object(bridge.services,'autostart') as auto,patch.object(bridge.services,'active',return_value=True),patch.object(bridge,'status',return_value={'status':{'state':'muted'},'active':True}):
            result=bridge.dispatch({'op':'save','values':values})
        self.assertEqual(load()['language'],'de')
        self.assertEqual(result['catalog']['settings'],'Einstellungen')
        self.assertIn(('kill','--signal=SIGUSR1',bridge.services.ENGINE),[c.args for c in control.call_args_list])
        auto.assert_called_once_with(False)

    def test_capture_rejects_arbitrary_file_paths(self):
        with self.assertRaises(ValueError):bridge.capture('../outside')

if __name__=='__main__':unittest.main()
