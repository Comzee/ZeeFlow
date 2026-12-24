// SPDX-License-Identifier: MIT
// target/receiver/tests/alsa_sink_test.cpp: the ALSA output on a sound card that exists only here. This file defines the functions of libasound
// that src/alsa_sink.cpp calls (the program is linked without -lasound): a card with a buffer, a clock of its own, and faults to plant.
// Real time, about 25 s.
#include <alsa/asoundlib.h>

#include <algorithm>
#include <cerrno>
#include <chrono>
#include <cstdio>
#include <cstring>
#include <mutex>
#include <thread>
#include <vector>

#include "alsa_sink.hpp"

using u64 = std::uint64_t;

// ---------------------------------------------------------------- the card
struct _snd_pcm_hw_params { unsigned rate, periods; u64 buffer; snd_pcm_format_t format; };
struct Opened { snd_pcm_format_t format; unsigned rate; bool operator==(const Opened&) const = default; };
struct _snd_pcm_sw_params { u64 start, avail_min; };
struct _snd_pcm {
    std::mutex m;
    // what it can do
    unsigned only_rate = 0;                   // 0: every rate
    bool s32 = true, stereo = true, rewinds = true;
    std::vector<snd_pcm_format_t> dsd;        // the DSD formats it has
    int open_error = 0;
    double ppm = 0;                           // its clock against the computer's
    // its state
    bool open = false;
    unsigned rate = 0;
    u64 fb = 8;                               // bytes of a frame
    std::vector<Opened> opened;               // every configuration it ran with
    int closes = 0;
    u64 buffer = 0, period = 0, start = 0;
    snd_pcm_state_t state = SND_PCM_STATE_OPEN;
    u64 t0 = 0, appl = 0, hw = 0;             // running since t0; frames written and played since the last prepare
    std::vector<std::uint8_t> queued;         // the frames in the buffer
    std::vector<std::uint8_t> played;         // every frame that came out
    int xruns = 0;
    // faults
    bool stuck = false, gone = false, starve = false;

    void run() {                              // the card's clock, up to now
        if (state != SND_PCM_STATE_RUNNING && state != SND_PCM_STATE_DRAINING) return;
        u64 to = stuck ? hw : static_cast<u64>(static_cast<double>(zf::mono_ns() - t0) * rate * (1 + ppm / 1e6) / 1e9);
        if (starve) { to = appl + 1; starve = false; }
        const u64 n = std::min(to, appl) - hw;
        played.insert(played.end(), queued.begin(), queued.begin() + static_cast<long>(n * fb));
        queued.erase(queued.begin(), queued.begin() + static_cast<long>(n * fb));
        hw += n;
        if (to < appl || stuck) return;
        if (state == SND_PCM_STATE_RUNNING) xruns++;
        state = state == SND_PCM_STATE_RUNNING ? SND_PCM_STATE_XRUN : SND_PCM_STATE_SETUP;
    }
    void go() { state = SND_PCM_STATE_RUNNING; t0 = zf::mono_ns(); }
} card;

