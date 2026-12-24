// SPDX-License-Identifier: MIT
// target/receiver/src/alsa_sink.cpp: S32_LE or DSD stereo frames to an ALSA device.
//
// Two threads share a ring of three bursts (300 ms). The receiver's thread writes what came from the network; the feeder thread, made by each
// stream, moves it into the device's own buffer (200 ms where the driver allows it). The feeder writes when the device has room, so the
// device's clock paces the stream: no rate is ever adjusted here.
//
//  - open(): exactly the stream's rate, 2 channels, S32_LE, every conversion switched off; what the device does not take is refused. For DSD
//    the first of ALSA's five DSD formats that the device has; they differ in the order of the bytes only, never in the bits.
//  - The device starts when two bursts have come. If the ring then runs dry, the feeder writes silence before the device's buffer is empty
//    and counts one underrun for the whole gap. If the device's buffer ran empty all the same, it is prepared again: also one underrun.
//  - close(true) plays out everything; close(false) drops it at once.
//  - A DSD stream (native, or DoP, known by its markers) never meets zeros or a sudden stop from here: a start (native only), a gap and both
//    kinds of close are DSD silence, and the device is stopped while it plays that silence. In DoP the markers go on in turn.
//  - A device that takes nothing for 2 s, or is gone, fails the stream.
#include "alsa_sink.hpp"

#include <alsa/asoundlib.h>

#include <algorithm>
#include <chrono>
#include <condition_variable>
#include <cstdio>
#include <cstring>
#include <thread>
#include <vector>

namespace zf {
namespace {

using u64 = std::uint64_t;
using i64 = std::int64_t;
constexpr u64 kFrame = 8;                    // bytes of an S32_LE stereo frame
constexpr u64 kRingBursts = 3, kStartBursts = 2;
constexpr unsigned kBufferUs = 200000, kPeriods = 4;
constexpr u64 kStallNs = 2000000000ull;
// 01101001: as many ones as zeros, in every byte order; Linux has the same (sound/core/pcm_misc.c). Zeros would be full-scale DC.
constexpr std::uint8_t kDsdSilence = 0x69;
constexpr std::uint8_t kDopA = 0x05, kDopB = 0xfa;
constexpr unsigned kDopFrames = 32;          // so many markers in turn make a DoP stream: DoP open standard 1.1, section 4, https://dsd-guide.com/dop-open-standard

// How a device can take the 32 DSD bits a channel has in a wire frame (l0 l1 l2 l3 r0 r1 r2 r3, l0 the earliest). A device frame holds `width`
// bytes of each channel, the oldest bit in the highest place of each sample (as MPD fills them, src/pcm/Dsd32.cxx and Dsd16.cxx), so 4 / width of them make a wire frame. from[i]: the wire frame's byte that goes to place i.
struct DsdLayout {
    snd_pcm_format_t format;
    const char* name;
    unsigned width;
    std::uint8_t from[kFrame];
};
constexpr DsdLayout kDsdLayouts[] = {
    {SND_PCM_FORMAT_DSD_U32_BE, "DSD_U32_BE", 4, {0, 1, 2, 3, 4, 5, 6, 7}},
    {SND_PCM_FORMAT_DSD_U32_LE, "DSD_U32_LE", 4, {3, 2, 1, 0, 7, 6, 5, 4}},
    {SND_PCM_FORMAT_DSD_U16_BE, "DSD_U16_BE", 2, {0, 1, 4, 5, 2, 3, 6, 7}},
    {SND_PCM_FORMAT_DSD_U16_LE, "DSD_U16_LE", 2, {1, 0, 5, 4, 3, 2, 7, 6}},
    {SND_PCM_FORMAT_DSD_U8, "DSD_U8", 1, {0, 4, 1, 5, 2, 6, 3, 7}},
};

class AlsaSink final : public Sink {
public:
    AlsaSink(Counters& c, std::string device)
        : dev_(std::move(device)), c_underruns_(c.at("sink.alsa_underruns")), c_silence_(c.at("sink.alsa_silence_frames")),
          c_frames_(c.at("sink.alsa_frames")), c_errors_(c.at("sink.alsa_errors")) {}
    ~AlsaSink() override { close(false); }

