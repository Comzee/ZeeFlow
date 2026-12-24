// SPDX-License-Identifier: MIT
// target/receiver/src/timed_sink.cpp: the sink that feeds the timed-release module (target/driver/CONTRACT.md). Audio goes
// into the ring the module maps to user space, by plain stores and one release store of `wr` per write: no ALSA, no snd-usb-audio, no
// system call per write. The producer is the receiver's one thread; it never wakes the module and waits on time, never on the module.
//
// How it feeds:
//  - open(): the device, INFO (rate, format, refill CPU), both mappings, the producer's placement (the refill CPU is refused), `wr = 0`,
//    START (so a refused start refuses the stream), `generation_seen = generation` (release).
//  - the first room() or write(): the ring is pre-filled with silence up to about the target, so the module's first refill finds its queue.
//  - room(): what fits under the target now, and when a burst will. The target is four module periods ahead of the estimated play position
//    (not of `rd`, which moves once a period); the hard limit is the contract's: never at or past rd + ring.
//  - write(): the frames at wr, released. The caller asked room() first, so it does not wait; should the estimate have moved back since,
//    it waits on the clock until 25 ms of room are due at the feedback rate (or the next refill, when `queued` caps the estimate).
//  - close(): STOP with drain (bounded by the module, under 1.5 s) or without; counters read, mappings released. After a FAILED stream or a
//    refused drain, STOP without drain.
#include <sched.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>

#include <algorithm>
#include <cerrno>
#include <cstdio>
#include <cstring>
#include <fcntl.h>
#include <thread>
#include <utility>
#include <vector>

#include "timed_sink.hpp"

