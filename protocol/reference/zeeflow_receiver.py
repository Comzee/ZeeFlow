#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""ZeeFlow v1 receiver (the target's side) with a simulated DAC: writes a WAV file or throws the samples away.

    python3 zeeflow_receiver.py --out received.wav
    python3 zeeflow_receiver.py --preload

Python 3.8 or newer, standard library only. The protocol is ../zeeflow-v1.md. The receiver is the clock: it asks for 100 ms of
audio whenever its queue has room for it. For a real target, replace SimulatedDac with something that feeds a sound device.
"""
import argparse
import hashlib
import select
import socket
import struct
import sys
import threading
import time
import wave

MAGIC = b"ZFL1"
PORT = 18900
HELLO, READY, REQUEST, AUDIO = 1, 2, 3, 4
OK, BUSY, UNSUPPORTED, DEVICE_ERROR = 0, 1, 2, 3
VERSION = 1
FORMAT_S32 = 1               # DoP too: the receiver does not see a difference
FORMAT_DSD = 2               # native DSD, the rate is the DSD rate / 32
DSD_RATES = [base * m for base in (44100, 48000) for m in (2, 4, 8, 16, 32)]       # DSD64 to DSD1024
FLAG_END = 1
FRAME_BYTES = 8
MAX_BURSTS = 3
TIMEOUT = 2.0                # seconds: for the HELLO, and from a REQUEST to the last byte of its AUDIO
RECEIVE_BUFFER = 2 << 20

HELLO_STRUCT = struct.Struct("<4sHHIHH16s")    # magic, type, version, rate, channels, format, reserved
READY_STRUCT = struct.Struct("<4sHHII")        # magic, type, status, burst_frames, queue_frames
REQUEST_STRUCT = struct.Struct("<4sHHII")      # magic, type, flags, frames, fill_frames
AUDIO_STRUCT = struct.Struct("<4sHHII")        # magic, type, flags, frames, reserved


class Closed(Exception):
    """The sender closed the connection."""


class Late(Exception):
    """The sender did not deliver in time."""


class Malformed(Exception):
    """The sender sent something the protocol does not allow."""


class Stopped(Exception):
    """This receiver is shutting down."""


class SimulatedDac:
    """A queue that a clock empties at the sample rate. Normally the clock starts with the first samples.

    With preload it starts when the whole stream is in memory (or the memory is full: then it goes on as a long queue).
    speed makes the clock run faster than real time, for tests.

    Nothing is played here, so silence is only counted. A real output that fills a gap, pads or stops must play the silence of the
    stream's format: zeros for PCM, the byte 0x69 for native DSD, where zeros are the loudest possible level. And it must close the
    device between PCM and DSD: one SimulatedDac, one stream."""

    def __init__(self, rate, queue_frames, preload=False, speed=1.0, out=None, sample_format=FORMAT_S32):
        self.rate, self.capacity, self.preload, self.speed = rate, queue_frames, preload, speed
        self.written = self.skipped = self.underruns = 0
        self.started_at = None
        self.dry = self.ended = False
        self.memory = []             # preload: the samples until the clock starts
        self.digest = hashlib.sha256()
        self.wav = self.raw = None
        if out and sample_format == FORMAT_DSD:
            self.raw = open(out, "wb")                   # the frames as they came: no WAV holds DSD
        elif out:
            self.wav = wave.open(out, "wb")
            self.wav.setparams((2, 4, rate, 0, "NONE", ""))

    def played(self):
        """Frames played so far. A clock that overtakes the queue plays silence: one underrun."""
        if self.started_at is None:
            return 0
        clock = int((time.monotonic() - self.started_at) * self.rate * self.speed) - self.skipped
        if clock > self.written:
            if not self.dry and not self.ended:      # running dry after END is how a stream finishes
                self.underruns += 1
            self.dry = True
            self.skipped += clock - self.written
            clock = self.written
        return clock

    def fill(self):
        return self.written - self.played()

    def seconds(self, frames):
        return max(0, frames) / (self.rate * self.speed)

    def start(self):
        if self.started_at is None:
            self.started_at = time.monotonic()
            for data in self.memory:
                self.output(data)
            self.memory = []

    def output(self, data):
        if self.wav:
            self.wav.writeframes(data)
        if self.raw:
            self.raw.write(data)

    def write(self, data):
        self.played()                # counts an underrun that ended just now
        self.dry = False
        self.digest.update(data)
        self.written += len(data) // FRAME_BYTES
        if self.started_at is None and self.preload:
            self.memory.append(data)
            if self.capacity - self.written < MAX_BURSTS * (self.rate // 10):
                self.start()
        else:
            self.start()
            self.output(data)

    def close(self):
        for file in (self.wav, self.raw):
            if file:
                file.close()


class Receiver:
    def __init__(self, bind="0.0.0.0", port=PORT, out=None, queue_ms=400, preload=False, preload_mb=1024, speed=1.0,
                 timeout=TIMEOUT, log=print):
        self.out, self.queue_ms, self.preload, self.preload_mb = out, queue_ms, preload, preload_mb
        self.speed, self.timeout, self.log = speed, timeout, log
        self.stop = threading.Event()
        self.counters = {name: 0 for name in (
            "connections", "streams", "requests", "audio_messages", "frames", "bytes", "underruns", "ends_end", "ends_close",
            "busy", "refused", "errors_timeout", "errors_malformed", "answer_max_us")}
        self.last_digest = None      # sha256 of the last stream's samples
        self.listener = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        if sys.platform != "win32":  # on Windows this option means something else: two programs on one port
            self.listener.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        self.set_options(self.listener)      # before listen: the buffer size is part of TCP's handshake
        self.listener.bind((bind, port))
        self.listener.listen(4)
        self.port = self.listener.getsockname()[1]

    @staticmethod
    def set_options(sock):
        idle = getattr(socket, "TCP_KEEPIDLE", getattr(socket, "TCP_KEEPALIVE", None))   # macOS has its own name for it
        for level, name, value in (
                (socket.IPPROTO_TCP, socket.TCP_NODELAY, 1),
                (socket.SOL_SOCKET, socket.SO_KEEPALIVE, 1),
                (socket.IPPROTO_TCP, idle, 5),
                (socket.IPPROTO_TCP, getattr(socket, "TCP_KEEPINTVL", None), 1),
                (socket.IPPROTO_TCP, getattr(socket, "TCP_KEEPCNT", None), 3),
                (socket.SOL_SOCKET, socket.SO_RCVBUF, RECEIVE_BUFFER)):
            if name is not None:
                try:
                    sock.setsockopt(level, name, value)
                except OSError:
                    pass             # this system does not have it, or limits it: the stream still works

    # ---- waiting, the only place this program sleeps

    def wait(self, conn, until):
        """True when conn has something to read, False when `until` has come. Meanwhile other callers are told BUSY."""
        while True:
            if self.stop.is_set():
                raise Stopped()
            left = until - time.monotonic()
            if left <= 0:
                return False
            watched = [self.listener] + ([conn] if conn else [])
            readable, _, _ = select.select(watched, [], [], min(left, 0.1))
            if self.listener in readable:
                other, _ = self.listener.accept()
                self.counters["busy"] += 1
                threading.Thread(target=self.refuse_busy, args=(other,), daemon=True).start()
            if conn in readable:
                return True

    @staticmethod
    def refuse_busy(sock):
        """READY with BUSY. The caller's HELLO is read first: closing with unread bytes could destroy the answer."""
        try:
            sock.settimeout(1.0)
            sock.recv(HELLO_STRUCT.size)
            sock.sendall(READY_STRUCT.pack(MAGIC, READY, BUSY, 0, 0))
        except OSError:
            pass
        sock.close()

    def read_exact(self, conn, count, until):
        data = bytearray()
        while len(data) < count:
            if not self.wait(conn, until):
                raise Late()
            try:
                part = conn.recv(count - len(data))
            except ConnectionError:
                raise Closed()
            if not part:
                raise Closed()
            data += part
        return bytes(data)

    # ---- the protocol

    def serve(self, once=False):
        """Streams, one after the other, until stop is set (or after the first one)."""
        try:
            while not self.stop.is_set():
                readable, _, _ = select.select([self.listener], [], [], 0.1)
                if readable:
                    conn, _ = self.listener.accept()
                    self.counters["connections"] += 1
                    streams = self.counters["streams"]
                    self.session(conn)
                    if once and self.counters["streams"] > streams:
                        break
        except Stopped:
            pass
        finally:
            self.listener.close()

    def session(self, conn):
        dac = None
        drain = False
        try:
            self.set_options(conn)
            conn.setblocking(True)
            asked = self.handshake(conn)
            if asked is None:
                return
            rate, sample_format = asked
            burst = rate // 10
            queue = self.preload_mb * 1_000_000 // FRAME_BYTES if self.preload else rate * self.queue_ms // 1000
            queue = max(queue, 4 * burst)
            try:
                dac = SimulatedDac(rate, queue, self.preload, self.speed, self.out, sample_format)
            except OSError as error:
                self.counters["refused"] += 1
                self.log("the output cannot be opened: %s" % error)
                conn.sendall(READY_STRUCT.pack(MAGIC, READY, DEVICE_ERROR, 0, 0))
                return
            conn.sendall(READY_STRUCT.pack(MAGIC, READY, OK, burst, min(queue, 0xFFFFFFFF)))
            self.counters["streams"] += 1
            self.pull(conn, dac, burst)          # returns at END
            self.counters["ends_end"] += 1
            drain = dac.ended = True
            if self.preload:
                conn.close()                     # everything is here: from now on the network is silent
                self.log("preloaded %d frames (%.1f s), playing" % (dac.written, dac.written / rate))
            dac.start()
            self.wait(None, time.monotonic() + dac.seconds(dac.fill()))      # play out
        except (Closed, ConnectionError):
            self.counters["ends_close"] += 1
        except Late:
            self.counters["errors_timeout"] += 1
            self.log("the sender was silent for %.1f s" % self.timeout)
        except Malformed as error:
            self.counters["errors_malformed"] += 1
            self.log("malformed: %s" % error)
        finally:
            conn.close()
            if dac:
                left = dac.fill()
                dac.close()
                self.last_digest = dac.digest.hexdigest()
                self.counters["underruns"] += dac.underruns
                self.log("stream over: %d frames, %s, sha256 of the samples: %s" % (
                    dac.written, "played to the end" if drain else "%d dropped" % left, self.last_digest))

    def handshake(self, conn):
        """Reads HELLO; the rate and format, or None after a refusal. READY with OK is sent by the caller, once the output is open."""
        hello = self.read_exact(conn, HELLO_STRUCT.size, time.monotonic() + self.timeout)
        magic, kind, version, rate, channels, sample_format, reserved = HELLO_STRUCT.unpack(hello)
        if magic != MAGIC or kind != HELLO or version != VERSION or reserved != bytes(16):
            raise Malformed("HELLO")
        known = 8000 <= rate <= 1536000 if sample_format == FORMAT_S32 else sample_format == FORMAT_DSD and rate in DSD_RATES
        if channels != 2 or not known:
            self.counters["refused"] += 1
            conn.sendall(READY_STRUCT.pack(MAGIC, READY, UNSUPPORTED, 0, 0))
            return None
        return rate, sample_format

    def pull(self, conn, dac, burst):
        """The pull loop: room for a burst, one REQUEST, exactly one AUDIO, and again. Returns after END."""
        while True:
            fill = dac.fill()
            bursts = min((dac.capacity - fill) // burst, MAX_BURSTS)
            # No REQUEST is open here, so anything that arrives is a close or a mistake.
            until = time.monotonic() + (0 if bursts else dac.seconds(burst - (dac.capacity - fill)) + 0.0005)
            if self.readable_now(conn) or self.wait(conn, until):
                try:
                    unasked = conn.recv(1)
                except ConnectionError:
                    raise Closed()
                if unasked:
                    raise Malformed("bytes nobody asked for")
                raise Closed()
            if not bursts:
                continue
            frames = bursts * burst
            asked_at = time.monotonic()
            until = asked_at + self.timeout
            conn.sendall(REQUEST_STRUCT.pack(MAGIC, REQUEST, 0, frames, min(fill, 0xFFFFFFFF)))
            self.counters["requests"] += 1
            magic, kind, flags, got, reserved = AUDIO_STRUCT.unpack(self.read_exact(conn, AUDIO_STRUCT.size, until))
            if magic != MAGIC or kind != AUDIO or flags & ~FLAG_END or reserved:
                raise Malformed("AUDIO header")
            if got > frames or (got == 0 and not flags & FLAG_END):
                raise Malformed("AUDIO with %d frames, asked for %d" % (got, frames))
            data = self.read_exact(conn, got * FRAME_BYTES, until)
            self.counters["answer_max_us"] = max(self.counters["answer_max_us"], int((time.monotonic() - asked_at) * 1e6))
            self.counters["audio_messages"] += 1
            self.counters["frames"] += got
            self.counters["bytes"] += len(data)
            if data:
                dac.write(data)
            if flags & FLAG_END:
                return

    @staticmethod
    def readable_now(conn):
        return bool(select.select([conn], [], [], 0)[0])


def main():
    parser = argparse.ArgumentParser(description="ZeeFlow v1 receiver with a simulated DAC")
    parser.add_argument("--bind", default="0.0.0.0", help="the IPv4 address to listen on (default: all)")
    parser.add_argument("--port", type=int, default=PORT)
    parser.add_argument("--out", metavar="WAV", help="write the samples here, native DSD as raw frames (each stream replaces the file)")
    parser.add_argument("--queue-ms", type=int, default=400, help="the queue in front of the DAC, at least 400")
    parser.add_argument("--preload", action="store_true", help="take the whole stream into memory, then play")
    parser.add_argument("--preload-mb", type=int, default=1024, help="memory for --preload; a longer stream starts when it is full")
    parser.add_argument("--speed", type=float, default=1.0, help="run the simulated DAC this many times faster")
    parser.add_argument("--once", action="store_true", help="exit after one stream")
    args = parser.parse_args()
    receiver = Receiver(args.bind, args.port, args.out, args.queue_ms, args.preload, args.preload_mb, args.speed)
    print("listening on %s:%d" % (args.bind, receiver.port), flush=True)
    try:
        receiver.serve(args.once)
    except KeyboardInterrupt:
        pass
    print(" ".join("%s=%s" % item for item in receiver.counters.items()))


if __name__ == "__main__":
    main()
