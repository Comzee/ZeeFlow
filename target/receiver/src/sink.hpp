// SPDX-License-Identifier: MIT
// target/receiver/src/sink.hpp: what the pull loop (receiver.cpp) and its outputs (timed_sink.cpp, alsa_sink.cpp) share: the clock, the counters and the output
// the loop feeds. Standard library only.
#pragma once
#include <atomic>
#include <cstddef>
#include <cstdint>
#include <map>
#include <mutex>
#include <string>
#include <string_view>

namespace zf {

std::uint64_t mono_ns();   // CLOCK_MONOTONIC in ns

struct Clock {   // the output's time; the tests give it a virtual one
    virtual std::uint64_t now_ns() = 0;
    virtual void wait_until(std::uint64_t ns) = 0;   // returns at once for a time that has passed
    virtual ~Clock() = default;
};
struct MonoClock final : Clock {   // CLOCK_MONOTONIC, waits with clock_nanosleep (absolute): no spinning
    std::uint64_t now_ns() override { return mono_ns(); }
    void wait_until(std::uint64_t ns) override;
};

class Counters {
public:
    // Creates the counter at 0 on first use. The reference stays valid for the object's life; adding to it takes no lock.
    std::atomic<std::int64_t>& at(std::string_view name) {
        std::lock_guard<std::mutex> g(m_);
        auto it = map_.find(name);
        if (it == map_.end()) it = map_.try_emplace(std::string(name), 0).first;
        return it->second;
    }
    std::int64_t value(std::string_view name) const {   // 0 for a name nobody counted
        std::lock_guard<std::mutex> g(m_);
        const auto it = map_.find(name);
        return it == map_.end() ? 0 : it->second.load();
    }
    std::string dump() const {   // one line, "name=value name=value ...", sorted by name
        std::lock_guard<std::mutex> g(m_);
        std::string out;
        for (const auto& [name, v] : map_) out += (out.empty() ? "" : " ") + name + "=" + std::to_string(v.load());
        return out;
    }

private:
    mutable std::mutex m_;
    std::map<std::string, std::atomic<std::int64_t>, std::less<>> map_;
};

enum class Format { Pcm, Dsd };   // S32_LE (DoP is PCM here), or 32 DSD bits for each channel, in the order of time, the first bit highest

// What the pull loop needs of the output: stereo frames of 8 bytes at the stream's frame rate. Each stream opens it and closes it again, so a
// change between PCM and DSD never happens on an open device. Whatever an output adds to a DSD stream is DSD silence, never zeros.
struct Sink {
    enum class Open { Ok, Unsupported, DeviceError };
    virtual Open open(std::uint32_t rate, Format format, std::string& why) = 0;
    // Without waiting: the frames that fit now (`room`), the frames queued ahead of the play position (`fill`), and when `want` frames of
    // room are due (`due_ns`, CLOCK_MONOTONIC ns; 0: now). False: the output failed (the stream ends at once).
    virtual bool room(std::uint64_t want, std::uint64_t& room, std::uint64_t& fill, std::uint64_t& due_ns) = 0;
    virtual bool write(const std::uint8_t* frames, std::size_t bytes) = 0;   // never waits when room() said it fits
    virtual void close(bool drain) = 0;      // drain: play out what is queued (END); else drop it at once (mute, nothing stale)
    virtual std::uint64_t queue_frames() const = 0;   // the queue's capacity (READY's queue_frames, information only)
    virtual std::uint64_t underruns() const = 0;      // the output's underrun events so far (all streams)
    virtual ~Sink() = default;
};

// Places the calling thread on one CPU (sched_setaffinity); false with `why` when the kernel refuses.
bool pin_this_thread(int cpu, std::string& why);

}  // namespace zf