namespace zf {

std::uint64_t mono_ns() {
    timespec ts{};
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return static_cast<std::uint64_t>(ts.tv_sec) * 1000000000ull + static_cast<std::uint64_t>(ts.tv_nsec);
}

void MonoClock::wait_until(std::uint64_t ns) {
    const timespec ts{static_cast<time_t>(ns / 1000000000ull), static_cast<long>(ns % 1000000000ull)};
    while (clock_nanosleep(CLOCK_MONOTONIC, TIMER_ABSTIME, &ts, nullptr) == EINTR) {
    }
}

bool pin_this_thread(int cpu, std::string& why) {
    if (cpu < 0 || cpu >= CPU_SETSIZE) {
        why = "cpu " + std::to_string(cpu) + " is not a CPU number";
        return false;
    }
    cpu_set_t set;
    CPU_ZERO(&set);
    CPU_SET(cpu, &set);
    if (sched_setaffinity(0, sizeof set, &set) != 0) {
        why = "sched_setaffinity(cpu " + std::to_string(cpu) + "): " + std::strerror(errno);
        return false;
    }
    return true;
}

namespace {

// ---------- the real device ----------
class RealSys final : public ZfreleaseSys {
public:
    int open(const std::string& path, std::string& why) override {
        // only the module's own device: a sound device opened by mistake would be played to
        const std::size_t slash = path.rfind('/');
        if (path.empty() || path[0] != '/' || slash == std::string::npos || path.substr(slash + 1) != "zfrelease") {
            why = "timed sink: " + path + " is not the timed-release module's device (an absolute path ending in /zfrelease)";
            return -1;
        }
        struct stat st {};
        if (lstat(path.c_str(), &st) != 0) {
            why = "timed sink: cannot examine " + path + ": " + std::strerror(errno) + " (is zfrelease.ko loaded?)";
            return -1;
        }
        if (!S_ISCHR(st.st_mode)) {
            why = "timed sink: " + path + " is not a character device";
            return -1;
        }
        const int fd = ::open(path.c_str(), O_RDWR | O_CLOEXEC | O_NOFOLLOW);
        if (fd < 0) why = "timed sink: cannot open " + path + ": " + std::strerror(errno) + (errno == EBUSY ? " (another opener holds the module)" : "");
        return fd;
    }
    int ioctl(int fd, unsigned long request, void* arg) override { return ::ioctl(fd, request, arg) < 0 ? -errno : 0; }
    void* map(int fd, std::size_t bytes, std::size_t offset, bool ring, std::string& why) override {
        void* p = ::mmap(nullptr, bytes, ring ? PROT_WRITE : PROT_READ | PROT_WRITE, MAP_SHARED, fd, static_cast<off_t>(offset));
        if (p == MAP_FAILED) {
            why = std::string("timed sink: cannot map the ") + (ring ? "ring" : "control page") + ": " + std::strerror(errno);
            return nullptr;
        }
        return p;
    }
    void unmap(void* p, std::size_t bytes) override { if (p) ::munmap(p, bytes); }
    void close(int fd) override { ::close(fd); }
    bool may_run_on(unsigned cpu) override {
        cpu_set_t set;
        CPU_ZERO(&set);
        return sched_getaffinity(0, sizeof set, &set) == 0 && cpu < CPU_SETSIZE && CPU_ISSET(cpu, &set);
    }
    bool pin(unsigned cpu, std::string& why) override { return pin_this_thread(static_cast<int>(cpu), why); }
};

using u64 = std::uint64_t;
using u32 = std::uint32_t;
using i64 = std::int64_t;

u64 ld(const zfrelease_u64& x) { return std::atomic_ref<zfrelease_u64>(const_cast<zfrelease_u64&>(x)).load(std::memory_order_acquire); }
u32 ld(const zfrelease_u32& x) { return std::atomic_ref<zfrelease_u32>(const_cast<zfrelease_u32&>(x)).load(std::memory_order_acquire); }
void st(zfrelease_u64& x, u64 v) { std::atomic_ref<zfrelease_u64>(x).store(v, std::memory_order_release); }
void st(zfrelease_u32& x, u32 v) { std::atomic_ref<zfrelease_u32>(x).store(v, std::memory_order_release); }

void raise_to(std::atomic<i64>& m, i64 v) {   // m = max(m, v)
    i64 cur = m.load(std::memory_order_relaxed);
    while (v > cur && !m.compare_exchange_weak(cur, v, std::memory_order_relaxed)) {
    }
}

constexpr u64 kStallNs = 2000000000ull;        // a wait for room in which the module moves nothing for this long fails the write
constexpr u64 kPiece = 4096;                   // frames copied and published at a time
constexpr u64 kFrame = 8;                      // bytes of an S32_LE stereo frame
constexpr u64 kTargetPeriods = 4;              // the lead over the play position, in module periods
constexpr u64 kWakeMs = 25;                    // a wait for room inside write() waits for this much

class TimedSink final : public Sink {
public:
    TimedSink(Clock& clock, Counters& c, ZfreleaseSys& sys, std::string device, int cpu)
        : clock_(clock), sys_(sys), dev_(std::move(device)), cpu_(cpu),
          c_xruns_(c.at("sink.timed_xruns")), c_under_frames_(c.at("sink.timed_underrun_frames")),
          c_queue_empty_(c.at("sink.timed_queue_empty")), c_usb_errors_(c.at("sink.timed_usb_errors")),
          c_refills_(c.at("sink.timed_refills")), c_refill_late_max_(c.at("sink.timed_refill_late_max_us")),
          c_full_waits_(c.at("sink.timed_full_waits")), c_wakes_(c.at("sink.timed_wakes")),
          c_wake_late_max_(c.at("sink.timed_wake_late_max_us")), c_wake_late_sum_(c.at("sink.timed_wake_late_sum_us")),
          c_errors_(c.at("sink.timed_errors")), c_stop_errors_(c.at("sink.timed_stop_errors")), c_frames_(c.at("sink.timed_frames")),
          c_silence_(c.at("sink.timed_silence_frames")), c_pair_retries_(c.at("sink.timed_pair_retries")),
          c_pair_giveups_(c.at("sink.timed_pair_giveups")), c_backsteps_(c.at("sink.timed_pos_backsteps")) {}
    ~TimedSink() override { close(false); }

