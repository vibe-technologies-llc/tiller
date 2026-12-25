import socket
import sys
import threading
from pathlib import Path

listener = socket.create_server(("0.0.0.0", int(sys.argv[1])))
Path(sys.argv[2]).touch()
threading.Event().wait()
