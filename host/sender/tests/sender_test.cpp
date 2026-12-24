// SPDX-License-Identifier: MIT
// host/sender/tests/sender_test.cpp: the sender through its C interface (zf_sender.h) to a scripted receiver on a loopback TCP pair. No root, no
// network beyond the loopback, no sound device.
//
// What it holds: the messages byte for byte (HELLO, the AUDIO header, READY and REQUEST parsed and refused); the endpoint's syntax and its
// pace; the specification's socket options read back from a connected socket; open's checks and the calls' rules (states, callbacks, two at
// once); the pull loop with varying request sizes, one AUDIO per REQUEST with exactly the frames asked, every payload byte the engine's
// stream in order, from a source that returns the hint and from ones that return other block sizes, and nothing sent without a request; a
// stop answered with END at the next request, then the close; a stop with no request coming; a restart and a rate change on the same
// output; the source's end, a bad block and a late pull; the receiver closing, falling silent, or asking wrongly; BUSY asked again, BUSY for
// good, the other refusals and no listener; the stream thread's priority; the counters and their file.
#include <arpa/inet.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <poll.h>
#include <sched.h>
#include <sys/socket.h>
#include <unistd.h>

#include <atomic>
#include <chrono>
#include <cstdio>
#include <cstring>
#include <functional>
#include <string>
#include <thread>
#include <tuple>
#include <vector>

#include "zf_sender.h"
#include "zeeflow.hpp"
#include "sender.hpp"

