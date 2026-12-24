// SPDX-License-Identifier: MIT
// host/sender/src/zeeflow.hpp
// ZeeFlow v1, the sender's side of the wire (protocol/zeeflow-v1.md): connect, HELLO, READY, then one AUDIO per REQUEST, pulled from the engine when
// the request arrives. The receiver's requests are the stream's clock: nothing here paces the stream but the kernel, by the socket's
// SO_MAX_PACING_RATE. stream.cpp runs it as an output's stream.
#pragma once
#include <cstddef>
#include <cstdint>
#include <string>

#include "counters.hpp"
#include "endpoint.hpp"

namespace zf {

// ---- the wire: little-endian, every message begins with the magic and a u16 type
inline constexpr std::uint8_t kMagic[4] = {'Z', 'F', 'L', '1'};
enum : std::uint16_t { kHello = 1, kReady = 2, kRequest = 3, kAudio = 4 };
enum : std::uint16_t { kStatusOk = 0, kStatusBusy = 1, kStatusUnsupported = 2, kStatusDevice = 3 };
inline constexpr std::uint16_t kVersion = 1;
inline constexpr std::uint16_t kFormatS32 = 1;   // S32_LE, the engine's words as they are; DoP too
inline constexpr std::uint16_t kFormatDsd = 2;   // 32 DSD bits for each channel, bytes in the order of time, the first bit highest
inline constexpr std::uint16_t kFlagEnd = 1;     // AUDIO flags bit 0
inline constexpr std::size_t kHelloBytes = 32, kReadyBytes = 16, kRequestBytes = 16, kAudioHeaderBytes = 16;
inline constexpr std::uint32_t kMaxBurstsPerRequest = 3;   // a REQUEST asks for at most 3 x burst_frames

// ---- the sender's numbers (the specification's)
inline constexpr int kTimeoutMs = 2000;                    // connect, READY, a REQUEST, a send: the peer is gone after 2 s
inline constexpr int kSendBufferBytes = 2 << 20;           // at least 2 MiB
inline constexpr int kKeepIdleS = 5, kKeepIntervalS = 1, kKeepCount = 3;
inline constexpr int kBusyRetryMs = 2000, kBusyPauseMs = 100;   // a BUSY receiver (still playing out our last END) is asked again for 2 s
inline constexpr int kDrainMs = 1000;                      // a stop waits this long for the request it answers with END

// The messages, byte for byte.
void put_hello(std::uint8_t out[kHelloBytes], std::uint32_t rate, std::uint16_t channels, std::uint16_t format);
void put_audio_header(std::uint8_t out[kAudioHeaderBytes], std::uint32_t frames, bool end);
// READY: a status 0 must carry burst_frames = the HELLO's rate / 10 (100 ms, the specification's), else it is malformed.
struct Ready { std::uint16_t status = 0; std::uint32_t burst_frames = 0, queue_frames = 0; };
bool parse_ready(const std::uint8_t in[kReadyBytes], std::uint32_t rate, Ready& r, std::string& why);
struct Request { std::uint32_t frames = 0, fill_frames = 0; };
bool parse_request(const std::uint8_t in[kRequestBytes], Request& r, std::string& why);

// Connects (non-blocking, kTimeoutMs), sets the specification's socket options, sends HELLO and reads READY; a BUSY answer is asked again
// until kBusyRetryMs have passed. Returns the connected socket with `ready` (status 0) or -1 with `ready.status` (the last READY's
// status, or 0xffff when none came: refused, unreachable, silent, malformed) and `why`.
int open_stream(const Endpoint& to, std::uint32_t rate, std::uint16_t channels, std::uint16_t format, Counters& c, Ready& ready, std::string& why);

// The engine's side of a stream, on the stream thread: `fill` writes up to `frames` frames at `dst` from the engine's pull callback and
// returns how many it wrote (fewer only at the source's end: `end`, or a bad block: `bad`); `draining` is a stop that asked for the end.
class Source {
public:
    virtual ~Source() = default;
    virtual void asked(std::uint32_t queued) = 0;   // a REQUEST came: so many frames of this stream wait in the receiver's queue
    virtual std::size_t fill(std::uint8_t* dst, std::size_t frames, bool& end, bool& bad) = 0;
    virtual bool draining() const = 0;
    // What goes out with END at a stop: up to `frames` frames of DSD silence at `dst`; nothing for PCM.
    virtual std::size_t farewell(std::uint8_t* dst, std::size_t frames) = 0;
};

enum class Exit { SourceEnd, Stopped, StoppedNoRequest, PeerClosed, PeerSilent, Malformed, SendError, BadBlock };
const char* exit_name(Exit e);

// After the last AUDIO (END): the write side half-closed, then every byte the receiver still sends (REQUESTs it queued before it read
// END) read and dropped until it closes, at most kDrainMs. A close with unread input would reset the connection and could cut the
// AUDIO still in the send queue.
void finish_after_end(int fd);

// The pull loop: waits for a REQUEST (kTimeoutMs, or the wake descriptor `wake_fd` that a stop writes), fills one AUDIO from `src`
// into `buf` (kAudioHeaderBytes + max_frames * frame_bytes) and sends it, until the stream ends. A stop is answered at the next
// REQUEST with AUDIO END (0 frames of PCM, a little silence of DSD); a source end with AUDIO END of what it had; either is followed by finish_after_end. Never sends
// AUDIO without a REQUEST. Does not close `fd`.
Exit run(int fd, int wake_fd, std::size_t frame_bytes, std::uint32_t max_frames, std::uint8_t* buf, Source& src, Counters& c,
         std::string& why);

}  // namespace zf
