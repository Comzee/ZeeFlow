// SPDX-License-Identifier: MIT
// host/sender/src/endpoint.hpp: a receiver's endpoint as text (protocol/zeeflow-v1.md "Socket options and pacing"). The recording fake reads it with the same code.
#pragma once
#include <netinet/in.h>

#include <cstdint>

namespace zf {

// SO_MAX_PACING_RATE of a connection, in bytes/s: a setting of the endpoint, from above the highest rate's stream (768k: 6.1 MB/s) to a
// 1 G link. host/engine's configuration holds the same range.
inline constexpr std::uint64_t kPacingRateBytes = 100000000;
inline constexpr std::uint64_t kMinPacingBytes = 8000000, kMaxPacingBytes = 125000000;

struct Endpoint {
    sockaddr_in to{};
    std::uint64_t pacing_bytes = kPacingRateBytes;
};

// "zeeflow:A.B.C.D:PORT[?pace=BYTES_PER_S]": a port 1-65535, the pace in kMinPacingBytes..kMaxPacingBytes, plain digits with no sign and no
// leading zero. false, and `out` untouched, for anything else.
bool parse_endpoint(const char* text, Endpoint& out);

}  // namespace zf