namespace {

int g_checks = 0, g_failed = 0;
#define CHECK(cond, ...)                                                                                                       \
    do {                                                                                                                       \
        ++g_checks;                                                                                                            \
        if (!(cond)) { ++g_failed; std::printf("FAIL %s:%d: %s: ", __FILE__, __LINE__, #cond); std::printf(__VA_ARGS__); std::printf("\n"); } \
    } while (0)

// the stream's rate and its burst (rate / 10): 705600 unless a test sets another (set_rate) before it starts the output
std::uint32_t kRate = 705600, kBurst = kRate / 10;
void set_rate(std::uint32_t rate) { kRate = rate; kBurst = rate / 10; }
constexpr std::size_t kFrameBytes = 8;

void put16(std::uint8_t* p, std::uint16_t v) { p[0] = v & 0xff; p[1] = v >> 8; }
void put32(std::uint8_t* p, std::uint32_t v) { for (int i = 0; i < 4; i++) p[i] = (v >> (8 * i)) & 0xff; }
std::uint16_t get16(const std::uint8_t* p) { return static_cast<std::uint16_t>(p[0] | (p[1] << 8)); }
std::uint32_t get32(const std::uint8_t* p) { return p[0] | p[1] << 8 | p[2] << 16 | static_cast<std::uint32_t>(p[3]) << 24; }

// the engine's stream: frame k is the two words 2k and 2k + 1 (little-endian), so any byte says where in the stream it sits
std::uint8_t stream_byte(std::uint64_t i) {
    const std::uint64_t word = i / 4;
    return static_cast<std::uint8_t>(static_cast<std::uint32_t>(word) >> (8 * (i % 4)));
}

// ---------------------------------------------------------------- the engine's side (the pull callback)

struct Src {
    std::vector<std::uint8_t> block;   // the block handed out (valid until the next pull)
    std::uint64_t next = 0;            // the next frame of the stream
    std::uint64_t limit = UINT64_MAX;  // frames before ZF_PULL_END
    std::size_t fixed_frames = 0;      // 0: exactly the hint (the engine); else this many frames per block whatever the hint
    std::atomic<int> pulls{0}, connected{0}, disconnected{0}, events{0};
    std::atomic<int> last_reason{-1};
    std::atomic<std::uint64_t> last_count{0};   // the last DISCONNECTED's number
};

int pull(void* user, size_t hint, zf_block* out) {
    Src& s = *static_cast<Src*>(user);
    s.pulls++;
    if (s.next >= s.limit) return ZF_PULL_END;
    std::size_t frames = s.fixed_frames ? s.fixed_frames : hint / kFrameBytes;
    frames = static_cast<std::size_t>(std::min<std::uint64_t>(frames, s.limit - s.next));
    // reserved once in main's sizes: the test's callback does not allocate after the first block of the largest size
    s.block.resize(frames * kFrameBytes);
    for (std::size_t i = 0; i < s.block.size(); i++) s.block[i] = stream_byte(s.next * kFrameBytes + i);
    s.next += frames;
    out->data = s.block.data();
    out->bytes = s.block.size();
    return ZF_PULL_BLOCK;
}

void on_event(void* user, const zf_event* ev) {
    Src& s = *static_cast<Src*>(user);
    s.events++;
    if (ev->kind == ZF_EVENT_CONNECTED) s.connected++;
    if (ev->kind == ZF_EVENT_DISCONNECTED) { s.disconnected++; s.last_reason = ev->reason; s.last_count = ev->count; }
}

zf_callbacks callbacks(Src& s) {
    zf_callbacks cb{};
    cb.struct_size = sizeof cb;
    cb.pull = pull;
    cb.event = on_event;
    cb.user = &s;
    return cb;
}

// ---------------------------------------------------------------- the receiver, scripted

bool read_n(int fd, void* buf, std::size_t n, int timeout_ms) {
    std::size_t have = 0;
    auto* b = static_cast<std::uint8_t*>(buf);
    while (have < n) {
        pollfd p{fd, POLLIN, 0};
        if (::poll(&p, 1, timeout_ms) <= 0) return false;
        const ssize_t r = ::recv(fd, b + have, n - have, 0);
        if (r <= 0) return false;
        have += static_cast<std::size_t>(r);
    }
    return true;
}
bool write_n(int fd, const void* buf, std::size_t n) { return ::send(fd, buf, n, MSG_NOSIGNAL) == static_cast<ssize_t>(n); }

// true when the peer sends nothing for `ms` (and has not closed)
bool quiet_for(int fd, int ms) {
    pollfd p{fd, POLLIN, 0};
    return ::poll(&p, 1, ms) == 0;
}
// true when the peer closes within `ms` with nothing more sent
bool closes_within(int fd, int ms) {
    pollfd p{fd, POLLIN, 0};
    if (::poll(&p, 1, ms) <= 0) return false;
    std::uint8_t b;
    return ::recv(fd, &b, 1, 0) == 0;
}

struct Receiver {
    enum class End { WaitEnd, Close, Silent, Malformed, TooLarge, KeepAsking };
    int lfd = -1;
    std::uint16_t port = 0;
    std::thread th;
    // the script
    std::vector<std::uint16_t> statuses{0};   // READY's status for each connection in turn (the last repeats)
    std::vector<std::uint32_t> requests;      // the requests of a stream
    std::vector<std::uint32_t> fills;         // the queue level each of them names (none: all that was asked for so far)
    End end = End::WaitEnd;
    int keep_asking_ms = 20;                  // KeepAsking: one burst request every this many ms until END
    int connections_to_serve = 1;             // streams served (READY 0) before the listener's thread ends
    // what it saw
    std::atomic<int> accepted{0}, streams{0};
    std::vector<std::uint8_t> hello;          // the last HELLO
    std::vector<std::uint32_t> hello_rates, ready_bursts;   // each stream's HELLO rate and the burst its READY named
    std::vector<std::uint8_t> got;            // every payload byte of every AUDIO, in order
    std::vector<std::uint32_t> answered;      // the frames of each AUDIO
    std::vector<bool> answer_ok;              // each AUDIO's frames <= its request and its reserved field 0
    std::atomic<bool> saw_end{false}, end_frames_zero{false}, closed_after_end{false}, quiet_after_script{false}, eof_without_end{false};
    std::atomic<bool> done{false};
    std::atomic<bool> go_end{false};          // WaitEnd: the test is about to stop the output
    std::atomic<int> streams_done{0};         // streams whose recording is complete and whose socket is closed
    std::uint32_t burst_override = 0;         // READY's burst_frames when not 0 (a malformed READY)
    bool pipelined = false;                   // send the script's requests back to back, then read the answers
    std::atomic<std::size_t> n_answered{0};   // answered.size(), for the test's thread

    Receiver() {
        lfd = ::socket(AF_INET, SOCK_STREAM | SOCK_CLOEXEC, 0);
        sockaddr_in a{};
        a.sin_family = AF_INET;
        a.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
        ::bind(lfd, reinterpret_cast<sockaddr*>(&a), sizeof a);
        ::listen(lfd, 4);
        socklen_t l = sizeof a;
        ::getsockname(lfd, reinterpret_cast<sockaddr*>(&a), &l);
        port = ntohs(a.sin_port);
    }
    ~Receiver() {
        if (th.joinable()) th.join();
        if (lfd >= 0) ::close(lfd);
    }
    std::string endpoint() const { return "zeeflow:127.0.0.1:" + std::to_string(port); }

    void ready(int fd, std::uint16_t status) {
        std::uint8_t r[16] = {'Z', 'F', 'L', '1'};
        put16(r + 4, 2);
        put16(r + 6, status);
        const std::uint32_t burst = hello.size() == 32 ? get32(hello.data() + 8) / 10 : kBurst;   // the receiver's answer: rate / 10 of the HELLO's rate
        const std::uint32_t named = status == 0 ? (burst_override ? burst_override : burst) : 0;
        if (status == 0) { hello_rates.push_back(get32(hello.data() + 8)); ready_bursts.push_back(named); }
        put32(r + 8, named);
        put32(r + 12, 4 * burst);
        write_n(fd, r, sizeof r);
    }
    static void request(int fd, std::uint32_t frames, std::uint32_t fill, std::uint16_t type = 3, std::uint16_t flags = 0) {
        std::uint8_t q[16] = {'Z', 'F', 'L', '1'};
        put16(q + 4, type);
        put16(q + 6, flags);
        put32(q + 8, frames);
        put32(q + 12, fill);
        write_n(fd, q, sizeof q);
    }
    // one AUDIO for a request of `asked` frames; false when none came
    bool audio(int fd, std::uint32_t asked, bool& end) {
        std::uint8_t h[16];
        if (!read_n(fd, h, sizeof h, 3000)) return false;
        const bool shape = std::memcmp(h, "ZFL1", 4) == 0 && get16(h + 4) == 4 && get32(h + 12) == 0;
        const std::uint32_t frames = get32(h + 8);
        end = (get16(h + 6) & 1) != 0;
        answer_ok.push_back(shape && frames <= asked && (frames > 0 || end) && (get16(h + 6) & ~1u) == 0);
        answered.push_back(frames);
        n_answered++;
        if (end) { saw_end = true; end_frames_zero = frames == 0; }
        const std::size_t old = got.size();
        got.resize(old + frames * kFrameBytes);
        return frames == 0 || read_n(fd, got.data() + old, frames * kFrameBytes, 3000);
    }

    void serve() {
        std::size_t conn = 0;
        while (streams.load() < connections_to_serve) {
            pollfd p{lfd, POLLIN, 0};
            if (::poll(&p, 1, 8000) <= 0) break;
            const int fd = ::accept4(lfd, nullptr, nullptr, SOCK_CLOEXEC);
            if (fd < 0) break;
            accepted++;
            std::uint8_t h[32];
            if (!read_n(fd, h, sizeof h, 3000)) { ::close(fd); continue; }
            hello.assign(h, h + 32);
            const std::uint16_t st = statuses[std::min(conn, statuses.size() - 1)];
            conn++;
            ready(fd, st);
            if (st != 0) { ::close(fd); continue; }
            streams++;
            stream(fd);
            ::close(fd);
            streams_done++;
        }
        done = true;
    }

    void stream(int fd) {
        bool end = false;
        std::uint32_t fill = 0;
        if (pipelined) {   // every request queued at once (the specification allows several back to back); the answers read in order
            for (std::uint32_t q : requests) request(fd, q, 0);
            for (std::uint32_t q : requests) {
                if (!audio(fd, q, end)) return;
                if (end) { closed_after_end = closes_within(fd, 3000); return; }
            }
            return;
        }
        for (std::size_t i = 0; i < requests.size(); i++) {
            const std::uint32_t q = requests[i];
            request(fd, q, i < fills.size() ? fills[i] : fill);
            if (!audio(fd, q, end)) return;
            if (end) { closed_after_end = closes_within(fd, 3000); return; }
            fill += q;
        }
        // nothing without a request
        quiet_after_script = quiet_for(fd, 200);
        switch (this->end) {
            case End::WaitEnd:
                // the next request, sent 100 ms after the test says it calls stop, is answered with END
                for (int i = 0; i < 2000 && !go_end.load(); i++) std::this_thread::sleep_for(std::chrono::milliseconds(5));
                std::this_thread::sleep_for(std::chrono::milliseconds(100));
                // two back to back: the first is answered with END, the second is never read by the sender, which must still
                // close cleanly (a close with unread input would be a reset, losing what was still queued)
                request(fd, kBurst, fill);
                request(fd, kBurst, fill);
                if (audio(fd, kBurst, end) && end) closed_after_end = closes_within(fd, 3000);
                return;
            case End::KeepAsking:
                for (int i = 0; i < 500; i++) {
                    std::this_thread::sleep_for(std::chrono::milliseconds(keep_asking_ms));
                    request(fd, kBurst, fill);
                    if (!audio(fd, kBurst, end)) return;
                    if (end) { closed_after_end = closes_within(fd, 3000); return; }
                }
                return;
            case End::Close: return;
            case End::Silent:
                // asks nothing more; the sender gives up after 2 s and closes without END
                eof_without_end = closes_within(fd, 4000);
                return;
            case End::Malformed:
                request(fd, kBurst, fill, 9);
                eof_without_end = closes_within(fd, 3000);
                return;
            case End::TooLarge:
                request(fd, 3 * kBurst + 1, fill);
                eof_without_end = closes_within(fd, 3000);
                return;
        }
    }
    void start() { th = std::thread([this] { serve(); }); }
    void join() { if (th.joinable()) th.join(); }
};

// ---------------------------------------------------------------- the sender

struct CounterFile {   // a counter file of this process's own, for the life of a test
    std::string path = "/var/tmp/zf_sender_test." + std::to_string(::getpid()) + ".counters";
    CounterFile() { ::unlink(path.c_str()); zf::set_counter_file(path); }
    ~CounterFile() { zf::set_counter_file(""); ::unlink(path.c_str()); }
};

// normal scheduling: the tests run without CAP_SYS_NICE (realtime() has the priority's own test)
zf_output_options options() {
    zf_output_options o{};
    o.struct_size = sizeof o;
    o.stream_cpu = o.event_cpu = -1;
    return o;
}

bool wait_state(zf_output* o, std::uint32_t want, int ms) {
    const auto end = std::chrono::steady_clock::now() + std::chrono::milliseconds(ms);
    zf_output_status st{};
    while (std::chrono::steady_clock::now() < end) {
        zf_output_get_status(o, &st);
        if (st.state == want) return true;
        std::this_thread::sleep_for(std::chrono::milliseconds(5));
    }
    return false;
}

std::string read_file(const std::string& p) {
    std::FILE* f = std::fopen(p.c_str(), "r");
    if (!f) return "";
    std::string s;
    char b[4096];
    for (std::size_t n; (n = std::fread(b, 1, sizeof b, f)) > 0;) s.append(b, n);
    std::fclose(f);
    return s;
}

bool stream_ok(const std::vector<std::uint8_t>& got) {
    for (std::size_t i = 0; i < got.size(); i++)
        if (got[i] != stream_byte(i)) { std::printf("  byte %zu is %u, the stream's is %u\n", i, got[i], stream_byte(i)); return false; }
    return true;
}

struct Opened {
    zf_sender* s = nullptr;
    zf_output* o = nullptr;
    bool ok = false;
    Opened(Src& src, const std::string& endpoint, std::uint32_t rate = kRate) {
        const zf_output_options opt = options();
        const zf_callbacks cb = callbacks(src);
        ok = zf_sender_create(&s) == ZF_OK && zf_output_open(s, endpoint.c_str(), &opt, &cb, &o) == ZF_OK && zf_output_set_format(o, ZF_FORMAT_PCM_S32, rate) == ZF_OK;
    }
    const zf::Counters& count() const { return zf::counters_of(s); }
    zf_output_status status() const { zf_output_status st{}; zf_output_get_status(o, &st); return st; }
    ~Opened() {
        if (o) zf_output_close(o);
        if (s) zf_sender_destroy(s);
    }
};

// ---------------------------------------------------------------- the tests

void messages() {
    std::uint8_t h[32];
    std::memset(h, 0xee, sizeof h);
    zf::put_hello(h, 768000, 2, zf::kFormatS32);
    const std::uint8_t want[32] = {'Z', 'F', 'L', '1', 1, 0, 1, 0, 0x00, 0xb8, 0x0b, 0x00, 2, 0, 1, 0};   // 768000 = 0x000bb800
    CHECK(std::memcmp(h, want, 32) == 0, "HELLO is magic, type 1, version 1, rate, channels, format 1 and 16 zero bytes");
    std::uint8_t a[16];
    zf::put_audio_header(a, 70560, true);
    const std::uint8_t wa[16] = {'Z', 'F', 'L', '1', 4, 0, 1, 0, 0xa0, 0x13, 0x01, 0, 0, 0, 0, 0};   // 70560 = 0x000113a0
    CHECK(std::memcmp(a, wa, 16) == 0, "AUDIO's header: magic, type 4, flags (bit 0 END), frames, reserved 0");
    zf::put_audio_header(a, 5, false);
    CHECK(get16(a + 6) == 0 && get32(a + 8) == 5, "AUDIO without END: flags 0");

    std::uint8_t r[16] = {'Z', 'F', 'L', '1', 2, 0, 0, 0};
    put32(r + 8, kBurst);
    put32(r + 12, 4 * kBurst);
    zf::Ready rd;
    std::string why;
    CHECK(zf::parse_ready(r, kRate, rd, why) && rd.status == 0 && rd.burst_frames == kBurst && rd.queue_frames == 4 * kBurst, "READY parsed: %s", why.c_str());
    put32(r + 8, 0);
    CHECK(!zf::parse_ready(r, kRate, rd, why), "READY OK with burst_frames 0 is refused");
    put32(r + 8, 76800);
    CHECK(!zf::parse_ready(r, kRate, rd, why) && why.find("rate / 10") != std::string::npos, "READY OK with another rate's burst is refused: %s", why.c_str());
    put32(r + 8, kBurst);
    CHECK(!zf::parse_ready(r, 768000, rd, why), "READY OK's burst_frames is the HELLO rate's / 10");
    put32(r + 8, 0);
    put16(r + 6, 1);
    CHECK(zf::parse_ready(r, kRate, rd, why) && rd.status == 1, "READY BUSY parsed (no burst needed)");
    r[0] = 'X';
    CHECK(!zf::parse_ready(r, kRate, rd, why) && why.find("magic") != std::string::npos, "a bad magic is refused: %s", why.c_str());
    std::uint8_t q[16] = {'Z', 'F', 'L', '1', 3, 0, 0, 0};
    put32(q + 8, 123);
    put32(q + 12, 456);
    zf::Request rq;
    CHECK(zf::parse_request(q, rq, why) && rq.frames == 123 && rq.fill_frames == 456, "REQUEST parsed");
    put16(q + 6, 1);
    CHECK(!zf::parse_request(q, rq, why), "REQUEST flags other than 0 are refused");
    put16(q + 6, 0);
    put16(q + 4, 2);
    CHECK(!zf::parse_request(q, rq, why), "a READY where a REQUEST belongs is refused");

    zf::Endpoint ep;
    CHECK(zf::parse_endpoint("zeeflow:192.168.1.50:18900", ep) && ntohs(ep.to.sin_port) == 18900 && ntohl(ep.to.sin_addr.s_addr) == 0xc0a80132, "an endpoint");
    for (const char* bad : {"zeeflow:192.168.1.50", "zeeflow:192.168.1.50:0", "zeeflow:192.168.1.50:65536", "zeeflow::18900", "zeeflow:192.168.1.50:18900x",
                            "zeeflow:my-target:18900", "zeeflow:fe80::1:18900", "tcp:192.168.1.50:18900", "zeeflow:192.168.1.50:-1"})
        CHECK(!zf::parse_endpoint(bad, ep), "'%s' is not an endpoint", bad);
    CHECK(!zf::parse_endpoint(nullptr, ep), "no text is not an endpoint");
}

void socket_options() {
    Receiver rx;
    rx.requests = {};
    rx.end = Receiver::End::Close;
    rx.start();
    zf::Counters c;
    zf::Endpoint to;
    zf::parse_endpoint(rx.endpoint().c_str(), to);
    zf::Ready rd;
    std::string why;
    const int fd = zf::open_stream(to, kRate, 2, zf::kFormatS32, c, rd, why);
    CHECK(fd >= 0 && rd.status == 0 && rd.burst_frames == kBurst && rd.queue_frames == 4 * kBurst, "open_stream: %s", why.c_str());
    if (fd < 0) return;
    auto opt = [&](int level, int name) { int v = -1; socklen_t l = sizeof v; ::getsockopt(fd, level, name, &v, &l); return v; };
    CHECK(opt(IPPROTO_TCP, TCP_NODELAY) == 1, "TCP_NODELAY");
    CHECK(opt(SOL_SOCKET, SO_KEEPALIVE) == 1, "SO_KEEPALIVE");
    CHECK(opt(IPPROTO_TCP, TCP_KEEPIDLE) == 5 && opt(IPPROTO_TCP, TCP_KEEPINTVL) == 1 && opt(IPPROTO_TCP, TCP_KEEPCNT) == 3, "keepalive 5 s, 1 s, 3 probes");
    std::uint64_t rate = 0;
    socklen_t rl = sizeof rate;
    ::getsockopt(fd, SOL_SOCKET, SO_MAX_PACING_RATE, &rate, &rl);
    CHECK(rate == 100000000ull, "SO_MAX_PACING_RATE is 100,000,000 bytes/s (read %llu)", static_cast<unsigned long long>(rate));
    const int sb = opt(SOL_SOCKET, SO_SNDBUF);
    // with CAP_NET_ADMIN SO_SNDBUFFORCE gives 2 MiB (read back doubled); without it the system's limit, counted
    CHECK((sb / 2 >= (2 << 20)) == (c.err_sndbuf_short.load() == 0), "the send buffer (%d read back) and its counter agree", sb);
    std::printf("sender_test: send buffer read back %d bytes (%s)\n", sb, sb / 2 >= (2 << 20) ? "2 MiB granted" : "short: no CAP_NET_ADMIN here, counted");
    CHECK(c.connections.load() == 1 && c.streams.load() == 1, "one connection, one stream");
    CHECK(rx.hello.size() == 32 && get16(rx.hello.data() + 4) == 1 && get16(rx.hello.data() + 6) == 1 && get32(rx.hello.data() + 8) == kRate &&
              get16(rx.hello.data() + 12) == 2 && get16(rx.hello.data() + 14) == 1,
          "the receiver read HELLO: version 1, the rate, 2 channels, S32_LE");
    ::close(fd);
    rx.join();
}

// the pacing rate is the endpoint's: `?pace=` in its text sets SO_MAX_PACING_RATE of the connection, no suffix is 100,000,000 bytes/s, and an
// endpoint whose pace is out of range or not a plain number is refused
void pacing_is_the_endpoints() {
    zf::Endpoint ep;
    CHECK(zf::parse_endpoint("zeeflow:192.168.1.51:18900?pace=25000000", ep) && ep.pacing_bytes == 25000000 && ntohs(ep.to.sin_port) == 18900 &&
              ntohl(ep.to.sin_addr.s_addr) == 0xc0a80133,
          "an endpoint with its pace (read %llu)", static_cast<unsigned long long>(ep.pacing_bytes));
    CHECK(zf::parse_endpoint("zeeflow:192.168.1.50:18900", ep) && ep.pacing_bytes == 100000000, "no pace: the default");
    CHECK(zf::parse_endpoint("zeeflow:192.168.1.51:18900?pace=8000000", ep) && ep.pacing_bytes == 8000000, "the lowest pace");
    CHECK(zf::parse_endpoint("zeeflow:192.168.1.51:18900?pace=125000000", ep) && ep.pacing_bytes == 125000000, "the highest pace");
    for (const char* bad : {"zeeflow:192.168.1.51:18900?", "zeeflow:192.168.1.51:18900?pace=", "zeeflow:192.168.1.51:18900?pace=0", "zeeflow:192.168.1.51:18900?pace=025000000",
                            "zeeflow:192.168.1.51:18900?pace=7999999", "zeeflow:192.168.1.51:18900?pace=125000001", "zeeflow:192.168.1.51:18900?pace=-25000000",
                            "zeeflow:192.168.1.51:18900?pace=+25000000", "zeeflow:192.168.1.51:18900?pace=25000000x", "zeeflow:192.168.1.51:18900?pace=2.5e7",
                            "zeeflow:192.168.1.51:18900?pace=1234567890123", "zeeflow:192.168.1.51:18900?rate=25000000", "zeeflow:192.168.1.51:18900?pace=25000000&x=1",
                            "zeeflow:192.168.1.51?pace=25000000", "zeeflow:192.168.1.51:?pace=25000000", "zeeflow:192.168.1.51:18900 ?pace=25000000"}) {
        ep.pacing_bytes = 7;
        CHECK(!zf::parse_endpoint(bad, ep) && ep.pacing_bytes == 7, "'%s' is not an endpoint", bad);
    }
    // through the C interface: the rate the endpoint's text names, on the sender's own connection (found by its peer: the receiver's port)
    for (const auto& [suffix, want] : {std::pair<std::string, std::uint64_t>{"", 100000000}, {"?pace=25000000", 25000000}}) {
        CounterFile cf;
        Receiver rx;
        rx.requests = {kBurst};
        rx.end = Receiver::End::KeepAsking;
        rx.start();
        Src src;
        Opened op(src, rx.endpoint() + suffix);
        CHECK(op.ok && zf_output_start(op.o) == ZF_OK, "start '%s'", suffix.c_str());
        std::uint64_t got = 0;
        int found = 0;
        for (int fd = 3; fd < 256; fd++) {
            sockaddr_in peer{};
            socklen_t pl = sizeof peer;
            int type = 0;
            socklen_t tl = sizeof type;
            if (::getsockopt(fd, SOL_SOCKET, SO_TYPE, &type, &tl) != 0 || type != SOCK_STREAM) continue;
            if (::getpeername(fd, reinterpret_cast<sockaddr*>(&peer), &pl) != 0 || peer.sin_family != AF_INET || ntohs(peer.sin_port) != rx.port) continue;
            socklen_t rl = sizeof got;
            if (::getsockopt(fd, SOL_SOCKET, SO_MAX_PACING_RATE, &got, &rl) == 0) found++;
        }
        CHECK(found == 1 && got == want, "the sender's connection ('%s'): %d found, SO_MAX_PACING_RATE %llu, wanted %llu", suffix.c_str(), found,
              static_cast<unsigned long long>(got), static_cast<unsigned long long>(want));
        CHECK(zf_output_stop(op.o) == ZF_OK, "stop");
        rx.join();
    }
}

void open_checks() {
    Src src;
    const zf_output_options opt = options();
    const zf_callbacks cb = callbacks(src);
    const char* at = "zeeflow:127.0.0.1:18900";
    CHECK(zf_api_version() == ZF_SENDER_API_VERSION, "the library is this header's");
    zf_sender* s = nullptr;
    CHECK(zf_sender_create(nullptr) == ZF_E_ARG && zf_sender_create(&s) == ZF_OK && s, "a sender");
    zf_output* o = nullptr;
    for (const char* bad : {"zeeflow:192.168.1.50", "192.168.1.50:18900", "eth0", ""})
        CHECK(zf_output_open(s, bad, &opt, &cb, &o) == ZF_E_ARG && !o, "'%s' does not open", bad);
    zf_output_options wrong = opt;
    wrong.struct_size--;
    CHECK(zf_output_open(s, at, &wrong, &cb, &o) == ZF_E_ARG && !o, "options of another size");
    zf_callbacks no_pull = cb;
    no_pull.pull = nullptr;
    CHECK(zf_output_open(s, at, &opt, &no_pull, &o) == ZF_E_ARG && !o, "no pull callback");
    CHECK(zf_output_open(s, at, &opt, &cb, &o) == ZF_OK && o, "open: nothing sent, nobody need listen");
    zf_output* o2 = nullptr;
    CHECK(zf_output_open(s, at, &opt, &cb, &o2) == ZF_E_STATE && !o2, "one output per endpoint");
    CHECK(zf_output_start(o) == ZF_E_STATE, "no start without a rate");
    for (std::uint32_t bad : {0u, 32000u, 44101u, 1411200u}) CHECK(zf_output_set_format(o, ZF_FORMAT_PCM_S32, bad) == ZF_E_FORMAT, "%u Hz is not a rate we send", bad);
    for (std::uint32_t base : {44100u, 48000u})
        for (std::uint32_t m = 1; m <= 16; m *= 2) CHECK(zf_output_set_format(o, ZF_FORMAT_PCM_S32, base * m) == ZF_OK, "%u Hz is", base * m);
    CHECK(zf_output_stop(o) == ZF_OK, "a stop with no stream does nothing");
    CHECK(zf_sender_destroy(s) == ZF_E_STATE, "a sender with an open output is not destroyed");
    CHECK(zf_output_close(o) == ZF_OK, "close");
    CHECK(zf_output_open(s, at, &opt, &cb, &o) == ZF_OK && zf_output_close(o) == ZF_OK, "the endpoint opens again after its close");
    CHECK(zf_sender_destroy(s) == ZF_OK, "destroy");
}

// SCHED_FIFO 99 and the pin are the stream's or there is no stream. With CAP_SYS_NICE the stream runs so; without, the start fails.
void realtime() {
    CounterFile cf;
    Receiver rx;
    rx.requests = {kBurst};
    rx.end = Receiver::End::KeepAsking;
    rx.start();
    struct Seen : Src { std::atomic<int> policy{-1}, priority{-1}, cpus{0}; } src;
    zf_output_options opt = options();
    opt.realtime = 1;
    cpu_set_t mine;
    ::sched_getaffinity(0, sizeof mine, &mine);
    for (int c = 0; c < CPU_SETSIZE && opt.stream_cpu < 0; c++) if (CPU_ISSET(c, &mine)) opt.stream_cpu = c;
    zf_callbacks cb = callbacks(src);
    cb.pull = [](void* user, std::size_t hint, zf_block* out) {
        Seen& s = *static_cast<Seen*>(static_cast<Src*>(user));
        sched_param sp{};
        int policy = 0;
        pthread_getschedparam(pthread_self(), &policy, &sp);
        cpu_set_t set;
        pthread_getaffinity_np(pthread_self(), sizeof set, &set);
        s.cpus = CPU_COUNT(&set);
        s.priority = sp.sched_priority;
        s.policy = policy;
        return pull(user, hint, out);
    };
    zf_sender* s = nullptr;
    zf_output* o = nullptr;
    CHECK(zf_sender_create(&s) == ZF_OK && zf_output_open(s, rx.endpoint().c_str(), &opt, &cb, &o) == ZF_OK && zf_output_set_format(o, ZF_FORMAT_PCM_S32, kRate) == ZF_OK, "open");
    const zf_result r = zf_output_start(o);
    if (r == ZF_OK) {
        for (int i = 0; i < 400 && src.policy < 0; i++) std::this_thread::sleep_for(std::chrono::milliseconds(5));
        CHECK(src.policy == SCHED_FIFO && src.priority == 99 && src.cpus == 1, "the stream thread: policy %d, priority %d, %d CPU(s)", src.policy.load(), src.priority.load(), src.cpus.load());
        std::printf("sender_test: real-time priority granted\n");
    } else {
        CHECK(r == ZF_E_CONNECT && src.pulls == 0 && src.events == 0, "no real-time priority here: the start fails (%d), nothing pulled", r);
        std::printf("sender_test: no CAP_SYS_NICE here: the start without its priority was refused\n");
    }
    CHECK(zf_output_close(o) == ZF_OK && zf_sender_destroy(s) == ZF_OK, "close");
    rx.join();
    if (r != ZF_OK) return;
    CHECK(rx.saw_end, "END");
}

// The rules of the calls: none from inside a callback, one at a time per sender; a late pull is an underrun; a bad block ends the stream.
void call_rules() {
    CounterFile cf;
    Receiver rx;
    rx.requests = {kBurst, 441};
    rx.end = Receiver::End::KeepAsking;
    rx.start();
    struct Calls : Src {
        zf_sender* s = nullptr;
        zf_output* o = nullptr;
        std::atomic<int> refused{0}, allowed{0}, late{0}, beside{0};
        std::atomic<std::uint64_t> underruns{0};
        void all() {
            zf_sender* s2 = nullptr;
            for (zf_result r : {zf_sender_create(&s2), zf_sender_destroy(s), zf_output_set_format(o, ZF_FORMAT_PCM_S32, 44100), zf_output_start(o), zf_output_stop(o), zf_output_close(o)})
                if (r == ZF_E_THREAD) refused++;
            zf_output_status st;
            if (zf_output_get_status(o, &st) == ZF_OK) allowed++;
        }
    } src;
    const zf_output_options opt = options();
    zf_callbacks cb = callbacks(src);
    cb.pull = [](void* user, std::size_t hint, zf_block* out) {
        Calls& c = *static_cast<Calls*>(static_cast<Src*>(user));
        if (c.pulls == 0) c.all();
        if (c.pulls == 1) {   // 441 frames last 0.6 ms: this pull is late, and a control call of another thread is refused beside the stop
            std::this_thread::sleep_for(std::chrono::milliseconds(20));
            c.late++;
        }
        return pull(user, hint, out);
    };
    cb.event = [](void* user, const zf_event* ev) {
        Calls& c = *static_cast<Calls*>(static_cast<Src*>(user));
        if (ev->kind == ZF_EVENT_CONNECTED) c.all();
        if (ev->kind == ZF_EVENT_UNDERRUN) c.underruns = ev->count;
        on_event(user, ev);
    };
    CHECK(zf_sender_create(&src.s) == ZF_OK && zf_output_open(src.s, rx.endpoint().c_str(), &opt, &cb, &src.o) == ZF_OK && zf_output_set_format(src.o, ZF_FORMAT_PCM_S32, kRate) == ZF_OK &&
              zf_output_start(src.o) == ZF_OK,
          "start");
    CHECK(zf_output_start(src.o) == ZF_E_STATE && zf_output_set_format(src.o, ZF_FORMAT_PCM_S32, 48000) == ZF_E_STATE, "no second start and no rate while started");
    for (int i = 0; i < 400 && (src.late == 0 || src.underruns == 0); i++) std::this_thread::sleep_for(std::chrono::milliseconds(5));
    std::atomic<bool> stopped{false};
    std::thread beside([&] { while (!stopped) if (zf_output_set_format(src.o, ZF_FORMAT_PCM_S32, 44100) == ZF_E_THREAD) src.beside++; });
    zf_result r;
    do r = zf_output_stop(src.o); while (r == ZF_E_THREAD);   // the other thread's call may be the one that runs
    stopped = true;
    beside.join();
    CHECK(r == ZF_OK && src.beside > 0, "a control call beside the stop was refused %d time(s)", src.beside.load());
    CHECK(src.refused == 12 && src.allowed == 2, "each of the 6 control calls refused from pull and from event (%d), the status allowed (%d)", src.refused.load(), src.allowed.load());
    zf_output_status st{};
    zf_output_get_status(src.o, &st);
    CHECK(st.underruns >= 1 && src.underruns == st.underruns, "the late pull: %llu underrun(s), the event says %llu", static_cast<unsigned long long>(st.underruns),
          static_cast<unsigned long long>(src.underruns.load()));
    CHECK(zf_output_close(src.o) == ZF_OK && zf_sender_destroy(src.s) == ZF_OK, "close");
    rx.join();

    for (int kind = 0; kind < 5; kind++) {   // no data, zero bytes, half a frame, over the maximum, an unknown return
        Receiver bad_rx;
        bad_rx.requests = {kBurst};
        bad_rx.end = Receiver::End::Close;
        bad_rx.start();
        struct Bad : Src { int kind = 0; } bad;
        bad.kind = kind;
        bad.block.resize(ZF_MAX_BLOCK_BYTES + kFrameBytes);
        zf_callbacks bcb = callbacks(bad);
        bcb.pull = [](void* user, std::size_t, zf_block* out) {
            Bad& b = *static_cast<Bad*>(static_cast<Src*>(user));
            out->data = b.kind == 0 ? nullptr : b.block.data();
            out->bytes = b.kind == 1 ? 0 : b.kind == 2 ? kFrameBytes / 2 : b.kind == 3 ? b.block.size() : kFrameBytes;
            return b.kind == 4 ? 7 : static_cast<int>(ZF_PULL_BLOCK);
        };
        zf_sender* s = nullptr;
        zf_output* o = nullptr;
        CHECK(zf_sender_create(&s) == ZF_OK && zf_output_open(s, bad_rx.endpoint().c_str(), &opt, &bcb, &o) == ZF_OK && zf_output_set_format(o, ZF_FORMAT_PCM_S32, kRate) == ZF_OK &&
                  zf_output_start(o) == ZF_OK && wait_state(o, ZF_STATE_LOST, 3000),
              "bad block %d: LOST", kind);
        CHECK(zf_output_close(o) == ZF_OK && bad.last_reason == ZF_REASON_BAD_BLOCK && zf::counters_of(s).err_bad_block == 1, "bad block %d: its reason and its count", kind);
        CHECK(zf_sender_destroy(s) == ZF_OK, "destroy");
        bad_rx.join();
        CHECK(bad_rx.answered.empty() && !bad_rx.saw_end, "bad block %d: nothing of it was sent, and no end mark: the receiver drops what it has", kind);
    }
}

// the pull loop, a stop answered with END, a restart: with a source that returns the hint (the engine) and one that does not
void pull_loop_and_stop(std::size_t fixed_frames) {
    CounterFile cf;
    Receiver rx;
    rx.requests = {3 * kBurst, kBurst, kBurst, 1, 7, kBurst / 2, 3 * kBurst, 12345};
    rx.end = Receiver::End::WaitEnd;
    rx.connections_to_serve = 2;
    rx.start();
    Src src;
    src.fixed_frames = fixed_frames;
    src.block.reserve(4 << 20);
    Opened op(src, rx.endpoint());
    CHECK(op.ok, "open and format");
    if (!op.ok) return;
    CHECK(zf_output_start(op.o) == ZF_OK, "start: connected, HELLO, READY");
    // the script's requests are answered, then the receiver asks once more and waits: the stop answers that one with END
    const auto t0 = std::chrono::steady_clock::now();
    while (rx.n_answered.load() < rx.requests.size() && std::chrono::steady_clock::now() - t0 < std::chrono::seconds(5))
        std::this_thread::sleep_for(std::chrono::milliseconds(5));
    std::this_thread::sleep_for(std::chrono::milliseconds(250));   // the receiver's quiet check (200 ms)
    rx.go_end = true;
    CHECK(zf_output_stop(op.o) == ZF_OK, "stop");
    // the receiver's recording of the first stream (END, then the close it waits for) is complete before anything of it is read
    for (int i = 0; i < 1000 && rx.streams_done.load() < 1; i++) std::this_thread::sleep_for(std::chrono::milliseconds(5));
    CHECK(rx.streams_done.load() == 1, "the receiver finished the first stream");
    zf_output_status st{};
    zf_output_get_status(op.o, &st);
    CHECK(st.state == ZF_STATE_CONFIGURED && st.last_reason == ZF_REASON_LOCAL_STOP && st.connects == 1 && st.disconnects == 1, "stopped: CONFIGURED");
    CHECK(src.connected == 1 && src.disconnected == 1 && src.last_reason == ZF_REASON_LOCAL_STOP, "one CONNECTED, one DISCONNECTED (LOCAL_STOP)");
    std::uint64_t asked = 0;
    for (auto q : rx.requests) asked += q;
    bool shapes = true, exact = rx.answered.size() == rx.requests.size() + 1;
    for (std::size_t i = 0; i < rx.answered.size(); i++) {
        shapes = shapes && rx.answer_ok[i];
        if (i < rx.requests.size()) exact = exact && rx.answered[i] == rx.requests[i];
    }
    CHECK(shapes && exact, "one AUDIO per REQUEST, each with exactly the frames asked (fixed block %zu)", fixed_frames);
    CHECK(rx.quiet_after_script.load(), "nothing is sent without a request");
    CHECK(rx.saw_end && rx.end_frames_zero && rx.closed_after_end, "the stop: the next request answered with END (0 frames), then a clean close (not a reset) with a second request unread");
    CHECK(rx.got.size() == asked * kFrameBytes && stream_ok(rx.got), "every frame of the engine's stream, in order (%zu bytes)", rx.got.size());
    if (fixed_frames == 0) CHECK(src.pulls == static_cast<int>(rx.requests.size()), "the engine's source: one pull per request (%d)", src.pulls.load());
    CHECK(st.bytes == src.next * kFrameBytes, "the status counts the pulled bytes");
    CHECK(op.count().requests == static_cast<std::int64_t>(rx.requests.size() + 1) &&
              op.count().audio_messages == static_cast<std::int64_t>(rx.requests.size() + 1) && op.count().frames == static_cast<std::int64_t>(asked) &&
              op.count().bytes == static_cast<std::int64_t>(asked * kFrameBytes) && op.count().ends_sent == 1 &&
              op.count().connections == 1 && op.count().streams == 1 && op.count().answer_build_max_ns > 0,
          "the counters: requests, audio messages, frames, bytes, one END, one connection, a build time");
    const std::string file = read_file(cf.path);
    CHECK(file.find("\nrequests=" + std::to_string(rx.requests.size() + 1) + "\n") != std::string::npos && file.find("\nends_sent=1\n") != std::string::npos,
          "the counter file holds the stream's counters after its end: '%s'", file.c_str());

    // a restart on the same output: a new connection, the stream goes on where the engine is
    rx.requests = {kBurst, kBurst};
    rx.answered.clear();
    rx.answer_ok.clear();
    rx.n_answered = 0;
    rx.saw_end = false;
    rx.go_end = false;
    const std::uint64_t from = src.next;
    const std::size_t before = rx.got.size();
    CHECK(zf_output_start(op.o) == ZF_OK, "a second start");
    const auto t1 = std::chrono::steady_clock::now();
    while (rx.n_answered.load() < 2 && std::chrono::steady_clock::now() - t1 < std::chrono::seconds(5)) std::this_thread::sleep_for(std::chrono::milliseconds(5));
    std::this_thread::sleep_for(std::chrono::milliseconds(250));
    rx.go_end = true;
    CHECK(zf_output_stop(op.o) == ZF_OK, "stop again");
    rx.join();
    CHECK(rx.streams == 2 && rx.saw_end && src.connected == 2 && src.disconnected == 2, "the second stream ran and ended with END");
    bool cont = rx.got.size() == before + (2 * kBurst + 0) * kFrameBytes;
    for (std::size_t i = before; cont && i < rx.got.size(); i++) cont = rx.got[i] == stream_byte(from * kFrameBytes + (i - before));
    CHECK(cont, "the second stream carries the engine's next frames");
}

// a stop while the receiver asks every 20 ms (the steady state): stop returns within a request's time, with END
void stop_while_asking() {
    CounterFile cf;
    Receiver rx;
    rx.requests = {kBurst};
    rx.end = Receiver::End::KeepAsking;
    rx.start();
    Src src;
    Opened op(src, rx.endpoint());
    CHECK(op.ok && zf_output_start(op.o) == ZF_OK, "start");
    std::this_thread::sleep_for(std::chrono::milliseconds(400));
    const auto t0 = std::chrono::steady_clock::now();
    CHECK(zf_output_stop(op.o) == ZF_OK, "stop");
    const auto ms = std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::steady_clock::now() - t0).count();
    rx.join();
    CHECK(ms < 500, "the stop took %lld ms (the next request comes within 20 ms + 200 ms of quiet check)", static_cast<long long>(ms));
    CHECK(rx.saw_end && rx.end_frames_zero && rx.closed_after_end && stream_ok(rx.got), "END, the close, the stream whole");
}

// the receiver stops asking while the sender is stopped: closed without END after the drain limit
void stop_with_no_request() {
    CounterFile cf;
    Receiver rx;
    rx.requests = {kBurst};
    rx.end = Receiver::End::Silent;
    rx.start();
    Src src;
    Opened op(src, rx.endpoint());
    CHECK(op.ok && zf_output_start(op.o) == ZF_OK, "start");
    std::this_thread::sleep_for(std::chrono::milliseconds(300));
    const auto t0 = std::chrono::steady_clock::now();
    CHECK(zf_output_stop(op.o) == ZF_OK, "stop");
    const auto ms = std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::steady_clock::now() - t0).count();
    rx.join();
    CHECK(ms >= 900 && ms < 1500, "the stop waited the drain limit (1 s) for a request, %lld ms", static_cast<long long>(ms));
    CHECK(!rx.saw_end && rx.eof_without_end, "no request to answer: closed without END");
    CHECK(src.last_reason == ZF_REASON_LOCAL_STOP, "LOCAL_STOP");
}

void source_end() {
    CounterFile cf;
    Receiver rx;
    rx.requests = {kBurst, kBurst, kBurst};
    rx.pipelined = true;   // the third request is queued, unread, when the second is answered with the last frames and END
    rx.start();
    Src src;
    src.limit = kBurst + kBurst / 3;   // the engine ends a third of the way into the second request
    Opened op(src, rx.endpoint());
    CHECK(op.ok && zf_output_start(op.o) == ZF_OK, "start");
    CHECK(wait_state(op.o, ZF_STATE_LOST, 3000), "LOST");
    rx.join();
    CHECK(rx.answered.size() == 2 && rx.answered[1] == kBurst / 3 && rx.saw_end && !rx.end_frames_zero && rx.closed_after_end,
          "the second request answered with the last frames and END, then a clean close (the third request unread, no reset)");
    CHECK(rx.got.size() == src.limit * kFrameBytes && stream_ok(rx.got), "the whole stream");
    zf_output_status st{};
    zf_output_get_status(op.o, &st);
    CHECK(st.last_reason == ZF_REASON_SOURCE_END, "the status's reason: SOURCE_END");
    // LOST is published before the DISCONNECTED event is delivered: the stop waits for every event of the stream (Quiescence)
    CHECK(zf_output_stop(op.o) == ZF_OK && wait_state(op.o, ZF_STATE_CONFIGURED, 100), "stop after LOST: CONFIGURED");
    CHECK(src.disconnected == 1 && src.last_reason == ZF_REASON_SOURCE_END, "one DISCONNECTED, SOURCE_END");
}

// the stream ends by the receiver's doing: `end` after one answered request; the reason the engine gets
void lost(Receiver::End end, int want, zf::Counters::Count zf::Counters::*counted, const char* counter, int min_ms) {
    CounterFile cf;
    Receiver rx;
    rx.requests = {kBurst};
    rx.end = end;
    rx.start();
    Src src;
    Opened op(src, rx.endpoint());
    CHECK(op.ok && zf_output_start(op.o) == ZF_OK, "start");
    const auto t0 = std::chrono::steady_clock::now();
    CHECK(wait_state(op.o, ZF_STATE_LOST, 4000), "LOST (%s)", counter);
    const auto ms = std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::steady_clock::now() - t0).count();
    rx.join();
    zf_output_status st{};
    zf_output_get_status(op.o, &st);
    CHECK(st.last_reason == want, "%s: reason %d, want %d", counter, st.last_reason, want);
    CHECK(op.count().*counted == 1, "%s counted", counter);
    CHECK(ms >= min_ms, "%s after %lld ms (at least %d)", counter, static_cast<long long>(ms), min_ms);
    if (end != Receiver::End::Close) CHECK(rx.eof_without_end && !rx.saw_end, "%s: closed without END", counter);
    // LOST is published before the DISCONNECTED event is delivered: the stop waits for every event of the stream (Quiescence)
    CHECK(zf_output_stop(op.o) == ZF_OK && wait_state(op.o, ZF_STATE_CONFIGURED, 100), "stop after LOST: CONFIGURED");
    CHECK(src.disconnected == 1 && src.last_reason == want, "one DISCONNECTED with the reason");
}

