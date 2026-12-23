import socket
import sys
import threading

listener = socket.create_server(("0.0.0.0", int(sys.argv[1])))
threading.Event().wait()