    Open open(u32 rate, Format format, std::string& why) override {
        if (format != Format::Pcm) {   // the module's own silence is zeros, which DSD must never get
            why = "timed sink: the timed-release module takes PCM frames only (DoP is PCM)";
            return Open::Unsupported;
        }
        close(false);   // a stream that was not closed
        if (cpu_ < 0) {
            why = "timed sink: no producer CPU (--cpu)";
            return Open::DeviceError;
        }
        fd_ = sys_.open(dev_, why);
        if (fd_ < 0) {
            if (why.empty()) why = "timed sink: cannot open " + dev_;
            return Open::DeviceError;
        }
        opened_ = true;
        const Open r = setup(rate, why);
        if (r != Open::Ok) teardown(false, false);
        return r;
    }

    bool write(const std::uint8_t* src, std::size_t bytes) override {
        if (!started_ || failed_) return false;
        if (bytes % kFrame != 0) return fail("a write of " + std::to_string(bytes) + " bytes is not whole frames of " + std::to_string(kFrame));
        if (!place()) return false;
        if (!primed_ && !prime()) return false;
        for (u64 left = bytes / kFrame; left > 0;) {
            const u64 n = std::min(left, kPiece);
            if (!push(src, n, false)) return false;
            src += n * kFrame;
            left -= n;
        }
        c_frames_.fetch_add(static_cast<i64>(bytes / kFrame), std::memory_order_relaxed);
        return true;
    }

    void close(bool drain) override {
        if (opened_) teardown(true, drain);
    }

    u64 underruns() const override { return xruns_done_ + (ctl_ && started_ ? ld(std::as_const(ctl_->underrun_events)) : 0); }
    u64 queue_frames() const override { return started_ ? target_ : 0; }

    bool room(u64 want, u64& room_out, u64& fill, u64& due_ns) override {
        room_out = fill = due_ns = 0;
        if (!started_ || failed_) return false;
        if (!place()) return false;
        if (!primed_ && !prime()) return false;
        const u64 now_ns = clock_.now_ns();
        const View v = view(now_ns);
        if (v.state == ZFRELEASE_FAILED) return fail("the module's stream FAILED (the device went away or a transfer was refused)");
        if (v.state == ZFRELEASE_IDLE) return fail("the module is IDLE: the stream was stopped under the sink");
        const i64 soft = static_cast<i64>(target_) + static_cast<i64>(v.pos) - static_cast<i64>(wr_);
        const i64 hard = static_cast<i64>(v.rd) + static_cast<i64>(ring_frames_) - static_cast<i64>(wr_);
        const i64 room = std::max<i64>(0, std::min(soft, hard));
        room_out = static_cast<u64>(room);
        fill = wr_ > v.pos ? wr_ - v.pos : 0;
        if (room >= static_cast<i64>(want)) {
            room_waiting_ = false;
            return true;
        }
        // the stall rule over the caller's waits: rd and queued unchanged for kStallNs while room is wanted fails the stream (a module stuck
        // in ARMED, a device that stopped moving), so the session ends instead of holding its sender forever (full_waits stays write()'s
        // own count: waiting for room before asking is the design, not a full ring)
        if (!room_waiting_ || v.rd != room_last_rd_ || v.queued != room_last_q_) {
            room_waiting_ = true;
            room_ep_ns_ = now_ns;
            room_last_rd_ = v.rd;
            room_last_q_ = v.queued;
        } else if (now_ns - room_ep_ns_ > kStallNs) {
            room_waiting_ = false;
            return fail("the module moves nothing: rd " + std::to_string(v.rd) + " and queued " + std::to_string(v.queued) + " have not changed for " +
                        std::to_string(kStallNs / 1000000) + " ms while the producer waits for room");
        }
        // when `want` frames of room are due: the same three cases as reserve()'s wait
        const u64 period_ns = static_cast<u64>(info_.period_us) * 1000;
        u64 wake_ns;
        if (hard < soft && hard < static_cast<i64>(want)) {   // the ring's own limit binds: rd moves at the next completion
            wake_ns = (v.rd > 0 && v.rd_ns > 0 ? v.rd_ns + period_ns : now_ns + period_ns / 4) + 2000000;
        } else if (v.capped) {   // the estimate cannot rise before the module queues more: its next refill
            wake_ns = std::max(v.next_refill_ns, now_ns) + 1000000;
        } else {   // the play position reaches it at the feedback rate (one frame more: the division rounds down)
            const u64 deficit = want - static_cast<u64>(room) + 1;
            wake_ns = now_ns + (v.fb ? deficit * kFeedbackDivisor / v.fb : deficit * 1000000000ull / rate_);
        }
        due_ns = std::clamp<u64>(wake_ns, now_ns + 100000, now_ns + period_ns);
        return true;
    }

private:
    Clock& clock_;
    ZfreleaseSys& sys_;
    std::string dev_;
    int cpu_;
    std::atomic<i64>&c_xruns_, &c_under_frames_, &c_queue_empty_, &c_usb_errors_, &c_refills_, &c_refill_late_max_, &c_full_waits_, &c_wakes_,
        &c_wake_late_max_, &c_wake_late_sum_, &c_errors_, &c_stop_errors_, &c_frames_, &c_silence_, &c_pair_retries_, &c_pair_giveups_, &c_backsteps_;
    bool room_waiting_ = false;       // room(): a wait for room is running since room_ep_ns_ with rd and queued last seen as below
    u64 room_ep_ns_ = 0, room_last_rd_ = 0, room_last_q_ = 0;
    u64 last_pos_ = 0;                // the previous play-position estimate of this stream (a lower one is a counted back step)