void refusals() {
    CounterFile cf;
    {   // BUSY twice (the receiver still playing out the last stream's END), then READY: the start goes on
        Receiver rx;
        rx.statuses = {1, 1, 0};
        rx.requests = {kBurst};
        rx.end = Receiver::End::Close;
        rx.start();
        Src src;
        Opened op(src, rx.endpoint());
        CHECK(op.ok && zf_output_start(op.o) == ZF_OK, "BUSY, BUSY, READY: started");
        rx.join();
        CHECK(rx.accepted == 3 && op.count().err_busy == 2 && op.count().connections == 3 && op.count().streams == 1,
              "asked three times, two BUSY counted");
    }
    struct Case { std::uint16_t status; zf_result want; zf::Counters::Count zf::Counters::*counted; const char* what; };
    for (const Case& k : {Case{1, ZF_E_CONNECT, &zf::Counters::err_busy, "BUSY for good"}, Case{2, ZF_E_FORMAT, &zf::Counters::err_refused, "status 2"},
                          Case{3, ZF_E_CONNECT, &zf::Counters::err_refused, "status 3"}}) {
        Receiver rx;
        rx.statuses = {k.status};
        rx.connections_to_serve = 1;
        rx.start();
        Src src;
        Opened op(src, rx.endpoint());
        const auto t0 = std::chrono::steady_clock::now();
        const zf_result r = op.ok ? zf_output_start(op.o) : ZF_E_INTERNAL;
        const auto ms = std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::steady_clock::now() - t0).count();
        CHECK(r == k.want, "%s: start returned %d, want %d", k.what, r, k.want);
        zf_output_status st{};
        zf_output_get_status(op.o, &st);
        CHECK(st.state == ZF_STATE_CONFIGURED && st.connects == 0 && src.events == 0 && src.pulls == 0, "%s: CONFIGURED, no event, nothing pulled", k.what);
        CHECK(op.count().*k.counted >= 1, "%s counted", k.what);
        if (k.status == 1) CHECK(ms >= 1800 && ms < 3000, "BUSY is asked again for 2 s, %lld ms", static_cast<long long>(ms));
        if (k.status == 3) CHECK(read_file(cf.path).find("\nerr.refused=1\n") != std::string::npos, "a refused handshake updates the counter file");
        ::shutdown(rx.lfd, SHUT_RDWR);   // the listener's thread ends at once
        rx.join();
    }
    {   // READY OK with a burst that is not the rate / 10 (76,800 at 705,600 Hz would let requests past the specification's maximum)
        Receiver rx;
        rx.burst_override = 76800;
        rx.start();
        Src src;
        Opened op(src, rx.endpoint());
        CHECK(op.ok && zf_output_start(op.o) == ZF_E_CONNECT, "a READY with a wrong burst_frames: ZF_E_CONNECT");
        CHECK(op.count().err_ready == 1 && op.count().streams == 0 && src.events == 0, "counted as a bad READY, no stream");
        ::shutdown(rx.lfd, SHUT_RDWR);
        rx.join();
    }
    {   // the counter file cannot be written (a read-only root): counted once, nothing else changes
        zf::set_counter_file("/nonexistent/zf-sender-test/counters");
        Receiver rx;
        rx.statuses = {3};
        rx.start();
        Src src;
        Opened op(src, rx.endpoint());
        CHECK(op.ok && zf_output_start(op.o) == ZF_E_CONNECT && zf_output_start(op.o) == ZF_E_CONNECT, "two refused starts");
        CHECK(op.count().err_counter_file == 1, "an unwritable counter file is counted once");
        ::shutdown(rx.lfd, SHUT_RDWR);
        rx.join();
        zf::set_counter_file(cf.path);
    }
    {   // nobody listens: the connect fails
        int port;
        {
            Receiver gone;
            port = gone.port;
        }
        Src src;
        Opened op(src, "zeeflow:127.0.0.1:" + std::to_string(port));
        CHECK(op.ok && zf_output_start(op.o) == ZF_E_CONNECT, "no listener: ZF_E_CONNECT");
        CHECK(op.count().err_connect == 1 && src.events == 0, "counted, no event");
    }
}

