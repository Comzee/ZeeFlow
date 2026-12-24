// SPDX-License-Identifier: MIT
// host/sender/src/stream.cpp
// An output's stream over ZeeFlow (zeeflow.hpp).
//
//   start   connect, HELLO, READY on the caller's thread (a refusal is start's result), then the stream thread, which gets its priority
//           and CPU before anything is published and then answers the receiver's requests (zf::run)
//   stop    tells the stream thread, which answers the next request with END; joined
#include <pthread.h>
#include <sched.h>
#include <sys/eventfd.h>
#include <time.h>
#include <unistd.h>

#include <algorithm>
#include <cstdio>
#include <cstring>

#include "zeeflow.hpp"
#include "output.hpp"
#include "sender.hpp"

namespace zf {
namespace {

constexpr int kPriority = 99;            // SCHED_FIFO, the stream thread's
constexpr std::uint16_t kChannels = 2;

std::mutex g_counter_file_m;
std::string g_counter_file;              // set_counter_file

struct ZeeflowTransport final : Transport {
    std::unique_ptr<Stream> stream(zf_output& o) override;
    std::uint64_t now_ns() override;
    void write_counter_file();
    Counters counters;
};

std::uint64_t mono_ns() {
    timespec ts{};
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return static_cast<std::uint64_t>(ts.tv_sec) * 1000000000ull + static_cast<std::uint64_t>(ts.tv_nsec);
}

std::uint64_t ZeeflowTransport::now_ns() { return mono_ns(); }

// The reason of a refusal or of a stream's end, for the engine's log (the result codes say what failed, not why). Never on the audio path.
void tell(const std::string& what, const std::string& why) {
    std::fprintf(stderr, "zf-sender: %s: %s\n", what.c_str(), why.c_str());
}

void ZeeflowTransport::write_counter_file() {
    std::string path, why;
    {
        std::lock_guard<std::mutex> g(g_counter_file_m);
        path = g_counter_file.empty() ? std::string(kCounterFile) : g_counter_file;
    }
    if (!counters.write_file(path, why)) {
        std::int64_t none = 0;
        counters.err_counter_file.compare_exchange_strong(none, 1);
    }
}

std::int32_t reason_of(Exit e) {
    switch (e) {
        case Exit::SourceEnd: return ZF_REASON_SOURCE_END;
        case Exit::BadBlock: return ZF_REASON_BAD_BLOCK;
        case Exit::PeerClosed: return ZF_REASON_RECEIVER_CLOSED;
        case Exit::SendError: return ZF_REASON_SEND_ERROR;
        case Exit::Stopped: case Exit::StoppedNoRequest: return ZF_REASON_LOCAL_STOP;
        case Exit::PeerSilent: case Exit::Malformed: break;
    }
    return ZF_REASON_RECEIVER_LOST;
}

// The calling thread's priority and CPU. The stream is not run without them: false with `why`.
bool thread_setup(const zf_output_options& opt, std::string& why) {
    if (opt.realtime) {
        sched_param sp{};
        sp.sched_priority = kPriority;
        if (const int e = pthread_setschedparam(pthread_self(), SCHED_FIFO, &sp); e != 0) {
            why = "SCHED_FIFO " + std::to_string(kPriority) + " refused: " + std::strerror(e) + " (needs CAP_SYS_NICE or RLIMIT_RTPRIO)";
            return false;
        }
    }
    if (opt.stream_cpu >= 0 && !pin_to(opt.stream_cpu)) {
        why = "the pin to CPU " + std::to_string(opt.stream_cpu) + " was refused";
        return false;
    }
    return true;
}

// The engine's pull callback as the source of run(). A request of n frames is one pull with a hint of n frames (the engine returns exactly
// the hint). A larger block is kept for the next request: it stays valid until the next pull is entered.
// A DSD stream begins and ends in DSD silence, which gives the DAC time to change over and is where it stops. The DoP markers are written here, on
// everything that goes out, so nothing the engine does (silence of its own, a dropped block, the next track) can break their order.
class PullSource final : public Source {
public:
    PullSource(zf_output& o, const std::atomic<bool>& draining) : o_(o), draining_(draining), dsd_(o.format != ZF_FORMAT_PCM_S32), lead_(dsd_ ? o.rate / 10 : 0), quiet_(lead_), first_(o.st.pulled_frames()) {}
    void asked(std::uint32_t queued) override {
        const std::uint64_t before = lead_ + queued;     // not the engine's, or not heard yet
        o_.st.set_heard(first_ + (sent_ > before ? sent_ - before : 0), mono_ns(), o_.rate);
    }
    std::size_t fill(std::uint8_t* dst, std::size_t frames, bool& end, bool& bad) override {
        std::size_t got = 0;
        while (got < frames) {
            if (quiet_ > 0) {
                const std::size_t n = std::min(quiet_, frames - got);
                zf_fill_silence(o_.format, dst + got * ZF_FRAME_BYTES, n);
                quiet_ -= n;
                got += n;
                continue;
            }
            if (over_) break;
            if (pos_ >= block_.bytes) {
                const std::size_t hint = std::min<std::size_t>((frames - got) * ZF_FRAME_BYTES, ZF_MAX_BLOCK_BYTES);
                const Pulled p = pull(o_, hint, block_, mono_ns);
                over_ = p == Pulled::End;
                bad = p == Pulled::Bad;
                if (bad) break;
                if (over_) {
                    quiet_ = tail();
                    continue;
                }
                pos_ = 0;
            }
            const std::size_t n = std::min(frames - got, (block_.bytes - pos_) / ZF_FRAME_BYTES);
            std::memcpy(dst + got * ZF_FRAME_BYTES, static_cast<const std::uint8_t*>(block_.data) + pos_, n * ZF_FRAME_BYTES);
            pos_ += n * ZF_FRAME_BYTES;
            got += n;
        }
        end = over_ && quiet_ == 0;
        mark(dst, got);
        sent_ += got;
        return got;
    }
    std::size_t farewell(std::uint8_t* dst, std::size_t frames) override {
        const std::size_t n = std::min(frames, tail());
        zf_fill_silence(o_.format, dst, n);
        mark(dst, n);
        return n;
    }
    bool draining() const override { return draining_.load(std::memory_order_acquire); }

private:
    std::size_t tail() const { return dsd_ ? o_.rate / 50 : 0; }
    void mark(std::uint8_t* p, std::size_t frames) {
        if (o_.format != ZF_FORMAT_DOP) return;
        for (std::size_t i = 0; i < frames; i++, p += ZF_FRAME_BYTES) {
            p[3] = p[7] = marker_;
            marker_ = static_cast<std::uint8_t>(~marker_);
        }
    }

