#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""ZeeFlow v1 sender (the host's side): sends a WAV file, a DSD file (.dsf) or a test tone to a ZeeFlow receiver.

    python3 zeeflow_sender.py 192.168.1.50 music.wav
    python3 zeeflow_sender.py 192.168.1.50 music.dsf --dop
    python3 zeeflow_sender.py 192.168.1.50 --tone 1000 --rate 96000 --seconds 10

Python 3.8 or newer, standard library only. The protocol is ../zeeflow-v1.md. The sender has no clock of its own: it answers
each REQUEST with exactly one AUDIO, and the receiver's requests set the speed.
"""
import argparse
import hashlib
import math
import signal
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
FORMAT_S32 = 1               # signed 32 bit, little-endian; DoP too
FORMAT_DSD = 2               # native DSD: 4 bytes a channel in the order of time, the first bit highest
DSD_SILENCE = 0x69           # as many ones as zeros. Zeros would be the loudest possible level
DOP_MARKERS = (0x05, 0xFA)   # the top byte of the DoP frames, in turn
FLAG_END = 1
FRAME_BYTES = 8              # 2 channels x 4 bytes
MAX_BURSTS = 3               # a REQUEST asks for at most 3 bursts

TIMEOUT = 2.0                # seconds: connect, READY, the next REQUEST, one send
BUSY_RETRY, BUSY_PAUSE = 2.0, 0.1
DRAIN = 1.0                  # after END: how long to wait for the receiver to close
SEND_BUFFER = 2 << 20
DEFAULT_PACE = 100_000_000   # bytes per second

# "<" = little-endian, no padding. H = 16 bit, I = 32 bit, both unsigned.
HELLO_STRUCT = struct.Struct("<4sHHIHH16s")    # magic, type, version, rate, channels, format, reserved
READY_STRUCT = struct.Struct("<4sHHII")        # magic, type, status, burst_frames, queue_frames
REQUEST_STRUCT = struct.Struct("<4sHHII")      # magic, type, flags, frames, fill_frames
AUDIO_STRUCT = struct.Struct("<4sHHII")        # magic, type, flags, frames, reserved


class ZeeFlowError(Exception):
    """The stream could not start, or it broke."""


def set_options(sock, pace):
    """The protocol's socket options. Returns True when the kernel does the pacing."""
    sock.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
    sock.setsockopt(socket.SOL_SOCKET, socket.SO_KEEPALIVE, 1)
    idle = getattr(socket, "TCP_KEEPIDLE", getattr(socket, "TCP_KEEPALIVE", None))   # macOS has its own name for it
    wanted = [
        (socket.IPPROTO_TCP, idle, 5),
        (socket.IPPROTO_TCP, getattr(socket, "TCP_KEEPINTVL", None), 1),
        (socket.IPPROTO_TCP, getattr(socket, "TCP_KEEPCNT", None), 3),
        (socket.SOL_SOCKET, socket.SO_SNDBUF, SEND_BUFFER),
    ]
    for level, name, value in wanted:
        if name is not None:
            try:
                sock.setsockopt(level, name, value)
            except OSError:
                pass         # this system does not have it, or limits it: the stream still works
    if sys.platform != "linux":
        return False
    try:
        sock.setsockopt(socket.SOL_SOCKET, getattr(socket, "SO_MAX_PACING_RATE", 47), pace)
        return True
    except OSError:
        return False


def read_exact(sock, count, what, timeout=TIMEOUT):
    """Exactly `count` bytes within `timeout`, however TCP cuts them up."""
    data = b""
    end = time.monotonic() + timeout
    while len(data) < count:
        left = end - time.monotonic()
        if left <= 0:
            raise ZeeFlowError("no %s within %.1f s" % (what, timeout))
        sock.settimeout(left)
        try:
            part = sock.recv(count - len(data))
        except socket.timeout:
            continue
        except OSError as error:
            raise ZeeFlowError("waiting for %s: %s" % (what, error))
        if not part:
            raise ZeeFlowError("the receiver closed the connection (waiting for %s)" % what)
        data += part
    return data