    int fd_ = -1;
    bool opened_ = false, started_ = false, primed_ = false, failed_ = false;
    zfrelease_ctl* ctl_ = nullptr;
    std::uint8_t* ring_ = nullptr;
    std::size_t ring_map_bytes_ = 0;
    zfrelease_info info_{};
    u32 rate_ = 0;
    u64 ring_frames_ = 0, period_frames_ = 0, target_ = 0, wake_frames_ = 0;
    u64 wr_ = 0;                      // the producer's: frames written, published with release
    u64 xruns_done_ = 0;              // the module's underrun events of the earlier streams
    std::thread::id placed_{};
    bool placed_any_ = false;
    std::vector<std::uint8_t> zeros_;

    // ---- start ----
    Open setup(u32 rate, std::string& why) {
        auto err = [&](const std::string& what, int e) {
            why = "timed sink: " + what + ": " + std::strerror(e);
            return Open::DeviceError;
        };
        auto refuse = [&](std::string what, Open r = Open::DeviceError) {
            why = "timed sink: " + std::move(what);
            return r;
        };
        info_ = {};
        if (int r = sys_.ioctl(fd_, ZFRELEASE_IOC_INFO, &info_)) return err("INFO", -r);
        if (info_.abi != ZFRELEASE_ABI) return refuse("the module speaks ABI " + std::to_string(info_.abi) + ", this sink " + std::to_string(ZFRELEASE_ABI));
        if (!(info_.formats & (1u << ZFRELEASE_FMT_S32_LE))) return refuse("the module does not offer S32_LE", Open::Unsupported);
        bool rate_ok = false;
        for (u32 i = 0; i < info_.nrates && i < 16; ++i) rate_ok = rate_ok || info_.rates[i] == rate;
        if (!rate_ok) return refuse("the module does not offer " + std::to_string(rate) + " Hz", Open::Unsupported);
        if (info_.refill_cpu == static_cast<u32>(cpu_))
            return refuse("the producer CPU " + std::to_string(cpu_) + " is the module's refill CPU: the producer never runs there (the feed contract's \"Who runs where\"; --cpu)");
        if (info_.period_us == 0 || info_.ring_map_bytes == 0) return refuse("the module reports no period or no ring");
        if (!place_for(why)) return Open::DeviceError;   // this thread (the one that starts the stream) is off the refill CPU too
        ring_map_bytes_ = info_.ring_map_bytes;
        ctl_ = static_cast<zfrelease_ctl*>(sys_.map(fd_, ZFRELEASE_CTL_BYTES, 0, false, why));
        if (!ctl_) return Open::DeviceError;
        ring_ = static_cast<std::uint8_t*>(sys_.map(fd_, ring_map_bytes_, static_cast<std::size_t>(ZFRELEASE_RING_PGOFF) * ZFRELEASE_CTL_BYTES, true, why));
        if (!ring_) return Open::DeviceError;
        if (ctl_->magic != ZFRELEASE_MAGIC || ctl_->abi != ZFRELEASE_ABI) {
            char b[16];
            std::snprintf(b, sizeof b, "%x", ctl_->magic);
            return refuse(std::string("the control page has magic 0x") + b + ", not the module's");
        }
        // the reset handshake (CONTRACT.md): wr = 0 before START, generation_seen = generation after it
        rate_ = rate;
        wr_ = 0;
        st(ctl_->wr, 0);
        zfrelease_start s{};   // start_frames 0: two transfers at the highest feedback the module accepts (the pre-fill is far more); start_at_ns 0: at once
        s.rate = rate_;
        s.format = ZFRELEASE_FMT_S32_LE;
        s.channels = 2;
        if (int r = sys_.ioctl(fd_, ZFRELEASE_IOC_START, &s)) return err("START", -r);
        started_ = true;
        last_pos_ = 0;
        st(ctl_->generation_seen, ld(std::as_const(ctl_->generation)));
        if (ctl_->frame_bytes != kFrame || ctl_->ring_bytes < kFrame || ctl_->ring_bytes > ring_map_bytes_)
            return refuse("the module set up a frame of " + std::to_string(ctl_->frame_bytes) + " bytes and a ring of " + std::to_string(ctl_->ring_bytes) +
                          " bytes, not what was asked");
        ring_frames_ = ctl_->ring_bytes / kFrame;
        period_frames_ = static_cast<u64>(rate_) * info_.period_us / 1000000;
        target_ = period_frames_ * kTargetPeriods;
        wake_frames_ = std::max<u64>(static_cast<u64>(rate_) * kWakeMs / 1000, 1);
        // a wake longer than the module's period would let the queued periods run out between two wakes
        if (wake_frames_ > period_frames_)
            return refuse("a wait of " + std::to_string(kWakeMs) + " ms is longer than the module's " + std::to_string(info_.period_us) + " us period");
        // the target, the room the estimate can add (a period beyond rd) and one wake must fit in the ring
        if (target_ + period_frames_ + wake_frames_ > ring_frames_)
            return refuse("a ring of " + std::to_string(ring_frames_) + " frames cannot hold the target of " + std::to_string(kTargetPeriods) +
                          " periods (" + std::to_string(target_) + " frames) and the play position's lead");
        zeros_.assign(std::size_t(std::min<u64>(wake_frames_, 16384)) * kFrame, 0);
        failed_ = false;
        primed_ = false;
        room_waiting_ = false;
        placed_any_ = false;
        return Open::Ok;
    }