// a rate change: one output, 44.1k then 192k: a stop (END, a clean close), a new format, a start (a new connection, another HELLO)
void rate_change() {
    CounterFile cf;
    Receiver rx;
    rx.connections_to_serve = 2;
    rx.end = Receiver::End::WaitEnd;
    set_rate(44100);
    rx.requests = {kBurst, kBurst, 1, 7};
    rx.start();
    Src src;
    src.block.reserve(4 << 20);
    Opened op(src, rx.endpoint(), 44100);
    CHECK(op.ok, "44.1k: open and format");
    if (!op.ok) { rx.join(); set_rate(705600); return; }
    CHECK(zf_output_start(op.o) == ZF_OK, "44.1k: start");
    const auto t0 = std::chrono::steady_clock::now();
    while (rx.n_answered.load() < rx.requests.size() && std::chrono::steady_clock::now() - t0 < std::chrono::seconds(5)) std::this_thread::sleep_for(std::chrono::milliseconds(5));
    std::this_thread::sleep_for(std::chrono::milliseconds(250));
    rx.go_end = true;
    CHECK(zf_output_stop(op.o) == ZF_OK, "44.1k: stop");
    for (int i = 0; i < 1000 && rx.streams_done.load() < 1; i++) std::this_thread::sleep_for(std::chrono::milliseconds(5));
    CHECK(rx.streams_done.load() == 1 && rx.saw_end && rx.closed_after_end, "44.1k: ended with END and a clean close");
    const std::size_t first_bytes = rx.got.size();
    std::uint64_t asked1 = 0;
    for (auto q : rx.requests) asked1 += q;
    CHECK(first_bytes == asked1 * kFrameBytes && stream_ok(rx.got), "44.1k: every frame asked came, in order");

    // the second stream at 192k: the next request script, a new format on the same output
    set_rate(192000);
    rx.requests = {kBurst, 3 * kBurst, kBurst / 2};
    rx.answered.clear();
    rx.answer_ok.clear();
    rx.n_answered = 0;
    rx.saw_end = false;
    rx.go_end = false;
    CHECK(zf_output_set_format(op.o, ZF_FORMAT_PCM_S32, 192000) == ZF_OK, "192k: the rate on the same output");
    const std::uint64_t from = src.next;
    CHECK(zf_output_start(op.o) == ZF_OK, "192k: start");
    const auto t1 = std::chrono::steady_clock::now();
    while (rx.n_answered.load() < rx.requests.size() && std::chrono::steady_clock::now() - t1 < std::chrono::seconds(5)) std::this_thread::sleep_for(std::chrono::milliseconds(5));
    std::this_thread::sleep_for(std::chrono::milliseconds(250));
    rx.go_end = true;
    CHECK(zf_output_stop(op.o) == ZF_OK, "192k: stop");
    rx.join();
    CHECK(rx.streams == 2 && rx.saw_end && rx.closed_after_end && src.connected == 2 && src.disconnected == 2 && src.last_count == 2 && op.status().disconnects == 2, "192k: the second stream ran and ended with END");
    CHECK(rx.hello_rates.size() == 2 && rx.hello_rates[0] == 44100 && rx.hello_rates[1] == 192000, "two HELLOs, each with its stream's rate");
    CHECK(rx.ready_bursts.size() == 2 && rx.ready_bursts[0] == 4410 && rx.ready_bursts[1] == 19200, "READY's burst was rate / 10 each time (4410, 19200)");
    std::uint64_t asked2 = 0;
    for (auto q : rx.requests) asked2 += q;
    bool exact = rx.answered.size() == rx.requests.size() + 1;
    for (std::size_t i = 0; exact && i < rx.requests.size(); i++) exact = rx.answered[i] == rx.requests[i] && rx.answer_ok[i];
    CHECK(exact, "192k: one AUDIO per REQUEST, the frames asked");
    bool cont = rx.got.size() == first_bytes + asked2 * kFrameBytes;
    for (std::size_t i = first_bytes; cont && i < rx.got.size(); i++) cont = rx.got[i] == stream_byte(from * kFrameBytes + (i - first_bytes));
    CHECK(cont, "192k: the stream goes on where the engine is, every frame in order");
    CHECK(op.count().connections == 2 && op.count().streams == 2 && op.count().ends_sent == 2, "the counters: two connections, two streams, two ENDs");
    set_rate(705600);
}

