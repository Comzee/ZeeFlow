// SPDX-License-Identifier: MIT
// host/sender/src/output.hpp: what an output is, whatever carries its stream: the handles, the rules of the callbacks, the status, the events. The
// C interface (api.cpp) is written on this and on Stream; the ZeeFlow stream (stream.cpp) is the product's, the recording fake (fake/) the tests'.
#pragma once
#include <algorithm>
#include <atomic>
#include <chrono>
#include <condition_variable>
#include <cstdint>
#include <deque>
#include <memory>
#include <mutex>
#include <string>
#include <thread>
#include <vector>

#include "endpoint.hpp"
#include "zf_sender.h"

namespace zf {

inline constexpr std::uint8_t kDsdSilence = 0x69;            // 01101001: as many ones as zeros. Zeros would be full-scale DC
inline constexpr std::uint8_t kDopMarker = 0x05;             // the first frame's marker; the next one's is its complement FA, and so on

// > 0 while this thread is inside pull or event: no control call is taken then.
inline thread_local int t_callback_depth = 0;
struct InCallback {
    InCallback() { ++t_callback_depth; }
    ~InCallback() { --t_callback_depth; }
};

// The status as one coherent snapshot: a sequence count over relaxed atomics, so a reader never holds up the stream thread.
struct Status {
    std::atomic<std::uint32_t> seq{0};
    std::atomic<std::uint32_t> state{ZF_STATE_OPEN};
    std::atomic<std::int32_t> last_reason{ZF_REASON_NONE};
    std::atomic<std::uint64_t> blocks{0}, bytes{0}, underruns{0}, connects{0}, disconnects{0};
    std::atomic<std::uint64_t> heard{0}, heard_ns{0}, rate{0};   // frames of all pulls that had been heard at this time; they go on at this rate
    std::atomic_flag writer = ATOMIC_FLAG_INIT;

