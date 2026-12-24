// SPDX-License-Identifier: MIT
// target/receiver/tests/receiver_test.cpp: the receiver over loopback TCP, a fake sender in the test thread, the receiver serving in
// another: the framing, the pull loop, END, a close without END, BUSY, a silent sender (2 s), refusals, malformed and unasked bytes, and
// the pull loop into the real timed sink over the model of the module (ZfreleaseModel). Real time, short streams (well under 2 s each).
#include <arpa/inet.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <poll.h>
#include <sys/socket.h>
#include <unistd.h>

#include <atomic>
#include <chrono>
#include <cstdio>
#include <cerrno>
#include <cstring>
#include <mutex>
#include <string>
#include <thread>
#include <vector>

#include "zfrelease_model.hpp"
#include "receiver.hpp"
#include "timed_sink.hpp"
#include "wire.hpp"

using namespace zf;

static int g_fail = 0, g_checks = 0;
#define CHECK(c, msg)                                                                     \
    do {                                                                                  \
        ++g_checks;                                                                       \
        if (!(c)) { ++g_fail; std::printf("FAIL %s:%d: %s\n", __FILE__, __LINE__, msg); } \
    } while (0)

// ---------- a fake output: consumes at the stream's rate from the open on, keeps a 4-burst target ----------
struct FakeSink final : Sink {
    std::mutex m;
    Open open_result = Open::Ok;
    Format format = Format::Pcm;
    std::uint32_t rate = 0;
    std::uint64_t t_open = 0, written = 0, target = 0, under = 0;
    bool is_open = false;
    int closes = 0, opens = 0;
    bool last_drain = false;
    std::vector<std::uint32_t> first_words;   // the first sample word of every frame written (the sender's frame counter)
    // the output starts consuming at the first write (the real sink's start silence stands in front of it)
    std::uint64_t consumed(std::uint64_t now) const { return t_open && now > t_open ? (now - t_open) * rate / 1000000000ull : 0; }
    Open open(std::uint32_t r, Format f, std::string& why) override {
        std::lock_guard<std::mutex> g(m);
        ++opens;
        format = f;
        if (open_result != Open::Ok) { why = "fake refusal"; return open_result; }
        rate = r; t_open = 0; written = 0; target = 4ull * (r / 10); is_open = true; first_words.clear();
        return Open::Ok;
    }
    bool room(std::uint64_t want, std::uint64_t& room, std::uint64_t& fill, std::uint64_t& due) override {
        std::lock_guard<std::mutex> g(m);
        const std::uint64_t now = mono_ns(), c = consumed(now);
        if (c > written) { under++; written = c; }   // ran dry: silence played, counted
        fill = written - c;
        room = target > fill ? target - fill : 0;
        due = room >= want ? 0 : now + (want - room) * 1000000000ull / rate + 1000;
        return true;
    }
    bool write(const std::uint8_t* p, std::size_t n) override {
        std::lock_guard<std::mutex> g(m);
        if (!t_open) t_open = mono_ns();
        for (std::size_t i = 0; i < n; i += 8) { std::uint32_t w; std::memcpy(&w, p + i, 4); first_words.push_back(w); }
        written += n / 8;
        return true;
    }
    void close(bool drain) override { std::lock_guard<std::mutex> g(m); ++closes; last_drain = drain; is_open = false; }
    std::uint64_t queue_frames() const override { return target; }
    std::uint64_t underruns() const override { return under; }
};