// ---------------------------------------------------------------- DSD

// Is this frame DSD silence? For DoP without a look at the marker.
bool silent(zf_format f, const std::uint8_t* p) {
    const std::uint8_t dsd[8] = {0x69, 0x69, 0x69, 0x69, 0x69, 0x69, 0x69, 0x69}, dop[8] = {0, 0x69, 0x69, p[3], 0, 0x69, 0x69, p[7]};
    return std::memcmp(p, f == ZF_FORMAT_DOP ? dop : dsd, 8) == 0;
}

void dsd_layout() {
    const std::uint8_t left[4] = {0x01, 0x02, 0x03, 0x04}, right[4] = {0xa1, 0xa2, 0xa3, 0xa4};   // 01 is the earliest byte
    std::uint8_t out[32];
    std::memset(out, 0xee, sizeof out);
    zf_pack_dsd(ZF_FORMAT_DSD_U32, left, right, out, 1);
    const std::uint8_t native[9] = {0x01, 0x02, 0x03, 0x04, 0xa1, 0xa2, 0xa3, 0xa4, 0xee};
    CHECK(std::memcmp(out, native, 9) == 0, "native DSD: the bytes in the order of time, left then right");
    zf_pack_dsd(ZF_FORMAT_DOP, left, right, out, 2);
    const std::uint8_t dop[17] = {0, 0x02, 0x01, 0x05, 0, 0xa2, 0xa1, 0x05, 0, 0x04, 0x03, 0x05, 0, 0xa4, 0xa3, 0x05, 0xee};
    CHECK(std::memcmp(out, dop, 17) == 0, "DoP: the earlier byte below the marker, then the later one, then 0");
    for (const zf_format f : {ZF_FORMAT_DSD_U32, ZF_FORMAT_DOP}) {
        std::memset(out, 0xee, sizeof out);
        zf_fill_silence(f, out, 3);
        CHECK(silent(f, out) && silent(f, out + 8) && silent(f, out + 16) && out[24] == 0xee, "silence of format %u, three frames and no more", f);
    }
    zf_fill_silence(ZF_FORMAT_PCM_S32, out, 1);
    CHECK(out[0] == 0 && std::memcmp(out, out + 1, 7) == 0, "PCM silence is zero");
}

