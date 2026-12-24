// SPDX-License-Identifier: MIT
// target/receiver/tests/zfrelease_model.hpp: the tests' model of the timed-release module zfrelease.ko, for where /dev/zfrelease does not exist.
#pragma once
#include <atomic>
#include <deque>
#include <functional>
#include <mutex>
#include <span>
#include <string>
#include <thread>
#include <utility>
#include <vector>

#include "timed_sink.hpp"

namespace zf {

// The module's half of the feed contract in user space: the control page and the ring as the header lays them out, the reset handshake
// (START refuses a nonzero wr; no frame is read while generation_seen != generation), the refill every period that queues up to `nurbs`
// transfers of one period each (a short one with silence only while fewer than `min_urbs` are in flight: an underrun), the transfers
// completing one after the other at the DAC's rate (`ppm` off the nominal one), `rd` and `rd_ns` moving at each completion, the feedback
// reading, STOP with and without drain and its bound, FAILED. It runs on `clock` and nothing else: with a virtual clock a test calls
// step() (or hooks it to the clock's), on a real clock start_thread() runs it. Everything the producer does on the
// control page and the ring is checked: a frame written past rd + ring is counted (overflow_events), and what played is what the ring
// held at the transfer's completion, so a frame overwritten too early shows in the bytes.
class ZfreleaseModel final : public ZfreleaseSys {
public:
    struct Config {
        double ppm = 0;                       // the DAC's rate against the nominal one
        unsigned refill_cpu = 1;
        unsigned period_us = 100000;
        unsigned nurbs = 3, min_urbs = 2;
        std::vector<std::uint32_t> rates = {44100, 48000, 88200, 96000, 176400, 192000, 352800, 384000, 705600, 768000};
        std::uint32_t formats = 1u << ZFRELEASE_FMT_S32_LE;
        std::uint32_t ring_map_bytes = 4190208;   // the module's ring: 4 MB less its last page
        std::uint32_t abi = ZFRELEASE_ABI, magic = ZFRELEASE_MAGIC;
        // faults a test plants
        int open_errno = 0;                   // open fails with it
        int start_errno = 0;                  // START fails with it
        int stop_errno = 0;                   // STOP fails with it (the stream is stopped nonetheless)
        bool pair_seq = true;                 // false: a module that has no rd_seq (the race the pair read closes)
        bool map_fails = false;
        std::uint64_t fail_at_ns = 0;         // the stream goes FAILED at this time (0: never)
        std::uint64_t stall_at_ns = 0;        // from this time on nothing completes and nothing is refilled: a module that hangs
    };
    struct Stats {
        std::uint64_t overflow_events = 0;    // the producer wrote a frame at or past rd + ring (a contract violation)
        std::uint64_t played_frames = 0;      // data frames that completed (silence of the module's own excluded)
        std::uint64_t silence_frames = 0;     // frames the sink noted as its own silence that completed
        std::uint64_t starts = 0, stops_drain = 0, stops_kill = 0, drain_timeouts = 0;
        std::uint64_t gate_skips = 0;         // refills that took wr as 0 for a generation_seen that was not the stream's
        unsigned max_in_flight = 0;
    };
    ZfreleaseModel(Clock& clock, Config cfg);
    explicit ZfreleaseModel(Clock& clock) : ZfreleaseModel(clock, Config{}) {}
    ~ZfreleaseModel() override;
    ZfreleaseModel(const ZfreleaseModel&) = delete;
    ZfreleaseModel& operator=(const ZfreleaseModel&) = delete;

    // In order, as transfers complete: the bytes of the sender's frames that played (the sink's noted silence left out).
    std::function<void(std::span<const std::uint8_t>)> played;

    void step(std::uint64_t now);             // runs every event due by `now`, in time order
    std::uint64_t next_event_ns();            // when the next one is due (far ahead when idle)
    void start_thread();                      // a thread that runs step() on the clock (a real one); stop_thread() or the destructor ends it
    void stop_thread();
    Stats stats();
    Config& config() { return cfg_; }
    zfrelease_ctl* ctl() { return ctl_; }         // the control page (a test reads and, to plant an error, writes it)
    std::uint8_t* ring() { return ring_; }

    int open(const std::string& path, std::string& why) override;
    int ioctl(int fd, unsigned long request, void* arg) override;
    void* map(int fd, std::size_t bytes, std::size_t offset, bool ring, std::string& why) override;
    void unmap(void*, std::size_t) override {}
    void close(int fd) override;
    bool may_run_on(unsigned cpu) override;
    bool pin(unsigned cpu, std::string& why) override;
    void note_silence(std::uint64_t first, std::uint64_t frames) override;
    std::function<void(int)> on_pair_read;    // a test: runs between the loads of the producer's rd/rd_ns pair (stage 0, 1, 2)
    void pair_read_hook(int stage) override { if (on_pair_read) on_pair_read(stage); }

private:
    struct Xfer { std::uint64_t end; std::uint64_t data; };
    using u64 = std::uint64_t;
    Clock& clock_;
    Config cfg_;
    std::recursive_mutex mu_;
    zfrelease_ctl* ctl_ = nullptr;
    std::uint8_t* ring_ = nullptr;
    bool opened_ = false;
    std::deque<Xfer> xfers_;
    u64 queued_ = 0, rd_ = 0, ring_frames_ = 0, frame_bytes_ = 8, start_frames_ = 0, W_ = 0;
    std::uint64_t next_refill_ = 0, last_end_ = 0, start_at_ns_ = 0, stop_t_ = 0;
    double frac_ = 0, frames_per_period_ = 0;
    bool ever_queued_ = false, stalled_ = false;
    std::uint32_t generation_ = 0;
    std::vector<std::pair<u64, u64>> silence_;   // [first, end) frames the sink noted
    Stats st_;
    std::thread th_;
    std::atomic<bool> quit_{false};
    static thread_local int pinned_;

    std::uint64_t period_ns() const { return static_cast<std::uint64_t>(cfg_.period_us) * 1000ull; }
    u64 wr_effective();
    void refill(std::uint64_t t);
    void complete(const Xfer& x);
    void queue_one(std::uint64_t t, u64 data);
    void check_overflow(u64 wr);
    void emit(u64 first, u64 frames);
    void set_state(unsigned s);
    void kill();
    int do_start(const zfrelease_start& s);
    int do_stop(const zfrelease_stop& s);
    void thread_main();
};

}  // namespace zf
