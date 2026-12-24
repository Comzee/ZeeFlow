// SPDX-License-Identifier: MIT
// target/receiver/tests/zfrelease_model.cpp: ZfreleaseModel, the feed contract (target/driver/CONTRACT.md, include/zfrelease.h) in user
// space: the layout of the control page and the ring, the reset handshake, the refill every period, the USB queue of `nurbs` transfers
// that complete one after the other at the DAC's rate, `rd`/`rd_ns`/`queued`/`fb_q16`, the underrun rule, STOP with and without drain and
// its bound, FAILED. What it simplifies: a transfer is one period long and carries the frames the DAC takes in a period (no packets,
// no guard page), the feedback is exact, the refill is never late.
#include <algorithm>
#include <cerrno>
#include <cmath>
#include <cstdlib>
#include <cstring>
#include <utility>

#include "zfrelease_model.hpp"

namespace zf {

namespace {
using u64 = std::uint64_t;
using u32 = std::uint32_t;
u64 ld(const zfrelease_u64& x) { return std::atomic_ref<zfrelease_u64>(const_cast<zfrelease_u64&>(x)).load(std::memory_order_acquire); }
u32 ld(const zfrelease_u32& x) { return std::atomic_ref<zfrelease_u32>(const_cast<zfrelease_u32&>(x)).load(std::memory_order_acquire); }
void st(zfrelease_u64& x, u64 v) { std::atomic_ref<zfrelease_u64>(x).store(v, std::memory_order_release); }
void st(zfrelease_u32& x, u32 v) { std::atomic_ref<zfrelease_u32>(x).store(v, std::memory_order_release); }
constexpr u64 kFar = 1ull << 62;
}  // namespace

thread_local int ZfreleaseModel::pinned_ = -1;

ZfreleaseModel::ZfreleaseModel(Clock& clock, Config cfg) : clock_(clock), cfg_(std::move(cfg)) {
    ctl_ = static_cast<zfrelease_ctl*>(std::aligned_alloc(4096, ZFRELEASE_CTL_BYTES));
    ring_ = static_cast<std::uint8_t*>(std::aligned_alloc(4096, cfg_.ring_map_bytes));
    std::memset(ctl_, 0, ZFRELEASE_CTL_BYTES);
    std::memset(ring_, 0, cfg_.ring_map_bytes);
}

ZfreleaseModel::~ZfreleaseModel() {
    stop_thread();
    std::free(ctl_);
    std::free(ring_);
}

void ZfreleaseModel::set_state(unsigned s) { st(ctl_->state, s); }

// ---------- the system calls ----------
int ZfreleaseModel::open(const std::string& path, std::string& why) {
    std::lock_guard<std::recursive_mutex> g(mu_);
    if (cfg_.open_errno) {
        why = "model: cannot open " + path + ": " + std::strerror(cfg_.open_errno);
        errno = cfg_.open_errno;
        return -1;
    }
    if (opened_) {
        why = "model: cannot open " + path + ": Device or resource busy (one opener at a time)";
        errno = EBUSY;
        return -1;
    }
    opened_ = true;
    std::memset(ctl_, 0, ZFRELEASE_CTL_BYTES);
    ctl_->magic = cfg_.magic;
    ctl_->abi = cfg_.abi;
    ctl_->generation = generation_;
    set_state(ZFRELEASE_IDLE);
    xfers_.clear();
    silence_.clear();
    queued_ = rd_ = 0;
    stalled_ = false;
    return 3;   // a descriptor number the sink only hands back
}

void ZfreleaseModel::close(int) {
    std::lock_guard<std::recursive_mutex> g(mu_);
    if (!opened_) return;
    if (ld(std::as_const(ctl_->state)) != ZFRELEASE_IDLE) {   // closing the file is a STOP without drain
        kill();
        st_.stops_kill++;
    }
    opened_ = false;
}

void* ZfreleaseModel::map(int, std::size_t bytes, std::size_t offset, bool ring, std::string& why) {
    if (cfg_.map_fails) {
        why = "model: cannot map the " + std::string(ring ? "ring" : "control page") + ": Cannot allocate memory";
        return nullptr;
    }
    if (!ring && offset == 0 && bytes == ZFRELEASE_CTL_BYTES) return ctl_;
    if (ring && offset == static_cast<std::size_t>(ZFRELEASE_RING_PGOFF) * ZFRELEASE_CTL_BYTES && bytes <= cfg_.ring_map_bytes) return ring_;
    why = "model: a mapping of " + std::to_string(bytes) + " bytes at offset " + std::to_string(offset) + " is neither the control page nor the ring";
    return nullptr;
}

bool ZfreleaseModel::may_run_on(unsigned cpu) { return pinned_ < 0 || pinned_ == static_cast<int>(cpu); }
bool ZfreleaseModel::pin(unsigned cpu, std::string&) {
    pinned_ = static_cast<int>(cpu);
    return true;
}

void ZfreleaseModel::note_silence(u64 first, u64 frames) {
    std::lock_guard<std::recursive_mutex> g(mu_);
    if (!silence_.empty() && silence_.back().second == first) silence_.back().second += frames;
    else silence_.emplace_back(first, first + frames);
}

int ZfreleaseModel::ioctl(int, unsigned long request, void* arg) {
    if (request == ZFRELEASE_IOC_STOP) return do_stop(*static_cast<const zfrelease_stop*>(arg));   // waits: takes the lock itself, in pieces
    std::lock_guard<std::recursive_mutex> g(mu_);
    if (request == ZFRELEASE_IOC_INFO) {
        zfrelease_info* i = static_cast<zfrelease_info*>(arg);
        std::memset(i, 0, sizeof *i);
        i->abi = cfg_.abi;
        i->formats = cfg_.formats;
        i->nrates = static_cast<u32>(std::min<std::size_t>(cfg_.rates.size(), 16));
        for (u32 k = 0; k < i->nrates; ++k) i->rates[k] = cfg_.rates[k];
        i->ring_map_bytes = cfg_.ring_map_bytes;
        i->period_us = cfg_.period_us;
        i->queue_us = cfg_.period_us * cfg_.nurbs;
        i->max_packet_frames = 97;
        i->refill_cpu = cfg_.refill_cpu;
        return 0;
    }
    if (request == ZFRELEASE_IOC_START) return do_start(*static_cast<const zfrelease_start*>(arg));
    return -ENOTTY;
}

int ZfreleaseModel::do_start(const zfrelease_start& s) {
    if (cfg_.start_errno) return -cfg_.start_errno;
    if (ld(std::as_const(ctl_->state)) != ZFRELEASE_IDLE) return -EBUSY;
    if (ld(std::as_const(ctl_->wr)) != 0) return -EINVAL;   // the producer's reset
    bool rate_ok = false;
    for (u32 r : cfg_.rates) rate_ok = rate_ok || r == s.rate;
    if (!rate_ok || s.channels != 2 || s.format != ZFRELEASE_FMT_S32_LE || !(cfg_.formats & (1u << s.format))) return -EINVAL;
    const u64 now = clock_.now_ns();
    ++generation_;
    st(ctl_->generation, generation_);
    ctl_->rate = s.rate;
    ctl_->format = s.format;
    frame_bytes_ = 8;
    ctl_->frame_bytes = static_cast<u32>(frame_bytes_);
    ctl_->ring_bytes = static_cast<u32>(cfg_.ring_map_bytes / frame_bytes_ * frame_bytes_);
    ring_frames_ = ctl_->ring_bytes / frame_bytes_;
    const double actual = static_cast<double>(s.rate) * (1.0 + cfg_.ppm / 1e6);
    frames_per_period_ = actual * cfg_.period_us / 1e6;
    frac_ = 0;
    ctl_->fb_q16 = static_cast<u32>(std::llround(actual * 65536.0 / 8000.0));
    ctl_->fb_ns = now;
    start_frames_ = s.start_frames ? s.start_frames : static_cast<u64>(std::ceil(2.02 * static_cast<double>(s.rate) * cfg_.period_us / 1e6));
    start_at_ns_ = s.start_at_ns;
    xfers_.clear();
    silence_.clear();
    queued_ = rd_ = 0;
    ever_queued_ = false;
    last_end_ = 0;
    for (zfrelease_u64* c : {&ctl_->queued, &ctl_->rd, &ctl_->rd_ns, &ctl_->rd_seq, &ctl_->refills, &ctl_->refill_late_max_ns, &ctl_->underrun_events, &ctl_->underrun_frames,
                         &ctl_->queue_empty, &ctl_->usb_packet_errors, &ctl_->usb_submit_errors, &ctl_->fb_errors})
        st(*c, 0);
    next_refill_ = now + period_ns() / 2;   // the first refill runs half a period after the start
    st(ctl_->refill_ns, now);
    st(ctl_->next_refill_ns, next_refill_);
    set_state(ZFRELEASE_ARMED);
    st_.starts++;
    return 0;
}

void ZfreleaseModel::kill() {
    xfers_.clear();
    set_state(ZFRELEASE_IDLE);
}

int ZfreleaseModel::do_stop(const zfrelease_stop& s) {
    const int err = cfg_.stop_errno ? -cfg_.stop_errno : 0;
    u64 bound;
    {
        std::lock_guard<std::recursive_mutex> g(mu_);
        const unsigned state = ld(std::as_const(ctl_->state));
        if (state == ZFRELEASE_IDLE) return err;
        if (!s.drain) {
            kill();
            st_.stops_kill++;
            return err;
        }
        if (state == ZFRELEASE_FAILED) {   // a drain while FAILED stops at once and says so
            kill();
            st_.stops_kill++;
            return -EIO;
        }
        // drain: W = wr as the producer wrote it for this stream, STOPPING, bound T
        W_ = wr_effective();
        stop_t_ = clock_.now_ns();
        const double rate = static_cast<double>(ctl_->rate);
        bound = stop_t_ + static_cast<u64>((static_cast<double>(W_ > rd_ ? W_ - rd_ : 0) / rate) * 1e9) + cfg_.period_us * cfg_.nurbs * 1000ull +
                2 * period_ns() + 100ull * 1000000ull;
        set_state(ZFRELEASE_STOPPING);
        st_.stops_drain++;
    }
    for (;;) {
        step(clock_.now_ns());
        {
            std::lock_guard<std::recursive_mutex> g(mu_);
            const unsigned now_state = ld(std::as_const(ctl_->state));
            if (now_state == ZFRELEASE_IDLE) return err;
            if (now_state == ZFRELEASE_FAILED) {
                kill();
                return -EIO;
            }
            if (clock_.now_ns() >= bound || stalled_) {
                kill();
                st_.drain_timeouts++;
                return -ETIMEDOUT;
            }
        }
        clock_.wait_until(clock_.now_ns() + 1000000ull);   // 1 ms
    }
}

// ---------- the module's own work ----------
u64 ZfreleaseModel::wr_effective() {
    const u32 gs = ld(std::as_const(ctl_->generation_seen)), gen = ld(std::as_const(ctl_->generation));
    if (gs != gen) {
        st_.gate_skips++;
        return 0;
    }
    return ld(std::as_const(ctl_->wr));
}

void ZfreleaseModel::check_overflow(u64 wr) {
    // the producer writes only frames below rd + ring: a wr beyond it means a frame the module has not played was written over
    if (wr > rd_ + ring_frames_) st_.overflow_events++;
}

void ZfreleaseModel::emit(u64 first, u64 frames) {
    // the frames [first, first + frames) as the ring holds them now, minus the sink's own silence, in order
    u64 a = first;
    const u64 end = first + frames;
    auto out = [&](u64 f0, u64 f1) {
        while (f0 < f1) {
            const u64 at = f0 % ring_frames_, n = std::min(f1 - f0, ring_frames_ - at);
            st_.played_frames += n;
            if (played) played(std::span<const std::uint8_t>(ring_ + at * frame_bytes_, n * frame_bytes_));
            f0 += n;
        }
    };
    while (a < end) {
        u64 next = end, skip_end = 0;
        bool in_silence = false;
        for (const auto& r : silence_) {
            if (r.first <= a && a < r.second) {
                in_silence = true;
                skip_end = std::min(r.second, end);
            } else if (r.first > a && r.first < next) {
                next = r.first;
            }
        }
        if (in_silence) {
            st_.silence_frames += skip_end - a;
            a = skip_end;
        } else {
            out(a, std::min(next, end));
            a = std::min(next, end);
        }
    }
}

void ZfreleaseModel::complete(const Xfer& x) {
    const u64 old = rd_;
    rd_ += x.data;
    emit(old, x.data);
    // the module's order (feed contract "The rd/rd_ns pair"): rd_seq odd, rd_ns, rd, rd_seq even. cfg_.pair_seq false is a module without it:
    // rd_seq stays 0 and the order is rd_ns then rd, so a producer that reads between them sees a pair from two completions.
    const u64 seq = ld(std::as_const(ctl_->rd_seq));
    if (cfg_.pair_seq) st(ctl_->rd_seq, seq + 1);
    st(ctl_->rd_ns, x.end);
    st(ctl_->rd, rd_);
    if (cfg_.pair_seq) st(ctl_->rd_seq, seq + 2);
    const u32 gs = ld(std::as_const(ctl_->generation_seen));
    if (gs == generation_) check_overflow(ld(std::as_const(ctl_->wr)));
    if (ld(std::as_const(ctl_->state)) == ZFRELEASE_STOPPING && rd_ >= W_) kill();
}

void ZfreleaseModel::queue_one(u64 t, u64 data) {
    const u64 start = std::max(t, last_end_);
    const bool dry = ever_queued_ && xfers_.empty() && last_end_ < t;   // the queue ran out before this refill: a gap on the wire
    if (dry) st(ctl_->queue_empty, ld(std::as_const(ctl_->queue_empty)) + 1);
    Xfer x{start + period_ns(), data};
    last_end_ = x.end;
    xfers_.push_back(x);
    queued_ += data;
    st(ctl_->queued, queued_);
    ever_queued_ = true;
    st_.max_in_flight = std::max<unsigned>(st_.max_in_flight, static_cast<unsigned>(xfers_.size()));
}

void ZfreleaseModel::refill(u64 t) {
    st(ctl_->refills, ld(std::as_const(ctl_->refills)) + 1);
    st(ctl_->refill_ns, t);
    next_refill_ = t + period_ns();
    st(ctl_->next_refill_ns, next_refill_);
    st(ctl_->fb_ns, t);
    const unsigned state = ld(std::as_const(ctl_->state));
    const u64 wr = wr_effective();
    if (ld(std::as_const(ctl_->generation_seen)) == generation_) check_overflow(ld(std::as_const(ctl_->wr)));
    // frames the DAC takes in one transfer: the accumulator carries the fraction from transfer to transfer
    auto take = [&]() {
        const double f = frames_per_period_ + frac_;
        const u64 n = static_cast<u64>(f);
        frac_ = f - static_cast<double>(n);
        return n;
    };
    if (state == ZFRELEASE_ARMED) {
        if (wr >= start_frames_ && t >= start_at_ns_) set_state(ZFRELEASE_RUNNING);
        else return;
    }
    const unsigned now_state = ld(std::as_const(ctl_->state));
    if (now_state == ZFRELEASE_RUNNING) {
        while (xfers_.size() < cfg_.nurbs) {
            const double keep = frac_;
            const u64 f = take(), avail = wr - queued_;
            if (avail >= f) {
                queue_one(t, f);
            } else if (xfers_.size() < cfg_.min_urbs) {   // fewer than min_urbs in flight: what there is and silence, an underrun
                st(ctl_->underrun_events, ld(std::as_const(ctl_->underrun_events)) + 1);
                st(ctl_->underrun_frames, ld(std::as_const(ctl_->underrun_frames)) + (f - avail));
                queue_one(t, avail);
            } else {   // the slot waits for the next refill: the queue still reaches past it
                frac_ = keep;
                break;
            }
        }
    } else if (now_state == ZFRELEASE_STOPPING) {
        while (xfers_.size() < cfg_.nurbs && queued_ < W_) {   // up to W, no deferral; the transfer that reaches W is padded with silence
            const u64 f = take();
            queue_one(t, std::min(f, W_ - queued_));
        }
        if (xfers_.empty() && rd_ >= W_) kill();
    }
}

u64 ZfreleaseModel::next_event_ns() {
    std::lock_guard<std::recursive_mutex> g(mu_);
    if (stalled_) return kFar;
    const unsigned state = ld(std::as_const(ctl_->state));
    u64 t = kFar;
    if (state == ZFRELEASE_ARMED || state == ZFRELEASE_RUNNING || state == ZFRELEASE_STOPPING) t = next_refill_;
    if (!xfers_.empty()) t = std::min(t, xfers_.front().end);
    return t;
}

void ZfreleaseModel::step(u64 now) {
    std::lock_guard<std::recursive_mutex> g(mu_);
    if (!opened_) return;
    if (!stalled_ && cfg_.stall_at_ns && now >= cfg_.stall_at_ns) stalled_ = true;
    for (;;) {
        if (stalled_) return;
        if (cfg_.fail_at_ns && now >= cfg_.fail_at_ns) {
            const unsigned s = ld(std::as_const(ctl_->state));
            if (s == ZFRELEASE_RUNNING || s == ZFRELEASE_ARMED || s == ZFRELEASE_STOPPING) {
                xfers_.clear();
                set_state(ZFRELEASE_FAILED);
            }
        }
        const u64 t = next_event_ns();
        if (t > now) return;
        if (!xfers_.empty() && xfers_.front().end == t) {   // a completion before a refill at the same instant
            const Xfer x = xfers_.front();
            xfers_.pop_front();
            complete(x);
        } else {
            refill(t);
        }
    }
}

ZfreleaseModel::Stats ZfreleaseModel::stats() {
    std::lock_guard<std::recursive_mutex> g(mu_);
    return st_;
}

void ZfreleaseModel::thread_main() {
    while (!quit_.load()) {
        const u64 t = next_event_ns(), now = clock_.now_ns();
        if (t <= now) {
            step(now);
            continue;
        }
        clock_.wait_until(std::min<u64>(t, now + 2000000ull));
        step(clock_.now_ns());
    }
}

void ZfreleaseModel::start_thread() {
    if (th_.joinable()) return;
    quit_ = false;
    th_ = std::thread([this] { thread_main(); });
}

void ZfreleaseModel::stop_thread() {
    quit_ = true;
    if (th_.joinable()) th_.join();
}

}  // namespace zf