    // ---- placement: the producer thread is never on the refill CPU ----
    bool place_for(std::string& why) {
        const std::thread::id me = std::this_thread::get_id();
        if (placed_any_ && placed_ == me) return true;
        std::string w;
        if (!sys_.pin(static_cast<unsigned>(cpu_), w)) {
            why = "timed sink: the producer is not placed on CPU " + std::to_string(cpu_) + ": " + w;
            return false;
        }
        if (sys_.may_run_on(info_.refill_cpu)) {   // the placement did not take: the thread could still run on the refill CPU
            why = "timed sink: after the placement on CPU " + std::to_string(cpu_) + " the thread can still run on the module's refill CPU " + std::to_string(info_.refill_cpu);
            return false;
        }
        placed_ = me;
        placed_any_ = true;
        return true;
    }
    bool place() {
        std::string why;
        if (place_for(why)) return true;
        return fail(why);
    }

    bool fail(const std::string& why) {
        if (!failed_) std::fprintf(stderr, "zeeflow: timed sink: %s\n", why.c_str());
        failed_ = true;
        c_errors_.fetch_add(1, std::memory_order_relaxed);
        return false;
    }

    // ---- the play position and the room ----
    struct View {
        u64 rd = 0, rd_ns = 0, queued = 0, pos = 0, next_refill_ns = 0;
        u32 fb = 0, state = 0;
        bool capped = false;   // the estimate ran into `queued`: it cannot grow until the module queues more
    };
    // `rd` and `rd_ns` are read as one pair (the feed contract's "rd/rd_ns pair"): between two equal, even loads of the module's
    // rd_seq. A read that overlaps a completion (rd_seq odd, or changed) is retried and counted; an older module leaves rd_seq at 0, so the first
    // pass succeeds, with the old race. A module stuck mid-update (rd_seq odd for kPairTries reads) gives the estimate up for this look: rd alone.
    static constexpr int kPairTries = 1000;
    View view(u64 now_ns) {
        View v;
        v.state = ld(std::as_const(ctl_->state));
        u64 rd = 0, rd_ns = 0;
        bool ok = false;
        for (int tries = 0; tries < kPairTries && !ok; ++tries) {
            const u64 s1 = ld(std::as_const(ctl_->rd_seq));
            sys_.pair_read_hook(0);
            if (s1 & 1) { c_pair_retries_.fetch_add(1, std::memory_order_relaxed); continue; }
            rd = ld(std::as_const(ctl_->rd));
            sys_.pair_read_hook(1);
            rd_ns = ld(std::as_const(ctl_->rd_ns));
            sys_.pair_read_hook(2);
            std::atomic_thread_fence(std::memory_order_acquire);
            const u64 s2 = std::atomic_ref<zfrelease_u64>(const_cast<zfrelease_u64&>(ctl_->rd_seq)).load(std::memory_order_relaxed);
            ok = s1 == s2;
            if (!ok) c_pair_retries_.fetch_add(1, std::memory_order_relaxed);
        }
        if (!ok) {
            c_pair_giveups_.fetch_add(1, std::memory_order_relaxed);
            rd = ld(std::as_const(ctl_->rd));   // rd alone needs no pair: the estimate falls back to it
            rd_ns = 0;
        }
        v.rd = rd;
        v.rd_ns = rd_ns;
        v.queued = ld(std::as_const(ctl_->queued));
        v.fb = ld(std::as_const(ctl_->fb_q16));
        v.next_refill_ns = ld(std::as_const(ctl_->next_refill_ns));
        // the module reports rd alone until the stream's first completion: no completion, no estimate (the feed contract)
        v.pos = timed_play_position(v.rd, rd_ns, v.queued, v.fb, now_ns, &v.capped);
        if (v.pos + 1000 < last_pos_) c_backsteps_.fetch_add(1, std::memory_order_relaxed);   // the estimate went back by more than rounding
        last_pos_ = v.pos;
        return v;
    }