void format_rates() {
    Src src;
    Opened op(src, "zeeflow:127.0.0.1:18900");
    for (const auto& [f, lo, hi] : {std::tuple{ZF_FORMAT_PCM_S32, 1u, 16u}, std::tuple{ZF_FORMAT_DSD_U32, 2u, 32u}, std::tuple{ZF_FORMAT_DOP, 4u, 16u}})
        for (const std::uint32_t base : {44100u, 48000u})
            for (std::uint32_t m = 1; m <= 64; m *= 2)
                CHECK((zf_output_set_format(op.o, f, base * m) == ZF_OK) == (m >= lo && m <= hi), "format %u at %u frames/s", f, base * m);
    CHECK(zf_output_set_format(op.o, 0, 44100) == ZF_E_FORMAT && zf_output_set_format(op.o, 4, 88200) == ZF_E_FORMAT, "an unknown format");
}

// The whole stream of a DSD format: 100 ms of DSD silence, the engine's bits, 20 ms of DSD silence at the end, whatever ends it; DoP markers in turn
// from the first frame to the last; and nowhere a frame of zeros.
void dsd_stream(zf_format f, std::uint32_t rate, std::size_t fixed_frames, bool stop) {
    CounterFile cf;
    set_rate(rate);
    Receiver rx;
    rx.requests = {3 * kBurst, kBurst, 1, 7, kBurst / 2, 12345};
    rx.end = Receiver::End::KeepAsking;
    rx.start();
    Src src;
    src.fixed_frames = fixed_frames;
    src.block.reserve(4 << 20);
    if (!stop) src.limit = 5 * kBurst + 33;
    Opened op(src, rx.endpoint(), 44100);
    CHECK(op.ok && zf_output_set_format(op.o, f, rate) == ZF_OK && zf_output_start(op.o) == ZF_OK, "start of format %u at %u", f, rate);
    CHECK(zf_output_set_format(op.o, ZF_FORMAT_PCM_S32, rate) == ZF_E_STATE, "no other format inside a stream");
    if (stop) {
        for (int i = 0; i < 1000 && rx.n_answered.load() < 8; i++) std::this_thread::sleep_for(std::chrono::milliseconds(5));
        CHECK(zf_output_stop(op.o) == ZF_OK, "stop");
    } else {
        CHECK(wait_state(op.o, ZF_STATE_LOST, 5000), "the source's end");
    }
    rx.join();
    CHECK(get16(rx.hello.data() + 14) == (f == ZF_FORMAT_DSD_U32 ? 2 : 1) && get32(rx.hello.data() + 8) == rate, "HELLO: DSD is format 2, DoP is format 1");
    bool shapes = rx.saw_end;
    for (const bool ok : rx.answer_ok) shapes = shapes && ok;
    CHECK(shapes, "every answer within its request, the last with END");
    const std::size_t frames = rx.got.size() / kFrameBytes, lead = rate / 10, tail = rate / 50;
    CHECK(frames > lead + tail, "%zu frames", frames);
    if (frames <= lead + tail) { set_rate(705600); return; }
    const std::size_t music = frames - lead - tail;
    bool quiet = true, bits = true, marks = true;
    for (std::size_t i = 0; i < frames; i++) {
        const std::uint8_t* p = rx.got.data() + i * kFrameBytes;
        if (i < lead || i >= lead + music) quiet = quiet && silent(f, p);
        else
            for (std::size_t b = 0; b < kFrameBytes; b++)
                if (f == ZF_FORMAT_DSD_U32 || b % 4 != 3) bits = bits && p[b] == stream_byte((i - lead) * kFrameBytes + b);
        if (f == ZF_FORMAT_DOP) marks = marks && p[3] == (i % 2 ? 0xfa : 0x05) && p[7] == p[3];
    }
    CHECK(quiet, "format %u: DSD silence, not zeros, before the first and after the last of the engine's frames", f);
    CHECK(bits && (stop ? music <= src.next : music == src.limit), "every DSD bit as the engine gave it (%zu frames)", music);
    CHECK(marks, "the markers in turn, 05 first, across blocks, bursts and silence");
    CHECK(op.count().frames == static_cast<std::int64_t>(frames), "the counters count what went out");
    set_rate(705600);
}

