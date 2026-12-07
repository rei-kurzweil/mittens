"""Browser MediaPipe bridge: serves web/ and relays landmarks to the engine.

The page (web/index.html) runs Pose Landmarker in the browser (WebAssembly,
CPU by default) and sends one binary WebSocket message per camera frame:
69 little-endian float32 values, `age_ms` then (x, y, z, visibility) for each
body_channel.LANDMARKS entry in order, as MediaPipe world landmarks. This
bridge converts them exactly as pose_sidecar.py does and publishes the same
`mediapipe.body.v1` channel, so scenes cannot tell the two apart.

Standard library only: no MediaPipe wheel, any Python 3.
"""
import argparse
import base64
import functools
import hashlib
import http.server
import pathlib
import struct
import threading
import time

import body_channel
import mchn

HERE = pathlib.Path(__file__).resolve().parent
WEB = HERE / "web"
MODELS = HERE / "models"
WS_GUID = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11"
MESSAGE = struct.Struct("<" + "f" * (1 + 4 * len(body_channel.LANDMARKS)))


class Relay:
    """Owns the channel publisher; WebSocket threads write, a timer thread polls."""

    def __init__(self, publisher, mirror):
        self.publisher = publisher
        self.mirror = mirror
        self.lock = threading.Lock()
        self.sent = 0
        threading.Thread(target=self._poll, daemon=True).start()

    def _poll(self):
        while True:
            with self.lock:
                self.publisher.poll()
            time.sleep(0.05)

    def frame(self, payload):
        if len(payload) != MESSAGE.size:
            return
        values = MESSAGE.unpack(payload)
        points = {
            name: body_channel.from_mediapipe(*values[1 + 4 * k : 5 + 4 * k])
            for k, name in enumerate(body_channel.LANDMARKS)
        }
        with self.lock:
            if self.publisher.write(body_channel.lanes(points, values[0], self.mirror)):
                self.sent += 1


class Handler(http.server.SimpleHTTPRequestHandler):
    extensions_map = {
        **http.server.SimpleHTTPRequestHandler.extensions_map,
        ".mjs": "text/javascript",
        ".js": "text/javascript",
        ".wasm": "application/wasm",
        ".task": "application/octet-stream",
    }

    def __init__(self, *args, relay=None, **kwargs):
        self.relay = relay
        super().__init__(*args, directory=str(WEB), **kwargs)

    def log_message(self, format, *args):
        pass

    def translate_path(self, path):
        clean = path.split("?", 1)[0].split("#", 1)[0]
        if clean.startswith("/models/"):
            return str(MODELS / pathlib.PurePosixPath(clean).name)
        return super().translate_path(path)

    def do_GET(self):
        if self.path.split("?", 1)[0] != "/ws":
            return super().do_GET()
        key = self.headers.get("Sec-WebSocket-Key")
        if not key or self.headers.get("Upgrade", "").lower() != "websocket":
            return self.send_error(400)
        accept = base64.b64encode(hashlib.sha1((key + WS_GUID).encode()).digest()).decode()
        self.send_response(101)
        self.send_header("Upgrade", "websocket")
        self.send_header("Connection", "Upgrade")
        self.send_header("Sec-WebSocket-Accept", accept)
        self.end_headers()
        self.wfile.flush()
        print("[web] page connected", flush=True)
        try:
            self._websocket()
        except (ConnectionError, OSError):
            pass
        print("[web] page disconnected", flush=True)
        self.close_connection = True

    def _websocket(self):
        while True:
            head = self.rfile.read(2)
            if len(head) < 2:
                return
            opcode = head[0] & 0x0F
            length = head[1] & 0x7F
            if length == 126:
                length = struct.unpack(">H", self.rfile.read(2))[0]
            elif length == 127:
                length = struct.unpack(">Q", self.rfile.read(8))[0]
            mask = self.rfile.read(4) if head[1] & 0x80 else b"\0\0\0\0"
            data = bytearray(self.rfile.read(length))
            for i in range(len(data)):
                data[i] ^= mask[i & 3]
            if opcode == 0x8:  # close
                self._send(0x8, b"")
                return
            if opcode == 0x9:  # ping
                self._send(0xA, bytes(data))
            elif opcode == 0x2:
                self.relay.frame(bytes(data))

    def _send(self, opcode, payload):
        self.wfile.write(bytes([0x80 | opcode, len(payload)]) + payload)
        self.wfile.flush()


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--engine", default="127.0.0.1:7300", help="MediaPipeTracking listen address")
    parser.add_argument("--bind", default="127.0.0.1:7301", help="UDP address; the component's .from() must match")
    parser.add_argument("--http", default="127.0.0.1:7380", help="page address (keep on localhost for camera access)")
    parser.add_argument("--mirror-input", action="store_true", help="the camera delivers mirrored frames")
    args = parser.parse_args()

    sock = mchn.bind(args.bind)
    publisher = mchn.RecordPublisher(
        sock, mchn.parse_address(args.engine), body_channel.CHANNEL, body_channel.FIELDS
    )
    relay = Relay(publisher, args.mirror_input)
    host, port = mchn.parse_address(args.http)
    server = http.server.ThreadingHTTPServer((host, port), functools.partial(Handler, relay=relay))
    server.daemon_threads = True
    print(f"[web] page http://{args.http}/  udp {args.bind} -> {args.engine} ({body_channel.CHANNEL})", flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        publisher.withdraw()


if __name__ == "__main__":
    main()