    // Blocks until at least min(want, wake) frames of room; the frames to write now (at most `want`), 0 after a failure.
    u64 reserve(u64 want) {
        u64 ep_ns = 0;
        u64 last_rd = ~0ull, last_q = ~0ull;
        bool waited = false;
        for (;;) {
            const u64 now_ns = clock_.now_ns();
            const View v = view(now_ns);
            if (v.state == ZFRELEASE_FAILED) {
                fail("the module's stream FAILED (the device went away or a transfer was refused)");
                return 0;
            }
            if (v.state == ZFRELEASE_IDLE) {
                fail("the module is IDLE: the stream was stopped under the sink");
                return 0;
            }
            const i64 soft = static_cast<i64>(target_) + static_cast<i64>(v.pos) - static_cast<i64>(wr_);
            const i64 hard = static_cast<i64>(v.rd) + static_cast<i64>(ring_frames_) - static_cast<i64>(wr_);
            const i64 room = std::min(soft, hard);
            if (room >= static_cast<i64>(std::min(want, wake_frames_))) return std::min<u64>(want, static_cast<u64>(room));
            // wait: for wake_frames of room
            if (!waited) {
                waited = true;
                ep_ns = now_ns;
                last_rd = v.rd;
                last_q = v.queued;
                ctl_->full_waits = ctl_->full_waits + 1;   // the producer's own counter
                c_full_waits_.fetch_add(1, std::memory_order_relaxed);
            } else if (v.rd != last_rd || v.queued != last_q) {
                ep_ns = now_ns;
                last_rd = v.rd;
                last_q = v.queued;
            } else if (now_ns - ep_ns > kStallNs) {
                fail("the module moves nothing: rd " + std::to_string(v.rd) + " and queued " + std::to_string(v.queued) + " have not changed for " +
                     std::to_string(kStallNs / 1000000) + " ms while the producer waits for room");
                return 0;
            }
            const u64 period_ns = static_cast<u64>(info_.period_us) * 1000;
            u64 wake_ns;
            if (hard < soft && hard < static_cast<i64>(wake_frames_)) {   // the ring's own limit binds: rd moves at the next completion
                wake_ns = (v.rd > 0 && v.rd_ns > 0 ? v.rd_ns + period_ns : now_ns + period_ns / 4) + 2000000;
                if (wake_ns <= now_ns) wake_ns = now_ns + 2000000;
            } else if (v.capped) {   // the estimate cannot rise before the module queues more: its next refill
                wake_ns = std::max(v.next_refill_ns, now_ns) + 1000000;
            } else {
                const u64 deficit = static_cast<u64>(static_cast<i64>(wake_frames_) - room);
                const u64 dt = v.fb ? deficit * kFeedbackDivisor / v.fb : deficit * 1000000000ull / rate_;
                wake_ns = now_ns + dt;
            }
            wake_ns = std::clamp<u64>(wake_ns, now_ns + 100000, now_ns + period_ns);
            clock_.wait_until(wake_ns);
            const u64 after = clock_.now_ns(), late_us = after > wake_ns ? (after - wake_ns) / 1000 : 0;
            c_wakes_.fetch_add(1, std::memory_order_relaxed);
            c_wake_late_sum_.fetch_add(static_cast<i64>(late_us), std::memory_order_relaxed);
            raise_to(c_wake_late_max_, static_cast<i64>(late_us));
        }
    }

