// SPDX-License-Identifier: MIT
// target/receiver/src/receiver.cpp: the pull loop (../README.md "How it runs"). One thread does everything: it sleeps in ppoll until the
// sink has room for a burst, sends one REQUEST, sleeps until the AUDIO is whole in the socket (SO_RCVLOWAT: the kernel wakes it once for
// the header and once for the payload, not per segment), copies it into the ring and sleeps again: about three wakeups per 100 ms.
#include "receiver.hpp"

#include <arpa/inet.h>
#include <fcntl.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <poll.h>
#include <sys/resource.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>

#include <algorithm>
#include <cerrno>
#include <cstdio>
#include <cstring>

#include "wire.hpp"

namespace zf {

namespace {
void max_into(std::atomic<std::int64_t>& m, std::int64_t v) {
    std::int64_t cur = m.load(std::memory_order_relaxed);
    while (v > cur && !m.compare_exchange_weak(cur, v, std::memory_order_relaxed)) {
    }
}
bool dsd_rate(std::uint32_t frames) {   // DSD64 to DSD1024 of both families, 32 bits a frame
    for (std::uint32_t base : {44100u, 48000u})
        for (std::uint32_t m = 2; m <= 32; m *= 2)
            if (frames == base * m) return true;
    return false;
}
// the specification's socket options of both ends: TCP_NODELAY, SO_KEEPALIVE idle 5 s, interval 1 s, 3 probes; this end's receive buffer
bool sockopts(int fd, int rcvbuf) {
    int one = 1, idle = 5, intvl = 1, cnt = 3;
    return setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &one, sizeof one) == 0 && setsockopt(fd, SOL_SOCKET, SO_KEEPALIVE, &one, sizeof one) == 0 &&
           setsockopt(fd, IPPROTO_TCP, TCP_KEEPIDLE, &idle, sizeof idle) == 0 && setsockopt(fd, IPPROTO_TCP, TCP_KEEPINTVL, &intvl, sizeof intvl) == 0 &&
           setsockopt(fd, IPPROTO_TCP, TCP_KEEPCNT, &cnt, sizeof cnt) == 0 && setsockopt(fd, SOL_SOCKET, SO_RCVBUF, &rcvbuf, sizeof rcvbuf) == 0;
}
}  // namespace

Receiver::Receiver(Sink& sink, Counters& c, Options o)
    : sink_(sink), o_(o), c_conn_(c.at("zeeflow.connections")), c_streams_(c.at("zeeflow.streams")), c_requests_(c.at("zeeflow.requests")),
      c_audio_(c.at("zeeflow.audio_msgs")), c_frames_(c.at("zeeflow.frames")), c_bytes_(c.at("zeeflow.bytes")), c_busy_(c.at("zeeflow.busy_refusals")),
      c_refused_fmt_(c.at("zeeflow.refused_unsupported")), c_refused_dev_(c.at("zeeflow.refused_device")), c_end_(c.at("zeeflow.ends_end")),
      c_closed_(c.at("zeeflow.ends_close")), c_stopped_(c.at("zeeflow.ends_stop")), c_err_timeout_(c.at("zeeflow.errors_timeout")),
      c_err_malformed_(c.at("zeeflow.errors_malformed")), c_err_sink_(c.at("zeeflow.errors_sink")), c_err_socket_(c.at("zeeflow.errors_socket")),
      c_ans_max_(c.at("zeeflow.answer_us_max")), c_ans_sum_(c.at("zeeflow.answer_us_sum")), c_waits_(c.at("zeeflow.waits")),
      c_vcsw_(c.at("zeeflow.stream_vcsw")), c_ivcsw_(c.at("zeeflow.stream_ivcsw")), c_stream_ms_(c.at("zeeflow.stream_ms")),
      c_underruns_(c.at("zeeflow.underruns")), c_start_requests_(c.at("zeeflow.start_requests")), c_ans_mean_(c.at("zeeflow.answer_us_mean")) {
    if (pipe2(wake_, O_CLOEXEC | O_NONBLOCK) != 0) wake_[0] = wake_[1] = -1;
}

Receiver::~Receiver() {
    if (cfd_ >= 0) ::close(cfd_);
    if (lfd_ >= 0) ::close(lfd_);
    for (int fd : wake_)
        if (fd >= 0) ::close(fd);
}