    zf_output& o_;
    const std::atomic<bool>& draining_;
    const bool dsd_;
    const std::size_t lead_;                 // frames of silence before the engine's first
    std::size_t quiet_;                      // frames of silence to send before anything else
    bool over_ = false;                      // the engine has ended the stream
    std::uint8_t marker_ = kDopMarker;       // the next frame's
    const std::uint64_t first_;              // frames pulled in the output's streams before this one
    std::uint64_t sent_ = 0;                 // frames sent in this one
    zf_block block_{nullptr, 0};
    std::size_t pos_ = 0;
};

class ZeeflowStream final : public Stream {
public:
    ZeeflowStream(ZeeflowTransport& t, zf_output& o) : t_(t), o_(o) {}
    zf_result start() override;
    void stop() override;

private:
    enum Setup { kSettingUp, kReady, kRefused };
    enum Gate { kShut, kRun, kReturn };
    void main();
    void close_fds();

    ZeeflowTransport& t_;
    zf_output& o_;
    std::thread thread_;
    std::atomic<int> setup_{kSettingUp};     // the stream thread's: does it have its priority and CPU
    std::string setup_why_;                  // written before setup_ turns kRefused
    std::atomic<int> gate_{kShut};           // start's: the thread waits until STARTED and CONNECTED are published
    std::atomic<bool> draining_{false};      // a stop: no new block is pulled, the next request is answered with END
    int fd_ = -1;                            // the connection: made by start, closed by the stream thread at the stream's end
    int wake_ = -1;                          // an eventfd a stop writes, so the wait for the next request sees it
    std::uint32_t max_frames_ = 0;           // the largest request answered
    std::vector<std::uint8_t> buf_;          // one AUDIO message
};

void ZeeflowStream::close_fds() {
    if (fd_ >= 0) ::close(fd_);
    if (wake_ >= 0) ::close(wake_);
    fd_ = wake_ = -1;
}

void ZeeflowStream::main() {
    const bool ok = thread_setup(o_.opt, setup_why_);
    setup_.store(ok ? kReady : kRefused, std::memory_order_release);
    setup_.notify_all();
    if (!ok) return;
    gate_.wait(kShut, std::memory_order_acquire);
    if (gate_.load(std::memory_order_acquire) != kRun) return;

    PullSource src(o_, draining_);
    std::string why;
    const Exit e = run(fd_, wake_, ZF_FRAME_BYTES, max_frames_, buf_.data(), src, t_.counters, why);
    ::close(fd_);   // after END the receiver plays out what it has; after anything else it stops at once (protocol/zeeflow-v1.md "How a stream ends")
    fd_ = -1;
    const bool stopped = draining_.load(std::memory_order_acquire);
    try {
        tell(o_.address, std::string("stream ended (") + exit_name(e) + (why.empty() ? "" : ": " + why) + "); " + t_.counters.line());
        t_.write_counter_file();
    } catch (...) {
    }
    ended(o_, stopped, reason_of(e));
}

zf_result ZeeflowStream::start() {
    Ready ready;
    std::string why;
    fd_ = open_stream(o_.endpoint, o_.rate, kChannels, o_.format == ZF_FORMAT_DSD_U32 ? kFormatDsd : kFormatS32, t_.counters, ready, why);
    t_.write_counter_file();
    if (fd_ < 0) {
        tell("start " + o_.address, why);
        return ready.status == kStatusUnsupported ? ZF_E_FORMAT : ZF_E_CONNECT;
    }
    // From here on a failure closes the connection without END: the receiver stops at once and listens again.
    struct Undo {
        ZeeflowStream* s;
        ~Undo() {
            if (!s) return;
            if (s->thread_.joinable()) {
                s->gate_.store(kReturn, std::memory_order_release);
                s->gate_.notify_all();
                s->thread_.join();
            }
            s->close_fds();
        }
    } undo{this};
    wake_ = ::eventfd(0, EFD_CLOEXEC | EFD_NONBLOCK);
    if (wake_ < 0) return ZF_E_NOMEM;
    // READY's burst_frames was checked to be rate / 10: the specification's most per request is 3 x that
    max_frames_ = std::min(o_.rate / 10 * kMaxBurstsPerRequest, ZF_MAX_BLOCK_BYTES / ZF_FRAME_BYTES);
    buf_.assign(kAudioHeaderBytes + std::size_t{max_frames_} * ZF_FRAME_BYTES, 0);
    setup_.store(kSettingUp);
    gate_.store(kShut);
    draining_.store(false);
    thread_ = std::thread(&ZeeflowStream::main, this);
    setup_.wait(kSettingUp, std::memory_order_acquire);
    if (setup_.load(std::memory_order_acquire) != kReady) {
        tell("start " + o_.address, setup_why_);
        return ZF_E_CONNECT;
    }
    started(o_);
    undo.s = nullptr;
    gate_.store(kRun, std::memory_order_release);
    gate_.notify_all();
    return ZF_OK;
}

// Every wait of the stream thread is bounded (2 s), so the join is too.
void ZeeflowStream::stop() {
    draining_.store(true, std::memory_order_release);
    const std::uint64_t one = 1;
    (void)!::write(wake_, &one, sizeof one);
    thread_.join();
    close_fds();
}

std::unique_ptr<Stream> ZeeflowTransport::stream(zf_output& o) { return std::make_unique<ZeeflowStream>(*this, o); }

}  // namespace

std::unique_ptr<Transport> make_transport() { return std::make_unique<ZeeflowTransport>(); }

const Counters& counters_of(const zf_sender* sender) { return static_cast<const ZeeflowTransport&>(*sender->transport).counters; }
void set_counter_file(std::string path) {
    std::lock_guard<std::mutex> g(g_counter_file_m);
    g_counter_file = std::move(path);
}

}  // namespace zf