    template <class F>
    void write(F f) {
        while (writer.test_and_set(std::memory_order_acquire)) {}
        seq.fetch_add(1, std::memory_order_acq_rel);
        f(*this);
        seq.fetch_add(1, std::memory_order_acq_rel);
        writer.clear(std::memory_order_release);
    }
    void set_state(std::uint32_t s) {
        write([s](Status& st) { st.state.store(s, std::memory_order_relaxed); });
    }
    void set_heard(std::uint64_t frames, std::uint64_t at_ns, std::uint32_t rate_hz) {
        write([=](Status& st) {
            st.heard.store(frames, std::memory_order_relaxed);
            st.heard_ns.store(at_ns, std::memory_order_relaxed);
            st.rate.store(rate_hz, std::memory_order_relaxed);
        });
    }
    std::uint64_t pulled_frames() const { return bytes.load(std::memory_order_relaxed) / ZF_FRAME_BYTES; }
    template <class Now>
    zf_output_status read(Now now) const {
        zf_output_status r{};
        for (int tries = 0;; tries++) {
            const std::uint32_t a = seq.load(std::memory_order_acquire);
            r.state = state.load(std::memory_order_relaxed);
            r.last_reason = last_reason.load(std::memory_order_relaxed);
            r.blocks = blocks.load(std::memory_order_relaxed);
            r.bytes = bytes.load(std::memory_order_relaxed);
            r.underruns = underruns.load(std::memory_order_relaxed);
            r.connects = connects.load(std::memory_order_relaxed);
            r.disconnects = disconnects.load(std::memory_order_relaxed);
            const std::uint64_t h = heard.load(std::memory_order_relaxed), at = heard_ns.load(std::memory_order_relaxed), hz = rate.load(std::memory_order_relaxed);
            std::atomic_thread_fence(std::memory_order_acquire);
            if ((a & 1) == 0 && seq.load(std::memory_order_relaxed) == a) {
                if (r.state != ZF_STATE_STARTED) return r;
                const std::uint64_t t = now(), since = t > at ? t - at : 0, frames = r.bytes / ZF_FRAME_BYTES;
                const std::uint64_t by_now = h + since / 1000000000u * hz + since % 1000000000u * hz / 1000000000u;
                r.queued_frames = frames - std::min(frames, by_now);
                return r;
            }
            if (tries > 64) std::this_thread::sleep_for(std::chrono::microseconds(20));   // a writer preempted in the middle
        }
    }
};

// The event thread and its queue: every CONNECTED and DISCONNECTED, at most one waiting UNDERRUN.
class Events {
public:
    void start(zf_output* o);          // throws std::system_error when the thread cannot be made
    void push(std::uint32_t kind, std::int32_t reason);   // may throw std::bad_alloc: nothing changed then
    void wait_delivered();
    void quit();                       // delivers what is queued, then joins the thread

private:
    void main();
    zf_output* o_ = nullptr;
    std::thread thread_;
    std::mutex m_;
    std::condition_variable cv_;
    std::deque<zf_event> q_;
    std::uint64_t connected_ = 0, disconnected_ = 0;
    bool underrun_waiting_ = false, delivering_ = false, quit_ = false;
};

// What carries an output's stream. Both calls come from a control call, one at a time.
class Stream {
public:
    virtual ~Stream() = default;
    virtual zf_result start() = 0;     // CONFIGURED -> STARTED, or a failure that leaves it CONFIGURED
    virtual void stop() = 0;           // STARTED or LOST: when it returns no pull runs or will run
};

// One per sender.
class Transport {
public:
    virtual ~Transport() = default;
    virtual std::unique_ptr<Stream> stream(zf_output& o) = 0;
    virtual std::uint64_t now_ns() = 0;   // the clock of Status::set_heard; from any thread
    // A control call on an output that was not refused for its thread, as it returns (`o` is null for an open that failed).
    virtual void called(const char* name, const zf_output* o, const char* endpoint, zf_result r) { (void)name, (void)o, (void)endpoint, (void)r; }
};
std::unique_ptr<Transport> make_transport();   // the linked library's: stream.cpp's or the fake's

zf_result create(std::unique_ptr<Transport> t, zf_sender** out);

bool pin_to(int cpu);                                  // the calling thread to one CPU
void started(zf_output& o);                            // STARTED and its CONNECTED event; throws with the output CONFIGURED again
void ended(zf_output& o, bool stopped, std::int32_t reason);   // the stream thread's last act: LOST unless stopped, and its DISCONNECTED event

enum class Pulled { Block, End, Bad };
Pulled pulled(zf_output& o, int returned, const zf_block& b, std::uint64_t took_ns);   // counts a block and an underrun

// One call of the engine's pull, on the stream thread; `now` is the clock in ns that says whether it was late.
template <class Now>
Pulled pull(zf_output& o, std::size_t hint, zf_block& b, Now now);

}  // namespace zf

struct zf_sender {
    std::mutex ctl;                       // held by the one control call that runs
    std::unique_ptr<zf::Transport> transport;
    std::vector<std::string> open;        // the endpoints of the open outputs
    std::uint32_t opened = 0;             // outputs opened so far
};

struct zf_output {
    zf_sender* s = nullptr;
    std::uint32_t serial = 0;             // the n-th output of its sender, from 1
    std::string address;
    zf::Endpoint endpoint;
    zf_output_options opt{};
    zf_callbacks cb{};
    zf_format format = ZF_FORMAT_PCM_S32;
    std::uint32_t rate = 0;
    zf::Status st;
    zf::Events events;
    std::unique_ptr<zf::Stream> stream;
};

template <class Now>
zf::Pulled zf::pull(zf_output& o, std::size_t hint, zf_block& b, Now now) {
    b = zf_block{nullptr, 0};
    const std::uint64_t t0 = now();
    int r;
    {
        InCallback in;
        r = o.cb.pull(o.cb.user, hint, &b);
    }
    return pulled(o, r, b, now() - t0);
}