    Open open(std::uint32_t rate, Format format, std::string& why) override {
        close(false);
        if (!alsa_name_ok(dev_, why)) return Open::DeviceError;
        const int mode = SND_PCM_NONBLOCK | SND_PCM_NO_AUTO_RESAMPLE | SND_PCM_NO_AUTO_CHANNELS | SND_PCM_NO_AUTO_FORMAT | SND_PCM_NO_SOFTVOL;
        if (const int e = snd_pcm_open(&pcm_, dev_.c_str(), SND_PCM_STREAM_PLAYBACK, mode); e < 0) {
            pcm_ = nullptr;
            why = "alsa: cannot open " + dev_ + ": " + snd_strerror(e) + (e == -EBUSY ? " (another program plays to it)" : "");
            return Open::DeviceError;
        }
        const Open r = format == Format::Dsd ? setup_dsd(rate, why) : setup(rate, SND_PCM_FORMAT_S32_LE, "S32_LE", why);
        if (r != Open::Ok) {
            snd_pcm_close(pcm_);
            pcm_ = nullptr;
            return r;
        }
        ring_frames_ = kRingBursts * (rate / 10) * per_wire_;
        ring_.assign(ring_frames_ * frame_, 0);
        rd_ = wr_ = 0;
        in_device_ = 0;
        quit_ = drain_ = false;
        failed_ = dry_ = false;
        fresh_ = true;
        dop_run_ = 0;
        marker_ = 0;
        sent_ = 0;
        feeder_ = std::thread([this] { feed(); });
        return Open::Ok;
    }

    bool room(u64 want, u64& room_out, u64& fill, u64& due_ns) override {
        std::lock_guard<std::mutex> g(m_);
        room_out = fill = due_ns = 0;
        if (!pcm_ || failed_) return false;
        const u64 free = ring_frames_ - (wr_ - rd_);
        room_out = free / per_wire_;
        fill = (wr_ - rd_ + in_device_) / per_wire_;
        // the ring empties in steps of a device period: look again a little after the time the missing frames take
        if (room_out < want) due_ns = mono_ns() + (want * per_wire_ - free) * 1000000000ull / rate_ + 5000000ull;
        return true;
    }

    bool write(const std::uint8_t* src, std::size_t bytes) override {
        const u64 n = bytes / kFrame * per_wire_;
        u64 at;
        {
            std::lock_guard<std::mutex> g(m_);
            if (!pcm_ || failed_ || bytes % kFrame != 0 || n > ring_frames_ - (wr_ - rd_)) return false;
            at = wr_ % ring_frames_;
        }
        const u64 first = std::min(n, ring_frames_ - at);   // free frames belong to this thread: copied without the lock
        copy_in(ring_.data() + at * frame_, src, first * frame_);
        copy_in(ring_.data(), src + first * frame_, (n - first) * frame_);
        {
            std::lock_guard<std::mutex> g(m_);
            wr_ += n;
        }
        cv_.notify_one();
        c_frames_.fetch_add(static_cast<i64>(bytes / kFrame), std::memory_order_relaxed);
        return true;
    }

    void close(bool drain) override {
        if (!pcm_) return;
        {
            std::lock_guard<std::mutex> g(m_);
            (drain ? drain_ : quit_) = true;
        }
        cv_.notify_one();
        feeder_.join();
        snd_pcm_close(pcm_);
        pcm_ = nullptr;
    }

    u64 queue_frames() const override { return (ring_frames_ + buffer_) / per_wire_; }
    u64 underruns() const override { return static_cast<u64>(c_underruns_.load(std::memory_order_relaxed)); }

private:
    std::string dev_;
    std::atomic<i64>&c_underruns_, &c_silence_, &c_frames_, &c_errors_;
    snd_pcm_t* pcm_ = nullptr;
    bool clocked_ = false;                   // a sound card; "null" and "file" take everything at once and never run dry
    const DsdLayout* dsd_ = nullptr;         // native DSD, and how this device takes it; null: PCM
    // All that follows counts in the device's frames of frame_ bytes. per_wire_ of them carry one frame of the wire.
    u64 frame_ = kFrame, per_wire_ = 1;
    u64 rate_ = 0, buffer_ = 0, period_ = 0;
    std::thread feeder_;
    std::mutex m_;                           // everything below, but for the ring's bytes
    std::condition_variable cv_;             // audio came, or quit_ or drain_ turned true
    std::vector<std::uint8_t> ring_;
    u64 ring_frames_ = 0, rd_ = 0, wr_ = 0;
    u64 in_device_ = 0;                      // frames in the device's buffer when the feeder last looked
    std::atomic<bool> quit_{false}, drain_{false};
    bool failed_ = false;
    u64 sent_ = 0;                           // the feeder's: frames given to the device since it was last prepared
    bool dry_ = false;                       // the feeder's: inside a gap that is counted already
    bool fresh_ = true;                      // the feeder's: nothing written since the device was prepared
    bool bye_ = false;                       // the feeder's: the last silence is on its way, quit_ no longer counts
    unsigned dop_run_ = 0;                   // the feeder's: frames with DoP markers in turn, up to the last one written
    std::uint8_t marker_ = 0;                // the feeder's: the last frame's top byte
    std::vector<std::uint8_t> quiet_;        // the feeder's: room for a period of silence