// ---------- the fake sender ----------
struct Client {
    int fd = -1;
    explicit Client(std::uint16_t port) {
        fd = socket(AF_INET, SOCK_STREAM, 0);
        sockaddr_in a{};
        a.sin_family = AF_INET;
        a.sin_port = htons(port);
        a.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
        if (connect(fd, reinterpret_cast<sockaddr*>(&a), sizeof a) != 0) { ::close(fd); fd = -1; }
        int one = 1;
        if (fd >= 0) setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &one, sizeof one);
    }
    ~Client() { if (fd >= 0) ::close(fd); }
    bool put(const void* p, std::size_t n) { return fd >= 0 && send(fd, p, n, MSG_NOSIGNAL) == static_cast<ssize_t>(n); }
    // n bytes within ms; returns bytes read (short: closed or timed out)
    std::size_t get(void* p, std::size_t n, int ms) {
        std::size_t got = 0;
        auto end = std::chrono::steady_clock::now() + std::chrono::milliseconds(ms);
        while (got < n) {
            const int left = static_cast<int>(std::chrono::duration_cast<std::chrono::milliseconds>(end - std::chrono::steady_clock::now()).count());
            if (left <= 0) break;
            pollfd pf{fd, POLLIN, 0};
            if (poll(&pf, 1, left) <= 0) break;
            const ssize_t r = recv(fd, static_cast<char*>(p) + got, n - got, 0);
            if (r <= 0) break;
            got += std::size_t(r);
        }
        return got;
    }
    // the peer closes within ms (whatever it still sends before is read and dropped)
    bool closed_within(int ms) {
        auto end = std::chrono::steady_clock::now() + std::chrono::milliseconds(ms);
        char b[4096];
        for (;;) {
            const int left = static_cast<int>(std::chrono::duration_cast<std::chrono::milliseconds>(end - std::chrono::steady_clock::now()).count());
            if (left <= 0) return false;
            pollfd pf{fd, POLLIN, 0};
            if (poll(&pf, 1, left) <= 0) return false;
            const ssize_t r = recv(fd, b, sizeof b, 0);
            if (r == 0 || (r < 0 && errno == ECONNRESET)) return true;
            if (r < 0) return false;
        }
    }
    bool hello(std::uint32_t rate, std::uint16_t ch = 2, std::uint16_t fmt = kFmtS32) {
        Hello h; h.rate = rate; h.channels = ch; h.format = fmt;
        const auto b = encode(h);
        return put(b.data(), b.size());
    }
    bool ready(Ready& r) {
        std::uint8_t b[kReadyBytes]; std::string why;
        return get(b, sizeof b, 2000) == sizeof b && decode(b, r, why);
    }
    bool request(Request& q, int ms = 2000) {
        std::uint8_t b[kRequestBytes]; std::string why;
        return get(b, sizeof b, ms) == sizeof b && decode(b, q, why);
    }
    // AUDIO of `frames` frames numbered from `first` (each frame's first word is its number), flags
    bool audio(std::uint32_t first, std::uint32_t frames, std::uint16_t flags = 0) {
        AudioHead a; a.flags = flags; a.frames = frames;
        const auto h = encode(a);
        std::vector<std::uint8_t> p(kAudioHeadBytes + std::size_t(frames) * 8);
        std::memcpy(p.data(), h.data(), h.size());
        for (std::uint32_t i = 0; i < frames; ++i) { const std::uint32_t w = first + i; std::memcpy(p.data() + kAudioHeadBytes + std::size_t(i) * 8, &w, 4); }
        return put(p.data(), p.size());
    }
};

struct Bed {
    Counters counters;
    Sink& sink;
    std::atomic<bool> stop{false};
    std::unique_ptr<Receiver> rx;
    std::thread th;
    explicit Bed(Sink& s, int timeout_ms = 2000) : sink(s) {
        Options o; o.port = 0; o.bind_addr = INADDR_LOOPBACK; o.answer_timeout_ms = timeout_ms;
        rx = std::make_unique<Receiver>(s, counters, o);
        std::string why;
        if (!rx->listen(why)) { std::printf("FAIL listen: %s\n", why.c_str()); std::exit(1); }
        th = std::thread([this] { rx->serve(stop); });
    }
    ~Bed() { stop = true; rx->wake(); th.join(); }
    std::int64_t c(const char* n) { return counters.value(n); }
    void settle() { std::this_thread::sleep_for(std::chrono::milliseconds(50)); }
};

// plays `frames_total` frames as the receiver asks for them, then answers the next request with END and `tail` frames; returns frames sent
static std::uint32_t play(Client& cl, std::uint32_t burst, std::uint32_t frames_total, std::uint32_t tail, std::vector<std::uint32_t>* asked) {
    std::uint32_t sent = 0;
    for (;;) {
        Request q;
        if (!cl.request(q)) return sent;
        if (asked) asked->push_back(q.frames);
        if (sent >= frames_total) { cl.audio(sent, std::min(tail, q.frames), kFlagEnd); return sent + std::min(tail, q.frames); }
        cl.audio(sent, q.frames);
        sent += q.frames;
        (void)burst;
    }
}

