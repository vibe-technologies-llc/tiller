import json
import signal
import sys
from pathlib import Path

import dbus
import dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

WATCHER = "org.kde.StatusNotifierWatcher"
ITEM = "org.kde.StatusNotifierItem"
MENU = "com.canonical.dbusmenu"
NOTIFICATIONS = "org.freedesktop.Notifications"
BETWEEN_LOOKS = 500


class Tray(dbus.service.Object):
    def __init__(self, bus, folder):
        super().__init__(bus, "/StatusNotifierWatcher")
        self.bus = bus
        self.folder = folder
        self.service = None

    @dbus.service.method(WATCHER, in_signature="s")
    def RegisterStatusNotifierItem(self, service):
        self.service = str(service)

    @dbus.service.method(dbus.PROPERTIES_IFACE, in_signature="ss", out_signature="v")
    def Get(self, _, name):
        return {"IsStatusNotifierHostRegistered": True, "ProtocolVersion": 0}[name]

    def look(self):
        if self.service is None:
            return True

        try:
            item = self.bus.get_object(self.service, "/StatusNotifierItem", introspect=False)
            menu = self.bus.get_object(self.service, "/MenuBar", introspect=False)
            _, _, headline, words = item.Get(ITEM, "ToolTip", dbus_interface=dbus.PROPERTIES_IFACE)
            pictures = item.Get(ITEM, "IconPixmap", dbus_interface=dbus.PROPERTIES_IFACE)
            _, (_, _, entries) = menu.GetLayout(0, -1, dbus.Array([], signature="s"), dbus_interface=MENU)
        except dbus.DBusException:
            (self.folder / "tray.json").unlink(missing_ok=True)
            return True

        shown = {
            "service": self.service,
            "headline": str(headline),
            "words": str(words),
            "menu": [
                [int(entry[0]), str(entry[1].get("label", "-")), bool(entry[1].get("enabled", True))]
                for entry in entries
            ],
        }
        (self.folder / "tray.json").write_text(json.dumps(shown, indent=2, ensure_ascii=False))
        width, height, argb = max(pictures, key=lambda picture: picture[0])
        pixels = bytes(argb)
        rgba = b"".join(pixels[at + 1 : at + 4] + pixels[at : at + 1] for at in range(0, len(pixels), 4))
        head = f"P7\nWIDTH {width}\nHEIGHT {height}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n"
        (self.folder / "tray.pam").write_bytes(head.encode() + rgba)
        return True


class Notifications(dbus.service.Object):
    def __init__(self, bus, folder):
        super().__init__(bus, "/org/freedesktop/Notifications")
        self.file = folder / "notices.json"
        self.told = []

    @dbus.service.method(NOTIFICATIONS, out_signature="as")
    def GetCapabilities(self):
        return ["actions", "body", "body-markup"]

    @dbus.service.method(NOTIFICATIONS, in_signature="susssasa{sv}i", out_signature="u")
    def Notify(self, _app, _replaces, _icon, title, body, _actions, hints, _lasts):
        self.told.append({"title": title, "body": body, "urgency": int(hints.get("urgency", 1))})
        self.file.write_text(json.dumps(self.told, indent=2, ensure_ascii=False))
        return len(self.told)

    @dbus.service.signal(NOTIFICATIONS, signature="us")
    def ActionInvoked(self, notice, action):
        pass

    def press_the_last(self):
        self.ActionInvoked(len(self.told), "default")
        return True


def main():
    DBusGMainLoop(set_as_default=True)

    folder = Path(sys.argv[1])
    bus = dbus.SessionBus()
    tray = Tray(bus, folder)
    notifications = Notifications(bus, folder)
    names = [dbus.service.BusName(name, bus) for name in (WATCHER, NOTIFICATIONS)]

    GLib.unix_signal_add(GLib.PRIORITY_DEFAULT, signal.SIGUSR1, notifications.press_the_last)

    GLib.timeout_add(BETWEEN_LOOKS, tray.look)
    GLib.MainLoop().run()
    del names


main()
