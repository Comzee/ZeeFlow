// SPDX-License-Identifier: MIT
// host/sender/src/endpoint.cpp
#include "endpoint.hpp"

#include <arpa/inet.h>

#include <string>
#include <string_view>

namespace zf {
namespace {

// 1 to `digits` decimal digits and nothing else; false otherwise
bool number(std::string_view s, std::size_t digits, std::uint64_t& out) {
    if (s.empty() || s.size() > digits) return false;
    std::uint64_t v = 0;
    for (char ch : s) {
        if (ch < '0' || ch > '9') return false;
        v = v * 10 + static_cast<std::uint64_t>(ch - '0');
    }
    out = v;
    return true;
}

}  // namespace

bool parse_endpoint(const char* text, Endpoint& out) {
    constexpr std::string_view scheme = "zeeflow:", key = "?pace=";
    if (!text) return false;
    std::string_view s(text);
    if (s.substr(0, scheme.size()) != scheme) return false;
    s.remove_prefix(scheme.size());
    Endpoint e;
    if (const auto q = s.find('?'); q != std::string_view::npos) {
        const std::string_view tail = s.substr(q);
        if (tail.substr(0, key.size()) != key || tail.substr(key.size(), 1) == "0" || !number(tail.substr(key.size()), 12, e.pacing_bytes)) return false;
        if (e.pacing_bytes < kMinPacingBytes || e.pacing_bytes > kMaxPacingBytes) return false;
        s = s.substr(0, q);
    }
    const auto colon = s.rfind(':');
    std::uint64_t port = 0;
    if (colon == std::string_view::npos || !number(s.substr(colon + 1), 5, port) || port == 0 || port > 65535) return false;
    e.to.sin_family = AF_INET;
    e.to.sin_port = htons(static_cast<std::uint16_t>(port));
    if (::inet_pton(AF_INET, std::string(s.substr(0, colon)).c_str(), &e.to.sin_addr) != 1) return false;
    out = e;
    return true;
}

}  // namespace zf