// The place that is heard: the pulled frames less the target's queue level, moving on between requests, without the sender's own silence, right in an
// output's second stream too, and 0 frames queued when no stream runs.
void heard_place(zf_format f, std::uint32_t rate) {
    CounterFile cf;
    set_rate(rate);
    const std::uint32_t lead = f == ZF_FORMAT_PCM_S32 ? 0 : kBurst;
    Receiver rx;
    rx.connections_to_serve = 2;
    rx.requests = {3 * kBurst, kBurst};
    rx.fills = {0, 3 * kBurst - lead - kBurst / 2};      // half a burst of the engine's is heard when the second request comes
    rx.start();
    Src src;
    Opened op(src, rx.endpoint(), 44100);
    CHECK(op.ok && zf_output_set_format(op.o, f, rate) == ZF_OK && op.status().queued_frames == 0, "nothing queued before a start");
    for (int stream = 0; stream < 2; stream++) {
        rx.go_end = false;
        const std::size_t answered = rx.n_answered;
        const std::uint64_t before = op.status().bytes / kFrameBytes;
        CHECK(zf_output_start(op.o) == ZF_OK, "start");
        for (int i = 0; i < 2000 && rx.n_answered < answered + 2; i++) std::this_thread::sleep_for(std::chrono::milliseconds(1));
        const zf_output_status st = op.status();
        const std::uint64_t pulled = st.bytes / kFrameBytes - before, most = pulled - kBurst / 2;
        CHECK(pulled == 4 * kBurst - lead, "%llu frames pulled", static_cast<unsigned long long>(pulled));
        CHECK(st.queued_frames <= most && st.queued_frames > most - kBurst, "format %u, stream %d: %llu frames wait, at most %llu", f, stream, static_cast<unsigned long long>(st.queued_frames), static_cast<unsigned long long>(most));
        std::this_thread::sleep_for(std::chrono::milliseconds(50));
        const zf_output_status later = op.status();
        CHECK(later.queued_frames + rate / 25 <= st.queued_frames && later.queued_frames > 0, "50 ms on, %llu", static_cast<unsigned long long>(later.queued_frames));
        std::this_thread::sleep_for(std::chrono::milliseconds(450));
        CHECK(op.status().queued_frames == 0, "never past what was pulled");
        const int done = rx.streams_done;
        rx.go_end = true;
        CHECK(zf_output_stop(op.o) == ZF_OK && op.status().queued_frames == 0, "nothing queued after a stop");
        for (int i = 0; i < 1000 && rx.streams_done == done; i++) std::this_thread::sleep_for(std::chrono::milliseconds(5));
    }
    rx.join();
    set_rate(705600);
}