bool Receiver::listen(std::string& why) {
    if (wake_[0] < 0) { why = "pipe2: " + std::string(std::strerror(errno)); return false; }
    lfd_ = socket(AF_INET, SOCK_STREAM | SOCK_CLOEXEC | SOCK_NONBLOCK, 0);
    if (lfd_ < 0) { why = "socket: " + std::string(std::strerror(errno)); return false; }
    int one = 1;
    // the options an accepted socket inherits; SO_RCVBUF before listen() so that the window scale offered in the SYN-ACK can grow to it
    if (setsockopt(lfd_, SOL_SOCKET, SO_REUSEADDR, &one, sizeof one) != 0 || !sockopts(lfd_, o_.rcvbuf)) {
        why = "setsockopt: " + std::string(std::strerror(errno));
        return false;
    }
    sockaddr_in a{};
    a.sin_family = AF_INET;
    a.sin_port = htons(o_.port);
    a.sin_addr.s_addr = htonl(o_.bind_addr);
    if (bind(lfd_, reinterpret_cast<sockaddr*>(&a), sizeof a) != 0 || ::listen(lfd_, 4) != 0) {
        why = "bind/listen on TCP " + std::to_string(o_.port) + ": " + std::strerror(errno);
        return false;
    }
    socklen_t l = sizeof a;
    getsockname(lfd_, reinterpret_cast<sockaddr*>(&a), &l);
    port_ = ntohs(a.sin_port);
    return true;
}

void Receiver::wake() {
    const char b = 1;
    if (wake_[1] >= 0) { [[maybe_unused]] ssize_t r = ::write(wake_[1], &b, 1); }
}

void Receiver::serve(const std::atomic<bool>& stop) {
    stop_ = &stop;
    while (!stop.load()) {
        pollfd p[2] = {{lfd_, POLLIN, 0}, {wake_[0], POLLIN, 0}};
        const int r = ppoll(p, 2, nullptr, nullptr);
        c_waits_.fetch_add(1, std::memory_order_relaxed);
        if (r < 0) continue;   // EINTR: the flag is read again
        if (p[1].revents) { char b[64]; while (::read(wake_[0], b, sizeof b) > 0) {} }
        if (stop.load()) break;
        if (!(p[0].revents & POLLIN)) continue;
        cfd_ = accept4(lfd_, nullptr, nullptr, SOCK_CLOEXEC | SOCK_NONBLOCK);
        if (cfd_ < 0) continue;
        c_conn_.fetch_add(1, std::memory_order_relaxed);
        lowat_ = 1;
        session();
        ::close(cfd_);
        cfd_ = -1;
    }
}

void Receiver::session() {
    if (!sockopts(cfd_, o_.rcvbuf)) { c_err_socket_.fetch_add(1); return; }
    std::uint8_t b[kHelloBytes];
    const Rd r = read_exact(b, kHelloBytes, mono_ns() + std::uint64_t(o_.answer_timeout_ms) * 1000000);
    if (r != Rd::Ok) { count_rd(r, "HELLO"); return; }
    Hello h;
    std::string why;
    if (!decode(b, h, why)) {
        std::fprintf(stderr, "zeeflow: malformed HELLO: %s\n", why.c_str());
        c_err_malformed_.fetch_add(1);
        return;
    }
    Ready rd;
    if (h.channels != 2 || !(h.format == kFmtS32 ? h.rate >= 8000 && h.rate <= 1536000 : h.format == kFmtDsd && dsd_rate(h.rate))) {
        rd.status = kUnsupported;
        std::fprintf(stderr, "zeeflow: refused: %u frames/s, %u channels, format %u (v1: 2 channels, S32_LE or DSD64 to DSD1024)\n", h.rate, h.channels, h.format);
    } else {
        const Sink::Open o = sink_.open(h.rate, h.format == kFmtDsd ? Format::Dsd : Format::Pcm, why);
        if (o != Sink::Open::Ok) {
            rd.status = o == Sink::Open::Unsupported ? kUnsupported : kDeviceError;
            std::fprintf(stderr, "zeeflow: refused: %s\n", why.c_str());
        }
    }
    if (rd.status != kOk) {
        (rd.status == kUnsupported ? c_refused_fmt_ : c_refused_dev_).fetch_add(1);
        const auto m = encode(rd);
        send_all(m.data(), m.size());
        return;
    }
    rd.burst_frames = h.rate / 10;
    rd.queue_frames = static_cast<std::uint32_t>(std::min<std::uint64_t>(sink_.queue_frames(), 0xffffffffu));
    const auto m = encode(rd);
    if (!send_all(m.data(), m.size())) {
        sink_.close(false);
        c_err_socket_.fetch_add(1);
        return;
    }
    stream(h.rate);
}