def send_paced(sock, data, pace, kernel_paces):
    """Sends all of `data`. Without the kernel's pacing: 16 KiB at a time, no faster than `pace`."""
    sock.settimeout(TIMEOUT)
    try:
        if kernel_paces:
            sock.sendall(data)
            return
        start, view = time.monotonic(), memoryview(data)
        for at in range(0, len(data), 16384):
            early = at / pace - (time.monotonic() - start)
            if early > 0:
                time.sleep(early)
            sock.sendall(view[at:at + 16384])
    except OSError as error:
        raise ZeeFlowError("sending: %s" % error)


def open_stream(host, port, rate, pace, sample_format=FORMAT_S32):
    """Connects, sends HELLO, reads READY; asks a BUSY receiver again for 2 s. Returns (socket, kernel_paces)."""
    give_up = time.monotonic() + BUSY_RETRY
    while True:
        sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        try:
            kernel_paces = set_options(sock, pace)      # before connect: the buffer size is part of TCP's handshake
            sock.settimeout(TIMEOUT)
            try:
                sock.connect((host, port))
                sock.sendall(HELLO_STRUCT.pack(MAGIC, HELLO, VERSION, rate, 2, sample_format, bytes(16)))
            except OSError as error:
                raise ZeeFlowError("connect to %s:%d: %s" % (host, port, error))
            magic, kind, status, burst, _queue = READY_STRUCT.unpack(read_exact(sock, READY_STRUCT.size, "READY"))
            if magic != MAGIC or kind != READY:
                raise ZeeFlowError("malformed READY")
            if status == OK:
                if burst != rate // 10:
                    raise ZeeFlowError("malformed READY: burst_frames %d, not rate / 10" % burst)
                return sock, kernel_paces
            if status != BUSY:
                reason = {UNSUPPORTED: "it does not take this rate or format", DEVICE_ERROR: "its output failed"}
                raise ZeeFlowError("the receiver refused: " + reason.get(status, "status %d" % status))
            if time.monotonic() + BUSY_PAUSE >= give_up:
                raise ZeeFlowError("the receiver is busy with another stream")
        except BaseException:
            sock.close()
            raise
        sock.close()
        time.sleep(BUSY_PAUSE)


def finish_after_end(sock):
    """After END: no more from us, then read what still comes until the receiver closes.

    Closing at once, with an unread REQUEST waiting, would make TCP reset the connection and could cut off the last audio."""
    end = time.monotonic() + DRAIN
    try:
        sock.shutdown(socket.SHUT_WR)
        while time.monotonic() < end:
            sock.settimeout(max(0.01, end - time.monotonic()))
            if not sock.recv(4096):
                return
    except OSError:
        pass


