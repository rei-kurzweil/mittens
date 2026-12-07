"""Browser bridge checks: page serving, WebSocket framing and the relayed channel.

    python3 tools/mediapipe/test_web_bridge.py
"""
import base64
import functools
import http.client
import http.server
import os
import socket
import struct
import threading
import time
import unittest

import body_channel
import mchn
import web_bridge
from test_mchn import FakeEngine, decode_declaration


def masked_frame(opcode, payload):
    mask = os.urandom(4)
    body = bytes(b ^ mask[i & 3] for i, b in enumerate(payload))
    length = len(payload)
    head = bytes([0x80 | opcode])
    head += bytes([0x80 | length]) if length < 126 else bytes([0x80 | 126]) + struct.pack(">H", length)
    return head + mask + body


class BridgeTests(unittest.TestCase):
    def setUp(self):
        self.engine = FakeEngine()
        publisher = mchn.RecordPublisher(
            mchn.bind("127.0.0.1:0"), self.engine.address, body_channel.CHANNEL, body_channel.FIELDS
        )
        self.relay = web_bridge.Relay(publisher, mirror=False)
        self.server = http.server.ThreadingHTTPServer(
            ("127.0.0.1", 0), functools.partial(web_bridge.Handler, relay=self.relay)
        )
        self.server.daemon_threads = True
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.port = self.server.server_address[1]

    def tearDown(self):
        self.server.shutdown()
        self.server.server_close()
        self.engine.sock.close()

    def test_serves_the_page(self):
        connection = http.client.HTTPConnection("127.0.0.1", self.port)
        connection.request("GET", "/?model=lite")
        response = connection.getresponse()
        self.assertEqual(response.status, 200)
        self.assertIn(b"PoseLandmarker", response.read())

    def test_relays_a_websocket_frame_as_a_channel_sample(self):
        declaration, sender = self.engine.receive()
        decode_declaration(declaration)
        self.engine.ack(declaration, sender)
        deadline = time.monotonic() + 2
        while not self.relay.publisher.ready and time.monotonic() < deadline:
            time.sleep(0.02)
        self.assertTrue(self.relay.publisher.ready)

        client = socket.create_connection(("127.0.0.1", self.port), timeout=2)
        key = base64.b64encode(os.urandom(16)).decode()
        client.sendall(
            (
                "GET /ws HTTP/1.1\r\nHost: x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
                f"Sec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n"
            ).encode()
        )
        self.assertIn(b"101", client.recv(1024).split(b"\r\n")[0])
        # MediaPipe world landmarks: +Y down, +Z away from the camera.
        values = [7.5] + [v for k in range(17) for v in (0.1 * k, 0.5, 0.25, 0.9)]
        client.sendall(masked_frame(0x2, struct.pack("<69f", *values)))

        while True:
            packet, _ = self.engine.receive()
            if packet[5] == mchn.SAMPLE:
                break
        lanes = struct.unpack("<69f", packet[mchn.HEADER :])
        self.assertAlmostEqual(lanes[0], 7.5, places=5)
        order = sorted(body_channel.FIELDS)
        at = 1 + 4 * (order.index("left_shoulder") - 1)
        # left_shoulder is landmark 1 in the page's order: x = 0.1, flipped Y/Z.
        self.assertEqual(
            [round(v, 5) for v in lanes[at : at + 4]], [0.1, -0.5, -0.25, 0.9]
        )
        client.sendall(masked_frame(0x8, b""))
        client.close()


if __name__ == "__main__":
    unittest.main()
