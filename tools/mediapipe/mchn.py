"""Minimal typed-channel (MCHN v1) publisher for one numeric record channel.

Speaks the wire format in docs/spec/typed-udp-channel-wire.md, publisher side
only: Declare until acknowledged (and every 250 ms after, as a heartbeat), then
unreliable latest-value Samples. Standard library only, so it can be tested
without MediaPipe installed.
"""
import os
import socket
import struct
import time

MAGIC = b"MCHN"
VERSION = 1
DECLARE, ACK, SAMPLE, WITHDRAW, REJECT = 1, 2, 3, 4, 5
HEADER = 38
MAX_DATAGRAM = 1200
F32, VEC2, VEC3, VEC4 = 1, 2, 3, 4
WIDTH = {F32: 1, VEC2: 2, VEC3: 3, VEC4: 4}
RETRY = 0.25
TIMEOUT = 3.0


def header(kind, epoch, channel, sequence):
    return MAGIC + bytes([VERSION, kind]) + epoch + struct.pack("<QQ", channel, sequence)


def _text(value):
    raw = value.encode("utf-8")
    if not 1 <= len(raw) <= 96 or b"\0" in raw:
        raise ValueError(f"invalid channel/field name {value!r}")
    return bytes([len(raw)]) + raw


def declaration(epoch, channel, name, fields):
    """`fields` maps field name -> tag; record fields go in canonical (sorted) order."""
    if not 1 <= len(fields) <= 32:
        raise ValueError("record must contain 1..=32 fields")
    out = header(DECLARE, epoch, channel, 0) + _text(name) + bytes([1, len(fields)])
    for field in sorted(fields):
        out += _text(field) + bytes([fields[field]])
    return out


class RecordPublisher:
    """Publishes one record channel from a bound socket to one engine address."""

    def __init__(self, sock, engine, name, fields):
        self.sock = sock
        self.engine = engine
        self.order = sorted(fields)
        self.lanes = sum(WIDTH[fields[f]] for f in self.order)
        self.epoch = os.urandom(16)
        self.channel = 1
        self.sequence = 0
        self.declaration = declaration(self.epoch, self.channel, name, fields)
        self.sample_header = struct.Struct("<4sBB16sQQ")
        self.payload = struct.Struct("<" + "f" * self.lanes)
        if HEADER + self.payload.size > MAX_DATAGRAM:
            raise ValueError("record does not fit one datagram")
        self.last_declare = None
        self.last_ack = None
        self.rejected = False

    @property
    def ready(self):
        return (
            self.last_ack is not None
            and not self.rejected
            and time.monotonic() - self.last_ack < TIMEOUT
        )

    def poll(self, now=None):
        """Drain ACK/REJECT replies and resend the declaration when due."""
        now = time.monotonic() if now is None else now
        while True:
            try:
                data, sender = self.sock.recvfrom(MAX_DATAGRAM)
            except (BlockingIOError, InterruptedError):
                break
            except ConnectionResetError:
                # Windows reports an earlier send to a closed port here.
                continue
            if len(data) != HEADER or data[:4] != MAGIC or data[4] != VERSION:
                continue
            kind = data[5]
            epoch = data[6:22]
            channel = struct.unpack_from("<Q", data, 22)[0]
            if epoch != self.epoch or channel != self.channel:
                continue
            if kind == ACK:
                if not self.ready:
                    print(f"[mchn] engine {sender[0]}:{sender[1]} acknowledged", flush=True)
                self.last_ack = now
                self.rejected = False
            elif kind == REJECT and not self.rejected:
                self.rejected = True
                self.last_ack = None
                print("[mchn] engine rejected the channel schema (version mismatch?)", flush=True)
        if self.last_declare is None or now - self.last_declare >= RETRY:
            self.last_declare = now
            self._send(self.declaration)

    def write(self, values):
        """Send one sample; `values` are f32 lanes in canonical field order."""
        if not self.ready:
            return False
        self.sequence += 1
        packet = self.sample_header.pack(
            MAGIC, VERSION, SAMPLE, self.epoch, self.channel, self.sequence
        ) + self.payload.pack(*values)
        return self._send(packet)

    def withdraw(self):
        self._send(header(WITHDRAW, self.epoch, self.channel, 0))

    def _send(self, packet):
        try:
            self.sock.sendto(packet, self.engine)
            return True
        except (BlockingIOError, ConnectionRefusedError, ConnectionResetError):
            return False


def bind(address):
    host, port = parse_address(address)
    sock = socket.socket(socket.AF_INET6 if ":" in host else socket.AF_INET, socket.SOCK_DGRAM)
    sock.bind((host, port))
    sock.setblocking(False)
    return sock


def parse_address(text):
    host, _, port = text.rpartition(":")
    return host.strip("[]"), int(port)