static void test_wire() {
    std::string why;
    Hello h; h.rate = 705600;
    auto hb = encode(h);
    Hello h2;
    CHECK(decode(hb.data(), h2, why) && h2.rate == 705600 && h2.channels == 2 && h2.format == 1 && h2.version == 1, "HELLO round trip");
    CHECK(hb[0] == 'Z' && hb[3] == '1' && hb[4] == 1 && hb[5] == 0 && hb[8] == (705600 & 0xff), "HELLO bytes little-endian");
    hb[20] = 1;
    CHECK(!decode(hb.data(), h2, why), "HELLO with a reserved byte set is malformed");
    hb = encode(h); hb[6] = 2;
    CHECK(!decode(hb.data(), h2, why), "HELLO version 2 is refused");
    Ready r{kBusy, 70560, 282240}, r2;
    auto rb = encode(r);
    CHECK(rb.size() == 16 && decode(rb.data(), r2, why) && r2.status == kBusy && r2.burst_frames == 70560 && r2.queue_frames == 282240, "READY round trip");
    Request q{76800, 1234}, q2;
    auto qb = encode(q);
    CHECK(decode(qb.data(), q2, why) && q2.frames == 76800 && q2.fill_frames == 1234 && qb[4] == 3, "REQUEST round trip");
    AudioHead a; a.frames = 76800;
    auto ab = encode(a);
    AudioHead a2;
    CHECK(decode(ab.data(), 76800, a2, why) && a2.frames == 76800 && !(a2.flags & kFlagEnd), "AUDIO head round trip");
    CHECK(!decode(ab.data(), 76799, a2, why), "AUDIO with more frames than asked is malformed");
    a.frames = 0;
    ab = encode(a);
    CHECK(!decode(ab.data(), 100, a2, why), "AUDIO with 0 frames and no END is malformed");
    a.flags = kFlagEnd;
    ab = encode(a);
    CHECK(decode(ab.data(), 100, a2, why) && a2.frames == 0, "AUDIO END with 0 frames is fine");
    a.flags = 2;
    ab = encode(a);
    CHECK(!decode(ab.data(), 100, a2, why), "AUDIO with an unknown flag bit is malformed");
    ab = encode(AudioHead{}); ab[0] = 'X';
    CHECK(!decode(ab.data(), 100, a2, why), "a wrong magic is malformed");
}

