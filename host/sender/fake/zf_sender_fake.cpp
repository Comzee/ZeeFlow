// SPDX-License-Identifier: MIT
// host/sender/fake/zf_sender_fake.cpp: zf::Transport as a clock, a queue and a record (zf_sender_fake.h).
#include "zf_sender_fake.h"

#include <algorithm>
#include <chrono>
#include <deque>
#include <set>

#include "../src/output.hpp"

// The counting allocator (alloc_count.c), when a test program links it: what the engine's callbacks do is counted apart.
extern "C" void zf_alloc_count_rt_thread(int on) __attribute__((weak));

namespace zf {
namespace {

using Lock = std::unique_lock<std::mutex>;
using Steady = std::chrono::steady_clock;

struct FakeStream;

struct Record {
    std::uint64_t blocks = 0, bytes = 0;
    std::vector<std::uint8_t> captured;
    FakeStream* running = nullptr;
};

struct FakeTransport final : Transport {
    explicit FakeTransport(const zf_fake_options& o) : opt(o) {
        if (opt.burst_ms == 0) opt.burst_ms = 100;
        if (opt.queue_ms == 0) opt.queue_ms = 400;
    }
    std::unique_ptr<Stream> stream(zf_output& o) override;
    void called(const char* name, const zf_output* o, const char* endpoint, zf_result r) override {
        std::lock_guard<std::mutex> g(m);
        zf_fake_call c{name, o ? o->serial : 0, r, o ? o->rate : 0, o ? o->format : zf_format{ZF_FORMAT_PCM_S32}, {}};
        std::string(endpoint ? endpoint : "").copy(c.endpoint, sizeof c.endpoint - 1);
        calls.push_back(c);
    }
    std::uint64_t now_ns() override {
        std::lock_guard<std::mutex> g(m);
        return now_locked();
    }
    std::uint64_t now_locked() const {
        return opt.manual_clock ? manual_now : static_cast<std::uint64_t>(std::chrono::nanoseconds(Steady::now() - epoch).count());
    }

    zf_fake_options opt;
    std::mutex m;                      // everything below; never held while a callback runs
    std::condition_variable cv;
    std::uint64_t manual_now = 0;
    const Steady::time_point epoch = Steady::now();
    std::deque<Record> records;        // by serial - 1
    std::vector<zf_fake_call> calls;
    std::set<std::uint32_t> refused;
    std::uint32_t refuse_connects = 0, fail_opens = 0;
};

struct FakeStream final : Stream {
    FakeStream(FakeTransport& t, zf_output& o) : t_(t), o_(o), user_(o.cb) {
        o.cb.pull = [](void* self, std::size_t hint, zf_block* b) {
            const Mark mark;
            const zf_callbacks& cb = static_cast<FakeStream*>(self)->user_;
            return cb.pull(cb.user, hint, b);
        };
        if (user_.event)
            o.cb.event = [](void* self, const zf_event* ev) {
                const Mark mark;
                const zf_callbacks& cb = static_cast<FakeStream*>(self)->user_;
                cb.event(cb.user, ev);
            };
        o.cb.user = this;
    }

    zf_result start() override {
        Lock l(t_.m);
        if (t_.refuse_connects > 0) { t_.refuse_connects--; return ZF_E_CONNECT; }
        if (t_.refused.count(o_.rate)) return ZF_E_FORMAT;
        stop_ = idle_ = done_ = false;
        drop_ = ZF_REASON_NONE;
        asked_ = 0;
        t0_ = t_.now_locked();
        thread_ = std::thread(&FakeStream::main, this);   // waits for the lock
        started(o_);
        record().running = this;
        return ZF_OK;
    }
    void stop() override {
        {
            Lock l(t_.m);
            stop_ = true;
            wake();
        }
        thread_.join();
    }

    // Under the lock: the stream looks at the clock and the script again.
    void wake() {
        idle_ = false;
        t_.cv.notify_all();
    }
    bool settled() const { return idle_ || done_; }