    // `frames` frames at `src` (S32_LE stereo) into the ring, in as many pieces as the room asks for.
    bool push(const std::uint8_t* src, u64 frames, bool silence) {
        while (frames > 0) {
            const u64 n = reserve(frames);
            if (n == 0) return false;
            const u64 at = wr_ % ring_frames_, first = std::min(n, ring_frames_ - at);
            std::memcpy(ring_ + at * kFrame, src, first * kFrame);
            if (first < n) std::memcpy(ring_, src + first * kFrame, (n - first) * kFrame);
            if (silence) sys_.note_silence(wr_, n);
            wr_ += n;
            st(ctl_->wr, wr_);   // release: the frames are in the ring before the module can see them
            src += n * kFrame;
            frames -= n;
        }
        return true;
    }

    // Silence before the first frame of the sender's, so that the module's first refill finds its queue and the ring sits at its target from
    // then on. How much: the target, less what will not have played at the first refill (`next_refill_ns`, half a period after START, while
    // the sender's frames arrive from now), less half a wake; never less than the 2.1 periods the module needs to start.
    bool prime() {
        primed_ = true;
        const u64 now_ns = clock_.now_ns(), nr = ld(std::as_const(ctl_->next_refill_ns));
        const u64 delay_frames = nr > now_ns ? (nr - now_ns) * rate_ / 1000000000ull : 0;
        u64 left = target_ > delay_frames + wake_frames_ / 2 ? target_ - delay_frames - wake_frames_ / 2 : 0;
        left = std::clamp<u64>(left, period_frames_ * 21 / 10, target_);
        const u64 chunk = zeros_.size() / kFrame;
        while (left > 0) {
            const u64 n = std::min(left, chunk);
            if (!push(zeros_.data(), n, true)) return false;
            left -= n;
            c_silence_.fetch_add(static_cast<i64>(n), std::memory_order_relaxed);
        }
        return true;
    }