// the pull loop and END, then a second stream closed without END, on the same listener
static void test_pull_end_and_close() {
    FakeSink s;
    Bed bed(s);
    {
        Client cl(bed.rx->port());
        CHECK(cl.hello(48000), "HELLO sent");
        Ready r;
        CHECK(cl.ready(r) && r.status == kOk && r.burst_frames == 4800 && r.queue_frames == 19200, "READY OK, burst rate/10, queue the sink's");
        std::vector<std::uint32_t> asked;
        const auto t0 = std::chrono::steady_clock::now();
        const std::uint32_t sent = play(cl, 4800, 48000 * 6 / 10, 1000, &asked);
        const double secs = std::chrono::duration<double>(std::chrono::steady_clock::now() - t0).count();
        CHECK(cl.closed_within(2000), "after END the receiver closes the connection");
        bed.settle();
        CHECK(!asked.empty() && asked[0] >= 4800 && asked[0] <= 3 * 4800 && asked[0] % 4800 == 0, "the first request: whole bursts, at most three");
        bool steady = true;
        for (std::size_t i = 1; i < asked.size(); ++i) steady = steady && asked[i] == 4800;
        CHECK(steady, "every later request is one burst (rate/10)");
        CHECK(secs > 0.25, "the receiver pulled at the sink's pace, not as fast as the sender answers");
        std::lock_guard<std::mutex> g(s.m);
        bool order = s.first_words.size() == sent;
        for (std::size_t i = 0; order && i < s.first_words.size(); ++i) order = s.first_words[i] == i;
        CHECK(order, "the sink got every frame sent, in order, once");
        CHECK(s.closes == 1 && s.last_drain, "END: the sink is closed with drain (plays out)");
        CHECK(bed.c("zeeflow.requests") == bed.c("zeeflow.audio_msgs") && bed.c("zeeflow.requests") == std::int64_t(asked.size()), "one AUDIO per REQUEST");
        CHECK(bed.c("zeeflow.ends_end") == 1 && bed.c("zeeflow.streams") == 1 && bed.c("zeeflow.frames") == std::int64_t(sent), "END counted, frames counted");
        CHECK(s.under == 0, "no underrun in the fake output");
        CHECK(bed.c("zeeflow.answer_us_mean") == bed.c("zeeflow.answer_us_sum") / bed.c("zeeflow.audio_msgs") && bed.c("zeeflow.answer_us_mean") > 0,
              "the counters carry the mean request-to-answer time over the complete AUDIO replies");
        const double waits_per_burst = double(bed.c("zeeflow.waits")) / double(asked.size());
        CHECK(waits_per_burst < 6, "a handful of waits per burst (no busy loop, no 1 ms slices)");
        std::printf("info: pull: %zu requests, %.1f waits per request, %.2f s\n", asked.size(), waits_per_burst, secs);
    }
    {
        Client cl(bed.rx->port());   // listening again after END
        CHECK(cl.hello(48000), "second HELLO");
        Ready r;
        CHECK(cl.ready(r) && r.status == kOk, "listening again after END: READY OK");
        Request q;
        CHECK(cl.request(q), "a request on the second stream");
        cl.audio(0, q.frames);
        CHECK(cl.request(q), "the next request");
        ::shutdown(cl.fd, SHUT_RDWR);   // gone without END
        ::close(cl.fd);
        cl.fd = -1;
        bed.settle();
        std::lock_guard<std::mutex> g(s.m);
        CHECK(s.closes == 2 && !s.last_drain, "a close without END: the sink is closed WITHOUT drain (mute, nothing stale)");
        CHECK(bed.c("zeeflow.ends_close") == 1, "the close is counted");
    }
    Client again(bed.rx->port());
    CHECK(again.hello(48000), "third HELLO");
    Ready r;
    CHECK(again.ready(r) && r.status == kOk, "listening again after a close without END");
}

static void test_busy() {
    FakeSink s;
    Bed bed(s);
    Client a(bed.rx->port());
    a.hello(48000);
    Ready r;
    CHECK(a.ready(r) && r.status == kOk, "first stream READY OK");
    Request q;
    CHECK(a.request(q), "first stream asks");
    Client b(bed.rx->port());
    CHECK(b.hello(48000), "a second connection while one streams");
    Ready rb;
    CHECK(b.ready(rb) && rb.status == kBusy, "the second connection gets READY BUSY");
    CHECK(b.closed_within(1000), "and is closed");
    a.audio(0, q.frames);
    CHECK(a.request(q), "the first stream goes on");
    CHECK(bed.c("zeeflow.busy_refusals") == 1, "BUSY counted");
}

static void test_silent_sender() {
    FakeSink s;
    Bed bed(s);
    Client cl(bed.rx->port());
    cl.hello(48000);
    Ready r;
    cl.ready(r);
    Request q;
    CHECK(cl.request(q), "the receiver asks");
    const auto t0 = std::chrono::steady_clock::now();
    CHECK(cl.closed_within(3000), "a sender that never answers: the receiver closes");
    const double secs = std::chrono::duration<double>(std::chrono::steady_clock::now() - t0).count();
    CHECK(secs > 1.9 && secs < 2.5, "after 2 s");
    bed.settle();
    {
        std::lock_guard<std::mutex> g(s.m);
        CHECK(s.closes == 1 && !s.last_drain, "the sink closed without drain");
    }
    CHECK(bed.c("zeeflow.errors_timeout") == 1, "the timeout is counted");
    Client again(bed.rx->port());
    again.hello(48000);
    CHECK(again.ready(r) && r.status == kOk, "listening again after the timeout");
    std::printf("info: silent sender closed after %.2f s\n", secs);
}

