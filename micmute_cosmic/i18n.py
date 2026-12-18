# SPDX-License-Identifier: GPL-3.0-or-later
import json
import os
from pathlib import Path

LANGUAGE_NAMES = {'pt_BR': 'Português (Brasil)', 'en': 'English', 'es': 'Español',
                  'fr': 'Français', 'de': 'Deutsch', 'ru': 'Русский'}

def system_language():
    # systemd's user-manager environment describes the desktop session; this also
    # avoids a terminal-only LC_ALL=C overriding the desktop's language choice.
    import subprocess
    env = os.environ
    try:
        result = subprocess.run(['systemctl', '--user', 'show-environment'],
                                capture_output=True, text=True, timeout=1)
        if result.returncode == 0:
            env = dict(line.split('=', 1) for line in result.stdout.splitlines() if '=' in line)
    except (OSError, subprocess.TimeoutExpired):
        pass
    return (env.get('LC_ALL') or env.get('LC_MESSAGES') or env.get('LANG') or 'en').split('.')[0]

class Translator:
    def __init__(self, language='auto'):
        language = system_language() if language == 'auto' else language
        short = language.split('_')[0].split('-')[0]
        self.language = 'pt_BR' if short == 'pt' else short if short in LANGUAGE_NAMES else 'en'
        root = Path(__file__).with_name('locales')
        self.catalog = json.loads((root / (self.language + '.json')).read_text())

    def __call__(self, key):
        return self.catalog.get(key, key)
