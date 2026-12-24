// SPDX-License-Identifier: MIT
// target/receiver/tests/timed_sink_test.cpp: the timed sink over the model of the module (zfrelease_model.hpp) on a virtual clock: the model runs when the
// clock is looked at or waited on, so every run replays exactly. The play-position formula, whole streams at four rates, two streams on
// one sink, the rd/rd_ns pair under torn reads, room() as the pull loop uses it, the contract's rules against hand-made producers, every
// refusal at open and every failure under a stream. Usage: timed_sink_test TMPDIR
#include <fcntl.h>
#include <unistd.h>

#include <algorithm>
#include <cerrno>
#include <cstdio>
#include <cstring>
#include <fstream>
#include <functional>
#include <iterator>
#include <memory>
#include <span>
#include <string>
#include <type_traits>
#include <vector>

#include "zfrelease_model.hpp"
#include "timed_sink.hpp"

using namespace zf;

namespace {

using u8 = std::uint8_t;
using u32 = std::uint32_t;
using u64 = std::uint64_t;
using i64 = std::int64_t;
using Bytes = std::vector<u8>;
constexpr u64 kMs = 1000000;
std::string g_tmp;
int g_checks = 0, g_failed = 0;

#define CHECK(cond, ...)                                                \
    do {                                                                \
        ++g_checks;                                                     \
        if (!(cond)) {                                                  \
            ++g_failed;                                                 \
            std::printf("FAIL %s:%d: %s: ", __FILE__, __LINE__, #cond); \
            std::printf(__VA_ARGS__);                                   \
            std::printf("\n");                                          \
        }                                                               \
    } while (0)
#define EQ(a, b, ...)                                                                                             \
    do {                                                                                                          \
        const auto va_ = (a);                                                                                     \
        const auto vb_ = static_cast<std::remove_cv_t<decltype(va_)>>(b);                                         \
        ++g_checks;                                                                                               \
        if (!(va_ == vb_)) {                                                                                      \
            ++g_failed;                                                                                           \
            std::printf("FAIL %s:%d: %s == %s: got %lld want %lld: ", __FILE__, __LINE__, #a, #b, (long long)va_, \
                        (long long)vb_);                                                                          \
            std::printf(__VA_ARGS__);                                                                             \
            std::printf("\n");                                                                                    \
        }                                                                                                         \
    } while (0)

// Time that moves only when somebody waits; `hook` runs whenever it is looked at or moved.
struct HookClock final : Clock {
    u64 t = 0;
    std::function<void(u64)> hook;
    u64 now_ns() override {
        if (hook) hook(t);
        return t;
    }
    void wait_until(u64 ns) override {
        t = std::max(t, ns);
        if (hook) hook(t);
    }
};

std::string capture_stderr(const std::function<void()>& fn) {
    const std::string path = g_tmp + "/stderr.txt";
    std::fflush(stderr);
    const int saved = dup(2);
    const int fd = ::open(path.c_str(), O_CREAT | O_TRUNC | O_WRONLY, 0600);
    dup2(fd, 2);
    ::close(fd);
    fn();
    std::fflush(stderr);
    dup2(saved, 2);
    ::close(saved);
    std::ifstream f(path, std::ios::binary);
    return std::string(std::istreambuf_iterator<char>(f), {});
}

u8 pattern(u64 i) { return static_cast<u8>((i * 2654435761u) >> 13); }

struct TRig {
    HookClock clock;
    Counters counters;
    ZfreleaseModel model;
    std::vector<u8> played;
    std::unique_ptr<Sink> sink;
    u64 max_ahead = 0;   // the most wr - rd the control page showed at any step
    explicit TRig(ZfreleaseModel::Config mc = {}) : model(clock, mc), sink(make_timed_sink(clock, counters, "/dev/zfrelease-model", 0, model)) {
        clock.hook = [this](u64 now) {
            model.step(now);
            const zfrelease_ctl* c = model.ctl();
            if (c->wr >= c->rd) max_ahead = std::max<u64>(max_ahead, c->wr - c->rd);
        };
        model.played = [this](std::span<const u8> b) { played.insert(played.end(), b.begin(), b.end()); };
    }
    ~TRig() { clock.hook = nullptr; }
    bool open(u32 rate, std::string& why) { return sink->open(rate, Format::Pcm, why) == Sink::Open::Ok; }
    i64 counter(const char* n) { return counters.value(n); }
};

Bytes stream_bytes(u64 frames, u64 seed = 0) {
    Bytes b(frames * 8);
    for (u64 i = 0; i < b.size(); ++i) b[i] = pattern(seed + i);
    return b;
}
// writes of 1400 bytes as fast as the sink lets them go; false when a write failed
bool write_all(Sink& sink, const Bytes& b, std::size_t chunk = 1400) {
    for (std::size_t off = 0; off < b.size(); off += chunk)
        if (!sink.write(b.data() + off, std::min(chunk, b.size() - off))) return false;
    return true;
}

void test_formula() {
    // 1 ms at 705.6k (fb_q16 = 5,780,275) is 705.6 frames
    EQ(timed_play_position(1000, 5000, 1ull << 40, 5780275, 5000 + 1000000), 1000 + 705, "1 ms at 705.6k");
    EQ(timed_play_position(1000, 5000, 1ull << 40, 5780275, 5000 + 100000000), 1000 + 70559, "100 ms at 705.6k");
    EQ(timed_play_position(1000, 5000, 1ull << 40, 5780275, 5000 + 5000000000ull), 1000 + 705599, "older than 1 s: capped at 1 s of frames");
    bool capped = false;
    EQ(timed_play_position(1000, 5000, 1500, 5780275, 5000 + 1000000, &capped), 1500, "capped at queued");
    CHECK(capped, "the cap is said");
    EQ(timed_play_position(1000, 5000, 1ull << 40, 5780275, 5000 + 1000000, &capped), 1705, "not capped");
    CHECK(!capped, "no cap said");
    EQ(timed_play_position(1000, 5000, 1ull << 40, 5780275, 4000), 1000, "the clock before rd_ns: no elapsed time");
    EQ(timed_play_position(0, 5000, 1ull << 40, 5780275, 9000000), 0, "before the first completion (rd 0) the position is rd");
    EQ(timed_play_position(1000, 0, 1ull << 40, 5780275, 9000000), 1000, "no rd_ns: rd");
    EQ(timed_play_position(1000, 5000, 1ull << 40, 0, 9000000), 1000, "no feedback reading: rd");
    // the largest feedback (97 frames a microframe) and a full second: 776,000 frames, no overflow
    EQ(timed_play_position(0 + 1, 1, 1ull << 40, 97u << 16, 1 + 1000000000ull), 1 + 776000, "97 frames a microframe for 1 s");
}

void test_stream() {
    // what the sender wrote is what the ring played, in order; no overflow, no underrun
    for (const u32 rate : {705600u, 768000u, 44100u, 192000u}) {
        TRig r;
        std::string why;
        CHECK(r.open(rate, why), "%u: open: %s", rate, why.c_str());
        const Bytes src = stream_bytes(rate * 3 / 2);
        CHECK(write_all(*r.sink, src), "%u: every write accepted", rate);
        r.sink->close(true);
        CHECK(r.played == src, "%u: the ring played the %zu bytes written, in order (%zu played)", rate, src.size(), r.played.size());
        const auto st = r.model.stats();
        EQ(st.overflow_events, 0u, "%u: nothing written past rd + ring", rate);
        EQ(r.model.ctl()->underrun_events, 0u, "%u: the module never ran short", rate);
        EQ(r.model.ctl()->queue_empty, 0u, "%u: the module's queue never ran out", rate);
        EQ(r.sink->underruns(), 0u, "%u: no underrun", rate);
        EQ(r.counter("sink.timed_xruns"), 0, "%u: the counter says none", rate);
        EQ(r.counter("sink.timed_errors"), 0, "%u: no error", rate);
        CHECK(st.max_in_flight <= 3, "%u: at most three transfers in flight (%u)", rate, st.max_in_flight);
        EQ(st.stops_drain, 1u, "%u: close is one STOP with drain", rate);
        EQ(st.stops_kill, 0u, "%u: and no stop without drain", rate);
        // the module's half stays near four periods ahead of rd (plus the one the estimate may lead by and one wake)
        const u64 period = rate / 10, wake = rate * 25 / 1000;
        CHECK(r.max_ahead <= 5 * period + wake + 4096, "%u: wr - rd stayed within five periods and a wake (%llu of %llu frames)", rate,
              (unsigned long long)r.max_ahead, (unsigned long long)(5 * period + wake));
        CHECK(r.max_ahead >= 3 * period, "%u: and did reach its target (%llu frames)", rate, (unsigned long long)r.max_ahead);
        // the first frame plays only after the four periods of silence: 1.5 s of audio and 0.4 s of silence
        const double end = static_cast<double>(r.clock.now_ns()) / 1e9;
        CHECK(end > 1.80 && end < 2.2, "%u: 1.5 s of audio and the target's silence take %.3f s", rate, end);
        // few wake-ups: at most 1000 / 25 a second (40) and not one per write (1.5 s of 1400-byte writes is thousands)
        CHECK(r.counter("sink.timed_wakes") <= 40 * 2 && r.counter("sink.timed_wakes") >= 20, "%u: %lld wake-ups for the stream", rate,
              (long long)r.counter("sink.timed_wakes"));
        // the silence at the start: the target less the module's delay to its first refill (50 ms) and half a wake: 3.375 periods
        EQ(r.counter("sink.timed_silence_frames"), static_cast<i64>(4 * period - period / 2 - wake / 2), "%u: the target's silence at the start", rate);
    }
}

void test_sessions() {
    // two streams on one sink: each START resets wr and bumps the generation; the second stream's bytes are all that play after the first
    TRig r;
    std::string why;
    const Bytes a = stream_bytes(70560 * 2), b = stream_bytes(70560 * 3, 12345);
    CHECK(r.open(705600, why) && write_all(*r.sink, a), "first session: %s", why.c_str());
    r.sink->close(true);
    EQ(r.played.size(), a.size(), "the first session played out");
    CHECK(r.played == a, "the first session's bytes");
    r.played.clear();
    CHECK(r.open(705600, why) && write_all(*r.sink, b), "second session: %s", why.c_str());
    r.sink->close(true);
    CHECK(r.played == b, "the second session's bytes only (%zu of %zu)", r.played.size(), b.size());
    const auto st = r.model.stats();
    EQ(st.starts, 2u, "two STARTs");
    EQ(r.model.ctl()->generation, 2u, "generation 2");
    EQ(st.overflow_events, 0u, "no overflow");
    EQ(r.counter("sink.timed_silence_frames"), 2 * (4 * 70560 - 70560 / 2 - 17640 / 2), "the same silence at each start");
}

// hand-made producers against the model: the contract's rules, each planted
struct Hand {
    HookClock clock;
    ZfreleaseModel model;
    std::vector<u8> played;
    explicit Hand(ZfreleaseModel::Config mc = {}) : model(clock, mc) {
        clock.hook = [this](u64 now) { model.step(now); };
        model.played = [this](std::span<const u8> b) { played.insert(played.end(), b.begin(), b.end()); };
    }
    ~Hand() { clock.hook = nullptr; }
    int fd = -1;
    zfrelease_ctl* ctl = nullptr;
    u8* ring = nullptr;
    bool open() {
        std::string why;
        fd = model.open("/dev/zfrelease-model", why);
        ctl = static_cast<zfrelease_ctl*>(model.map(fd, ZFRELEASE_CTL_BYTES, 0, false, why));
        ring = static_cast<u8*>(model.map(fd, 4190208, ZFRELEASE_RING_PGOFF * ZFRELEASE_CTL_BYTES, true, why));
        return fd >= 0 && ctl && ring;
    }
    int start(u32 rate = 705600, u32 start_frames = 0) {
        zfrelease_start s{};
        s.rate = rate;
        s.format = ZFRELEASE_FMT_S32_LE;
        s.channels = 2;
        s.start_frames = start_frames;
        return model.ioctl(fd, ZFRELEASE_IOC_START, &s);
    }
    int stop(bool drain) {
        zfrelease_stop s{};
        s.drain = drain;
        return model.ioctl(fd, ZFRELEASE_IOC_STOP, &s);
    }
    void seen() { ctl->generation_seen = ctl->generation; }
    void wait_ms(u64 ms) { clock.wait_until(clock.now_ns() + ms * kMs); }
    void fill(u64 first, u64 frames, u64 seed = 0) {   // frames [first, first + frames) of the stream, patterned, at their ring positions
        const u64 ring_frames = ctl->ring_bytes / 8;
        for (u64 f = first; f < first + frames; ++f)
            for (u32 k = 0; k < 8; ++k) ring[(f % ring_frames) * 8 + k] = pattern(seed + f * 8 + k);
    }
};

// The producer reads rd and rd_ns as one pair under rd_seq. A completion forced between the loads of the pair: a module with rd_seq
// (the sink retries; the estimate never steps back), a module without it (the estimate steps back by about a transfer: the planted fault the
// retry exists for), and a module stuck mid-update (the sink gives the estimate up for that look and goes on with rd alone).
void test_pair() {
    struct Out { i64 retries, giveups, backsteps; bool bytes_ok; u64 overflow; u64 seq; int tears; };
    auto run = [&](bool pair_seq, int mode) {   // mode 0: one completion forced between the loads, every 7th look; 1: rd_seq stuck odd
        ZfreleaseModel::Config mc;
        mc.pair_seq = pair_seq;
        TRig r(mc);   // looks between completions (a 25 ms wake step), where the estimate has run on from rd
        int looks = 0, tears = 0;
        r.model.on_pair_read = [&](int stage) {
            zfrelease_ctl* c = r.model.ctl();
            if (mode == 1) {
                if (stage == 0) std::atomic_ref<zfrelease_u64>(c->rd_seq).store(1, std::memory_order_release);
                return;
            }
            if (stage == 0) { ++looks; return; }
            static thread_local u64 rd_at = 0;
            if (stage == 1) {
                rd_at = c->rd;
                if (looks % 7 == 0 && c->state == ZFRELEASE_RUNNING) {   // let the module's next completion run right here, between the two loads
                    for (int guard = 0; guard < 20 && c->rd == rd_at; ++guard) r.clock.wait_until(r.model.next_event_ns());
                    if (c->rd != rd_at) ++tears;   // a completion really ran between the two loads
                }
            }
        };
        const Bytes src = stream_bytes(705600 * 3 / 2);
        std::string why;
        CHECK(r.open(705600, why), "open: %s", why.c_str());
        CHECK(write_all(*r.sink, src), "every write accepted");
        r.sink->close(true);
        Out o{r.counter("sink.timed_pair_retries"), r.counter("sink.timed_pair_giveups"), r.counter("sink.timed_pos_backsteps"), r.played == src,
              r.model.stats().overflow_events, r.model.ctl()->rd_seq, tears};
        return o;
    };
    const Out good = run(true, 0);
    CHECK(good.tears >= 3, "the test tore the pair %d times", good.tears);
    CHECK(good.retries >= good.tears, "every completion between the loads is retried (%lld retries for %d tears)", static_cast<long long>(good.retries), good.tears);
    EQ(good.backsteps, 0, "with rd_seq the estimate never steps back");
    EQ(good.giveups, 0, "no look gave up");
    CHECK(good.bytes_ok && good.overflow == 0, "every byte played in order, no overflow");
    CHECK(good.seq > 0 && good.seq % 2 == 0, "rd_seq is even after the stream and counted the completions (%llu)", static_cast<unsigned long long>(good.seq));
    const Out old = run(false, 0);
    EQ(old.retries, 0, "a module without rd_seq: nothing to retry");
    CHECK(old.tears >= 3 && old.retries == 0, "the same tears against that module (%d) go unnoticed: the pair the sink used was torn, the fault the retry closes", old.tears);
    CHECK(old.bytes_ok && old.overflow == 0, "the bytes are still right (pacing errs on the safe side)");
    const Out stuck = run(true, 1);
    CHECK(stuck.giveups >= 1, "a module stuck mid-update: the look gives up (%lld)", static_cast<long long>(stuck.giveups));
    CHECK(stuck.bytes_ok && stuck.overflow == 0, "and the stream goes on with rd alone, every byte in order");
}

// The pull loop's use of the sink (receiver.cpp): ask for a burst of room, wait on the clock until it is due, write what fits. The ring holds its
// target, the writes never wait, each burst is due about 100 ms after the last, and a drop plays nothing more.
void test_room() {
    for (const u32 rate : {44100u, 192000u, 705600u, 768000u}) {
        TRig r;
        std::string why;
        CHECK(r.open(rate, why), "%u: open: %s", rate, why.c_str());
        EQ(r.sink->queue_frames(), 4 * (rate / 10), "%u: the queue is four periods", rate);
        const u64 burst = rate / 10;
        const Bytes src = stream_bytes(burst * 30);
        u64 sent = 0, waits = 0, min_fill = ~0ull;
        while (sent < 30 * burst) {
            u64 room = 0, fill = 0, due = 0;
            CHECK(r.sink->room(burst, room, fill, due), "%u: room", rate);
            if (r.clock.t > 500 * kMs) min_fill = std::min(min_fill, fill);
            if (room < burst) {
                CHECK(due > r.clock.t && due <= r.clock.t + 100 * kMs, "%u: due within a period (%llu ns)", rate, (unsigned long long)(due - r.clock.t));
                r.clock.wait_until(due);
                if (++waits > 200) break;
                continue;
            }
            EQ(due, 0u, "%u: room now", rate);
            CHECK(r.sink->write(src.data() + sent * 8, burst * 8), "%u: write", rate);
            sent += burst;
        }
        EQ(r.counter("sink.timed_full_waits"), 0, "%u: no write waited", rate);
        CHECK(waits < 60, "%u: about one wait a burst (%llu for 30)", rate, (unsigned long long)waits);
        CHECK(min_fill >= 29 * burst / 10, "%u: the ring stays about three periods ahead at the least (%llu frames)", rate, (unsigned long long)min_fill);
        EQ(r.sink->underruns(), 0u, "%u: no underrun", rate);
        r.sink->close(false);
        EQ(r.model.stats().stops_drain, 0u, "%u: dropped, not drained", rate);
        CHECK(r.played.size() < src.size() && std::equal(r.played.begin(), r.played.end(), src.begin()), "%u: what played is the start of what was sent", rate);
        EQ(r.model.stats().overflow_events, 0u, "%u: nothing written past rd + ring", rate);
        EQ(r.sink->queue_frames(), 0u, "%u: closed", rate);
    }
}

void test_contract() {
    {   // START refuses a wr the producer did not reset (EINVAL); after the reset it starts
        Hand h;
        CHECK(h.open(), "the model opens");
        h.ctl->wr = 5;
        EQ(h.start(), -EINVAL, "START with wr != 0");
        EQ(h.ctl->state, ZFRELEASE_IDLE, "still idle");
        h.ctl->wr = 0;
        EQ(h.start(), 0, "START after the reset");
        EQ(h.ctl->state, ZFRELEASE_ARMED, "armed");
        EQ(h.start(), -EBUSY, "START while not idle");
        EQ(h.stop(false), 0, "stop");
        std::string why;
        CHECK(h.model.open("/dev/zfrelease-model", why) < 0 && why.find("busy") != std::string::npos, "a second opener is refused: %s", why.c_str());
    }
    {   // the generation gate: a wr published before generation_seen is never read; after it the stream starts
        Hand h;
        CHECK(h.open() && h.start() == 0, "start");
        h.fill(0, 4 * 70560);
        h.ctl->wr = 4 * 70560;   // published, but the producer has not said it writes for this generation
        h.wait_ms(450);
        EQ(h.ctl->queued, 0u, "nothing queued while generation_seen != generation");
        EQ(h.ctl->state, ZFRELEASE_ARMED, "still armed");
        CHECK(h.model.stats().gate_skips > 0, "the refills took wr as 0");
        h.seen();
        h.wait_ms(250);
        CHECK(h.ctl->queued > 0 && h.ctl->state == ZFRELEASE_RUNNING, "after generation_seen the stream runs (queued %llu)", (unsigned long long)h.ctl->queued);
        h.stop(false);
        // an earlier stream's wr is not a later stream's: the second START refuses it, and with the reset the old frames never go out
        CHECK(h.ctl->wr != 0, "wr is the producer's: STOP leaves it");
        EQ(h.start(), -EINVAL, "the next START refuses the stale wr");
    }
    {   // a producer that writes past rd + ring: the model counts it (a contract violation it cannot otherwise stop)
        Hand h;
        CHECK(h.open() && h.start() == 0, "start");
        h.seen();
        h.fill(0, 4 * 70560);
        h.ctl->wr = 4 * 70560;
        h.wait_ms(120);
        EQ(h.model.stats().overflow_events, 0u, "no overflow at four periods");
        h.ctl->wr = h.ctl->rd + h.ctl->ring_bytes / 8 + 3 * 70560;   // and it stays beyond: the next completion moves rd by one period only
        h.wait_ms(120);
        CHECK(h.model.stats().overflow_events > 0, "a wr beyond rd + ring is counted (planted)");
        h.ctl->wr = h.ctl->rd;
        h.stop(false);
    }
    {   // a producer that is late: fewer frames than a transfer needs with fewer than min_urbs in flight: an underrun, counted, silence sent
        Hand h;
        CHECK(h.open() && h.start(705600, 1) == 0, "start");
        h.seen();
        h.fill(0, 70560 + 30000);
        h.ctl->wr = 70560 + 30000;
        h.wait_ms(500);
        CHECK(h.ctl->underrun_events >= 1, "a late producer: underrun events (%llu)", (unsigned long long)h.ctl->underrun_events);
        CHECK(h.ctl->underrun_frames > 0, "and the silence counted");
        EQ(h.ctl->rd, 70560u + 30000, "every frame written played, none repeated");
        h.stop(false);
    }
    {   // a frame overwritten before it played shows in what played (the model reads the ring at the completion): planted
        Hand h;
        CHECK(h.open() && h.start() == 0, "start");
        h.seen();
        h.fill(0, 4 * 70560);
        h.ctl->wr = 4 * 70560;
        h.ring[8 * 100] ^= 0xff;   // frame 100 changed after it was published
        h.wait_ms(350);
        h.stop(true);
        std::vector<u8> want;
        for (u64 i = 0; i < 4 * 70560 * 8ull; ++i) want.push_back(pattern(i));
        CHECK(h.played.size() == want.size() && h.played != want, "the early overwrite is in the played bytes (%zu of %zu)", h.played.size(), want.size());
    }
    {   // STOP with drain plays every frame below wr as it was at the call, and returns 0
        Hand h;
        CHECK(h.open() && h.start() == 0, "start");
        h.seen();
        h.fill(0, 50000);
        h.ctl->wr = 50000;   // under start_frames: ARMED, the start threshold is bypassed by the drain
        EQ(h.stop(true), 0, "drain from ARMED");
        EQ(h.played.size(), 50000u * 8, "all of it played");
        EQ(h.ctl->state, ZFRELEASE_IDLE, "idle");
        // a drain while idle is 0; a kill leaves what had not played
        EQ(h.stop(true), 0, "drain while IDLE");
    }
    {   // the rd the producer sees moves one transfer at a time, rd_ns with it; the feedback reading is the DAC's rate
        Hand h;
        CHECK(h.open() && h.start() == 0, "start");
        EQ(h.ctl->fb_q16, 5780275u, "feedback at 705.6k: 14.7 frames a microframe in Q16");
        h.seen();
        h.fill(0, 4 * 70560);
        h.ctl->wr = 4 * 70560;
        h.wait_ms(140);
        EQ(h.ctl->rd, 0u, "no completion before the first transfer ends");
        h.wait_ms(20);
        EQ(h.ctl->rd, 70560u, "one period played at the first completion");
        CHECK(h.ctl->rd_ns > 0 && h.ctl->rd_ns <= h.clock.now_ns(), "rd_ns is when it moved");
        h.stop(false);
    }
}

void test_refusals() {
    // every refusal names what is wrong; nothing is left open
    struct Case { const char* what; std::function<void(ZfreleaseModel::Config&)> mut; const char* want; Sink::Open open; };
    const Case cases[] = {
        {"open refused", [](ZfreleaseModel::Config& c) { c.open_errno = EACCES; }, "Permission denied", Sink::Open::DeviceError},
        {"START busy", [](ZfreleaseModel::Config& c) { c.start_errno = EBUSY; }, "START: Device or resource busy", Sink::Open::DeviceError},
        {"START no device", [](ZfreleaseModel::Config& c) { c.start_errno = ENODEV; }, "START: No such device", Sink::Open::DeviceError},
        {"another ABI", [](ZfreleaseModel::Config& c) { c.abi = 2; }, "speaks ABI 2", Sink::Open::DeviceError},
        {"another magic", [](ZfreleaseModel::Config& c) { c.magic = 0x12345678; }, "control page has magic 0x12345678", Sink::Open::DeviceError},
        {"rate not offered", [](ZfreleaseModel::Config& c) { c.rates = {44100, 48000}; }, "does not offer 705600 Hz", Sink::Open::Unsupported},
        {"format not offered", [](ZfreleaseModel::Config& c) { c.formats = 0; }, "does not offer S32_LE", Sink::Open::Unsupported},
        {"the producer on the refill CPU", [](ZfreleaseModel::Config& c) { c.refill_cpu = 0; }, "is the module's refill CPU", Sink::Open::DeviceError},
        {"the mapping fails", [](ZfreleaseModel::Config& c) { c.map_fails = true; }, "cannot map the control page", Sink::Open::DeviceError},
        {"a ring too small for the target", [](ZfreleaseModel::Config& c) { c.ring_map_bytes = 1 << 20; }, "cannot hold the target of 4 periods", Sink::Open::DeviceError},
        {"a period shorter than a wait", [](ZfreleaseModel::Config& c) { c.period_us = 2500; }, "longer than the module's 2500 us period", Sink::Open::DeviceError},
    };
    for (const Case& c : cases) {
        ZfreleaseModel::Config mc;
        c.mut(mc);
        TRig r(mc);
        std::string why;
        CHECK(r.sink->open(88200, Format::Dsd, why) == Sink::Open::Unsupported && why.find("PCM frames only") != std::string::npos, "native DSD is refused: %s", why.c_str());
        CHECK(r.sink->open(705600, Format::Pcm, why) == c.open, "%s: refused", c.what);
        CHECK(why.find(c.want) != std::string::npos, "%s: the reason names it: '%s' (wanted '%s')", c.what, why.c_str(), c.want);
        CHECK(!write_all(*r.sink, stream_bytes(100)), "%s: no write after a refused open", c.what);
        // nothing is left running or held: the module is idle and its one opener is free again
        EQ(r.model.ctl()->state, ZFRELEASE_IDLE, "%s: the module is idle after the refusal", c.what);
        std::string why2;
        if (std::strcmp(c.what, "open refused") != 0) {
            const int fd = r.model.open("/dev/zfrelease-model", why2);
            CHECK(fd >= 0, "%s: the opener is free again: %s", c.what, why2.c_str());
            if (fd >= 0) r.model.close(fd);
        }
    }
    {   // placement: a pin the kernel refuses, a pin that does not take
        struct WrapSys final : ZfreleaseSys {
            explicit WrapSys(ZfreleaseSys& i) : in(i) {}
            ZfreleaseSys& in;
            bool pin_ok = true, still_runs = false;
            int open(const std::string& p, std::string& w) override { return in.open(p, w); }
            int ioctl(int fd, unsigned long rq, void* a) override { return in.ioctl(fd, rq, a); }
            void* map(int fd, std::size_t b, std::size_t o, bool r, std::string& w) override { return in.map(fd, b, o, r, w); }
            void unmap(void* p, std::size_t b) override { in.unmap(p, b); }
            void close(int fd) override { in.close(fd); }
            bool may_run_on(unsigned cpu) override { return still_runs || in.may_run_on(cpu); }
            bool pin(unsigned cpu, std::string& w) override {
                if (!pin_ok) { w = "sched_setaffinity: Operation not permitted"; return false; }
                return in.pin(cpu, w);
            }
            void note_silence(std::uint64_t a, std::uint64_t b) override { in.note_silence(a, b); }
        };
        HookClock clock;
        Counters counters;
        ZfreleaseModel model(clock);
        WrapSys w(model);
        std::string why;
        w.pin_ok = false;
        auto s1 = make_timed_sink(clock, counters, "/dev/zfrelease-model", 0, w);
        CHECK(s1->open(705600, Format::Pcm, why) == Sink::Open::DeviceError && why.find("not placed on CPU 0") != std::string::npos && why.find("Operation not permitted") != std::string::npos,
              "a refused pin: %s", why.c_str());
        w.pin_ok = true;
        w.still_runs = true;
        auto s2 = make_timed_sink(clock, counters, "/dev/zfrelease-model", 0, w);
        CHECK(s2->open(705600, Format::Pcm, why) == Sink::Open::DeviceError && why.find("can still run on the module's refill CPU 1") != std::string::npos, "a pin that did not take: %s", why.c_str());
        w.still_runs = false;
        auto s3 = make_timed_sink(clock, counters, "/dev/zfrelease-model", 0, w);
        CHECK(s3->open(705600, Format::Pcm, why) == Sink::Open::Ok, "and with both fine it opens: %s", why.c_str());
        s3->close(true);
        auto s4 = make_timed_sink(clock, counters, "/dev/zfrelease-model", -1, w);
        CHECK(s4->open(705600, Format::Pcm, why) == Sink::Open::DeviceError && why.find("no producer CPU") != std::string::npos, "no producer CPU: %s", why.c_str());
    }
    {   // the real device: only the module's own node
        HookClock clock;
        Counters counters;
        const std::string reg = g_tmp + "/zfrelease";
        { std::ofstream(reg) << "x"; }
        struct Q { std::string path, want; };
        const Q qs[] = {{"/dev/null", "not the timed-release module's device"},
                        {"/dev/snd/pcmC0D0p", "not the timed-release module's device"},
                        {"zfrelease", "not the timed-release module's device"},
                        {"/dev/zfrelease", "cannot examine /dev/zfrelease"},   // where the module is not loaded
                        {reg, "not a character device"}};
        for (const Q& q : qs) {
            auto s = make_timed_sink(clock, counters, q.path, 0);
            std::string why;
            CHECK(s->open(705600, Format::Pcm, why) == Sink::Open::DeviceError && why.find(q.want) != std::string::npos, "%s: '%s'", q.path.c_str(), why.c_str());
        }
        std::remove(reg.c_str());
    }
}

void test_failures() {
    {   // the stream FAILED under the sink: the next writes fail, once, naming it; close stops without drain
        TRig r;
        r.model.config().fail_at_ns = 1200 * kMs;
        std::string why;
        CHECK(r.open(705600, why), "open: %s", why.c_str());
        const Bytes src = stream_bytes(705600 * 3);
        bool ok = true;
        const std::string err = capture_stderr([&] { ok = write_all(*r.sink, src); });
        CHECK(!ok, "a write failed after the module's FAILED");
        CHECK(err.find("the module's stream FAILED") != std::string::npos, "the diagnostic: '%s'", err.c_str());
        CHECK(!r.sink->write(src.data(), 8), "and every write after it");
        EQ(r.counter("sink.timed_errors"), 1, "one error counted");
        r.sink->close(true);
        EQ(r.model.stats().stops_drain, 0u, "no drain of a failed stream");
        CHECK(r.model.stats().stops_kill >= 1, "stopped without drain");
        EQ(r.counter("sink.timed_stop_errors"), 0, "a clean stop");
    }
    {   // a module that moves nothing: the producer's wait for room fails after 2 s with the numbers
        TRig r;
        r.model.config().stall_at_ns = 1000 * kMs;
        std::string why;
        CHECK(r.open(705600, why), "open: %s", why.c_str());
        const Bytes src = stream_bytes(705600 * 5);
        bool ok = true;
        const std::string err = capture_stderr([&] { ok = write_all(*r.sink, src); });
        CHECK(!ok, "the write failed");
        CHECK(err.find("the module moves nothing") != std::string::npos && err.find("2000 ms") != std::string::npos, "the diagnostic: '%s'", err.c_str());
        const std::string err2 = capture_stderr([&] { r.sink->close(true); });
        CHECK(err2.find("STOP") == std::string::npos || r.counter("sink.timed_stop_errors") == 0, "a failed stream is stopped without drain: '%s'", err2.c_str());
    }
    {   // a drain the module cannot finish (it hangs at the call): ETIMEDOUT, counted, the stream is stopped
        TRig r;
        std::string why;
        CHECK(r.open(705600, why), "open: %s", why.c_str());
        CHECK(write_all(*r.sink, stream_bytes(70560)), "write");
        r.model.config().stall_at_ns = r.clock.now_ns() + 1;
        const std::string err = capture_stderr([&] { r.sink->close(true); });
        CHECK(err.find("STOP with drain: Connection timed out") != std::string::npos, "the diagnostic: '%s'", err.c_str());
        EQ(r.counter("sink.timed_stop_errors"), 1, "the refused drain counted");
        EQ(r.model.stats().drain_timeouts, 1u, "the model timed out");
        EQ(r.model.ctl()->state, ZFRELEASE_IDLE, "and stopped");
    }
    {   // any other STOP error: the drain is retried as a stop at once, both counted
        TRig r;
        r.model.config().stop_errno = EINTR;
        std::string why;
        CHECK(r.open(705600, why), "open: %s", why.c_str());
        CHECK(write_all(*r.sink, stream_bytes(70560)), "write");
        const std::string err = capture_stderr([&] { r.sink->close(true); });
        CHECK(err.find("STOP with drain: Interrupted system call") != std::string::npos, "the diagnostic: '%s'", err.c_str());
        EQ(r.counter("sink.timed_stop_errors"), 2, "both refusals counted");
    }
    {   // a write that is not whole frames is refused
        TRig r;
        std::string why;
        CHECK(r.open(705600, why), "open: %s", why.c_str());
        const Bytes b = stream_bytes(10);
        bool ok = true;
        const std::string err = capture_stderr([&] { ok = r.sink->write(b.data(), 13); });
        CHECK(!ok && err.find("not whole frames of 8") != std::string::npos, "13 bytes of 8-byte frames: '%s'", err.c_str());
    }
    {   // the underruns are the module's underrun events, kept across streams
        TRig r;
        std::string why;
        CHECK(r.open(705600, why), "open: %s", why.c_str());
        // starve it: 1.2 periods written, then wait
        CHECK(write_all(*r.sink, stream_bytes(50000)), "write");
        r.clock.wait_until(r.clock.now_ns() + 800 * kMs);
        CHECK(r.sink->underruns() >= 1, "the module's underrun events are the sink's (%llu)", (unsigned long long)r.sink->underruns());
        r.sink->close(true);
        CHECK(r.sink->underruns() >= 1 && r.counter("sink.timed_xruns") == static_cast<i64>(r.sink->underruns()), "kept after close and in the counter");
        CHECK(r.counter("sink.timed_underrun_frames") > 0, "the silence counted");
    }
}

}  // namespace

int main(int argc, char** argv) {
    if (argc != 2) { std::fprintf(stderr, "usage: timed_sink_test TMPDIR\n"); return 2; }
    g_tmp = argv[1];
    test_formula();
    test_stream();
    test_sessions();
    test_pair();
    test_room();
    test_contract();
    test_refusals();
    test_failures();
    std::printf("SINKTEST %s checks=%d failed=%d\n", g_failed ? "FAIL" : "PASS", g_checks, g_failed);
    return g_failed ? 1 : 0;
}