static void test_refusals_and_malformed() {
    FakeSink s;
    Bed bed(s);
    Ready r;
    {
        Client cl(bed.rx->port());
        cl.hello(48000, 1);
        CHECK(cl.ready(r) && r.status == kUnsupported && cl.closed_within(1000), "1 channel: READY 2 and close");
    }
    {
        Client cl(bed.rx->port());
        cl.hello(48000, 2, 3);
        CHECK(cl.ready(r) && r.status == kUnsupported && cl.closed_within(1000), "format 3: READY 2 and close");
    }
    for (const std::uint32_t rate : {44100u, 48000u, 88201u, 192001u, 768001u, 2822400u}) {
        Client cl(bed.rx->port());
        cl.hello(rate, 2, kFmtDsd);
        CHECK(cl.ready(r) && r.status == kUnsupported, "DSD at a rate that no DSD rate / 32 is: READY 2");
    }
    CHECK(s.opens == 0, "none of them reached the output");
    s.open_result = Sink::Open::Unsupported;
    {
        Client cl(bed.rx->port());
        cl.hello(12345);
        CHECK(cl.ready(r) && r.status == kUnsupported, "a rate the output does not offer: READY 2");
    }
    s.open_result = Sink::Open::DeviceError;
    {
        Client cl(bed.rx->port());
        cl.hello(48000);
        CHECK(cl.ready(r) && r.status == kDeviceError && cl.closed_within(1000), "the output cannot open: READY 3 and close");
    }
    s.open_result = Sink::Open::Ok;
    {
        Client cl(bed.rx->port());
        std::uint8_t junk[32] = {'N', 'O', 'P', 'E'};
        cl.put(junk, sizeof junk);
        CHECK(cl.closed_within(1000), "a malformed HELLO: close");
    }
    {
        Client cl(bed.rx->port());
        cl.hello(48000);
        cl.ready(r);
        Request q;
        cl.request(q);
        AudioHead a; a.frames = q.frames;
        auto h = encode(a);
        h[1] = 'X';
        cl.put(h.data(), h.size());
        CHECK(cl.closed_within(1000), "a malformed AUDIO: close");
    }
    {
        Client cl(bed.rx->port());
        cl.hello(48000);
        cl.ready(r);
        Request q;
        cl.request(q);
        cl.audio(0, q.frames + 1);   // more than asked
        CHECK(cl.closed_within(1000), "an AUDIO longer than the request: close");
    }
    bed.settle();
    CHECK(bed.c("zeeflow.errors_malformed") == 3 && bed.c("zeeflow.refused_unsupported") == 9 && bed.c("zeeflow.refused_device") == 1, "refusals and malformed counted");
    std::lock_guard<std::mutex> g(s.m);
    CHECK(!s.is_open && !s.last_drain, "a malformed stream closes the sink without drain");
}

static void test_unasked_bytes() {
    FakeSink s;
    Bed bed(s);
    Client cl(bed.rx->port());
    cl.hello(48000);
    Ready r;
    cl.ready(r);
    // the start request (three bursts: the output's target is four) and the one that fills the target; then the receiver waits for room
    Request q;
    std::uint32_t sent = 0;
    for (int i = 0; i < 2 && cl.request(q); ++i) { cl.audio(sent, q.frames); sent += q.frames; }
    CHECK(sent == 4 * 4800, "the receiver asked for its target, then stops asking");
    std::this_thread::sleep_for(std::chrono::milliseconds(20));
    CHECK(bed.c("zeeflow.requests") == 2, "no request while the queue is full");
    // bytes it did not ask for end the stream (the sender never sends unasked)
    std::vector<std::uint8_t> junk(64, 0);
    cl.put(junk.data(), junk.size());
    CHECK(cl.closed_within(1500), "unasked bytes: close");
    bed.settle();
    CHECK(bed.c("zeeflow.errors_malformed") == 1, "unasked bytes are counted as malformed");
}

