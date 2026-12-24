// SPDX-License-Identifier: MIT
// target/receiver/src/timed_sink.hpp: the output of the receiver: S32_LE frames into the ring the timed-release module zfrelease.ko maps to user space.
// The feed contract is target/driver/CONTRACT.md; its exact layout is target/driver/include/zfrelease.h.
#pragma once
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <memory>
#include <string>

#include "zfrelease.h"
#include "sink.hpp"

namespace zf {

// The play position the producer estimates between completions (CONTRACT.md), all u64, ns and Q16:
//   elapsed = clamp(now_ns - rd_ns, 0, 1 s);  pos = min(rd + elapsed x fb_q16 / 8,192,000,000, queued)
// 8,192,000,000 = 65536 x 10^9 / 8000. Until the stream's first completion (rd == 0, or no rd_ns, or no feedback reading) the module
// reports rd alone and so does this: pos = rd. `capped` says the estimate ran into `queued`.
constexpr std::uint64_t kFeedbackDivisor = 8192000000ull;
inline std::uint64_t timed_play_position(std::uint64_t rd, std::uint64_t rd_ns, std::uint64_t queued, std::uint32_t fb_q16, std::uint64_t now_ns,
                                         bool* capped = nullptr) {
    if (capped) *capped = false;
    if (rd == 0 || rd_ns == 0 || fb_q16 == 0) return rd;
    const std::uint64_t el = now_ns > rd_ns ? std::min<std::uint64_t>(now_ns - rd_ns, 1000000000ull) : 0;
    const std::uint64_t est = rd + el * fb_q16 / kFeedbackDivisor;
    if (capped) *capped = est > queued;
    return std::min(est, queued);
}

// The system calls the sink makes on the module's device: the real ones, or the tests' model of the module (tests/zfrelease_model.hpp).
struct ZfreleaseSys {
    virtual int open(const std::string& path, std::string& why) = 0;               // a descriptor, or -1 with `why`
    virtual int ioctl(int fd, unsigned long request, void* arg) = 0;                // 0, or -errno
    // The control page (ring false: offset 0, read-write) or the ring (ring true: from ZFRELEASE_RING_PGOFF, write-only). nullptr with `why`.
    virtual void* map(int fd, std::size_t bytes, std::size_t offset, bool ring, std::string& why) = 0;
    virtual void unmap(void* p, std::size_t bytes) = 0;
    virtual void close(int fd) = 0;
    virtual bool may_run_on(unsigned cpu) = 0;                                      // the calling thread's affinity holds `cpu`
    virtual bool pin(unsigned cpu, std::string& why) = 0;                           // place the calling thread on `cpu` only
    // Model only: the frames [first, first + frames) of the stream are the sink's own silence, not the sender's audio.
    virtual void note_silence(std::uint64_t first, std::uint64_t frames) { (void)first; (void)frames; }
    // Model only: called between the loads of the rd/rd_ns pair (stage 0 after rd_seq, 1 after rd, 2 after rd_ns), where a test lets a completion run.
    virtual void pair_read_hook(int stage) { (void)stage; }
    virtual ~ZfreleaseSys() = default;
};
ZfreleaseSys& real_zfrelease_sys();   // /dev/zfrelease: open (only the module's device: an absolute path ending in /zfrelease, a character device), ioctl, mmap

// `device` is the path `sys` opens; `cpu` the producer's CPU (the thread that calls room() and write() is placed on it), which must not be the
// module's refill CPU (open refuses it).
std::unique_ptr<Sink> make_timed_sink(Clock& clock, Counters& counters, std::string device, int cpu, ZfreleaseSys& sys = real_zfrelease_sys());

}  // namespace zf