extern "C" {
const char* snd_strerror(int e) { return std::strerror(-e); }
int snd_pcm_open(snd_pcm_t** p, const char*, snd_pcm_stream_t, int) {
    if (card.open_error) return -card.open_error;
    card.open = true;
    *p = &card;
    return 0;
}
int snd_pcm_close(snd_pcm_t* p) { p->open = false; p->closes++; p->state = SND_PCM_STATE_OPEN; p->queued.clear(); return 0; }
snd_pcm_type_t snd_pcm_type(snd_pcm_t*) { return SND_PCM_TYPE_HW; }
snd_pcm_state_t snd_pcm_state(snd_pcm_t* p) { std::lock_guard<std::mutex> g(p->m); p->run(); return p->state; }
size_t snd_pcm_hw_params_sizeof(void) { return sizeof(_snd_pcm_hw_params); }
size_t snd_pcm_sw_params_sizeof(void) { return sizeof(_snd_pcm_sw_params); }
int snd_pcm_hw_params_any(snd_pcm_t*, snd_pcm_hw_params_t* h) { *h = {}; return 0; }
int snd_pcm_hw_params_set_rate_resample(snd_pcm_t*, snd_pcm_hw_params_t*, unsigned) { return 0; }
int snd_pcm_hw_params_set_access(snd_pcm_t*, snd_pcm_hw_params_t*, snd_pcm_access_t) { return 0; }
int snd_pcm_hw_params_set_format(snd_pcm_t* p, snd_pcm_hw_params_t* h, snd_pcm_format_t f) {
    h->format = f;
    return (p->s32 && f == SND_PCM_FORMAT_S32_LE) || std::count(p->dsd.begin(), p->dsd.end(), f) ? 0 : -EINVAL;
}
int snd_pcm_hw_params_set_channels(snd_pcm_t* p, snd_pcm_hw_params_t*, unsigned n) { return p->stereo && n == 2 ? 0 : -EINVAL; }
int snd_pcm_hw_params_set_rate(snd_pcm_t* p, snd_pcm_hw_params_t* h, unsigned r, int) { h->rate = r; return p->only_rate && p->only_rate != r ? -EINVAL : 0; }
int snd_pcm_hw_params_set_buffer_time_near(snd_pcm_t*, snd_pcm_hw_params_t* h, unsigned* us, int*) { h->buffer = u64{h->rate} * *us / 1000000; return 0; }
int snd_pcm_hw_params_set_periods_near(snd_pcm_t*, snd_pcm_hw_params_t* h, unsigned* n, int*) { h->periods = *n; return 0; }
int snd_pcm_hw_params(snd_pcm_t* p, snd_pcm_hw_params_t* h) {
    p->rate = h->rate;
    p->fb = h->format == SND_PCM_FORMAT_DSD_U8 ? 2 : h->format == SND_PCM_FORMAT_DSD_U16_LE || h->format == SND_PCM_FORMAT_DSD_U16_BE ? 4 : 8;
    p->opened.push_back({h->format, h->rate});
    p->period = h->buffer / h->periods;
    p->buffer = h->buffer = p->period * h->periods;
    p->queued.clear();
    p->appl = p->hw = 0;
    p->state = SND_PCM_STATE_PREPARED;
    return 0;
}
int snd_pcm_hw_params_get_buffer_size(const snd_pcm_hw_params_t* h, snd_pcm_uframes_t* v) { *v = h->buffer; return 0; }
int snd_pcm_hw_params_get_period_size(const snd_pcm_hw_params_t* h, snd_pcm_uframes_t* v, int*) { *v = h->buffer / h->periods; return 0; }
int snd_pcm_hw_params_get_rate(const snd_pcm_hw_params_t* h, unsigned* v, int* dir) { *v = h->rate; *dir = 0; return 0; }
int snd_pcm_hw_params_get_sbits(const snd_pcm_hw_params_t*) { return 32; }
int snd_pcm_sw_params_current(snd_pcm_t*, snd_pcm_sw_params_t* s) { *s = {}; return 0; }
int snd_pcm_sw_params_set_start_threshold(snd_pcm_t*, snd_pcm_sw_params_t* s, snd_pcm_uframes_t v) { s->start = v; return 0; }
int snd_pcm_sw_params_set_avail_min(snd_pcm_t*, snd_pcm_sw_params_t* s, snd_pcm_uframes_t v) { s->avail_min = v; return 0; }
int snd_pcm_sw_params(snd_pcm_t* p, snd_pcm_sw_params_t* s) { p->start = s->start; return 0; }
int snd_pcm_prepare(snd_pcm_t* p) {
    std::lock_guard<std::mutex> g(p->m);
    p->queued.clear();
    p->appl = p->hw = 0;
    p->state = SND_PCM_STATE_PREPARED;
    return 0;
}
int snd_pcm_drop(snd_pcm_t* p) { std::lock_guard<std::mutex> g(p->m); p->run(); p->queued.clear(); p->state = SND_PCM_STATE_SETUP; return 0; }
int snd_pcm_start(snd_pcm_t* p) { std::lock_guard<std::mutex> g(p->m); if (p->state != SND_PCM_STATE_PREPARED) return -EBADFD; p->go(); return 0; }
snd_pcm_sframes_t snd_pcm_rewindable(snd_pcm_t* p) {
    std::lock_guard<std::mutex> g(p->m);
    p->run();
    return p->rewinds ? static_cast<snd_pcm_sframes_t>(p->appl - p->hw) : 0;
}
snd_pcm_sframes_t snd_pcm_rewind(snd_pcm_t* p, snd_pcm_uframes_t n) {
    std::lock_guard<std::mutex> g(p->m);
    p->run();
    n = std::min<u64>(n, p->appl - p->hw);
    p->appl -= n;
    p->queued.resize((p->appl - p->hw) * p->fb);
    return static_cast<snd_pcm_sframes_t>(n);
}
int snd_pcm_drain(snd_pcm_t* p) {
    std::lock_guard<std::mutex> g(p->m);
    p->run();
    if (p->state == SND_PCM_STATE_PREPARED && !p->queued.empty()) p->go();
    if (p->state != SND_PCM_STATE_RUNNING) return 0;
    p->state = SND_PCM_STATE_DRAINING;
    return -EAGAIN;
}
snd_pcm_sframes_t snd_pcm_avail(snd_pcm_t* p) {
    std::lock_guard<std::mutex> g(p->m);
    p->run();
    if (p->gone) return -ENODEV;
    if (p->state == SND_PCM_STATE_XRUN) return -EPIPE;
    return static_cast<snd_pcm_sframes_t>(p->buffer - (p->appl - p->hw));
}
snd_pcm_sframes_t snd_pcm_writei(snd_pcm_t* p, const void* data, snd_pcm_uframes_t n) {
    std::lock_guard<std::mutex> g(p->m);
    p->run();
    if (p->gone) return -ENODEV;
    if (p->state == SND_PCM_STATE_XRUN) return -EPIPE;
    n = std::min<u64>(n, p->buffer - (p->appl - p->hw));
    if (n == 0) return -EAGAIN;
    const auto* b = static_cast<const std::uint8_t*>(data);
    p->queued.insert(p->queued.end(), b, b + n * p->fb);
    p->appl += n;
    if (p->state == SND_PCM_STATE_PREPARED && p->appl >= p->start) p->go();
    return static_cast<snd_pcm_sframes_t>(n);
}
int snd_pcm_wait(snd_pcm_t* p, int ms) {
    for (const u64 until = zf::mono_ns() + static_cast<u64>(ms) * 1000000; zf::mono_ns() < until; std::this_thread::sleep_for(std::chrono::milliseconds(1)))
        if (const auto a = snd_pcm_avail(p); a < 0 || static_cast<u64>(a) >= p->period) return 1;
    return 0;
}
}

