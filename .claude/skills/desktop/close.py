import ctypes
import sys

CLIENT_MESSAGE = 33
LONGS_OF_AN_EVENT = 24


class ClientMessage(ctypes.Structure):
    _fields_ = [
        ("type", ctypes.c_int),
        ("serial", ctypes.c_ulong),
        ("send_event", ctypes.c_int),
        ("display", ctypes.c_void_p),
        ("window", ctypes.c_ulong),
        ("message_type", ctypes.c_ulong),
        ("format", ctypes.c_int),
        ("data", ctypes.c_long * 5),
        ("rest", ctypes.c_long * LONGS_OF_AN_EVENT),
    ]


def main():
    window = int(sys.argv[1])
    x11 = ctypes.CDLL("libX11.so.6")

    x11.XOpenDisplay.restype = ctypes.c_void_p
    x11.XInternAtom.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_int]
    x11.XInternAtom.restype = ctypes.c_ulong
    x11.XSendEvent.argtypes = [ctypes.c_void_p, ctypes.c_ulong, ctypes.c_int, ctypes.c_long, ctypes.c_void_p]
    x11.XSync.argtypes = [ctypes.c_void_p, ctypes.c_int]

    display = x11.XOpenDisplay(None)
    protocols = x11.XInternAtom(display, b"WM_PROTOCOLS", 0)
    closing = x11.XInternAtom(display, b"WM_DELETE_WINDOW", 0)
    data = (ctypes.c_long * 5)(closing, 0, 0, 0, 0)
    message = ClientMessage(CLIENT_MESSAGE, 0, 1, display, window, protocols, 32, data)

    x11.XSendEvent(display, window, 0, 0, ctypes.byref(message))
    x11.XSync(display, 0)


main()
