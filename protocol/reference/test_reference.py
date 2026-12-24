#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Tests of the reference sender and receiver over the loopback: python3 test_reference.py

The scripted peers here also show, message by message, what each side must do. To check a receiver of your own instead of ours,
start it (nothing may be connected to it) and run:

    ZEEFLOW_RECEIVER=192.168.1.50:18900 python3 test_reference.py ReceiverRules
"""
import hashlib
import os
import socket
import struct
import tempfile
import threading
import time
import unittest
import wave

import zeeflow_receiver as rx
import zeeflow_sender as tx

RATE = 48000                 # a receiver under test must take this rate
BURST = RATE // 10


def noise(frames):
    """Bytes that repeat nowhere near a burst's length, so a lost or doubled frame is seen."""
    out = b"".join(hashlib.sha256(struct.pack("<I", i)).digest() for i in range(frames // 4 + 1))
    return out[:frames * 8]


def bytes_source(data):
    position = [0]

    def read_frames(count):
        at = position[0]
        position[0] = at + count * 8
        return data[at:at + count * 8]

    return read_frames


class OtherReceiver:
    """A receiver that is not ours: only what can be seen from the network is checked, not its counters."""

    def __init__(self, address):
        self.host, port = address.rsplit(":", 1)
        self.port, self.counters = int(port), None

    def __enter__(self):
        return self

    def __exit__(self, *_):
        pass


def receiver_under_test(**options):
    address = os.environ.get("ZEEFLOW_RECEIVER")
    return OtherReceiver(address) if address else RunningReceiver(**options)


class RunningReceiver:
    """The reference receiver in a thread, its DAC 20 times faster than real time."""

    def __init__(self, **options):
        options.setdefault("speed", 20.0)
        self.rx = rx.Receiver(bind="127.0.0.1", port=0, log=lambda *_: None, **options)
        self.rx.host = "127.0.0.1"
        self.thread = threading.Thread(target=self.rx.serve)

    def __enter__(self):
        self.thread.start()
        return self.rx

    def __exit__(self, *_):
        self.rx.stop.set()
        self.thread.join(5)


class ScriptedSender:
    """A hand-driven sender: says exactly what the test tells it to."""

    def __init__(self, receiver):
        self.sock = socket.create_connection((receiver.host, receiver.port), timeout=3)

    def hello(self, rate=RATE, channels=2, sample_format=1, version=1, magic=b"ZFL1", kind=1, reserved=bytes(16)):
        self.sock.sendall(struct.pack("<4sHHIHH16s", magic, kind, version, rate, channels, sample_format, reserved))

    def read(self, count):
        data = b""
        while len(data) < count:
            part = self.sock.recv(count - len(data))
            if not part:
                raise EOFError
            data += part
        return data

    def ready(self):
        magic, kind, status, burst, queue = struct.unpack("<4sHHII", self.read(16))
        assert (magic, kind) == (b"ZFL1", 2)
        return status, burst, queue

    def request(self):
        magic, kind, flags, frames, fill = struct.unpack("<4sHHII", self.read(16))
        assert (magic, kind, flags) == (b"ZFL1", 3, 0)
        return frames, fill

    def audio(self, data, frames=None, flags=0, magic=b"ZFL1", kind=4, reserved=0):
        frames = len(data) // 8 if frames is None else frames
        self.sock.sendall(struct.pack("<4sHHII", magic, kind, flags, frames, reserved) + data)

    def closed(self):
        """True when the receiver closes (requests that still arrive are skipped)."""
        try:
            while self.sock.recv(4096):
                pass
            return True
        except ConnectionError:
            return True
        except socket.timeout:
            return False

    def close(self):
        self.sock.close()


def wait_for(condition, seconds=3):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if condition():
            return True
        time.sleep(0.01)
    return False


class Vectors(unittest.TestCase):
    """The hex of ../zeeflow-v1.md "Test vectors"."""

    def test_messages(self):
        def same(message, text):
            self.assertEqual(message.hex(), text.replace(" ", ""))

        same(tx.HELLO_STRUCT.pack(b"ZFL1", 1, 1, 705600, 2, 1, bytes(16)),
             "5a464c31 0100 0100 40c40a00 0200 0100 00000000000000000000000000000000")
        same(rx.READY_STRUCT.pack(b"ZFL1", 2, 0, 70560, 282240), "5a464c31 0200 0000 a0130100 804e0400")
        same(rx.READY_STRUCT.pack(b"ZFL1", 2, 1, 0, 0), "5a464c31 0200 0100 00000000 00000000")
        same(rx.REQUEST_STRUCT.pack(b"ZFL1", 3, 0, 70560, 211680), "5a464c31 0300 0000 a0130100 e03a0300")
        same(tx.AUDIO_STRUCT.pack(b"ZFL1", 4, 0, 70560, 0), "5a464c31 0400 0000 a0130100 00000000")
        same(tx.AUDIO_STRUCT.pack(b"ZFL1", 4, 1, 0, 0), "5a464c31 0400 0100 00000000 00000000")
        same(tx.AUDIO_STRUCT.pack(b"ZFL1", 4, 1, 2, 0) + struct.pack("<iiii", 0x12345600, -256, 256, -2 ** 31),
             "5a464c31 0400 0100 02000000 00000000 00563412 00ffffff 00010000 00000080")

        same(tx.HELLO_STRUCT.pack(b"ZFL1", 1, 1, 88200, 2, 2, bytes(16)),
             "5a464c31 0100 0100 88580100 0200 0200 00000000000000000000000000000000")
        left, right = bytes([1, 2, 3, 4]), bytes([0xA1, 0xA2, 0xA3, 0xA4])
        same(tx.AUDIO_STRUCT.pack(b"ZFL1", 4, 1, 1, 0) + tx.DsdSource(2822400, None).pack(left, right),
             "5a464c31 0400 0100 01000000 00000000 01020304 a1a2a3a4")
        same(tx.AUDIO_STRUCT.pack(b"ZFL1", 4, 1, 2, 0) + tx.DsdSource(2822400, None, dop=True).pack(left, right),
             "5a464c31 0400 0100 02000000 00000000 00020105 00a2a105 000403fa 00a4a3fa")

    def test_widening(self):
        self.assertEqual(tx.to_s32(struct.pack("<hh", 0x1234, -1), 2), struct.pack("<ii", 0x12340000, -65536))
        self.assertEqual(tx.to_s32(bytes([0x56, 0x34, 0x12]), 3), struct.pack("<i", 0x12345600))


class Loopback(unittest.TestCase):
    """The reference sender into the reference receiver."""

    def test_bit_exact(self):
        for frames in (20 * BURST, 20 * BURST + 1, 1, 0):        # END with and without samples
            for preload in (False, True):
                with self.subTest(frames=frames, preload=preload), RunningReceiver(preload=preload) as receiver:
                    data = noise(frames)
                    counters = tx.send_stream("127.0.0.1", RATE, bytes_source(data), receiver.port)
                    self.assertTrue(wait_for(lambda: receiver.last_digest))
                    self.assertEqual(receiver.last_digest, hashlib.sha256(data).hexdigest())
                    self.assertEqual(counters["frames"], frames)
                    self.assertEqual(counters["requests"], counters["audio_messages"])
                    self.assertEqual(receiver.counters["requests"], receiver.counters["audio_messages"])
                    self.assertEqual(receiver.counters["ends_end"], 1)

    def test_wav_file(self):
        with tempfile.TemporaryDirectory() as folder:
            source, result = os.path.join(folder, "in.wav"), os.path.join(folder, "out.wav")
            pcm24 = noise(6000)[:20000 * 2]                      # any bytes are valid 24 bit samples
            pcm24 = pcm24[:len(pcm24) // 6 * 6]
            with wave.open(source, "wb") as wav:
                wav.setparams((2, 3, 44100, 0, "NONE", ""))
                wav.writeframes(pcm24)
            with RunningReceiver(out=result) as receiver:
                rate, read_frames = tx.wav_source(source)
                tx.send_stream("127.0.0.1", rate, read_frames, receiver.port)
                self.assertTrue(wait_for(lambda: receiver.last_digest))
            with wave.open(result, "rb") as wav:
                self.assertEqual((wav.getframerate(), wav.getnchannels(), wav.getsampwidth()), (44100, 2, 4))
                self.assertEqual(wav.readframes(wav.getnframes()), tx.to_s32(pcm24, 3))

    def test_the_receiver_is_the_clock(self):
        with RunningReceiver(speed=2.0) as receiver:             # 1.2 s of music, a 0.4 s queue, twice real time
            start = time.monotonic()
            tx.send_stream("127.0.0.1", RATE, bytes_source(noise(12 * BURST)), receiver.port)
            self.assertGreater(time.monotonic() - start, 0.35)

    def test_preload_is_not_paced_by_the_clock(self):
        with RunningReceiver(speed=1.0, preload=True) as receiver:
            start = time.monotonic()
            tx.send_stream("127.0.0.1", RATE, bytes_source(noise(50 * BURST)), receiver.port)    # 5 s of music
            self.assertLess(time.monotonic() - start, 2.5)

    def test_stop_ends_with_end(self):
        stop = threading.Event()
        with RunningReceiver(speed=1.0) as receiver:
            threading.Timer(0.3, stop.set).start()
            tx.send_stream("127.0.0.1", RATE, lambda n: bytes(n * 8), receiver.port, stop=stop)
            self.assertTrue(wait_for(lambda: receiver.counters["ends_end"] == 1))

    def test_busy(self):
        with RunningReceiver() as receiver:
            first = ScriptedSender(receiver)
            first.hello()
            self.assertEqual(first.ready()[0], tx.OK)
            frames, _ = first.request()
            second = ScriptedSender(receiver)
            second.hello()
            self.assertEqual(second.ready(), (tx.BUSY, 0, 0))
            self.assertTrue(second.closed())
            first.audio(bytes(frames * 8))                       # the first stream did not notice
            first.request()
            with self.assertRaisesRegex(tx.ZeeFlowError, "busy with another"):
                pump = threading.Thread(target=self.keep_playing, args=(first,), daemon=True)
                pump.start()
                tx.send_stream("127.0.0.1", RATE, bytes_source(b""), receiver.port)
            first.close()
            second.close()

    @staticmethod
    def keep_playing(sender):
        try:
            sender.audio(bytes(BURST * 8))
            while True:
                frames, _ = sender.request()
                sender.audio(bytes(frames * 8))
        except (OSError, EOFError):
            pass


def write_dsf(path, rate, left, right, block=4096):
    """A stereo DSF file of DSD bytes in the order of time, the first bit highest: DSF wants it lowest, and pads the last block with zeros."""
    turned = bytes(int("{:08b}".format(b)[::-1], 2) for b in range(256))
    data = b""
    for at in range(0, len(left), block):
        for channel in (left, right):
            data += channel[at:at + block].translate(turned).ljust(block, b"\0")
    with open(path, "wb") as file:
        file.write(b"DSD " + struct.pack("<QQQ", 28, 92 + len(data), 0))
        file.write(b"fmt " + struct.pack("<QIIIIIIQII", 52, 1, 0, 2, 2, rate, 1, len(left) * 8, block, 0))
        file.write(b"data" + struct.pack("<Q", 12 + len(data)) + data)


class Dsd(unittest.TestCase):
    """Native DSD and DoP from a file to the receiver's output: every bit, and DSD silence where there is no music."""

    def unpack(self, frames, dop):
        """(left, right) of frames; for DoP also checks that the markers take turns from the first frame to the last."""
        if dop:
            marks = b"\x05\xfa" * (len(frames) // 16 + 1)
            self.assertEqual((frames[3::8], frames[7::8]), (marks[:len(frames) // 8],) * 2)
            self.assertEqual(set(frames[0::4]), {0})
        places = ((2, 1), (6, 5)) if dop else ((0, 1, 2, 3), (4, 5, 6, 7))
        return tuple(bytes(b for group in zip(*(frames[p::8] for p in channel)) for b in group) for channel in places)

    def test_file(self):
        music = noise(5000)
        left, right = music[:19999], music[20000:39999]          # not whole frames: the last one is filled up
        with tempfile.TemporaryDirectory() as folder:
            source, result = os.path.join(folder, "in.dsf"), os.path.join(folder, "out")
            write_dsf(source, 2822400, left, right)
            for dop in (False, True):
                with self.subTest(dop=dop), RunningReceiver(out=result) as receiver:
                    frames = tx.DsdSource(*tx.dsf_source(source), dop=dop)
                    self.assertEqual((frames.rate, frames.format), (176400, 1) if dop else (88200, 2))
                    tx.send_stream("127.0.0.1", frames.rate, frames, receiver.port, sample_format=frames.format)
                    self.assertTrue(wait_for(lambda: receiver.last_digest))
                    if dop:
                        with wave.open(result, "rb") as wav:
                            got = wav.readframes(wav.getnframes())
                    else:
                        with open(result, "rb") as file:
                            got = file.read()
                    lead, tail = b"\x69" * (2822400 // 8 // 10), b"\x69" * (2822400 // 8 // 50)
                    fill = b"\x69" * (-len(left) % (2 if dop else 4))
                    self.assertEqual(self.unpack(got, dop), (lead + left + fill + tail, lead + right + fill + tail))

    def test_stop_ends_in_silence(self):
        for dop in (False, True):
            asked, stop = [], threading.Event()

            def read_dsd(count):
                asked.append(count)
                if len(asked) == 3:
                    stop.set()
                return b"\x96" * count, b"\x96" * count

            with self.subTest(dop=dop), tempfile.TemporaryDirectory() as folder:
                result = os.path.join(folder, "out")
                with RunningReceiver(out=result) as receiver:
                    frames = tx.DsdSource(2822400, read_dsd, dop=dop)
                    tx.send_stream("127.0.0.1", frames.rate, frames, receiver.port, stop=stop, sample_format=frames.format)
                    self.assertTrue(wait_for(lambda: receiver.counters["ends_end"] == 1 and receiver.last_digest))
                with open(result, "rb") as file:
                    got = file.read()[44 if dop else 0:]
                left, right = self.unpack(got, dop)
                self.assertEqual(left, right)
                self.assertEqual(left, b"\x69" * 35280 + b"\x96" * sum(asked) + b"\x69" * 7056)

    def test_rates(self):
        for step, native, dop in ((32, 0, 0), (64, 1, 1), (256, 1, 1), (512, 1, 0), (1024, 1, 0), (2048, 0, 0)):
            for base in (44100, 48000):
                for as_dop, there in ((False, native), (True, dop)):
                    with self.subTest(step=step, base=base, dop=as_dop):
                        if there:
                            self.assertEqual(tx.DsdSource(base * step, None, as_dop).rate, base * step // (16 if as_dop else 32))
                        else:
                            self.assertRaises(tx.ZeeFlowError, tx.DsdSource, base * step, None, as_dop)

    def test_a_receiver_without_dsd(self):
        """An old receiver answers READY 2, and the sender says so: it never sends DSD as PCM instead."""
        listener = socket.create_server(("127.0.0.1", 0))
        self.addCleanup(listener.close)

        def run():
            conn, _ = listener.accept()
            with conn:
                conn.recv(32, socket.MSG_WAITALL)
                conn.sendall(struct.pack("<4sHHII", b"ZFL1", 2, 2, 0, 0))

        threading.Thread(target=run, daemon=True).start()
        frames = tx.DsdSource(2822400, lambda n: (b"", b""))
        with self.assertRaisesRegex(tx.ZeeFlowError, "does not take this rate or format"):
            tx.send_stream("127.0.0.1", frames.rate, frames, listener.getsockname()[1], sample_format=frames.format)


class ReceiverRules(unittest.TestCase):
    """What a receiver must do with a sender that stops or misbehaves."""

    def counted(self, receiver, name, count):
        if receiver.counters is not None:
            self.assertTrue(wait_for(lambda: receiver.counters[name] == count))

    def answer(self, receiver, **hello):
        """The receiver's answer to a wrong HELLO, None when it closes without one. BUSY for a moment is allowed, as in play()."""
        for _ in range(20):
            sender = ScriptedSender(receiver)
            self.addCleanup(sender.close)
            sender.hello(**hello)
            try:
                got = sender.ready()
            except (EOFError, ConnectionError):
                return sender, None
            if got[0] != tx.BUSY:
                break
            time.sleep(0.1)
        return sender, got

    def play(self, receiver):
        for _ in range(20):                      # BUSY for a moment is allowed: the last stream may still be ending
            sender = ScriptedSender(receiver)
            self.addCleanup(sender.close)
            sender.hello()
            status, burst, _ = sender.ready()
            if status != tx.BUSY:
                break
            time.sleep(0.1)
        self.assertEqual((status, burst), (tx.OK, BURST))
        return sender

    def listening_again(self, receiver):
        again = self.play(receiver)
        self.assertGreater(again.request()[0], 0)
        again.close()

    def test_requests(self):
        with receiver_under_test() as receiver:
            sender = self.play(receiver)
            for _ in range(6):
                frames, _ = sender.request()
                self.assertIn(frames, (BURST, 2 * BURST, 3 * BURST))
                sender.audio(bytes(frames * 8))
            sender.request()
            sender.audio(bytes(80))              # fewer than asked for, without END: allowed
            sender.request()

    def test_close_without_end(self):
        with receiver_under_test(speed=1.0) as receiver:
            sender = self.play(receiver)
            sender.audio(noise(sender.request()[0]))
            sender.close()
            self.counted(receiver, "ends_close", 1)
            self.counted(receiver, "ends_end", 0)
            self.listening_again(receiver)

    def test_silent_sender(self):
        with receiver_under_test(timeout=0.3) as receiver:
            sender = self.play(receiver)
            sender.request()
            self.assertTrue(sender.closed())
            self.counted(receiver, "errors_timeout", 1)
            self.listening_again(receiver)

    def test_half_an_answer_is_late_too(self):
        with receiver_under_test(timeout=0.3) as receiver:
            sender = self.play(receiver)
            frames, _ = sender.request()
            sender.audio(bytes(80), frames=frames)
            self.assertTrue(sender.closed())
            self.counted(receiver, "errors_timeout", 1)

    def test_refused(self):
        with receiver_under_test() as receiver:
            for wrong in ({"channels": 1}, {"channels": 6}, {"sample_format": 0}, {"sample_format": 3}, {"rate": 0}, {"rate": 3072000},
                          {"sample_format": 2, "rate": 44100}, {"sample_format": 2, "rate": 2822400}):    # DSD: the frame rate, not the DSD rate
                with self.subTest(wrong):
                    sender, got = self.answer(receiver, **wrong)
                    self.assertEqual(got, (tx.UNSUPPORTED, 0, 0))
                    self.assertTrue(sender.closed())
                    sender.close()

    def test_malformed_hello(self):
        with receiver_under_test() as receiver:
            for wrong in ({"magic": b"HTTP"}, {"kind": 3}, {"version": 2}, {"reserved": bytes(15) + b"\1"}):
                with self.subTest(wrong):
                    _, got = self.answer(receiver, **wrong)
                    self.assertIsNone(got)       # closed, no READY
            self.counted(receiver, "errors_malformed", 4)

    def test_malformed_audio(self):
        wrongs = (
            lambda s, n: s.audio(bytes(n * 8), magic=b"ZFL2"),
            lambda s, n: s.audio(bytes(n * 8), kind=3),
            lambda s, n: s.audio(bytes(n * 8), flags=2),
            lambda s, n: s.audio(bytes(n * 8), reserved=1),
            lambda s, n: s.audio(bytes(n * 8 + 8)),              # one frame more than asked for
            lambda s, n: s.audio(b""),                           # no frames and no END
            # Two answers to one request, in one packet: apart, a new REQUEST could come between them and make the second one right.
            lambda s, n: s.sock.sendall(struct.pack("<4sHHII", b"ZFL1", 4, 0, 1, 0) + bytes(8) + struct.pack("<4sHHII", b"ZFL1", 4, 1, 0, 0)),
        )
        for count, wrong in enumerate(wrongs):
            with self.subTest(case=count), receiver_under_test(speed=1.0) as receiver:
                sender = self.play(receiver)
                wrong(sender, sender.request()[0])
                self.assertTrue(sender.closed())
                self.counted(receiver, "errors_malformed", 1)
                self.counted(receiver, "ends_end", 0)
                self.listening_again(receiver)


class SenderRules(unittest.TestCase):
    """What a sender must do with a receiver that stops or misbehaves."""

    def against(self, script, expected, **options):
        listener = socket.create_server(("127.0.0.1", 0))
        self.addCleanup(listener.close)
        failed = []

        def run():
            conn, _ = listener.accept()
            with conn:
                try:
                    self.assertEqual(len(conn.recv(32, socket.MSG_WAITALL)), 32)
                    script(conn)
                except Exception as error:       # an exception in a thread does not fail a test by itself
                    failed.append(error)

        thread = threading.Thread(target=run)
        thread.start()
        with self.assertRaisesRegex(tx.ZeeFlowError, expected):
            tx.send_stream("127.0.0.1", RATE, lambda n: bytes(n * 8), listener.getsockname()[1], **options)
        thread.join(5)
        self.assertEqual(failed, [])

    @staticmethod
    def ready(conn, status=0, burst=BURST, magic=b"ZFL1"):
        conn.sendall(struct.pack("<4sHHII", magic, 2, status, burst, 4 * BURST))

    def test_ready(self):
        self.against(lambda c: self.ready(c, 2, 0), "does not take")
        self.against(lambda c: self.ready(c, 3, 0), "output failed")
        self.against(lambda c: self.ready(c, burst=BURST + 1), "malformed READY")
        self.against(lambda c: self.ready(c, magic=b"HTTP"), "malformed READY")
        self.against(lambda c: None, "closed")

    def test_requests(self):
        def ask(frames, flags=0, magic=b"ZFL1", kind=3):
            def script(conn):
                self.ready(conn)
                conn.sendall(struct.pack("<4sHHII", magic, kind, flags, frames, 0))
                self.assertEqual(conn.recv(1), b"")              # closed, and not one byte sent
            return script

        self.against(ask(0), "malformed REQUEST")
        self.against(ask(3 * BURST + 1), "malformed REQUEST")
        self.against(ask(BURST, flags=1), "malformed REQUEST")
        self.against(ask(BURST, magic=b"ZFL0"), "malformed REQUEST")
        self.against(ask(BURST, kind=4), "malformed REQUEST")

    def test_receiver_that_never_asks(self):
        def script(conn):
            self.ready(conn)
            self.assertEqual(conn.recv(1), b"")                  # nothing is sent unasked

        self.against(script, "no REQUEST", timeout=0.3)

    def test_two_requests_at_once(self):
        """A receiver may send several REQUESTs back to back; they are answered in order."""
        listener = socket.create_server(("127.0.0.1", 0))
        self.addCleanup(listener.close)
        data, got = noise(2 * BURST + 5), []

        def run():
            conn, _ = listener.accept()
            with conn:
                conn.recv(32, socket.MSG_WAITALL)
                self.ready(conn)
                conn.sendall(struct.pack("<4sHHII", b"ZFL1", 3, 0, BURST, 0) * 3)
                for _ in range(3):
                    _, _, flags, frames, _ = struct.unpack("<4sHHII", conn.recv(16, socket.MSG_WAITALL))
                    got.append((flags, frames, conn.recv(frames * 8, socket.MSG_WAITALL)))

        thread = threading.Thread(target=run)
        thread.start()
        tx.send_stream("127.0.0.1", RATE, bytes_source(data), listener.getsockname()[1])
        thread.join(5)
        self.assertEqual([g[:2] for g in got], [(0, BURST), (0, BURST), (1, 5)])
        self.assertEqual(b"".join(g[2] for g in got), data)


if __name__ == "__main__":
    unittest.main()