// ---------------------------------------------------------------- the tests
namespace {

int g_checks = 0, g_failed = 0;
#define CHECK(c, ...)                                                                                                    \
    do {                                                                                                                 \
        ++g_checks;                                                                                                      \
        if (!(c)) { ++g_failed; std::printf("FAIL %s:%d: ", __FILE__, __LINE__); std::printf(__VA_ARGS__); std::puts(""); } \
    } while (0)

constexpr std::uint32_t kRate = 48000, kBurst = kRate / 10;

struct Bed {                                  // a sink on a fresh card, fed as the pull loop does it
    zf::Counters counters;
    std::unique_ptr<zf::Sink> sink = zf::make_alsa_sink(counters, "hw:CARD=Test");
    std::string why;
    std::uint32_t next = 1;                   // the next frame's number (0 is silence)
    Bed() {
        card.only_rate = 0;
        card.s32 = card.stereo = card.rewinds = true;
        card.dsd.clear();
        card.opened.clear();
        card.closes = 0;
        card.open_error = 0;
        card.stuck = card.gone = card.starve = false;
        card.ppm = 0;
        card.xruns = 0;
        card.played.clear();
    }
    bool open(std::uint32_t rate = kRate) { return sink->open(rate, zf::Format::Pcm, why) == zf::Sink::Open::Ok; }
    bool burst(std::uint32_t frames = kBurst) {   // waits for room, then writes; false when the sink failed
        for (;;) {
            u64 room = 0, fill = 0, due = 0;
            if (!sink->room(frames, room, fill, due)) return false;
            if (room >= frames) break;
            CHECK(due > zf::mono_ns(), "without room there is a time to look again");
            std::this_thread::sleep_for(std::chrono::nanoseconds(due - std::min(due, zf::mono_ns())));
        }
        std::vector<std::uint32_t> f(frames * 2);
        for (std::uint32_t i = 0; i < frames; i++) f[2 * i] = next++, f[2 * i + 1] = ~f[2 * i];
        return sink->write(reinterpret_cast<const std::uint8_t*>(f.data()), frames * 8);
    }
    std::int64_t c(const char* n) { return counters.value(n); }
    // The numbered frames that came out, in order and whole: how many. Silence between them is counted in `silent`; -1 for anything else.
    long heard(std::size_t& silent) {
        std::vector<std::uint32_t> w(card.played.size() / 4);
        std::memcpy(w.data(), card.played.data(), card.played.size());
        long n = 0;
        silent = 0;
        for (std::size_t i = 0; i < w.size(); i += 2) {
            if (w[i] == 0 && w[i + 1] == 0) { silent++; continue; }
            if (w[i] != static_cast<std::uint32_t>(++n) || w[i + 1] != ~w[i]) return -1;
        }
        return n;
    }
};

void names() {
    std::string why;
    for (const char* ok : {"hw:0", "hw:CARD=DAC,DEV=0", "null", "file:/tmp/x,raw"}) CHECK(zf::alsa_name_ok(ok, why), "%s is taken", ok);
    for (const char* bad : {"default", "plughw:0", "plug:hw:0", "dmix", "sysdefault:CARD=DAC", "pulse", ""}) CHECK(!zf::alsa_name_ok(bad, why), "'%s' is refused", bad);
}

void refusals() {
    using Open = zf::Sink::Open;
    Bed b;
    card.only_rate = 44100;
    CHECK(b.sink->open(kRate, zf::Format::Pcm, b.why) == Open::Unsupported && b.why.find("does not take 48000 Hz") != std::string::npos && !card.open, "a rate it lacks: %s", b.why.c_str());
    CHECK(b.open(44100), "the rate it has: %s", b.why.c_str());
    card.only_rate = 0;
    card.s32 = false;
    CHECK(b.sink->open(kRate, zf::Format::Pcm, b.why) == Open::Unsupported && b.why.find("S32_LE") != std::string::npos && !card.open, "a format it lacks: %s", b.why.c_str());
    card.s32 = true;
    card.stereo = false;
    CHECK(b.sink->open(kRate, zf::Format::Pcm, b.why) == Open::Unsupported && !card.open, "no stereo: %s", b.why.c_str());
    card.stereo = true;
    card.open_error = EBUSY;
    CHECK(b.sink->open(kRate, zf::Format::Pcm, b.why) == Open::DeviceError && b.why.find("another program") != std::string::npos, "a busy card: %s", b.why.c_str());
    u64 r, f, d;
    CHECK(!b.sink->room(1, r, f, d), "no room without a stream");
}

void whole_stream(double ppm) {
    Bed b;
    card.ppm = ppm;
    CHECK(b.open(), "%s", b.why.c_str());
    CHECK(b.sink->queue_frames() == 3 * kBurst + kRate / 5, "the queue: three bursts and 200 ms");
    const u64 t0 = zf::mono_ns();
    for (int i = 0; i < 12; i++) CHECK(b.burst(), "burst %d", i);
    CHECK(b.burst(777), "a short last answer");
    b.sink->close(true);
    const double s = static_cast<double>(zf::mono_ns() - t0) / 1e9;
    std::size_t silent = 0;
    const long n = b.heard(silent);
    CHECK(n == 12 * kBurst + 777, "%.0f ppm: every frame once, in order, unchanged (%ld)", ppm, n);
    CHECK(silent < card.period && b.c("sink.alsa_underruns") == 0 && card.xruns == 0, "no gap: %zu frames of silence at the end, %lld underruns", silent, static_cast<long long>(b.c("sink.alsa_underruns")));
    CHECK(card.played.size() / 8 % card.period == 0, "whole periods");
    CHECK(s > 1.15 && s < 1.6, "the card's clock paced it: %.2f s for 1.2 s of audio", s);
    CHECK(!card.open, "closed");
}

void short_stream() {   // shorter than what the start waits for
    Bed b;
    CHECK(b.open() && b.burst(10), "10 frames");
    b.sink->close(true);
    std::size_t silent = 0;
    CHECK(b.heard(silent) == 10, "a stream of 10 frames is played");
}

void gap() {   // the sender pauses for longer than everything queued
    Bed b;
    CHECK(b.open(), "%s", b.why.c_str());
    for (int i = 0; i < 4; i++) b.burst();
    std::this_thread::sleep_for(std::chrono::milliseconds(800));
    for (int i = 0; i < 6; i++) CHECK(b.burst(), "the stream goes on");
    b.sink->close(true);
    std::size_t silent = 0;
    const long n = b.heard(silent);
    CHECK(n == 10 * kBurst, "nothing is lost around the gap (%ld)", n);
    CHECK(b.sink->underruns() == 1 && card.xruns == 0, "one gap, one underrun (%llu), the card never ran empty", static_cast<unsigned long long>(b.sink->underruns()));
    CHECK(silent > kRate / 4 && b.c("sink.alsa_silence_frames") > 0, "the gap is silence (%zu frames)", silent);
}

void card_ran_empty() {   // the feeder came too late
    Bed b;
    CHECK(b.open(), "%s", b.why.c_str());
    for (int i = 0; i < 6; i++) b.burst();
    {
        std::lock_guard<std::mutex> g(card.m);
        card.starve = true;
    }
    for (int i = 0; i < 6; i++) CHECK(b.burst(), "the stream goes on");
    b.sink->close(true);
    std::size_t silent = 0;
    const long n = b.heard(silent);
    CHECK(card.xruns == 1 && b.sink->underruns() == 1, "prepared again, one underrun (%d, %llu)", card.xruns, static_cast<unsigned long long>(b.sink->underruns()));
    CHECK(n == 12 * kBurst, "every frame still once and in order (%ld)", n);
}

void dropped() {
    Bed b;
    CHECK(b.open(), "%s", b.why.c_str());
    for (int i = 0; i < 5; i++) b.burst();
    const u64 t0 = zf::mono_ns();
    b.sink->close(false);
    std::size_t silent = 0;
    const long n = b.heard(silent);
    CHECK(zf::mono_ns() - t0 < 60000000ull && n >= 0 && n < 4 * kBurst, "close without END: silent at once, the queue dropped (%ld of %u frames heard)", n, 5 * kBurst);
}

void faults() {
    for (const bool gone : {true, false}) {
        Bed b;
        CHECK(b.open(), "%s", b.why.c_str());
        for (int i = 0; i < 4; i++) b.burst();
        {
            std::lock_guard<std::mutex> g(card.m);
            (gone ? card.gone : card.stuck) = true;
        }
        const u64 t0 = zf::mono_ns();
        while (b.burst()) {}
        const double s = static_cast<double>(zf::mono_ns() - t0) / 1e9;
        CHECK(gone ? s < 0.5 : s > 1.9 && s < 2.6, "%s: the stream fails after %.2f s", gone ? "unplugged" : "a card that stands still", s);
        CHECK(b.c("sink.alsa_errors") == 1, "counted");
        b.sink->close(false);
        card.gone = card.stuck = false;
        CHECK(b.open() && b.burst(), "the next stream opens again");
    }
}

// ---------------------------------------------------------------- DSD
// A DSD stream over the fake card. Every wire frame carries its number in bytes that are never 69 or 00, so that music, DSD silence and zeros
// cannot be taken for each other.
constexpr std::uint8_t kBe[8] = {0, 1, 2, 3, 4, 5, 6, 7};

struct DsdBed : Bed {
    bool dop;
    std::uint32_t rate;
    std::uint32_t n = 0;                      // wire frames sent
    explicit DsdBed(bool dop_, std::vector<snd_pcm_format_t> formats = {SND_PCM_FORMAT_DSD_U32_BE}) : dop(dop_), rate(dop_ ? 176400 : 88200) {
        if (!dop) card.dsd = std::move(formats);
    }
    bool start() { return sink->open(rate, dop ? zf::Format::Pcm : zf::Format::Dsd, why) == zf::Sink::Open::Ok; }
    static std::uint8_t digit(std::uint32_t v) { return static_cast<std::uint8_t>(0x80 | (v & 0x3f)); }
    std::uint32_t turn_at = ~0u;              // DoP: from this frame on the markers are the other way round, as after an odd number of lost frames
    void bytes(std::uint32_t i, std::uint8_t* p) const {
        if (dop) {
            const std::uint8_t mark = i % 2 == (i >= turn_at) ? 0x05 : 0xfa;
            const std::uint8_t w[8] = {0, digit(i), digit(i >> 6), mark, 0, digit(i >> 12), digit(~i), mark};
            std::memcpy(p, w, 8);
        } else {
            for (unsigned b = 0; b < 8; b++) p[b] = b < 4 ? digit(i >> (6 * b)) : digit(~i >> (6 * (b - 4)));
        }
    }
    bool send(std::uint32_t frames) {
        for (;;) {
            u64 room = 0, fill = 0, due = 0;
            if (!sink->room(frames, room, fill, due)) return false;
            if (room >= frames) break;
            std::this_thread::sleep_for(std::chrono::nanoseconds(due - std::min(due, zf::mono_ns())));
        }
        std::vector<std::uint8_t> f(frames * 8);
        for (std::uint32_t i = 0; i < frames; i++) bytes(n++, f.data() + i * 8);
        return sink->write(f.data(), f.size());
    }
    struct Heard { bool clean = true, marks = true; std::uint32_t music = 0; std::size_t before = 0, after = 0, inside = 0; };
    // What the card played, put back into the order of the wire with `order` (place i holds the wire's byte order[i]): clean is false for any
    // frame that is neither the next one of the music nor DSD silence.
    Heard hear(const std::uint8_t* order = kBe) {
        Heard h;
        std::uint8_t mark = 0;
        for (std::size_t at = 0; at + 8 <= card.played.size(); at += 8) {
            std::uint8_t w[8], want[8];
            for (unsigned b = 0; b < 8; b++) w[order[b]] = card.played[at + b];
            bytes(h.music, want);
            const std::uint8_t dsd[8] = {0x69, 0x69, 0x69, 0x69, 0x69, 0x69, 0x69, 0x69}, d[8] = {0, 0x69, 0x69, w[3], 0, 0x69, 0x69, w[7]};
            if (std::memcmp(w, want, 8) == 0) h.music++, h.inside += h.after, h.after = 0;
            else if (std::memcmp(w, dop ? d : dsd, 8) == 0) (h.music ? h.after : h.before)++;
            else h.clean = false;
            if (dop) {
                h.marks = h.marks && w[3] == w[7] && (w[3] == 0x05 || w[3] == 0xfa) && w[3] != mark;
                mark = w[3];
            }
        }
        return h;
    }
};

// Every format a card may have: the same bits in the card's own order of bytes, DSD silence first and last.
void dsd_formats() {
    struct Case { snd_pcm_format_t format; unsigned times; std::uint8_t order[8]; };
    const Case cases[] = {   // from ALSA's definitions: the earliest bit in the highest place of the sample, U16 and U32 in the byte order named
        {SND_PCM_FORMAT_DSD_U32_BE, 1, {0, 1, 2, 3, 4, 5, 6, 7}}, {SND_PCM_FORMAT_DSD_U32_LE, 1, {3, 2, 1, 0, 7, 6, 5, 4}},
        {SND_PCM_FORMAT_DSD_U16_BE, 2, {0, 1, 4, 5, 2, 3, 6, 7}}, {SND_PCM_FORMAT_DSD_U16_LE, 2, {1, 0, 5, 4, 3, 2, 7, 6}},
        {SND_PCM_FORMAT_DSD_U8, 4, {0, 4, 1, 5, 2, 6, 3, 7}},
    };
    for (const Case& c : cases) {
        DsdBed b(false, {c.format});
        CHECK(b.start(), "%s", b.why.c_str());
        CHECK(card.opened == std::vector<Opened>({{c.format, b.rate * c.times}}), "format %d at %u times the frame rate", c.format, c.times);
        CHECK(b.sink->queue_frames() == 3 * (b.rate / 10) + b.rate / 5, "the queue in frames of the wire (%llu)", static_cast<unsigned long long>(b.sink->queue_frames()));
        for (int i = 0; i < 5; i++) CHECK(b.send(b.rate / 10), "burst %d", i);
        CHECK(b.send(777), "a short last answer");
        b.sink->close(true);
        const auto h = b.hear(c.order);
        CHECK(h.clean && h.music == b.n && h.inside == 0, "format %d: every bit once and in order (%u of %u)", c.format, h.music, b.n);
        CHECK(h.before >= b.rate / 50 && h.after >= b.rate / 50, "DSD silence first (%zu frames) and last (%zu)", h.before, h.after);
        CHECK(b.sink->underruns() == 0 && card.xruns == 0 && !card.open, "no underrun, closed");
    }
    DsdBed b(false, {SND_PCM_FORMAT_DSD_U8, SND_PCM_FORMAT_DSD_U32_LE});
    CHECK(b.start() && card.opened.back().format == SND_PCM_FORMAT_DSD_U32_LE, "the widest format of two");
    b.sink->close(false);
    card.dsd.clear();
    CHECK(b.sink->open(b.rate, zf::Format::Dsd, b.why) == zf::Sink::Open::Unsupported && b.why.find("DSD_U32_BE") != std::string::npos && !card.open,
          "a card without DSD is refused, and gets no PCM: %s", b.why.c_str());
    card.dsd = {SND_PCM_FORMAT_DSD_U32_BE};
    card.only_rate = 88200;
    CHECK(b.sink->open(176400, zf::Format::Dsd, b.why) == zf::Sink::Open::Unsupported && !card.open, "a DSD rate it lacks: %s", b.why.c_str());
}

void dsd_ends(bool dop) {
    const char* name = dop ? "DoP" : "native DSD";
    {   // END of a stream that is shorter than what the start waits for
        DsdBed b(dop);
        CHECK(b.start() && b.send(100), "100 frames");
        b.sink->close(true);
        const auto h = b.hear();
        CHECK(h.clean && h.marks && h.music == 100 && h.after >= b.rate / 50, "%s: a short stream, then silence (%u, %zu)", name, h.music, h.after);
    }
    {   // a gap longer than everything queued, twice, with an odd number of frames before it
        DsdBed b(dop);
        CHECK(b.start(), "%s", b.why.c_str());
        for (int round = 0; round < 3; round++) {
            if (round > 0) std::this_thread::sleep_for(std::chrono::milliseconds(700));
            if (round == 2) b.turn_at = b.n;   // one of the two gaps needs one more frame of silence to keep the turn
            for (int i = 0; i < 3; i++) CHECK(b.send(b.rate / 10 - 1), "the stream goes on");
        }
        b.sink->close(true);
        const auto h = b.hear();
        CHECK(h.clean && h.music == b.n, "%s: a gap is DSD silence, never zeros or old frames, and nothing is lost (%u of %u)", name, h.music, b.n);
        CHECK(h.marks, "%s: the markers go on through the gap", name);
        CHECK(h.inside > b.rate / 4 && h.after >= b.rate / 50 && b.sink->underruns() == 2 && card.xruns == 0, "%s: two gaps (%zu frames, %llu)", name, h.inside, static_cast<unsigned long long>(b.sink->underruns()));
    }
    {   // the card ran empty: prepared again, and silence before the music
        DsdBed b(dop);
        CHECK(b.start(), "%s", b.why.c_str());
        for (int i = 0; i < 5; i++) b.send(b.rate / 10);
        {
            std::lock_guard<std::mutex> g(card.m);
            card.starve = true;
        }
        for (int i = 0; i < 4; i++) CHECK(b.send(b.rate / 10), "the stream goes on");
        b.sink->close(true);
        const auto h = b.hear();
        CHECK(card.xruns == 1 && b.sink->underruns() == 1 && h.clean && h.marks && h.music == b.n && h.inside >= b.rate / 50, "%s: ran empty: silence, then the rest (%u of %u, %zu)", name, h.music, b.n, h.inside);
    }
    for (const bool rewinds : {true, false}) {   // the connection was lost
        DsdBed b(dop);
        card.rewinds = rewinds;
        CHECK(b.start(), "%s", b.why.c_str());
        for (int i = 0; i < 5; i++) b.send(b.rate / 10);
        const u64 t0 = zf::mono_ns();
        b.sink->close(false);
        const double ms = static_cast<double>(zf::mono_ns() - t0) / 1e6;
        const auto h = b.hear();
        CHECK(h.clean && h.marks && h.music > 0 && h.music < b.n && h.after >= b.rate / 50, "%s: closed without END: the card stops in DSD silence (%zu frames)", name, h.after);
        CHECK(ms < (rewinds ? 100 : 350), "%s: after %.0f ms", name, ms);
    }
}

void format_switch() {   // PCM, DSD, PCM: the card is closed in between, and each stream has its own silence
    DsdBed b(false);
    CHECK(b.open(88200) && b.burst(8820) && b.burst(8820), "PCM");
    b.sink->close(true);
    CHECK(!card.open && card.closes == 1, "closed after PCM");
    card.played.clear();
    CHECK(b.start() && b.send(8820) && b.send(8820), "DSD");
    b.sink->close(true);
    CHECK(!card.open && card.closes == 2 && b.hear().clean, "closed after DSD, and not one frame of the PCM stream in it");
    card.played.clear();
    b.next = 1;
    CHECK(b.open(88200) && b.burst(8820) && b.burst(8820), "PCM again");
    b.sink->close(true);
    std::size_t silent = 0;
    CHECK(b.heard(silent) == 2 * 8820 && silent < card.period, "PCM keeps its zeros, no DSD silence in it");
    CHECK(card.opened == std::vector<Opened>({{SND_PCM_FORMAT_S32_LE, 88200}, {SND_PCM_FORMAT_DSD_U32_BE, 88200}, {SND_PCM_FORMAT_S32_LE, 88200}}), "three configurations");
}

}  // namespace

int main() {
    names();
    refusals();
    whole_stream(0);
    whole_stream(500);
    whole_stream(-500);
    short_stream();
    gap();
    card_ran_empty();
    dropped();
    faults();
    dsd_formats();
    dsd_ends(false);
    dsd_ends(true);
    format_switch();
    std::printf("ALSATEST %s checks=%d failed=%d\n", g_failed ? "FAIL" : "PASS", g_checks, g_failed);
    return g_failed ? 1 : 0;
}
