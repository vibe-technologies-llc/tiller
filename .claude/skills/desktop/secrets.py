import json
import os
import sys
from pathlib import Path

import dbus
import dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

ROOT = "/org/freedesktop/secrets"
SERVICE = "org.freedesktop.Secret.Service"
COLLECTION = "org.freedesktop.Secret.Collection"
ITEM = "org.freedesktop.Secret.Item"
PROMPT = "org.freedesktop.Secret.Prompt"
SESSION = "org.freedesktop.Secret.Session"
NOTHING = dbus.ObjectPath("/")
DEFAULT = f"{ROOT}/collection/bench"


class Refused(dbus.DBusException):
    _dbus_error_name = "org.freedesktop.DBus.Error.NotSupported"


class Store:
    def __init__(self, folder):
        self.file = folder / "secrets.json"
        self.mood_file = folder / "secrets.mood"
        self.items = json.loads(self.file.read_text()) if self.file.exists() else {}
        self.exported = {}

    def mood(self):
        return self.mood_file.read_text().strip()

    def is_locked(self):
        return self.mood() != "willing"

    def save(self):
        self.file.write_text(json.dumps(self.items, indent=2))

    def matching(self, wanted):
        return [
            dbus.ObjectPath(path)
            for path, item in self.items.items()
            if all(item["attributes"].get(name) == value for name, value in wanted.items())
        ]


class WithProperties(dbus.service.Object):
    def properties(self):
        return {}

    def changed(self, name, value):
        raise Refused(name)

    @dbus.service.method(dbus.PROPERTIES_IFACE, in_signature="ss", out_signature="v")
    def Get(self, _, name):
        return self.properties()[name]

    @dbus.service.method(dbus.PROPERTIES_IFACE, in_signature="s", out_signature="a{sv}")
    def GetAll(self, _):
        return self.properties()

    @dbus.service.method(dbus.PROPERTIES_IFACE, in_signature="ssv")
    def Set(self, _, name, value):
        self.changed(name, value)


class Item(WithProperties):
    def __init__(self, bus, path, store):
        super().__init__(bus, path)
        self.path = path
        self.store = store

    def properties(self):
        item = self.store.items[self.path]

        return {
            "Label": item["label"],
            "Locked": self.store.is_locked(),
            "Attributes": dbus.Dictionary(item["attributes"], signature="ss"),
            "Created": dbus.UInt64(0),
            "Modified": dbus.UInt64(0),
        }

    def changed(self, name, value):
        if name != "Label":
            raise Refused(name)

        self.store.items[self.path]["label"] = str(value)
        self.store.save()

    @dbus.service.method(ITEM, in_signature="o", out_signature="(oayays)")
    def GetSecret(self, session):
        secret = self.store.items[self.path]["secret"].encode()

        return (session, dbus.ByteArray(b""), dbus.ByteArray(secret), "text/plain")

    @dbus.service.method(ITEM, out_signature="o")
    def Delete(self):
        del self.store.items[self.path]
        self.store.save()
        self.remove_from_connection()
        self.store.exported.pop(self.path)
        return NOTHING


class Collection(WithProperties):
    def __init__(self, bus, store):
        super().__init__(bus, DEFAULT)
        self.bus = bus
        self.store = store

        for path in store.items:
            store.exported[path] = Item(bus, path, store)

    def properties(self):
        items = [dbus.ObjectPath(path) for path in self.store.items]

        return {
            "Label": "Bench",
            "Locked": self.store.is_locked(),
            "Items": dbus.Array(items, signature="o"),
            "Created": dbus.UInt64(0),
            "Modified": dbus.UInt64(0),
        }

    @dbus.service.method(COLLECTION, in_signature="a{ss}", out_signature="ao")
    def SearchItems(self, wanted):
        return self.store.matching(wanted)

    @dbus.service.method(COLLECTION, in_signature="a{sv}(oayays)b", out_signature="oo")
    def CreateItem(self, properties, secret, replaces):
        attributes = {str(name): str(value) for name, value in properties[f"{ITEM}.Attributes"].items()}
        known = self.store.matching(attributes) if replaces else []
        taken = [int(path.rsplit("/", 1)[1]) for path in self.store.items]
        path = str(known[0]) if known else f"{DEFAULT}/{max(taken, default=0) + 1}"

        self.store.items[path] = {
            "label": str(properties[f"{ITEM}.Label"]),
            "attributes": attributes,
            "secret": bytes(secret[2]).decode(),
        }
        self.store.save()

        if path not in self.store.exported:
            self.store.exported[path] = Item(self.bus, path, self.store)

        return (dbus.ObjectPath(path), NOTHING)


class Session(dbus.service.Object):
    @dbus.service.method(SESSION)
    def Close(self):
        pass


class Prompt(dbus.service.Object):
    def __init__(self, bus, path, store):
        super().__init__(bus, path)
        self.store = store

    @dbus.service.method(PROMPT, in_signature="s")
    def Prompt(self, _):
        if self.store.mood() == "locked":
            GLib.idle_add(self.dismiss)

    @dbus.service.method(PROMPT)
    def Dismiss(self):
        self.dismiss()

    def dismiss(self):
        self.Completed(True, dbus.Array([], signature="o"))

    @dbus.service.signal(PROMPT, signature="bv")
    def Completed(self, is_dismissed, result):
        pass


class Service(WithProperties):
    def __init__(self, bus, store):
        super().__init__(bus, ROOT)
        self.store = store

    def properties(self):
        return {"Collections": dbus.Array([dbus.ObjectPath(DEFAULT)], signature="o")}

    @dbus.service.method(SERVICE, in_signature="sv", out_signature="vo")
    def OpenSession(self, algorithm, _):
        if algorithm != "plain":
            raise Refused(algorithm)

        return ("", dbus.ObjectPath(f"{ROOT}/session/bench"))

    @dbus.service.method(SERVICE, in_signature="s", out_signature="o")
    def ReadAlias(self, _):
        return dbus.ObjectPath(DEFAULT)

    @dbus.service.method(SERVICE, in_signature="ao", out_signature="aoo")
    def Unlock(self, wanted):
        if self.store.is_locked():
            return (dbus.Array([], signature="o"), dbus.ObjectPath(f"{ROOT}/prompt/bench"))

        return (wanted, NOTHING)


def main():
    folder = Path(sys.argv[1])
    runtime = os.environ["XDG_RUNTIME_DIR"]
    is_ours = runtime.startswith("/tmp/tiller-desktop.")

    if not is_ours or os.environ["DBUS_SESSION_BUS_ADDRESS"] != f"unix:path={runtime}/bus":
        sys.exit("secrets.py: only for the bus of run.sh")

    DBusGMainLoop(set_as_default=True)

    bus = dbus.SessionBus()
    store = Store(folder)

    Service(bus, store)
    Collection(bus, store)
    Session(bus, f"{ROOT}/session/bench")
    Prompt(bus, f"{ROOT}/prompt/bench", store)

    name = dbus.service.BusName("org.freedesktop.secrets", bus, do_not_queue=True)

    GLib.MainLoop().run()
    del name


main()
