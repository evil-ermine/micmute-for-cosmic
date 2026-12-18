# SPDX-License-Identifier: GPL-3.0-or-later
import os
import time
import dbus
import dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib
from . import __version__
from .config import load, ready, shortcut_label
from .i18n import Translator
from . import services

SNI = 'org.kde.StatusNotifierItem'
MENU = 'com.canonical.dbusmenu'
PROPS = 'org.freedesktop.DBus.Properties'

class Menu(dbus.service.Object):
    def __init__(self, indicator):
        self.indicator = indicator
        self.revision = 1
        super().__init__(indicator.bus, '/Menu')

    def entries(self):
        t = self.indicator.t
        return [(1, t('settings')), (2, t('stop' if self.indicator.active else 'start')),
                (3, t('restart')), (4, t('test')), (5, t('about')), (6, t('quit'))]

    def props(self, ident):
        return dbus.Dictionary({'label': dict(self.entries())[ident], 'enabled': True, 'visible': True}, signature='sv')

    @dbus.service.method(MENU, in_signature='iias', out_signature='u(ia{sv}av)')
    def GetLayout(self, parent, depth, names):
        children = [dbus.Struct((i, self.props(i), dbus.Array([], signature='v')), signature='ia{sv}av') for i, _ in self.entries()]
        root = (0, dbus.Dictionary({'children-display': 'submenu'}, signature='sv'), dbus.Array(children, signature='v'))
        if parent:
            root = next((c for c in children if c[0] == parent), (parent, dbus.Dictionary({}, signature='sv'), dbus.Array([], signature='v')))
        return self.revision, root

    @dbus.service.method(MENU, in_signature='aias', out_signature='a(ia{sv})')
    def GetGroupProperties(self, ids, names):
        return [(i, self.props(i)) for i, _ in self.entries() if not ids or i in ids]

    @dbus.service.method(MENU, in_signature='is', out_signature='v')
    def GetProperty(self, ident, name):
        return self.props(ident)[name]

    @dbus.service.method(MENU, in_signature='isvu', out_signature='')
    def Event(self, ident, event, data, timestamp):
        if event != 'clicked':
            return
        if ident == 1:
            self.indicator.spawn('--settings')
        elif ident == 2:
            if not ready(self.indicator.values):
                self.indicator.spawn('--settings')
            else:
                self.indicator.action('stop' if self.indicator.active else 'start')
        elif ident == 3:
            self.indicator.action('restart')
        elif ident == 4:
            self.indicator.spawn('--test-sound', 'open')
        elif ident == 5:
            self.indicator.spawn('--about')
        elif ident == 6:
            self.indicator.action('stop')
            self.indicator.loop.quit()

    @dbus.service.method(MENU, in_signature='a(isvu)', out_signature='ai')
    def EventGroup(self, events):
        errors = []
        for args in events:
            try:
                self.Event(*args)
            except Exception:
                errors.append(args[0])
        return errors

    @dbus.service.method(MENU, in_signature='i', out_signature='b')
    def AboutToShow(self, ident):
        self.indicator.refresh()
        return False

    @dbus.service.method(PROPS, in_signature='ss', out_signature='v')
    def Get(self, interface, prop):
        return self.GetAll(interface)[prop]

    @dbus.service.method(PROPS, in_signature='s', out_signature='a{sv}')
    def GetAll(self, interface):
        return {'Version': dbus.UInt32(3), 'TextDirection': 'ltr', 'Status': 'normal', 'IconThemePath': dbus.Array([], signature='s')}

    @dbus.service.signal(MENU, signature='ui')
    def LayoutUpdated(self, revision, parent):
        pass