    bool dop() const { return dop_run_ >= kDopFrames; }
    bool dsd() const { return dsd_ != nullptr || dop(); }

    void copy_in(std::uint8_t* to, const std::uint8_t* src, std::size_t bytes) const {
        if (!dsd_ || dsd_->format == SND_PCM_FORMAT_DSD_U32_BE) {
            if (bytes > 0) std::memcpy(to, src, bytes);
            return;
        }
        for (std::size_t i = 0; i < bytes; i += kFrame)
            for (std::size_t b = 0; b < kFrame; b++) to[i + b] = src[i + dsd_->from[b]];
    }

    Open setup_dsd(std::uint32_t rate, std::string& why) {
        std::string tried;
        for (const DsdLayout& l : kDsdLayouts) {
            dsd_ = &l;
            if (const Open r = setup(rate, l.format, l.name, why); r != Open::Unsupported) return r;
            tried += "; " + why;
        }
        why = "alsa: " + dev_ + " does not take native DSD at " + std::to_string(rate) + " frames/s (DoP may work)" + tried;
        return Open::Unsupported;
    }

    Open setup(std::uint32_t wire_rate, snd_pcm_format_t format, const char* name, std::string& why) {
        if (format == SND_PCM_FORMAT_S32_LE) dsd_ = nullptr;
        per_wire_ = dsd_ ? 4 / dsd_->width : 1;
        frame_ = kFrame / per_wire_;
        const auto rate = static_cast<unsigned>(wire_rate * per_wire_);
        rate_ = rate;
        int e = 0;
        auto no = [&](const std::string& what, Open r) {
            why = "alsa: " + dev_ + " " + what + ": " + snd_strerror(e);
            return r;
        };
        snd_pcm_hw_params_t* hw;
        snd_pcm_hw_params_alloca(&hw);
        if ((e = snd_pcm_hw_params_any(pcm_, hw)) < 0) return no("has no configuration", Open::DeviceError);
        if ((e = snd_pcm_hw_params_set_rate_resample(pcm_, hw, 0)) < 0) return no("cannot switch resampling off", Open::DeviceError);
        if ((e = snd_pcm_hw_params_set_access(pcm_, hw, SND_PCM_ACCESS_RW_INTERLEAVED)) < 0) return no("does not take interleaved frames", Open::Unsupported);
        if ((e = snd_pcm_hw_params_set_format(pcm_, hw, format)) < 0) return no(std::string("does not take ") + name, Open::Unsupported);
        if ((e = snd_pcm_hw_params_set_channels(pcm_, hw, 2)) < 0) return no("does not take 2 channels", Open::Unsupported);
        if ((e = snd_pcm_hw_params_set_rate(pcm_, hw, rate, 0)) < 0) return no("does not take " + std::to_string(rate) + " Hz", Open::Unsupported);
        unsigned us = kBufferUs, periods = kPeriods;
        snd_pcm_hw_params_set_buffer_time_near(pcm_, hw, &us, nullptr);   // wishes: a driver with a smaller buffer is fine
        snd_pcm_hw_params_set_periods_near(pcm_, hw, &periods, nullptr);
        if ((e = snd_pcm_hw_params(pcm_, hw)) < 0) return no("refused the configuration", Open::DeviceError);
        snd_pcm_uframes_t buffer = 0, period = 0;
        unsigned got = 0;
        int dir = 0;
        if ((e = snd_pcm_hw_params_get_buffer_size(hw, &buffer)) < 0 || (e = snd_pcm_hw_params_get_period_size(hw, &period, &dir)) < 0 ||
            (e = snd_pcm_hw_params_get_rate(hw, &got, &dir)) < 0)
            return no("does not say what it set up", Open::DeviceError);
        if (got != rate || dir != 0) {
            why = "alsa: " + dev_ + " runs at " + std::to_string(got) + " Hz, not at " + std::to_string(rate);
            return Open::Unsupported;
        }
        if (period == 0 || buffer < 2 * period) {
            why = "alsa: " + dev_ + " has a buffer of less than two periods";
            return Open::DeviceError;
        }
        buffer_ = buffer;
        period_ = period;
        clocked_ = snd_pcm_type(pcm_) == SND_PCM_TYPE_HW;
        snd_pcm_sw_params_t* sw;
        snd_pcm_sw_params_alloca(&sw);
        if ((e = snd_pcm_sw_params_current(pcm_, sw)) < 0 || (e = snd_pcm_sw_params_set_start_threshold(pcm_, sw, buffer_ / 2)) < 0 ||
            (e = snd_pcm_sw_params_set_avail_min(pcm_, sw, period_)) < 0 || (e = snd_pcm_sw_params(pcm_, sw)) < 0)
            return no("refused the start threshold", Open::DeviceError);
        std::fprintf(stderr, "zeeflow: %s: %u Hz, %s (%d bits used), buffer %lu frames, period %lu\n", dev_.c_str(), rate, name, snd_pcm_hw_params_get_sbits(hw), buffer, period);
        return Open::Ok;
    }