void Receiver::stream(std::uint32_t rate) {
    c_streams_.fetch_add(1, std::memory_order_relaxed);
    const std::uint32_t burst = rate / 10;
    buf_.resize(std::size_t(burst) * kMaxBurstsPerRequest * 8);
    rusage ru0{}, ru1{};
    getrusage(RUSAGE_THREAD, &ru0);
    const std::uint64_t t_start = mono_ns(), under0 = sink_.underruns();
    bool drain = false, first = true;
    for (;;) {
        if (stop_->load()) { c_stopped_.fetch_add(1); break; }
        std::uint64_t room = 0, fill = 0, due = 0;
        if (!sink_.room(burst, room, fill, due)) { c_err_sink_.fetch_add(1); break; }
        // no request is outstanding here: any byte already queued was not asked for, and a close ends the stream at once (a REQUEST
        // sent now would make an unasked AUDIO look like its answer). The low-water mark is 1 again, so one unasked byte wakes the wait.
        set_lowat(1);
        if (const Rd u = unasked(); u != Rd::Ok) {
            if (u == Rd::Closed) c_closed_.fetch_add(1);
            break;
        }
        if (room < burst) {   // sleep until a burst fits; the connection is watched meanwhile
            const Rd w = wait(due, true);
            if (w == Rd::Stopped) { c_stopped_.fetch_add(1); break; }
            continue;   // readable: the check above reads what it is
        }
        // one request: a burst, or at the start (or after a late answer) as many whole bursts as fit, at most three
        const std::uint32_t n = static_cast<std::uint32_t>(std::min<std::uint64_t>(room / burst, kMaxBurstsPerRequest)) * burst;
        const auto q = encode(Request{n, static_cast<std::uint32_t>(std::min<std::uint64_t>(fill, 0xffffffffu))});
        const std::uint64_t t0 = mono_ns(), deadline = t0 + std::uint64_t(o_.answer_timeout_ms) * 1000000;
        if (!send_all(q.data(), q.size())) { c_err_socket_.fetch_add(1); break; }
        c_requests_.fetch_add(1, std::memory_order_relaxed);
        if (first || n > burst) c_start_requests_.fetch_add(1, std::memory_order_relaxed);
        first = false;
        std::uint8_t hb[kAudioHeadBytes];
        Rd r = read_exact(hb, sizeof hb, deadline);
        if (r != Rd::Ok) { count_rd(r, "AUDIO"); break; }
        AudioHead ah;
        std::string why;
        if (!decode(hb, n, ah, why)) {
            std::fprintf(stderr, "zeeflow: malformed AUDIO: %s\n", why.c_str());
            c_err_malformed_.fetch_add(1);
            break;
        }
        const std::size_t bytes = std::size_t(ah.frames) * 8;
        r = read_exact(buf_.data(), bytes, deadline);
        if (r != Rd::Ok) { count_rd(r, "AUDIO payload"); break; }
        const std::int64_t us = static_cast<std::int64_t>((mono_ns() - t0) / 1000);
        max_into(c_ans_max_, us);
        c_ans_sum_.fetch_add(us, std::memory_order_relaxed);
        const std::int64_t answers = c_audio_.fetch_add(1, std::memory_order_relaxed) + 1;
        c_ans_mean_.store(c_ans_sum_.load(std::memory_order_relaxed) / answers, std::memory_order_relaxed);   // over every complete AUDIO
        c_frames_.fetch_add(ah.frames, std::memory_order_relaxed);
        c_bytes_.fetch_add(static_cast<std::int64_t>(bytes + kAudioHeadBytes), std::memory_order_relaxed);
        if (bytes && !sink_.write(buf_.data(), bytes)) { c_err_sink_.fetch_add(1); break; }
        if (ah.flags & kFlagEnd) { c_end_.fetch_add(1); drain = true; break; }
    }
    getrusage(RUSAGE_THREAD, &ru1);
    sink_.close(drain);   // END: play out what is queued; anything else: drop it at once (mute, nothing stale)
    c_vcsw_.fetch_add(ru1.ru_nvcsw - ru0.ru_nvcsw, std::memory_order_relaxed);
    c_ivcsw_.fetch_add(ru1.ru_nivcsw - ru0.ru_nivcsw, std::memory_order_relaxed);
    c_stream_ms_.fetch_add(static_cast<std::int64_t>((mono_ns() - t_start) / 1000000), std::memory_order_relaxed);
    c_underruns_.fetch_add(static_cast<std::int64_t>(sink_.underruns() - under0), std::memory_order_relaxed);
}

// with no request outstanding: Ok when nothing is queued; Closed on the sender's close; Error (counted malformed) on a queued byte
Receiver::Rd Receiver::unasked() {
    std::uint8_t peek;
    const ssize_t n = recv(cfd_, &peek, 1, MSG_PEEK | MSG_DONTWAIT);
    if (n == 0) return Rd::Closed;
    if (n > 0) {
        std::fprintf(stderr, "zeeflow: the sender sent bytes nobody asked for\n");
        c_err_malformed_.fetch_add(1);
        return Rd::Error;
    }
    if (errno == EAGAIN || errno == EWOULDBLOCK || errno == EINTR) return Rd::Ok;
    if (errno == ECONNRESET) return Rd::Closed;
    c_err_socket_.fetch_add(1);
    return Rd::Error;
}