    std::int32_t drop_ = ZF_REASON_NONE;

private:
    struct Mark {   // the engine's callback runs
        Mark() { if (zf_alloc_count_rt_thread) zf_alloc_count_rt_thread(1); }
        ~Mark() { if (zf_alloc_count_rt_thread) zf_alloc_count_rt_thread(0); }
    };
    Record& record() { return t_.records[o_.serial - 1]; }

    void main() {
        Lock l(t_.m);
        const std::uint64_t burst = std::max<std::uint64_t>(1, std::uint64_t{o_.rate} * t_.opt.burst_ms / 1000);
        const std::uint64_t queue = std::max<std::uint64_t>(burst, std::uint64_t{o_.rate} * t_.opt.queue_ms / 1000);
        const std::uint64_t first = o_.st.pulled_frames();
        for (;;) {
            if (stop_ || drop_ != ZF_REASON_NONE) return end(stop_, drop_);
            const std::uint64_t now = t_.now_locked() - t0_;
            const auto played = static_cast<std::uint64_t>(static_cast<unsigned __int128>(now) * o_.rate / 1000000000u);
            if (asked_ + burst > played + queue) {   // the next burst does not fit yet
                idle_ = true;
                t_.cv.notify_all();
                const auto woken = [&] { return !idle_; };
                if (t_.opt.manual_clock) {
                    t_.cv.wait(l, woken);
                } else {
                    const auto due = static_cast<unsigned __int128>(asked_ + burst - queue) * 1000000000u / o_.rate + 1;
                    t_.cv.wait_until(l, t_.epoch + std::chrono::nanoseconds(t0_ + static_cast<std::uint64_t>(due)), woken);
                    idle_ = false;
                }
                continue;
            }
            o_.st.set_heard(first + std::min(asked_, played), t0_ + now, o_.rate);
            l.unlock();
            zf_block b;
            const Pulled p = pull(o_, burst * ZF_FRAME_BYTES, b, [&] {
                Lock c(t_.m);
                return t_.now_locked();
            });
            l.lock();
            if (p != Pulled::Block) return end(false, p == Pulled::End ? ZF_REASON_SOURCE_END : ZF_REASON_BAD_BLOCK);
            asked_ += b.bytes / ZF_FRAME_BYTES;
            Record& r = record();
            r.blocks++;
            r.bytes += b.bytes;
            const std::size_t keep = std::min<std::size_t>(b.bytes, t_.opt.capture_bytes - r.captured.size());
            const auto* data = static_cast<const std::uint8_t*>(b.data);
            r.captured.insert(r.captured.end(), data, data + keep);
        }
    }
    void end(bool stopped, std::int32_t reason) {
        ended(o_, stopped, reason);
        record().running = nullptr;
        done_ = true;
        t_.cv.notify_all();
    }

    FakeTransport& t_;
    zf_output& o_;
    const zf_callbacks user_;          // the engine's, behind the marking ones
    std::thread thread_;
    bool stop_ = false, idle_ = false, done_ = false;
    std::uint64_t t0_ = 0, asked_ = 0;
};

std::unique_ptr<Stream> FakeTransport::stream(zf_output& o) {
    std::lock_guard<std::mutex> g(m);
    if (fail_opens > 0) { fail_opens--; throw std::bad_alloc(); }
    if (records.size() < o.serial) records.resize(o.serial);
    return std::make_unique<FakeStream>(*this, o);
}

FakeTransport* of(zf_sender* s) { return s ? static_cast<FakeTransport*>(s->transport.get()) : nullptr; }

// A script call: refused from inside a callback; else `f` under the lock.
template <class F>
zf_result script(zf_sender* s, F f) {
    if (t_callback_depth > 0) return ZF_E_THREAD;
    if (!s) return ZF_E_ARG;
    FakeTransport& t = *of(s);
    Lock l(t.m);
    return f(t, l);
}

template <class F>
zf_result recorded(zf_sender* s, std::uint32_t serial, F f) {
    if (!s) return ZF_E_ARG;
    FakeTransport& t = *of(s);
    Lock l(t.m);
    if (serial == 0 || serial > t.records.size()) return ZF_E_ARG;
    f(t.records[serial - 1]);
    return ZF_OK;
}

}  // namespace

std::unique_ptr<Transport> make_transport() { return std::make_unique<FakeTransport>(zf_fake_options{sizeof(zf_fake_options), 0, 0, 0, 0}); }

}  // namespace zf