// Two AUDIO for one REQUEST. The second is queued behind the first before the receiver asks again: it is unasked, the stream ends
// (malformed) and only the first is played; it is never taken as the answer to a later request (here an END that would drain).
static void test_two_answers() {
    FakeSink s;
    Bed bed(s);
    Client cl(bed.rx->port());
    cl.hello(48000);
    Ready r;
    cl.ready(r);
    Request q;
    CHECK(cl.request(q), "the start request");
    std::vector<std::uint8_t> two;
    auto add = [&](std::uint32_t first, std::uint32_t frames, std::uint16_t flags) {
        AudioHead a; a.flags = flags; a.frames = frames;
        const auto h = encode(a);
        two.insert(two.end(), h.begin(), h.end());
        for (std::uint32_t i = 0; i < frames; ++i) { std::uint8_t f[8] = {}; const std::uint32_t w = first + i; std::memcpy(f, &w, 4); two.insert(two.end(), f, f + 8); }
    };
    add(0, q.frames, 0);
    add(q.frames, 100, kFlagEnd);
    cl.put(two.data(), two.size());   // one send: both are in the receiver's socket when it finishes the first
    CHECK(cl.closed_within(1500), "two answers to one request: close");
    bed.settle();
    CHECK(bed.c("zeeflow.errors_malformed") == 1, "the second answer is counted malformed");
    CHECK(bed.c("zeeflow.audio_msgs") == 1 && bed.c("zeeflow.requests") == 1 && bed.c("zeeflow.ends_end") == 0, "only the asked AUDIO is taken, no END");
    std::lock_guard<std::mutex> g(s.m);
    CHECK(s.first_words.size() == q.frames && s.closes == 1 && !s.last_drain, "only the first is written; the sink is dropped, not drained");
}

// The output stops moving (the module stuck in ARMED) while the sender keeps the connection open and waits for a request.
// The timed sink's stall rule (2 s without rd or queued moving) holds over room() too: the session ends and the listener is free again.
static void test_stalled_output();

// The timed sink over the model of the module, whose thread runs while a stream is open. The system calls the sink makes are passed on to the
// model, with the rate of each START noted (what the module would play at).
struct RecSys final : ZfreleaseSys {
    ZfreleaseModel& m;
    std::vector<std::uint32_t> start_rates;
    explicit RecSys(ZfreleaseModel& m_) : m(m_) {}
    int open(const std::string& path, std::string& why) override { return m.open(path, why); }
    int ioctl(int fd, unsigned long request, void* arg) override {
        if (request == ZFRELEASE_IOC_START) start_rates.push_back(static_cast<const zfrelease_start*>(arg)->rate);
        return m.ioctl(fd, request, arg);
    }
    void* map(int fd, std::size_t bytes, std::size_t offset, bool ring, std::string& why) override { return m.map(fd, bytes, offset, ring, why); }
    void unmap(void* p, std::size_t n) override { m.unmap(p, n); }
    void close(int fd) override { m.close(fd); }
    bool may_run_on(unsigned cpu) override { return m.may_run_on(cpu); }
    bool pin(unsigned cpu, std::string& why) override { return m.pin(cpu, why); }
    void note_silence(std::uint64_t first, std::uint64_t frames) override { m.note_silence(first, frames); }
    void pair_read_hook(int stage) override { m.pair_read_hook(stage); }
};
struct ModelSink final : Sink {
    MonoClock clock;
    Counters counters;
    ZfreleaseModel model{clock};
    RecSys sys{model};
    std::unique_ptr<Sink> inner = make_timed_sink(clock, counters, "/dev/zfrelease-model", 0, sys);
    std::vector<std::uint32_t> played;   // the first word of every frame that played
    std::mutex pm;
    bool run;   // false: the module never steps (stuck in ARMED: rd and queued never move)
    explicit ModelSink(bool run_ = true) : run(run_) {
        model.played = [this](std::span<const std::uint8_t> b) {
            std::lock_guard<std::mutex> g(pm);
            for (std::size_t i = 0; i + 8 <= b.size(); i += 8) { std::uint32_t w; std::memcpy(&w, b.data() + i, 4); played.push_back(w); }
        };
    }
    Open open(std::uint32_t rate, Format format, std::string& why) override {
        const Open o = inner->open(rate, format, why);
        if (o == Open::Ok && run) model.start_thread();
        return o;
    }
    bool room(std::uint64_t w, std::uint64_t& r, std::uint64_t& f, std::uint64_t& d) override { return inner->room(w, r, f, d); }
    bool write(const std::uint8_t* p, std::size_t n) override { return inner->write(p, n); }
    void close(bool drain) override { inner->close(drain); if (run) model.stop_thread(); }
    std::uint64_t queue_frames() const override { return inner->queue_frames(); }
    std::uint64_t underruns() const override { return inner->underruns(); }
    std::int64_t c(const char* n) { return counters.value(n); }
};