void Receiver::count_rd(Rd r, const char* what) {
    switch (r) {
        case Rd::Closed: c_closed_.fetch_add(1); break;
        case Rd::Timeout:
            std::fprintf(stderr, "zeeflow: no %s within %d ms\n", what, o_.answer_timeout_ms);
            c_err_timeout_.fetch_add(1);
            break;
        case Rd::Stopped: c_stopped_.fetch_add(1); break;
        case Rd::Error: c_err_socket_.fetch_add(1); break;
        case Rd::Ok: break;
    }
}

void Receiver::set_lowat(int n) {
    n = std::max(1, n);
    if (n == lowat_) return;
    if (setsockopt(cfd_, SOL_SOCKET, SO_RCVLOWAT, &n, sizeof n) == 0) lowat_ = n;
}

Receiver::Rd Receiver::read_exact(std::uint8_t* p, std::size_t n, std::uint64_t deadline_ns) {
    std::size_t got = 0;
    while (got < n) {
        const ssize_t r = recv(cfd_, p + got, n - got, MSG_DONTWAIT);
        if (r > 0) { got += std::size_t(r); continue; }
        if (r == 0) return Rd::Closed;
        if (errno == EINTR) continue;
        if (errno != EAGAIN && errno != EWOULDBLOCK) return errno == ECONNRESET ? Rd::Closed : Rd::Error;
        // sleep until the rest is there: the kernel wakes the poll only once that many bytes are queued (or on a close)
        set_lowat(static_cast<int>(std::min<std::size_t>(n - got, 0x7fffffff)));
        const Rd w = wait(deadline_ns, true);
        if (w != Rd::Ok) return w;
    }
    return Rd::Ok;
}

Receiver::Rd Receiver::wait(std::uint64_t deadline_ns, bool conn) {
    for (;;) {
        if (stop_->load()) return Rd::Stopped;
        const std::uint64_t now = mono_ns();
        if (deadline_ns && now >= deadline_ns) return Rd::Timeout;
        timespec ts{}, *tp = nullptr;
        if (deadline_ns) {
            const std::uint64_t d = deadline_ns - now;
            ts = {static_cast<time_t>(d / 1000000000ull), static_cast<long>(d % 1000000000ull)};
            tp = &ts;
        }
        pollfd p[3] = {{wake_[0], POLLIN, 0}, {lfd_, POLLIN, 0}, {conn ? cfd_ : -1, POLLIN | POLLRDHUP, 0}};
        const int r = ppoll(p, 3, tp, nullptr);
        c_waits_.fetch_add(1, std::memory_order_relaxed);
        if (r < 0) continue;
        if (p[0].revents) { char b[64]; while (::read(wake_[0], b, sizeof b) > 0) {} }
        if (stop_->load()) return Rd::Stopped;
        if (p[1].revents & POLLIN) busy();
        if (p[2].revents) return Rd::Ok;
        if (r == 0) return deadline_ns ? Rd::Timeout : Rd::Ok;
    }
}

void Receiver::busy() {   // a second connection while one streams: READY status BUSY, close
    const int fd = accept4(lfd_, nullptr, nullptr, SOCK_CLOEXEC | SOCK_NONBLOCK);
    if (fd < 0) return;
    c_busy_.fetch_add(1, std::memory_order_relaxed);
    Ready r;
    r.status = kBusy;
    const auto m = encode(r);
    [[maybe_unused]] ssize_t n = send(fd, m.data(), m.size(), MSG_NOSIGNAL | MSG_DONTWAIT);
    ::close(fd);
}

bool Receiver::send_all(const std::uint8_t* p, std::size_t n) {
    std::size_t done = 0;
    while (done < n) {
        const ssize_t r = send(cfd_, p + done, n - done, MSG_NOSIGNAL | MSG_DONTWAIT);
        if (r > 0) { done += std::size_t(r); continue; }
        if (r < 0 && errno == EINTR) continue;
        if (r < 0 && (errno == EAGAIN || errno == EWOULDBLOCK)) {   // 16 bytes into an empty send buffer: never in practice
            pollfd pf{cfd_, POLLOUT, 0};
            if (poll(&pf, 1, o_.answer_timeout_ms) <= 0) return false;
            continue;
        }
        return false;
    }
    return true;
}

}  // namespace zf
