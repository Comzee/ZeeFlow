// SPDX-License-Identifier: MIT
// host/sender/src/zeeflow.cpp
// ZeeFlow v1, the sender's side (protocol/zeeflow-v1.md): the messages, the socket and the pull loop. zeeflow.hpp says what each does.
#include "zeeflow.hpp"

#include <fcntl.h>
#include <netinet/tcp.h>
#include <poll.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>

#include <algorithm>
#include <cerrno>
#include <chrono>
#include <cstring>
#include <thread>

namespace zf {
namespace {

std::int64_t now_ns() {
    timespec ts{};
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return static_cast<std::int64_t>(ts.tv_sec) * 1000000000ll + ts.tv_nsec;
}
constexpr std::int64_t ms_ns(int ms) { return static_cast<std::int64_t>(ms) * 1000000ll; }

void put16(std::uint8_t* p, std::uint16_t v) { p[0] = v & 0xff; p[1] = v >> 8; }
void put32(std::uint8_t* p, std::uint32_t v) { for (int i = 0; i < 4; i++) p[i] = (v >> (8 * i)) & 0xff; }
std::uint16_t get16(const std::uint8_t* p) { return static_cast<std::uint16_t>(p[0] | (p[1] << 8)); }
std::uint32_t get32(const std::uint8_t* p) {
    return static_cast<std::uint32_t>(p[0]) | static_cast<std::uint32_t>(p[1]) << 8 | static_cast<std::uint32_t>(p[2]) << 16 |
           static_cast<std::uint32_t>(p[3]) << 24;
}

bool header_ok(const std::uint8_t* in, std::uint16_t type, const char* what, std::string& why) {
    if (std::memcmp(in, kMagic, 4) != 0) { why = std::string(what) + ": not ZFL1 (bad magic)"; return false; }
    if (get16(in + 4) != type) { why = std::string(what) + ": type " + std::to_string(get16(in + 4)) + ", not " + std::to_string(type); return false; }
    return true;
}

int poll_ms(std::int64_t until) {
    const std::int64_t left = until - now_ns();
    if (left <= 0) return 0;
    return static_cast<int>(std::min<std::int64_t>((left + 999999) / 1000000, 60000));
}

// Reads n bytes into buf (from `have` on) before `until`. 1: all there; 0: the peer closed; -1: time out; -2: an error (errno kept);
// -3: the wake descriptor is readable (a stop), with `have` kept for the next call.
int read_full(int fd, int wake_fd, std::uint8_t* buf, std::size_t n, std::size_t& have, std::int64_t until) {
    while (have < n) {
        const ssize_t r = ::recv(fd, buf + have, n - have, 0);
        if (r > 0) { have += static_cast<std::size_t>(r); continue; }
        if (r == 0) return 0;
        if (errno == EINTR) continue;
        if (errno != EAGAIN && errno != EWOULDBLOCK) return -2;
        pollfd p[2] = {{fd, POLLIN, 0}, {wake_fd, POLLIN, 0}};
        const int ms = poll_ms(until);
        if (ms == 0) return -1;
        const int k = ::poll(p, wake_fd >= 0 ? 2 : 1, ms);
        if (k < 0 && errno != EINTR) return -2;
        if (k > 0 && wake_fd >= 0 && (p[1].revents & POLLIN)) return -3;
    }
    return 1;
}

// Sends n bytes before `until` (MSG_NOSIGNAL: a closed peer is an error, not a signal). false: why says what failed.
bool send_all(int fd, const std::uint8_t* buf, std::size_t n, std::int64_t until, std::string& why) {
    std::size_t done = 0;
    while (done < n) {
        const ssize_t r = ::send(fd, buf + done, n - done, MSG_NOSIGNAL);
        if (r > 0) { done += static_cast<std::size_t>(r); continue; }
        if (r < 0 && errno == EINTR) continue;
        if (r < 0 && errno != EAGAIN && errno != EWOULDBLOCK) { why = std::string("send: ") + std::strerror(errno); return false; }
        pollfd p{fd, POLLOUT, 0};
        const int ms = poll_ms(until);
        if (ms == 0) { why = "send: the peer took nothing for " + std::to_string(kTimeoutMs) + " ms"; return false; }
        if (::poll(&p, 1, ms) < 0 && errno != EINTR) { why = std::string("poll: ") + std::strerror(errno); return false; }
    }
    return true;
}

// The specification's socket options. false: one the kernel refused (why names it). A send buffer below 2 MiB (no CAP_NET_ADMIN for
// SO_SNDBUFFORCE and a low net.core.wmem_max) is counted, not fatal.
bool set_options(int fd, Counters& c, std::uint64_t pacing_bytes, std::string& why) {
    const int one = 1, idle = kKeepIdleS, intvl = kKeepIntervalS, cnt = kKeepCount;
    struct { int level, name; const void* v; socklen_t len; const char* what; } opts[] = {
        {IPPROTO_TCP, TCP_NODELAY, &one, sizeof one, "TCP_NODELAY"},
        {SOL_SOCKET, SO_KEEPALIVE, &one, sizeof one, "SO_KEEPALIVE"},
        {IPPROTO_TCP, TCP_KEEPIDLE, &idle, sizeof idle, "TCP_KEEPIDLE"},
        {IPPROTO_TCP, TCP_KEEPINTVL, &intvl, sizeof intvl, "TCP_KEEPINTVL"},
        {IPPROTO_TCP, TCP_KEEPCNT, &cnt, sizeof cnt, "TCP_KEEPCNT"},
    };
    for (const auto& o : opts)
        if (::setsockopt(fd, o.level, o.name, o.v, o.len) != 0) { why = std::string(o.what) + ": " + std::strerror(errno); c.err_options++; return false; }
    const std::uint64_t rate64 = pacing_bytes;
    const std::uint32_t rate32 = static_cast<std::uint32_t>(pacing_bytes);
    if (::setsockopt(fd, SOL_SOCKET, SO_MAX_PACING_RATE, &rate64, sizeof rate64) != 0 &&
        ::setsockopt(fd, SOL_SOCKET, SO_MAX_PACING_RATE, &rate32, sizeof rate32) != 0) {
        why = std::string("SO_MAX_PACING_RATE: ") + std::strerror(errno);
        c.err_options++;
        return false;
    }
    const int sb = kSendBufferBytes;
    if (::setsockopt(fd, SOL_SOCKET, SO_SNDBUFFORCE, &sb, sizeof sb) != 0) ::setsockopt(fd, SOL_SOCKET, SO_SNDBUF, &sb, sizeof sb);
    int got = 0;
    socklen_t gl = sizeof got;
    // the kernel reports twice what it was given (its bookkeeping share): 2 MiB asked and granted reads back as 4 MiB
    if (::getsockopt(fd, SOL_SOCKET, SO_SNDBUF, &got, &gl) != 0 || got / 2 < kSendBufferBytes) c.err_sndbuf_short++;
    return true;
}

int connect_once(const Endpoint& to, Counters& c, std::string& why) {
    const int fd = ::socket(AF_INET, SOCK_STREAM | SOCK_CLOEXEC | SOCK_NONBLOCK, 0);
    if (fd < 0) { why = std::string("socket: ") + std::strerror(errno); return -1; }
    if (!set_options(fd, c, to.pacing_bytes, why)) { ::close(fd); return -1; }
    if (::connect(fd, reinterpret_cast<const sockaddr*>(&to.to), sizeof to.to) != 0) {
        if (errno != EINPROGRESS) { why = std::string("connect: ") + std::strerror(errno); ::close(fd); return -1; }
        pollfd p{fd, POLLOUT, 0};
        const std::int64_t until = now_ns() + ms_ns(kTimeoutMs);
        int k;
        do k = ::poll(&p, 1, poll_ms(until)); while (k < 0 && errno == EINTR);
        if (k == 0) { why = "connect: no answer in " + std::to_string(kTimeoutMs) + " ms"; ::close(fd); return -1; }
        int err = 0;
        socklen_t el = sizeof err;
        if (k < 0 || ::getsockopt(fd, SOL_SOCKET, SO_ERROR, &err, &el) != 0 || err != 0) {
            why = std::string("connect: ") + std::strerror(k < 0 ? errno : err);
            ::close(fd);
            return -1;
        }
    }
    return fd;
}

void max_into(std::atomic<std::int64_t>& a, std::int64_t v) {
    std::int64_t cur = a.load(std::memory_order_relaxed);
    while (v > cur && !a.compare_exchange_weak(cur, v, std::memory_order_relaxed)) {}
}

}  // namespace

void put_hello(std::uint8_t out[kHelloBytes], std::uint32_t rate, std::uint16_t channels, std::uint16_t format) {
    std::memset(out, 0, kHelloBytes);
    std::memcpy(out, kMagic, 4);
    put16(out + 4, kHello);
    put16(out + 6, kVersion);
    put32(out + 8, rate);
    put16(out + 12, channels);
    put16(out + 14, format);
}

void put_audio_header(std::uint8_t out[kAudioHeaderBytes], std::uint32_t frames, bool end) {
    std::memcpy(out, kMagic, 4);
    put16(out + 4, kAudio);
    put16(out + 6, end ? kFlagEnd : 0);
    put32(out + 8, frames);
    put32(out + 12, 0);
}

bool parse_ready(const std::uint8_t in[kReadyBytes], std::uint32_t rate, Ready& r, std::string& why) {
    if (!header_ok(in, kReady, "READY", why)) return false;
    r.status = get16(in + 6);
    r.burst_frames = get32(in + 8);
    r.queue_frames = get32(in + 12);
    if (r.status == kStatusOk && r.burst_frames != rate / 10) {
        why = "READY: status 0 with burst_frames " + std::to_string(r.burst_frames) + ", not the rate / 10 (" + std::to_string(rate / 10) + ")";
        return false;
    }
    return true;
}

void finish_after_end(int fd) {
    ::shutdown(fd, SHUT_WR);
    const std::int64_t until = now_ns() + ms_ns(kDrainMs);
    std::uint8_t sink[4096];
    for (;;) {
        const ssize_t r = ::recv(fd, sink, sizeof sink, 0);
        if (r > 0) continue;
        if (r == 0) return;   // the receiver closed: everything we sent was taken
        if (errno == EINTR) continue;
        if (errno != EAGAIN && errno != EWOULDBLOCK) return;
        pollfd p{fd, POLLIN, 0};
        const int ms = poll_ms(until);
        if (ms == 0 || (::poll(&p, 1, ms) < 0 && errno != EINTR)) return;
    }
}

bool parse_request(const std::uint8_t in[kRequestBytes], Request& r, std::string& why) {
    if (!header_ok(in, kRequest, "REQUEST", why)) return false;
    if (get16(in + 6) != 0) { why = "REQUEST: flags " + std::to_string(get16(in + 6)) + ", not 0"; return false; }
    r.frames = get32(in + 8);
    r.fill_frames = get32(in + 12);
    return true;
}

int open_stream(const Endpoint& to, std::uint32_t rate, std::uint16_t channels, std::uint16_t format, Counters& c, Ready& ready, std::string& why) {
    const std::int64_t busy_until = now_ns() + ms_ns(kBusyRetryMs);
    for (;;) {
        ready = Ready{};
        ready.status = 0xffff;
        const int fd = connect_once(to, c, why);
        if (fd < 0) { c.err_connect++; return -1; }
        c.connections++;
        std::uint8_t hello[kHelloBytes];
        put_hello(hello, rate, channels, format);
        if (!send_all(fd, hello, sizeof hello, now_ns() + ms_ns(kTimeoutMs), why)) { c.err_connect++; ::close(fd); return -1; }
        std::uint8_t in[kReadyBytes];
        std::size_t have = 0;
        const int r = read_full(fd, -1, in, sizeof in, have, now_ns() + ms_ns(kTimeoutMs));
        if (r != 1) {
            why = r == 0 ? "READY: the peer closed before it answered" : r == -1 ? "READY: no answer in " + std::to_string(kTimeoutMs) + " ms"
                                                                       : std::string("READY: ") + std::strerror(errno);
            c.err_ready++;
            ::close(fd);
            return -1;
        }
        Ready got;
        if (!parse_ready(in, rate, got, why)) { c.err_ready++; ::close(fd); return -1; }
        ready = got;
        if (got.status == kStatusOk) {
            c.streams++;
            return fd;
        }
        ::close(fd);
        if (got.status == kStatusBusy) {
            c.err_busy++;
            if (now_ns() + ms_ns(kBusyPauseMs) < busy_until) {
                std::this_thread::sleep_for(std::chrono::milliseconds(kBusyPauseMs));
                continue;
            }
            why = "READY: BUSY for " + std::to_string(kBusyRetryMs) + " ms (another stream holds the receiver)";
            return -1;
        }
        c.err_refused++;
        why = got.status == kStatusUnsupported ? "READY: status 2, the rate or format is not supported"
              : got.status == kStatusDevice    ? "READY: status 3, the receiver's device failed"
                                               : "READY: status " + std::to_string(got.status);
        return -1;
    }
}

const char* exit_name(Exit e) {
    switch (e) {
        case Exit::SourceEnd: return "source-end";
        case Exit::Stopped: return "stopped";
        case Exit::StoppedNoRequest: return "stopped-no-request";
        case Exit::PeerClosed: return "peer-closed";
        case Exit::PeerSilent: return "peer-silent";
        case Exit::Malformed: return "malformed";
        case Exit::SendError: return "send-error";
        case Exit::BadBlock: return "bad-block";
    }
    return "unknown";
}

Exit run(int fd, int wake_fd, std::size_t frame_bytes, std::uint32_t max_frames, std::uint8_t* buf, Source& src, Counters& c,
         std::string& why) {
    std::uint8_t req[kRequestBytes];
    std::size_t have = 0;
    std::int64_t req_until = now_ns() + ms_ns(kTimeoutMs);   // a request is due within 2 s of READY or of the last answer
    std::int64_t drain_until = 0;                            // a stop: the request it answers with END is due by then
    for (;;) {
        if (drain_until == 0 && src.draining()) {
            drain_until = now_ns() + ms_ns(kDrainMs);
            wake_fd = -1;   // seen: never polled again (the descriptor stays readable)
        }
        const std::int64_t until = drain_until != 0 ? std::min(req_until, drain_until) : req_until;
        const int r = read_full(fd, wake_fd, req, sizeof req, have, until);
        if (r == -3) { wake_fd = -1; continue; }   // a stop: the loop sees `draining` above
        if (r != 1) {
            if (drain_until != 0) { why = "no request came to answer with END"; return Exit::StoppedNoRequest; }
            if (r == -1) { c.err_peer_silent++; why = "no request for " + std::to_string(kTimeoutMs) + " ms"; return Exit::PeerSilent; }
            c.err_peer_closed++;
            why = r == 0 ? "the receiver closed the connection" : std::string("recv: ") + std::strerror(errno);
            return Exit::PeerClosed;
        }
        have = 0;
        const std::int64_t t0 = now_ns();
        Request q;
        if (!parse_request(req, q, why)) { c.err_malformed++; return Exit::Malformed; }
        if (q.frames == 0 || q.frames > max_frames) {
            c.err_malformed++;
            why = "REQUEST for " + std::to_string(q.frames) + " frames (1 to " + std::to_string(max_frames) + ")";
            return Exit::Malformed;
        }
        c.requests++;
        src.asked(q.fill_frames);
        if (src.draining()) {   // a stop: this request is answered with END; no more of the engine's audio
            const std::size_t silent = src.farewell(buf + kAudioHeaderBytes, q.frames), bytes = silent * frame_bytes;
            put_audio_header(buf, static_cast<std::uint32_t>(silent), true);
            if (!send_all(fd, buf, kAudioHeaderBytes + bytes, now_ns() + ms_ns(kTimeoutMs), why)) { c.err_send++; return Exit::SendError; }
            c.audio_messages++;
            c.frames += static_cast<std::int64_t>(silent);
            c.bytes += static_cast<std::int64_t>(bytes);
            c.ends_sent++;
            finish_after_end(fd);
            return Exit::Stopped;
        }
        bool end = false, bad = false;
        const std::size_t got = src.fill(buf + kAudioHeaderBytes, q.frames, end, bad);
        if (bad) { c.err_bad_block++; why = "the engine's pull returned a bad block"; return Exit::BadBlock; }
        put_audio_header(buf, static_cast<std::uint32_t>(got), end);
        max_into(c.answer_build_max_ns, now_ns() - t0);
        const std::size_t payload = got * frame_bytes;
        if (!send_all(fd, buf, kAudioHeaderBytes + payload, now_ns() + ms_ns(kTimeoutMs), why)) { c.err_send++; return Exit::SendError; }
        c.audio_messages++;
        c.frames += static_cast<std::int64_t>(got);
        c.bytes += static_cast<std::int64_t>(payload);
        if (end) {
            c.ends_sent++;
            why = "the engine ended the stream";
            finish_after_end(fd);
            return Exit::SourceEnd;
        }
        req_until = now_ns() + ms_ns(kTimeoutMs);
    }
}

}  // namespace zf