    // ---- the feeder thread ----
    void feed() {
        bye_ = false;
        quiet_.assign(period_ * frame_, 0);
        std::unique_lock<std::mutex> g(m_);
        cv_.wait(g, [&] { return quit_ || drain_ || wr_ >= kStartBursts * (rate_ / 10); });
        auto news = [&] { return quit_ || drain_ || wr_ > rd_; };
        while (!quit_) {
            if (const u64 have = wr_ - rd_; have > 0) {
                const u64 at = rd_ % ring_frames_;
                const std::uint8_t* p = ring_.data() + at * frame_;
                g.unlock();
                // DSD starts with silence; after a gap in DoP one more frame of it where the music's first marker would repeat the last one
                const u64 before = !clocked_ ? 0 : fresh_ && dsd() ? period_ : dry_ && dop() && p[3] == marker_ ? 1 : 0;
                i64 n = before > 0 ? quiet(before) : put(p, std::min({have, ring_frames_ - at, period_}));
                if (n > 0 && before > 0) {
                    n = 0;                   // none of the ring's
                } else if (n > 0) {
                    note_markers(p, static_cast<u64>(n));
                    dry_ = false;
                }
                g.lock();
                if (n < 0) return failed();
                rd_ += static_cast<u64>(n);
            } else if (drain_) {
                g.unlock();
                play_out();
                return;
            } else if (!clocked_) {
                cv_.wait(g, news);
            } else {
                g.unlock();
                const u64 left = look();
                g.lock();
                if (left > period_) {        // time enough: wait for audio until one period is left
                    cv_.wait_for(g, std::chrono::nanoseconds((left - period_) * 1000000000ull / rate_ + 1000), news);
                    continue;
                }
                if (news()) continue;
                g.unlock();
                gap();
                const i64 n = quiet(period_);
                g.lock();
                if (n < 0) return failed();
                c_silence_.fetch_add(n / static_cast<i64>(per_wire_), std::memory_order_relaxed);
            }
        }
        g.unlock();
        if (clocked_ && dsd() && snd_pcm_state(pcm_) == SND_PCM_STATE_RUNNING) {   // close(false): what is not on its way yet is taken back
            const snd_pcm_sframes_t back = snd_pcm_rewindable(pcm_) - static_cast<snd_pcm_sframes_t>(rate_ / 100);
            const snd_pcm_sframes_t n = back > 0 ? snd_pcm_rewind(pcm_, static_cast<snd_pcm_uframes_t>(back)) : 0;
            if (n > 0 && n % 2 != 0) marker_ ^= 0xff;
            silence_then_stop();             // a driver that takes nothing back plays its buffer to the end, at most 200 ms
        }
        snd_pcm_drop(pcm_);                  // nothing old is heard
    }

    // Writes up to `frames` (a period at most) of the stream's silence: zeros in PCM, 0x69 in DSD, in DoP with the markers going on. As put().
    i64 quiet(u64 frames) {
        std::uint8_t* q = quiet_.data();
        if (dop()) {
            std::uint8_t m = marker_;
            for (u64 i = 0; i < frames * 2; i++, q += 4) {
                if (i % 2 == 0) m ^= 0xff;
                q[0] = 0, q[1] = q[2] = kDsdSilence, q[3] = m;
            }
        } else {
            std::memset(q, dsd_ ? kDsdSilence : 0, frames * frame_);
        }
        const i64 n = put(quiet_.data(), frames);
        if (n > 0 && dop() && n % 2 != 0) marker_ ^= 0xff;
        return n;
    }

    void note_markers(const std::uint8_t* p, u64 frames) {
        if (dsd_) return;
        for (u64 i = 0; i < frames; i++, p += kFrame) {
            const bool is = (p[3] == kDopA || p[3] == kDopB) && p[7] == p[3];
            dop_run_ = !is ? 0 : p[3] == (marker_ ^ 0xff) ? std::min(dop_run_ + 1, kDopFrames) : 1;
            marker_ = p[3];
        }
    }

