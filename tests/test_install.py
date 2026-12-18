# SPDX-License-Identifier: GPL-3.0-or-later
"""Exercise installation files and migration with an isolated account and session manager."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT=Path(__file__).resolve().parent.parent

class InstallTests(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory()
        self.root=Path(self.temp.name)
        self.home=self.root/'account';self.home.mkdir()
        self.bin=self.root/'tools';self.bin.mkdir()
        self.log=self.root/'systemctl.log'
        shim=self.bin/'systemctl'
        shim.write_text('''#!/usr/bin/python3
import os,sys
with open(os.environ['INSTALL_TEST_LOG'],'a') as f:f.write(' '.join(sys.argv[1:])+'\\n')
if 'is-enabled' in sys.argv:sys.exit(0 if os.environ.get('LEGACY_ENABLED')=='1' else 1)
if 'is-active' in sys.argv:sys.exit(1)
sys.exit(0)
''')
        shim.chmod(0o755)
        self.native=self.root/'native-fixture'
        self.native.write_text('#!/bin/sh\nexit 0\n');self.native.chmod(0o755)
        self.env=dict(os.environ,HOME=str(self.home),XDG_CONFIG_HOME=str(self.home/'.config'),
                      XDG_STATE_HOME=str(self.home/'.local/state'),INSTALL_TEST_LOG=str(self.log),
                      DBUS_SESSION_BUS_ADDRESS='unix:path='+str(self.root/'isolated-bus'),
                      PATH=str(self.bin)+':'+os.environ['PATH'])

    def tearDown(self):self.temp.cleanup()

    def install(self):
        result=subprocess.run(['/usr/bin/python3',str(ROOT/'scripts/install-user.py'),'--ui-binary',str(self.native)],
                              env=self.env,text=True,capture_output=True,timeout=12)
        self.assertEqual(result.returncode,0,result.stdout+result.stderr)

    def test_clean_install_upgrade_and_remove_preserve_preferences(self):
        self.install()
        self.assertTrue((self.home/'.local/bin/micmute-for-cosmic').is_file())
        self.assertNotIn('--user enable ',self.log.read_text())
        self.assertNotIn('--user restart ',self.log.read_text())
        self.assertFalse((self.home/'.config/micmute-for-cosmic/settings.json').exists())
        config=self.home/'.config/micmute-for-cosmic/settings.json'
        config.parent.mkdir();config.write_text(json.dumps({'schema_version':1,'language':'fr','volume':.3}))
        before=config.read_bytes()
        self.install()
        self.assertEqual(config.read_bytes(),before)
        result=subprocess.run(['/usr/bin/python3',str(ROOT/'scripts/uninstall-user.py')],env=self.env,capture_output=True,timeout=8)
        self.assertEqual(result.returncode,0)
        self.assertFalse((self.home/'.local/bin/micmute-for-cosmic').exists())
        self.assertFalse((self.home/'.local/lib/micmute-for-cosmic').exists())
        self.assertEqual(config.read_bytes(),before)

    def test_migration_backup_and_no_personal_defaults_in_package(self):
        legacy=self.home/'.config/ptt-mic/config';legacy.parent.mkdir(parents=True)
        legacy.write_text('key=KEY_F24\nclose_delay_ms=320\nvolume=0.2\nsound_enabled=false\n')
        old_program=self.home/'.local/bin/ptt-mic';old_program.parent.mkdir(parents=True)
        old_program.write_text('if binary.lower() == "discord":\n    pass\n')
        units=self.home/'.config/systemd/user';units.mkdir(parents=True)
        for name in ('ptt-mic.service','micmute-panel.service'):
            (units/name).write_text('[Service]\nExecStart=/example/legacy\n')
        launcher=self.home/'Desktop/Scripts/micmute.sh';launcher.parent.mkdir(parents=True)
        launcher.write_text('systemctl --user start ptt-mic.service\n')
        self.env['LEGACY_ENABLED']='1'
        self.install()
        migrated=json.loads((self.home/'.config/micmute-for-cosmic/settings.json').read_text())
        self.assertEqual(migrated['shortcut'],['KEY_F24'])
        self.assertEqual(migrated['close_delay_ms'],320)
        self.assertEqual(migrated['volume'],.2)
        self.assertEqual(migrated['language'],'auto')
        self.assertTrue(migrated['autostart'])
        self.assertEqual(migrated['applications'][0]['value'],'discord')
        self.assertTrue(list((self.home/'.local/state/micmute-for-cosmic/backups').glob('*/config')))
        self.assertIn('micmute-for-cosmic.service',launcher.read_text())
        self.assertIn('--user disable ptt-mic.service',self.log.read_text())
        self.assertIn('--user restart micmute-for-cosmic.service',self.log.read_text())

if __name__=='__main__':unittest.main()