class Indicator(dbus.service.Object):
    def __init__(self):
        DBusGMainLoop(set_as_default=True)
        self.bus = dbus.SessionBus()
        self.owner = dbus.service.BusName('org.micmuteforcosmic.MicMute.Indicator', self.bus, do_not_queue=True)
        self.name = dbus.service.BusName(f'org.kde.StatusNotifierItem-{os.getpid()}-1', self.bus)
        super().__init__(self.bus, '/StatusNotifierItem')
        self.values = load()
        self.t = Translator(self.values['language'])
        self.active = False
        self.next_check = 0
        self.snapshot = None
        self.icon = 'microphone-sensitivity-muted-symbolic'
        self.title = 'MicMute for COSMIC'
        self.tooltip = ''
        self.children = []
        self.loop = GLib.MainLoop()
        self.menu = Menu(self)
        self.register()
        self.bus.add_signal_receiver(self.watcher_changed, signal_name='NameOwnerChanged',
                                     dbus_interface='org.freedesktop.DBus', arg0='org.kde.StatusNotifierWatcher')
        GLib.timeout_add(300, self.refresh)
        self.refresh()

    def register(self):
        try:
            watcher = dbus.Interface(self.bus.get_object('org.kde.StatusNotifierWatcher', '/StatusNotifierWatcher'), 'org.kde.StatusNotifierWatcher')
            watcher.RegisterStatusNotifierItem(self.name.get_name())
        except dbus.DBusException:
            return False
        return True

    def watcher_changed(self, name, old, new):
        if new:
            self.register()

    def spawn(self, *args):
        self.children.append(services.launch(*args))

    def action(self, action):
        import subprocess
        self.children.append(subprocess.Popen(['systemctl', '--user', action, services.ENGINE]))
        self.next_check = 0

    @dbus.service.method(PROPS, in_signature='ss', out_signature='v')
    def Get(self, interface, name):
        return self.GetAll(interface)[name]

    @dbus.service.method(PROPS, in_signature='s', out_signature='a{sv}')
    def GetAll(self, interface):
        return {'Category': 'Hardware', 'Id': 'micmute-for-cosmic', 'Title': self.title,
                'Status': 'Active', 'WindowId': dbus.UInt32(0), 'IconName': self.icon,
                'IconPixmap': dbus.Array([], signature='(iiay)'), 'ItemIsMenu': True,
                'Menu': dbus.ObjectPath('/Menu'),
                'ToolTip': dbus.Struct((self.icon, dbus.Array([], signature='(iiay)'), 'MicMute for COSMIC', self.tooltip), signature='sa(iiay)ss')}

    @dbus.service.method(SNI, in_signature='ii', out_signature='')
    def Activate(self, x, y):
        self.spawn('--settings')

    @dbus.service.method(SNI, in_signature='ii', out_signature='')
    def SecondaryActivate(self, x, y):
        self.spawn('--settings')

    @dbus.service.method(SNI, in_signature='ii', out_signature='')
    def ContextMenu(self, x, y):
        # COSMIC reads /Menu. Hosts that call only ContextMenu still have a useful action.
        self.spawn('--settings')

    @dbus.service.signal(SNI)
    def NewIcon(self):
        pass

    @dbus.service.signal(SNI)
    def NewToolTip(self):
        pass

    @dbus.service.signal(SNI)
    def NewTitle(self):
        pass

    def refresh(self):
        self.children = [p for p in self.children if p.poll() is None]
        try:
            values = load()
        except (ValueError, OSError):
            values = self.values
        if time.monotonic() >= self.next_check:
            self.next_check = time.monotonic() + 2
            self.active = services.active()
        state = services.state()
        key = state['state'] if self.active else 'stopped'
        if values != self.values:
            self.values = values
            self.t = Translator(values['language'])
        snapshot = (key, state.get('error'), repr(values), self.active)
        if snapshot != self.snapshot:
            self.snapshot = snapshot
            if key == 'setup' and values['mode'] == 'system':
                key = 'setup_system'
            self.title = 'MicMute for COSMIC · ' + self.t(key)
            self.tooltip = self.t(state.get('error') or key) + '\n' + self.t('mode_system' if values['mode'] == 'system' else 'mode_applications') + '\n' + self.t('activation_toggle' if values['activation'] == 'toggle' else 'activation_hold') + '\n' + (shortcut_label(values['shortcut']) or self.t('not_set'))
            self.icon = ('microphone-sensitivity-high-symbolic' if key == 'open' else
                         'media-playback-stop-symbolic' if key == 'stopped' else
                         'dialog-warning-symbolic' if state.get('error') or (key.startswith('setup') or key == 'permissions') else
                         'microphone-sensitivity-muted-symbolic')
            self.NewIcon(); self.NewTitle(); self.NewToolTip()
            self.menu.revision += 1
            self.menu.LayoutUpdated(self.menu.revision, 0)
        return True

def run():
    try:
        indicator = Indicator()
        indicator.loop.run()
    except dbus.exceptions.NameExistsException:
        pass