    void failed() {                          // under the lock: room() and write() say so to the pull loop
        failed_ = true;
        c_errors_.fetch_add(1, std::memory_order_relaxed);
        snd_pcm_drop(pcm_);
    }

    void gap() {
        if (!dry_) c_underruns_.fetch_add(1, std::memory_order_relaxed);
        dry_ = true;
    }

    u64 look() {                             // frames the device still holds
        const snd_pcm_sframes_t free = snd_pcm_avail(pcm_);
        const u64 left = free < 0 ? 0 : buffer_ - std::min<u64>(buffer_, static_cast<u64>(free));
        std::lock_guard<std::mutex> g(m_);
        in_device_ = clocked_ ? left : 0;
        return left;
    }

    // Writes 1 to `frames` frames as soon as the device has room. The frames taken, 0 when quit_ came, -1 when the device failed.
    i64 put(const std::uint8_t* p, u64 frames) {
        const u64 t0 = mono_ns();
        while (!quit_ || bye_) {
            const snd_pcm_sframes_t n = snd_pcm_writei(pcm_, p, frames);
            if (n > 0) {
                sent_ += static_cast<u64>(n);
                fresh_ = false;
                look();
                return n;
            }
            if (n == 0 || n == -EAGAIN) {
                if (mono_ns() - t0 > kStallNs) return say("takes nothing", -ETIMEDOUT);
                snd_pcm_wait(pcm_, 100);     // until a period is free
            } else if (n == -EPIPE || n == -ESTRPIPE) {   // the buffer ran empty, or the computer slept
                gap();
                sent_ = 0;
                if (const int e = snd_pcm_prepare(pcm_); e < 0) return say("does not start again", e);
                fresh_ = true;
                if (dsd() && !bye_) return 0;   // silence first: feed() comes back with it
            } else if (n != -EINTR) {
                return say("failed", static_cast<int>(n));
            }
        }
        return 0;
    }

    i64 say(const char* what, int e) {
        std::fprintf(stderr, "zeeflow: alsa: %s %s: %s\n", dev_.c_str(), what, snd_strerror(e));
        return -1;
    }

    // Silence behind the last audio until that audio, and 30 ms of the silence, have been played: the device stops in silence, and never comes
    // round to old frames in its buffer. 30 ms, because Linux counts a frame as played when it goes into the USB queue, which holds up to 18 ms
    // (MAX_QUEUE in sound/usb/card.h).
    void silence_then_stop() {
        bye_ = true;
        const u64 margin = rate_ * 3 / 100, need = 2 * margin + period_, until = mono_ns() + buffer_ * 1000000000ull / rate_ + 500000000ull;
        u64 written = 0;
        while (written < need && mono_ns() < until) {
            const i64 n = quiet(std::min(period_, need - written));
            if (n < 0) return;
            written += static_cast<u64>(n);
        }
        if (snd_pcm_state(pcm_) == SND_PCM_STATE_PREPARED) snd_pcm_start(pcm_);   // a stream too short to have started it
        while (look() + margin > written && mono_ns() < until) std::this_thread::sleep_for(std::chrono::milliseconds(2));
        snd_pcm_drop(pcm_);
    }

    // END. PCM: the last period is filled up with silence (some hardware plays whole periods only), then the device plays what it has.
    void play_out() {
        if (clocked_ && dsd()) return silence_then_stop();
        while (clocked_ && sent_ % period_ != 0)
            if (quiet(period_ - sent_ % period_) <= 0) break;
        const u64 until = mono_ns() + buffer_ * 1000000000ull / rate_ + 500000000ull;
        int e = snd_pcm_drain(pcm_);         // -EAGAIN: it plays, and this device does not block
        while (e == -EAGAIN && snd_pcm_state(pcm_) == SND_PCM_STATE_DRAINING && mono_ns() < until) std::this_thread::sleep_for(std::chrono::milliseconds(5));
        snd_pcm_drop(pcm_);
    }
};

}  // namespace

bool alsa_name_ok(const std::string& device, std::string& why) {
    if (device.rfind("hw:", 0) == 0 || device == "null" || device.rfind("file:", 0) == 0) return true;
    why = "alsa: " + device + " may change the samples on their way: name the hardware itself, hw:CARD=...,DEV=... (aplay -L lists the names)";
    return false;
}

std::unique_ptr<Sink> make_alsa_sink(Counters& counters, std::string device) { return std::make_unique<AlsaSink>(counters, std::move(device)); }

}  // namespace zf
