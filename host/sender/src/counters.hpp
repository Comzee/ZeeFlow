// SPDX-License-Identifier: MIT
// host/sender/src/counters.hpp: what a sender counts over its life (protocol/zeeflow-v1.md "Counters"). The stream thread adds to them, so they are atomics.
#pragma once
#include <atomic>
#include <cstdint>
#include <string>

namespace zf {

struct Counters {
    using Count = std::atomic<std::int64_t>;
    Count connections{0}, streams{0}, requests{0}, audio_messages{0}, frames{0}, bytes{0}, answer_build_max_ns{0}, ends_sent{0};
    Count err_connect{0}, err_busy{0}, err_refused{0}, err_ready{0}, err_peer_closed{0}, err_peer_silent{0}, err_malformed{0}, err_send{0},
        err_bad_block{0}, err_sndbuf_short{0}, err_options{0};
    Count err_counter_file{0};   // the counter file could not be written (counted once); not in the line or the file

    std::string line() const;   // "connections=... streams=... ...", for the one stderr line at a stream's end
    // The same as a text file, one `name=value` per line, written whole (a temporary file renamed over it). false with `why` when it
    // cannot be written.
    bool write_file(const std::string& path, std::string& why) const;
};

// Rewritten after every handshake and at every stream's end. On a read-only system it cannot be written: counted, nothing else changes.
inline constexpr const char* kCounterFile = "/tmp/zf-sender-counters.txt";

}  // namespace zf