using namespace zf;

extern "C" {

zf_result zf_fake_sender_create(const zf_fake_options* options, zf_sender** out) {
    if (!options || options->struct_size != sizeof *options) return ZF_E_ARG;
    return create(std::make_unique<FakeTransport>(*options), out);
}

uint32_t zf_fake_output_serial(const zf_output* o) { return o ? o->serial : 0; }

zf_result zf_fake_advance(zf_sender* s, uint64_t ns) {
    return script(s, [&](FakeTransport& t, Lock& l) -> zf_result {
        if (!t.opt.manual_clock) return ZF_E_STATE;
        t.manual_now += ns;
        for (Record& r : t.records) if (r.running) r.running->wake();
        t.cv.wait(l, [&] { return std::all_of(t.records.begin(), t.records.end(), [](const Record& r) { return !r.running || r.running->settled(); }); });
        return ZF_OK;
    });
}

zf_result zf_fake_jump(zf_sender* s, uint64_t ns) {
    if (!s || !of(s)->opt.manual_clock) return ZF_E_ARG;
    Lock l(of(s)->m);
    of(s)->manual_now += ns;
    return ZF_OK;
}

zf_result zf_fake_refuse_rate(zf_sender* s, uint32_t rate_hz) {
    return script(s, [&](FakeTransport& t, Lock&) -> zf_result {
        if (rate_hz == 0) t.refused.clear(); else t.refused.insert(rate_hz);
        return ZF_OK;
    });
}

zf_result zf_fake_refuse_connects(zf_sender* s, uint32_t n) {
    return script(s, [&](FakeTransport& t, Lock&) -> zf_result { t.refuse_connects = n; return ZF_OK; });
}

zf_result zf_fake_fail_opens(zf_sender* s, uint32_t n) {
    return script(s, [&](FakeTransport& t, Lock&) -> zf_result { t.fail_opens = n; return ZF_OK; });
}

zf_result zf_fake_drop(zf_sender* s, uint32_t serial, int32_t reason) {
    return script(s, [&](FakeTransport& t, Lock& l) -> zf_result {
        if (reason == ZF_REASON_NONE || serial == 0 || serial > t.records.size()) return ZF_E_ARG;
        FakeStream* running = t.records[serial - 1].running;
        if (!running) return ZF_E_STATE;
        running->drop_ = reason;
        running->wake();
        t.cv.wait(l, [&] { return t.records[serial - 1].running != running; });
        return ZF_OK;
    });
}

size_t zf_fake_call_count(zf_sender* s) {
    Lock l(of(s)->m);
    return of(s)->calls.size();
}

zf_result zf_fake_call_get(zf_sender* s, size_t index, zf_fake_call* out) {
    if (!s || !out) return ZF_E_ARG;
    Lock l(of(s)->m);
    if (index >= of(s)->calls.size()) return ZF_E_ARG;
    *out = of(s)->calls[index];
    return ZF_OK;
}

zf_result zf_fake_blocks(zf_sender* s, uint32_t serial, uint64_t* blocks, uint64_t* bytes) {
    if (!blocks || !bytes) return ZF_E_ARG;
    return recorded(s, serial, [&](const Record& r) { *blocks = r.blocks; *bytes = r.bytes; });
}

zf_result zf_fake_stream_bytes(zf_sender* s, uint32_t serial, uint8_t* out, size_t capacity, size_t* copied) {
    if (!copied || (capacity > 0 && !out)) return ZF_E_ARG;
    return recorded(s, serial, [&](const Record& r) {
        *copied = std::min(capacity, r.captured.size());
        std::copy_n(r.captured.begin(), *copied, out);
    });
}

}  // extern "C"