def send_stream(host, rate, read_frames, port=PORT, pace=DEFAULT_PACE, stop=None, timeout=TIMEOUT, sample_format=FORMAT_S32):
    """Plays one stream to its end and returns the counters.

    read_frames(n) returns up to n frames as bytes (8 per frame); fewer than n means the music ends there.
    stop, a threading.Event, ends the stream early: the next REQUEST is answered with END. A source with a method last_words(n)
    (DsdSource) gives up to n frames of its silence to go with that END."""
    counters = {"requests": 0, "audio_messages": 0, "frames": 0, "bytes": 0, "answer_build_max_us": 0}
    sock, kernel_paces = open_stream(host, port, rate, pace, sample_format)
    try:
        while True:
            head = read_exact(sock, REQUEST_STRUCT.size, "REQUEST", timeout)
            magic, kind, flags, frames, _fill = REQUEST_STRUCT.unpack(head)
            if magic != MAGIC or kind != REQUEST or flags != 0:
                raise ZeeFlowError("malformed REQUEST")
            if not 1 <= frames <= MAX_BURSTS * (rate // 10):
                raise ZeeFlowError("malformed REQUEST: %d frames" % frames)
            counters["requests"] += 1
            asked_at = time.monotonic()
            end = stop is not None and stop.is_set()
            data = getattr(read_frames, "last_words", lambda n: b"")(frames) if end else read_frames(frames)
            got = len(data) // FRAME_BYTES
            end = end or got < frames
            answer = AUDIO_STRUCT.pack(MAGIC, AUDIO, FLAG_END if end else 0, got, 0) + data
            took = int((time.monotonic() - asked_at) * 1e6)
            counters["answer_build_max_us"] = max(counters["answer_build_max_us"], took)
            send_paced(sock, answer, pace, kernel_paces)
            counters["audio_messages"] += 1
            counters["frames"] += got
            counters["bytes"] += len(data)
            if end:
                finish_after_end(sock)
                return counters
    finally:
        sock.close()             # without END before it, this tells the receiver to go silent at once


def to_s32(data, width):
    """16, 24 or 32 bit little-endian PCM to 32 bit: the value moves to the top bytes, nothing is rounded."""
    if width == 4:
        return bytes(data)
    out = bytearray(len(data) // width * 4)
    for i in range(width):
        out[4 - width + i::4] = data[i::width]
    return bytes(out)


def wav_source(path):
    """(rate, read_frames) of a PCM WAV file with 1 or 2 channels; mono is sent on both."""
    wav = wave.open(path, "rb")
    width, channels = wav.getsampwidth(), wav.getnchannels()
    if width not in (2, 3, 4) or channels not in (1, 2):
        raise ZeeFlowError("%s: only 16, 24 or 32 bit PCM with 1 or 2 channels" % path)

    def read_frames(count):
        data = to_s32(wav.readframes(count), width)
        if channels == 1:
            both = bytearray(len(data) * 2)
            for i in range(4):
                both[i::8] = both[i + 4::8] = data[i::4]
            data = bytes(both)
        return data

    return wav.getframerate(), read_frames


class DsdSource:
    """DSD as frames, native or DoP (https://dsd-guide.com/dop-open-standard), beginning (100 ms) and ending (20 ms) in DSD silence.

    read_dsd(n) returns up to n bytes of each channel, (left, right), in the order of time, the first bit highest."""

    def __init__(self, dsd_rate, read_dsd, dop=False):
        self.dop, self.size = dop, 2 if dop else 4               # DSD bytes a channel has in a frame
        self.rate, self.format = dsd_rate // (8 * self.size), FORMAT_S32 if dop else FORMAT_DSD
        if self.rate not in [base * m for base in (44100, 48000) for m in ((4, 8, 16) if dop else (2, 4, 8, 16, 32))]:    # from DSD64 on
            raise ZeeFlowError("no %s at a DSD rate of %d" % ("DoP" if dop else "native DSD", dsd_rate))
        self.read_dsd, self.quiet, self.over, self.sent = read_dsd, self.rate // 10, False, 0

    def pack(self, left, right):
        frames = len(left) // self.size
        out = bytearray(frames * FRAME_BYTES)
        for channel, data in ((0, left), (4, right)):
            for i in range(self.size):                           # DoP is a little-endian word: marker on top, then the earlier byte
                out[channel + (2 - i if self.dop else i)::8] = data[i::self.size]
        if self.dop:                                             # counted over the whole stream: no burst or silence breaks the order
            for i in (0, 1):
                marks = bytes([DOP_MARKERS[(self.sent + i) % 2]]) * len(range(i, frames, 2))
                out[3 + 8 * i::16] = out[7 + 8 * i::16] = marks
        self.sent += frames
        return bytes(out)

    def silence(self, frames):
        half = bytes([DSD_SILENCE]) * (frames * self.size)
        return self.pack(half, half)

    def __call__(self, count):
        out = b""
        while len(out) < count * FRAME_BYTES:
            room = count - len(out) // FRAME_BYTES
            if self.quiet:
                n = min(room, self.quiet)
                self.quiet -= n
                out += self.silence(n)
            elif self.over:
                break
            else:
                left, right = self.read_dsd(room * self.size)
                self.over = len(left) < room * self.size
                if self.over:                                    # a last frame that is not full is filled up with silence, not zeros
                    fill = bytes([DSD_SILENCE]) * (-len(left) % self.size)
                    left, right, self.quiet = left + fill, right + fill, self.rate // 50
                out += self.pack(left, right)
        return out

    def last_words(self, frames):
        return self.silence(min(frames, self.rate // 50))


def dsf_source(path):
    """(dsd_rate, read_dsd) of a DSF file with 1 or 2 channels. DSF keeps each channel in blocks, its first bit lowest: turned round here.

    https://dsd-guide.com/sites/default/files/white-papers/DSFFileFormatSpec_E.pdf"""
    file = open(path, "rb")
    head = file.read(28 + 52 + 12)
    if len(head) < 92 or head[:4] != b"DSD " or head[28:32] != b"fmt " or head[80:84] != b"data":
        raise ZeeFlowError("%s: not a DSF file" % path)
    channels, rate, bits, samples, block = struct.unpack("<IIIQI", head[52:76])
    if channels not in (1, 2) or bits not in (1, 8) or not 0 < block <= 1 << 20:
        raise ZeeFlowError("%s: only DSF with 1 or 2 channels" % path)
    turned = bytes(int("{:08b}".format(b)[::-1], 2) if bits == 1 else b for b in range(256))
    left_over, kept = [samples // 8], [b"", b""]                 # whole bytes of each channel still to read

    def read_dsd(count):
        while len(kept[0]) < count and left_over[0]:
            blocks = [file.read(block) for _ in range(channels)]
            n = min(left_over[0], min(map(len, blocks)))
            left_over[0] = left_over[0] - n if n else 0
            for i in (0, 1):
                kept[i] += blocks[i % channels][:n].translate(turned)
        out = kept[0][:count], kept[1][:count]
        kept[:] = kept[0][count:], kept[1][count:]
        if not left_over[0]:
            file.close()
        return out

    return rate, read_dsd


def tone_source(rate, hertz, seconds, level_db=-20.0):
    """A sine wave (no dither: a test signal, not music)."""
    peak = 10 ** (level_db / 20) * (2 ** 31 - 1)
    total, position = int(rate * seconds), [0]

    def read_frames(count):
        first = position[0]
        position[0] = last = min(total, first + count)
        samples = (int(peak * math.sin(2 * math.pi * hertz * n / rate)) for n in range(first, last))
        return b"".join(struct.pack("<ii", s, s) for s in samples)

    return read_frames


def main():
    parser = argparse.ArgumentParser(description="ZeeFlow v1 sender")
    parser.add_argument("host", help="the receiver's IPv4 address")
    parser.add_argument("file", nargs="?", help="a PCM WAV file or a DSD file (.dsf)")
    parser.add_argument("--dop", action="store_true", help="send DSD as DoP, for a receiver or DAC without native DSD")
    parser.add_argument("--port", type=int, default=PORT)
    parser.add_argument("--pace", type=int, default=DEFAULT_PACE, help="bytes per second at most, 8000000 to 125000000")
    parser.add_argument("--tone", type=float, metavar="HZ", help="send a sine wave at -20 dBFS instead of a file")
    parser.add_argument("--rate", type=int, default=48000, help="the tone's sample rate")
    parser.add_argument("--seconds", type=float, default=5.0, help="the tone's length")
    args = parser.parse_args()
    if (args.file is None) == (args.tone is None):
        parser.error("give a file or --tone")
    if args.dop and not (args.file or "").lower().endswith(".dsf"):
        parser.error("--dop needs a .dsf file")
    if not 8_000_000 <= args.pace <= 125_000_000:
        parser.error("--pace must be 8000000 to 125000000")

    stop = threading.Event()
    signal.signal(signal.SIGINT, lambda *_: stop.set())      # Ctrl-C: end the stream cleanly
    digest = hashlib.sha256()
    try:
        sample_format = FORMAT_S32
        if args.file and args.file.lower().endswith(".dsf"):
            source = DsdSource(*dsf_source(args.file), dop=args.dop)
            rate, sample_format = source.rate, source.format
        elif args.file:
            rate, source = wav_source(args.file)
        else:
            rate, source = args.rate, tone_source(args.rate, args.tone, args.seconds)

        def hashed(count):
            data = source(count)
            digest.update(data)
            return data

        if sample_format == FORMAT_DSD or args.dop:              # a stop ends in DSD silence too
            def last_words(count):
                data = source.last_words(count)
                digest.update(data)
                return data
            hashed.last_words = last_words
        counters = send_stream(args.host, rate, hashed, args.port, args.pace, stop, sample_format=sample_format)
    except (ZeeFlowError, wave.Error, OSError, EOFError) as error:
        sys.exit("zeeflow_sender: %s" % error)
    print("sent rate=%d %s" % (rate, " ".join("%s=%s" % item for item in counters.items())))
    print("sha256 of the samples: " + digest.hexdigest())


if __name__ == "__main__":
    main()
