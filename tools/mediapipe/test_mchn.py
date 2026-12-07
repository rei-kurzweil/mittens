"""Protocol checks for the sidecar, mirroring src/engine/udp_channels/protocol.rs.

    python3 tools/mediapipe/test_mchn.py
"""
import socket
import struct
import time
import unittest

import body_channel
import mchn
import pose_sidecar


def decode_declaration(packet):
    assert packet[:4] == b"MCHN" and packet[4] == 1 and packet[5] == mchn.DECLARE
    assert struct.unpack_from("<Q", packet, 30)[0] == 0, "control sequence is zero"
    pos = mchn.HEADER

    def text():
        nonlocal pos
        n = packet[pos]
        value = packet[pos + 1 : pos + 1 + n].decode()
        pos += 1 + n
        return value

    name = text()
    kind, count = packet[pos], packet[pos + 1]
    pos += 2
    assert kind == 1
    fields = []
    for _ in range(count):
        field = text()
        fields.append((field, packet[pos]))
        pos += 1
    assert pos == len(packet), "no trailing declaration bytes"
    assert [f for f, _ in fields] == sorted(f for f, _ in fields), "canonical order"
    return name, fields


class FakeEngine:
    def __init__(self):
        self.sock = mchn.bind("127.0.0.1:0")
        self.sock.setblocking(True)
        self.sock.settimeout(2.0)
        self.address = self.sock.getsockname()

    def receive(self):
        return self.sock.recvfrom(mchn.MAX_DATAGRAM)

    def ack(self, packet, to):
        self.sock.sendto(mchn.header(mchn.ACK, packet[6:22], struct.unpack_from("<Q", packet, 22)[0], 0), to)


class ProtocolTests(unittest.TestCase):
    def test_body_declaration_matches_engine_schema(self):
        packet = mchn.declaration(b"\1" * 16, 1, body_channel.CHANNEL, body_channel.FIELDS)
        name, fields = decode_declaration(packet)
        self.assertEqual(name, "mediapipe.body.v1")
        self.assertEqual(len(fields), 18)
        self.assertEqual(dict(fields)["age_ms"], mchn.F32)
        self.assertEqual(dict(fields)["left_hip"], mchn.VEC4)
        self.assertLessEqual(len(packet), mchn.MAX_DATAGRAM)

    def test_lanes_follow_field_order_and_mirror(self):
        pose = pose_sidecar.synthetic_pose(0.3)
        lanes = body_channel.lanes(pose, 12.5)
        self.assertEqual(len(lanes), 17 * 4 + 1)
        self.assertEqual(lanes[0], 12.5)  # "age_ms" sorts first
        order = sorted(body_channel.FIELDS)
        at = 1 + 4 * (order.index("left_wrist") - 1)
        self.assertEqual(tuple(lanes[at : at + 4]), pose["left_wrist"])
        mirrored = body_channel.lanes(pose, 0.0, mirror=True)
        x, y, z, v = pose["right_wrist"]
        self.assertEqual(tuple(mirrored[at : at + 4]), (-x, y, z, v))

    def test_declares_until_acked_then_sends_samples(self):
        engine = FakeEngine()
        sock = mchn.bind("127.0.0.1:0")
        publisher = mchn.RecordPublisher(sock, engine.address, body_channel.CHANNEL, body_channel.FIELDS)
        lanes = body_channel.lanes(pose_sidecar.synthetic_pose(0.0), 3.0)
        self.assertFalse(publisher.write(lanes), "no samples before ACK")
        publisher.poll()
        declaration, sender = engine.receive()
        decode_declaration(declaration)
        engine.ack(declaration, sender)
        deadline = time.monotonic() + 2.0
        while not publisher.ready and time.monotonic() < deadline:
            publisher.poll()
            time.sleep(0.01)
        self.assertTrue(publisher.ready)
        for _ in range(2):
            self.assertTrue(publisher.write(lanes))
        sequences = []
        while len(sequences) < 2:
            packet, _ = engine.receive()
            if packet[5] == mchn.SAMPLE:
                self.assertEqual(len(packet), mchn.HEADER + 4 * len(lanes))
                self.assertEqual(packet[6:22], declaration[6:22], "same publisher epoch")
                sequences.append(struct.unpack_from("<Q", packet, 30)[0])
        self.assertEqual(sequences, [1, 2])
        sock.close()
        engine.sock.close()


if __name__ == "__main__":
    unittest.main()
