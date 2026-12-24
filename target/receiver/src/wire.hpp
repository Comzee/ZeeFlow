// SPDX-License-Identifier: MIT
// target/receiver/src/wire.hpp: ZeeFlow v1's four messages, encoded and checked. The specification is protocol/zeeflow-v1.md;
// this file only lays the bytes out. All integers little-endian; every message starts with the magic "ZFL1" and a u16 type.
#pragma once
#include <array>
#include <cstdint>
#include <cstring>
#include <string>

namespace zf {

constexpr std::uint16_t kPort = 18900;
constexpr std::uint8_t kMagic[4] = {'Z', 'F', 'L', '1'};
enum Type : std::uint16_t { kHello = 1, kReady = 2, kRequest = 3, kAudio = 4 };
enum Status : std::uint16_t { kOk = 0, kBusy = 1, kUnsupported = 2, kDeviceError = 3 };
constexpr std::uint16_t kVersion = 1;
constexpr std::uint16_t kFmtS32 = 1;          // S32_LE, 24 significant bits in the high bits; DoP too
constexpr std::uint16_t kFmtDsd = 2;          // native DSD, 32 bits for each channel: 4 bytes in the order of time, the first bit highest
constexpr std::uint16_t kFlagEnd = 1;         // AUDIO bit 0: no more audio follows
constexpr std::size_t kHelloBytes = 32, kReadyBytes = 16, kRequestBytes = 16, kAudioHeadBytes = 16;
constexpr std::uint32_t kMaxBurstsPerRequest = 3;

inline void put16(std::uint8_t* p, std::uint16_t v) { p[0] = std::uint8_t(v); p[1] = std::uint8_t(v >> 8); }
inline void put32(std::uint8_t* p, std::uint32_t v) { for (int i = 0; i < 4; ++i) p[i] = std::uint8_t(v >> (8 * i)); }
inline std::uint16_t get16(const std::uint8_t* p) { return std::uint16_t(p[0] | (p[1] << 8)); }
inline std::uint32_t get32(const std::uint8_t* p) { return std::uint32_t(p[0]) | std::uint32_t(p[1]) << 8 | std::uint32_t(p[2]) << 16 | std::uint32_t(p[3]) << 24; }
inline void head(std::uint8_t* p, std::uint16_t type) { std::memcpy(p, kMagic, 4); put16(p + 4, type); }
inline bool is(const std::uint8_t* p, std::uint16_t type) { return std::memcmp(p, kMagic, 4) == 0 && get16(p + 4) == type; }

struct Hello { std::uint16_t version = kVersion; std::uint32_t rate = 0; std::uint16_t channels = 2, format = kFmtS32; };
struct Ready { std::uint16_t status = kOk; std::uint32_t burst_frames = 0, queue_frames = 0; };
struct Request { std::uint32_t frames = 0, fill_frames = 0; };
struct AudioHead { std::uint16_t flags = 0; std::uint32_t frames = 0; };

inline std::array<std::uint8_t, kHelloBytes> encode(const Hello& h) {
    std::array<std::uint8_t, kHelloBytes> b{};
    head(b.data(), kHello);
    put16(b.data() + 6, h.version);
    put32(b.data() + 8, h.rate);
    put16(b.data() + 12, h.channels);
    put16(b.data() + 14, h.format);
    return b;
}
inline std::array<std::uint8_t, kReadyBytes> encode(const Ready& r) {
    std::array<std::uint8_t, kReadyBytes> b{};
    head(b.data(), kReady);
    put16(b.data() + 6, r.status);
    put32(b.data() + 8, r.burst_frames);
    put32(b.data() + 12, r.queue_frames);
    return b;
}
inline std::array<std::uint8_t, kRequestBytes> encode(const Request& q) {
    std::array<std::uint8_t, kRequestBytes> b{};
    head(b.data(), kRequest);
    put16(b.data() + 6, 0);
    put32(b.data() + 8, q.frames);
    put32(b.data() + 12, q.fill_frames);
    return b;
}
inline std::array<std::uint8_t, kAudioHeadBytes> encode(const AudioHead& a) {
    std::array<std::uint8_t, kAudioHeadBytes> b{};
    head(b.data(), kAudio);
    put16(b.data() + 6, a.flags);
    put32(b.data() + 8, a.frames);
    put32(b.data() + 12, 0);
    return b;
}

// Decoders: false with `why` for anything the specification does not allow (a malformed message closes the connection).
inline bool decode(const std::uint8_t* b, Hello& h, std::string& why) {
    if (!is(b, kHello)) { why = "not a HELLO (magic or type)"; return false; }
    h.version = get16(b + 6);
    h.rate = get32(b + 8);
    h.channels = get16(b + 12);
    h.format = get16(b + 14);
    for (std::size_t i = 16; i < kHelloBytes; ++i)
        if (b[i]) { why = "HELLO's reserved bytes are not zero"; return false; }
    if (h.version != kVersion) { why = "HELLO version " + std::to_string(h.version) + ", not 1"; return false; }
    return true;
}
inline bool decode(const std::uint8_t* b, Ready& r, std::string& why) {
    if (!is(b, kReady)) { why = "not a READY"; return false; }
    r.status = get16(b + 6);
    r.burst_frames = get32(b + 8);
    r.queue_frames = get32(b + 12);
    return true;
}
inline bool decode(const std::uint8_t* b, Request& q, std::string& why) {
    if (!is(b, kRequest) || get16(b + 6) != 0) { why = "not a REQUEST (magic, type or flags)"; return false; }
    q.frames = get32(b + 8);
    q.fill_frames = get32(b + 12);
    return true;
}
// `asked`: the frames of the REQUEST this AUDIO answers.
inline bool decode(const std::uint8_t* b, std::uint32_t asked, AudioHead& a, std::string& why) {
    if (!is(b, kAudio)) { why = "not an AUDIO (magic or type)"; return false; }
    a.flags = get16(b + 6);
    a.frames = get32(b + 8);
    if (a.flags & ~kFlagEnd) { why = "AUDIO has unknown flag bits"; return false; }
    if (get32(b + 12) != 0) { why = "AUDIO's reserved word is not zero"; return false; }
    if (a.frames > asked) { why = "AUDIO carries " + std::to_string(a.frames) + " frames, the request asked " + std::to_string(asked); return false; }
    if (a.frames == 0 && !(a.flags & kFlagEnd)) { why = "AUDIO with 0 frames and no END"; return false; }
    return true;
}

}  // namespace zf