// The 768k rate's 600 KB answers, the start silence, no overflow, every frame the sender sent played in order, no underrun, END drains.
static void test_timed_sink_over_model(bool end, std::uint32_t rate = 768000) {
    const std::uint32_t burst = rate / 10;   // every rate played here divides by 10
    const std::uint32_t tail = rate / 25;    // 30000 frames at 768k
    const std::string tag = std::to_string(rate) + ": ";
    ModelSink sink;
    Bed bed(sink);
    Client cl(bed.rx->port());
    cl.hello(rate);
    Ready r;
    CHECK(cl.ready(r) && r.status == kOk && r.burst_frames == burst && r.queue_frames == 4 * burst, (tag + "READY OK, burst rate/10, queue the sink's target").c_str());
    std::vector<std::uint32_t> asked;
    std::uint32_t sent = 0;
    if (end) {
        sent = play(cl, burst, rate, tail, &asked);
        CHECK(cl.closed_within(3000), "END: the receiver closes after the drain");
    } else {
        for (int i = 0; i < 8; ++i) {
            Request q;
            if (!cl.request(q)) break;
            asked.push_back(q.frames);
            cl.audio(sent, q.frames);
            sent += q.frames;
        }
        ::shutdown(cl.fd, SHUT_RDWR);
    }
    bed.settle();
    bed.stop = true;
    bed.rx->wake();
    bed.th.join();
    bed.stop = false;
    bed.th = std::thread([] {});
    const auto st = sink.model.stats();
    std::lock_guard<std::mutex> g(sink.pm);
    CHECK(sink.sys.start_rates == std::vector<std::uint32_t>{rate}, (tag + "the module was started once, at the HELLO's rate").c_str());
    CHECK(st.overflow_events == 0, "the receiver never wrote past rd + ring");
    CHECK(sink.c("sink.timed_errors") == 0 && sink.c("sink.timed_stop_errors") == 0, "no timed-sink error");
    CHECK(sink.c("sink.timed_full_waits") == 0, "the pull loop never waited inside write() (it asks only when there is room)");
    if (end) {
        bool order = sink.played.size() == sent;
        for (std::size_t i = 0; order && i < sink.played.size(); ++i) order = sink.played[i] == i;
        CHECK(order, "the module played every frame the sender sent, in order, after the sink's start silence");
        CHECK(st.stops_drain == 1, "END: STOP with drain");
        CHECK(sink.c("sink.timed_xruns") == 0 && bed.c("zeeflow.underruns") == 0, "no underrun");
        std::printf("info: model %u: %zu requests (first %u), %lld waits, %u frames played\n", static_cast<unsigned>(rate), asked.size(), asked.empty() ? 0 : asked[0],
                    static_cast<long long>(bed.c("zeeflow.waits")), static_cast<unsigned>(sink.played.size()));
    } else {
        CHECK(st.stops_kill == 1 && st.stops_drain == 0, "a close without END: STOP without drain");
        CHECK(sink.played.size() < sent, "what was queued is dropped, not played out");
    }
}

