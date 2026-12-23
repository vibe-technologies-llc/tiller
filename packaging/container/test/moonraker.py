import json
import signal
import socket
import sys
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

port = int(sys.argv[1])
klippers_socket = sys.argv[2]


def is_joined():
    try:
        with socket.socket(socket.AF_UNIX) as klipper:
            klipper.connect(klippers_socket)
        return True
    except OSError:
        return False


class Answer(BaseHTTPRequestHandler):
    def do_GET(self):
        info = {"klippy_connected": is_joined(), "moonraker_version": "v0.9.3-0-gpretend"}
        body = json.dumps({"result": info}).encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


signal.signal(signal.SIGTERM, lambda *_: sys.exit(0))

try:
    server = ThreadingHTTPServer(("0.0.0.0", port), Answer)
except OSError:
    threading.Event().wait()

server.serve_forever()