    // ---- the counters of the module, added to the run's at the end of each stream ----
    void collect() {
        const u64 xr = ld(std::as_const(ctl_->underrun_events));
        c_xruns_.fetch_add(static_cast<i64>(xr), std::memory_order_relaxed);
        xruns_done_ += xr;
        c_under_frames_.fetch_add(static_cast<i64>(ld(std::as_const(ctl_->underrun_frames))), std::memory_order_relaxed);
        c_queue_empty_.fetch_add(static_cast<i64>(ld(std::as_const(ctl_->queue_empty))), std::memory_order_relaxed);
        c_usb_errors_.fetch_add(static_cast<i64>(ld(std::as_const(ctl_->usb_packet_errors)) + ld(std::as_const(ctl_->usb_submit_errors)) +
                                                            ld(std::as_const(ctl_->fb_errors))), std::memory_order_relaxed);
        c_refills_.fetch_add(static_cast<i64>(ld(std::as_const(ctl_->refills))), std::memory_order_relaxed);
        raise_to(c_refill_late_max_, static_cast<i64>(ld(std::as_const(ctl_->refill_late_max_ns)) / 1000));
    }

    void teardown(bool stop, bool drain) {
        if (started_ && stop && ctl_) {
            zfrelease_stop sp{};
            sp.drain = drain && !failed_ ? 1 : 0;   // a failed stream has nothing to drain
            int r = sys_.ioctl(fd_, ZFRELEASE_IOC_STOP, &sp);
            if (r) {
                c_stop_errors_.fetch_add(1, std::memory_order_relaxed);
                std::fprintf(stderr, "zeeflow: timed sink: STOP%s: %s\n", sp.drain ? " with drain" : "", std::strerror(-r));
                if (sp.drain && r != -ETIMEDOUT && r != -EIO) {   // those two have stopped the stream already; any other: stop it now
                    sp.drain = 0;
                    if (sys_.ioctl(fd_, ZFRELEASE_IOC_STOP, &sp)) c_stop_errors_.fetch_add(1, std::memory_order_relaxed);
                }
            }
        }
        if (started_ && ctl_) collect();
        if (ring_) sys_.unmap(ring_, ring_map_bytes_);
        if (ctl_) sys_.unmap(ctl_, ZFRELEASE_CTL_BYTES);
        if (fd_ >= 0) sys_.close(fd_);
        ring_ = nullptr;
        ctl_ = nullptr;
        fd_ = -1;
        opened_ = started_ = primed_ = false;
        room_waiting_ = false;
    }
};

}  // namespace

ZfreleaseSys& real_zfrelease_sys() {
    static RealSys sys;
    return sys;
}

std::unique_ptr<Sink> make_timed_sink(Clock& clock, Counters& counters, std::string device, int cpu, ZfreleaseSys& sys) {
    return std::make_unique<TimedSink>(clock, counters, sys, std::move(device), cpu);
}

}  // namespace zf