// A rate change: one receiver, one real timed sink, one module; a 44.1k stream plays to END and the receiver closes, then a
// 96k stream on a new connection (a new HELLO) plays to END. Each stream's frames come out once and in order; no underrun, overflow or error.
static void test_two_rates() {
    ModelSink sink;
    Bed bed(sink);
    for (const std::uint32_t rate : {44100u, 96000u}) {
        const std::string tag = "rate change, " + std::to_string(rate) + ": ";
        {
            std::lock_guard<std::mutex> g(sink.pm);
            sink.played.clear();
        }
        Client cl(bed.rx->port());
        cl.hello(rate);
        Ready r;
        CHECK(cl.ready(r) && r.status == kOk && r.burst_frames == rate / 10 && r.queue_frames == 4 * (rate / 10), (tag + "READY OK, burst rate/10, queue four bursts").c_str());
        const std::uint32_t sent = play(cl, rate / 10, rate / 2, rate / 25, nullptr);
        CHECK(cl.closed_within(3000), (tag + "END: the receiver closes after the drain").c_str());
        bed.settle();
        std::lock_guard<std::mutex> g(sink.pm);
        bool order = sink.played.size() == sent && sent > 0;
        for (std::size_t i = 0; order && i < sink.played.size(); ++i) order = sink.played[i] == i;
        CHECK(order, (tag + "every frame played once and in order").c_str());
    }
    const auto st = sink.model.stats();
    CHECK(st.overflow_events == 0, "rate change: the receiver never wrote past rd + ring");
    CHECK(st.stops_drain == 2 && st.stops_kill == 0, "rate change: two streams, two drained STOPs");
    CHECK(sink.sys.start_rates == std::vector<std::uint32_t>({44100u, 96000u}), "rate change: the module was started at 44100, then at 96000 (each HELLO's rate)");
    CHECK(sink.c("sink.timed_errors") == 0 && sink.c("sink.timed_stop_errors") == 0, "rate change: no timed-sink error");
    CHECK(sink.c("sink.timed_xruns") == 0 && bed.c("zeeflow.underruns") == 0, "rate change: no underrun");
}

// DSD reaches the output as DSD at its frame rate, PCM as PCM, each on an output that was closed in between; the timed-release output refuses DSD.
static void test_dsd() {
    {
        FakeSink s;
        Bed bed(s);
        int streams = 0;
        for (const auto& [format, rate] : {std::pair{kFmtS32, 88200u}, std::pair{kFmtDsd, 88200u}, std::pair{kFmtDsd, 1536000u}, std::pair{kFmtS32, 88200u}}) {
            Client cl(bed.rx->port());
            Ready r;
            cl.hello(rate, 2, format);
            CHECK(cl.ready(r) && r.status == kOk && r.burst_frames == rate / 10, "READY OK, burst rate / 10");
            CHECK(play(cl, rate / 10, rate, 100, nullptr) > 0 && cl.closed_within(3000), "played to END");
            bed.settle();
            ++streams;
            CHECK(s.format == (format == kFmtDsd ? Format::Dsd : Format::Pcm) && s.rate == rate && s.opens == streams && s.closes >= streams && !s.is_open, "opened in the HELLO's format, closed after it");
        }
    }
    ModelSink sink;
    Bed bed(sink);
    Client cl(bed.rx->port());
    Ready r;
    cl.hello(88200, 2, kFmtDsd);
    CHECK(cl.ready(r) && r.status == kUnsupported && cl.closed_within(1000) && sink.sys.start_rates.empty(), "native DSD never reaches the timed-release module");
}

static void test_stalled_output() {
    ModelSink sink(false);
    Bed bed(sink);
    Client cl(bed.rx->port());
    cl.hello(768000);
    Ready r;
    CHECK(cl.ready(r) && r.status == kOk, "stuck output: READY OK");
    const auto t0 = std::chrono::steady_clock::now();
    CHECK(cl.closed_within(4000), "stuck output: the receiver ends the session (no request, the connection closed)");
    const double secs = std::chrono::duration<double>(std::chrono::steady_clock::now() - t0).count();
    CHECK(secs >= 1.9 && secs < 3.5, "after the sink's 2 s stall limit");
    bed.settle();
    CHECK(bed.c("zeeflow.requests") == 0 && bed.c("zeeflow.errors_sink") == 1 && sink.c("sink.timed_errors") == 1, "counted as a sink error");
    Client again(bed.rx->port());
    CHECK(again.hello(768000) && again.ready(r), "the listener is free again");
    std::printf("info: stuck output closed after %.2f s\n", secs);
}

int main() {
    test_wire();
    test_pull_end_and_close();
    test_busy();
    test_silent_sender();
    test_refusals_and_malformed();
    test_unasked_bytes();
    test_two_answers();
    test_stalled_output();
    test_timed_sink_over_model(true);
    test_timed_sink_over_model(false);
    for (const std::uint32_t r : {44100u, 96000u, 192000u, 384000u}) test_timed_sink_over_model(true, r);
    test_two_rates();
    test_dsd();
    std::printf("RECEIVERTEST %s checks=%d failed=%d\n", g_fail ? "FAIL" : "PASS", g_checks, g_fail);
    return g_fail ? 1 : 0;
}