// PCM, DSD, PCM on one output: each a stream of its own with an END and a new HELLO, so that the receiver closes its device in between
void format_change() {
    CounterFile cf;
    set_rate(176400);
    Receiver rx;
    rx.connections_to_serve = 3;
    rx.requests = {kBurst};
    rx.end = Receiver::End::KeepAsking;
    rx.start();
    Src src;
    Opened op(src, rx.endpoint());
    std::size_t at = 0;
    for (const zf_format f : {ZF_FORMAT_PCM_S32, ZF_FORMAT_DSD_U32, ZF_FORMAT_PCM_S32}) {
        const int before = rx.streams_done;
        CHECK(zf_output_set_format(op.o, f, 176400) == ZF_OK && zf_output_start(op.o) == ZF_OK, "a stream of format %u", f);
        const std::uint64_t from = src.next;
        std::this_thread::sleep_for(std::chrono::milliseconds(300));
        CHECK(zf_output_stop(op.o) == ZF_OK, "stop");
        for (int i = 0; i < 1000 && rx.streams_done == before; i++) std::this_thread::sleep_for(std::chrono::milliseconds(5));
        CHECK(rx.streams_done == before + 1 && rx.saw_end && rx.closed_after_end && get16(rx.hello.data() + 14) == f, "END, a close, and its own HELLO");
        CHECK(rx.end_frames_zero == (f == ZF_FORMAT_PCM_S32), "PCM ends with no frames, DSD with silence");
        bool same = f != ZF_FORMAT_PCM_S32 || rx.got.size() > at;
        if (f == ZF_FORMAT_PCM_S32)
            for (std::size_t i = at; i < rx.got.size(); i++) same = same && rx.got[i] == stream_byte(from * kFrameBytes + i - at);
        CHECK(same, "PCM goes out exactly as before: nothing added");
        at = rx.got.size();
        rx.saw_end = false;
    }
    rx.join();
    set_rate(705600);
}

}  // namespace

int main() {
    messages();
    socket_options();
    pacing_is_the_endpoints();
    open_checks();
    realtime();
    call_rules();
    pull_loop_and_stop(0);
    pull_loop_and_stop(1000);
    pull_loop_and_stop(100000);
    for (const std::uint32_t r : {44100u, 192000u}) {   // a low and a high rate (the receiver's burst follows the HELLO)
        set_rate(r);
        pull_loop_and_stop(0);
    }
    set_rate(705600);
    rate_change();
    stop_while_asking();
    stop_with_no_request();
    source_end();
    lost(Receiver::End::Close, ZF_REASON_RECEIVER_CLOSED, &zf::Counters::err_peer_closed, "peer_closed", 0);
    lost(Receiver::End::Silent, ZF_REASON_RECEIVER_LOST, &zf::Counters::err_peer_silent, "peer_silent", 1900);
    lost(Receiver::End::Malformed, ZF_REASON_RECEIVER_LOST, &zf::Counters::err_malformed, "malformed", 0);
    lost(Receiver::End::TooLarge, ZF_REASON_RECEIVER_LOST, &zf::Counters::err_malformed, "malformed", 0);
    refusals();
    dsd_layout();
    format_rates();
    for (const bool stop : {false, true}) {
        dsd_stream(ZF_FORMAT_DSD_U32, 88200, 0, stop);
        dsd_stream(ZF_FORMAT_DSD_U32, 1536000, 0, stop);
        dsd_stream(ZF_FORMAT_DSD_U32, 176400, 1000, stop);
        dsd_stream(ZF_FORMAT_DOP, 176400, 0, stop);
        dsd_stream(ZF_FORMAT_DOP, 705600, 999, stop);
    }
    format_change();
    heard_place(ZF_FORMAT_PCM_S32, 192000);
    heard_place(ZF_FORMAT_DSD_U32, 88200);
    std::printf("sender_test: %d checks, %d failed\n", g_checks, g_failed);
    return g_failed == 0 ? 0 : 1;
}
