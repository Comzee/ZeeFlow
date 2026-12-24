// SPDX-License-Identifier: MIT
// host/sender/src/api.cpp
// The C interface of zf_sender.h: the handles and their rules, the status, the events. What carries a stream is behind zf::Stream.
#include <pthread.h>
#include <sched.h>

#include <algorithm>
#include <cstdio>
#include <cstring>
#include <new>
#include <system_error>

#include "output.hpp"

namespace zf {

bool pin_to(int cpu) {
    if (cpu < 0 || cpu >= CPU_SETSIZE) return false;
    cpu_set_t set;
    CPU_ZERO(&set);
    CPU_SET(cpu, &set);
    return pthread_setaffinity_np(pthread_self(), sizeof set, &set) == 0;
}

// ---------------------------------------------------------------- the events

void Events::start(zf_output* o) {
    o_ = o;
    thread_ = std::thread(&Events::main, this);
}

void Events::push(std::uint32_t kind, std::int32_t reason) {
    std::lock_guard<std::mutex> g(m_);
    if (kind == ZF_EVENT_UNDERRUN) {
        if (underrun_waiting_) return;   // the one waiting stands for this one too
        q_.push_back(zf_event{kind, reason, 0});
        underrun_waiting_ = true;
    } else {
        std::uint64_t& count = kind == ZF_EVENT_CONNECTED ? connected_ : disconnected_;
        if (kind == ZF_EVENT_DISCONNECTED) ++count;   // also when there is no memory for the event: the status has counted this stream's end
        q_.push_back(zf_event{kind, reason, kind == ZF_EVENT_DISCONNECTED ? count : count + 1});
        if (kind == ZF_EVENT_CONNECTED) ++count;      // a start without its event is taken back (started())
    }
    cv_.notify_all();
}

void Events::wait_delivered() {
    std::unique_lock<std::mutex> g(m_);
    cv_.wait(g, [&] { return q_.empty() && !delivering_; });
}

void Events::quit() {
    {
        std::lock_guard<std::mutex> g(m_);
        quit_ = true;
        cv_.notify_all();
    }
    thread_.join();
}

void Events::main() {
    if (o_->opt.event_cpu >= 0) pin_to(o_->opt.event_cpu);
    std::unique_lock<std::mutex> g(m_);
    for (;;) {
        cv_.wait(g, [&] { return quit_ || !q_.empty(); });
        if (q_.empty()) return;
        zf_event ev = q_.front();
        q_.pop_front();
        if (ev.kind == ZF_EVENT_UNDERRUN) {
            underrun_waiting_ = false;
            ev.count = o_->st.underruns.load(std::memory_order_relaxed);
        }
        delivering_ = true;
        g.unlock();
        if (o_->cb.event) {
            InCallback in;
            o_->cb.event(o_->cb.user, &ev);
        }
        g.lock();
        delivering_ = false;
        cv_.notify_all();
    }
}

// ---------------------------------------------------------------- what a stream tells its output

void started(zf_output& o) {
    o.st.write([](Status& st) {
        st.state.store(ZF_STATE_STARTED, std::memory_order_relaxed);
        st.connects.fetch_add(1, std::memory_order_relaxed);
    });
    try {
        o.events.push(ZF_EVENT_CONNECTED, ZF_REASON_NONE);
    } catch (...) {
        o.st.write([](Status& st) {
            st.state.store(ZF_STATE_CONFIGURED, std::memory_order_relaxed);
            st.connects.fetch_sub(1, std::memory_order_relaxed);
        });
        throw;
    }
}

void ended(zf_output& o, bool stopped, std::int32_t reason) {
    if (stopped) reason = ZF_REASON_LOCAL_STOP;
    o.st.write([&](Status& st) {
        if (!stopped) st.state.store(ZF_STATE_LOST, std::memory_order_relaxed);
        st.last_reason.store(reason, std::memory_order_relaxed);
        st.disconnects.fetch_add(1, std::memory_order_relaxed);
    });
    try {
        o.events.push(ZF_EVENT_DISCONNECTED, reason);
    } catch (...) {   // no memory for the event: the status holds the reason
    }
}

Pulled pulled(zf_output& o, int returned, const zf_block& b, std::uint64_t took_ns) {
    if (returned == ZF_PULL_END) return Pulled::End;
    if (returned != ZF_PULL_BLOCK || !b.data || b.bytes == 0 || b.bytes % ZF_FRAME_BYTES != 0 || b.bytes > ZF_MAX_BLOCK_BYTES) return Pulled::Bad;
    const bool late = static_cast<unsigned __int128>(took_ns) * o.rate > static_cast<unsigned __int128>(b.bytes / ZF_FRAME_BYTES) * 1000000000ull;
    o.st.write([&](Status& s) {
        s.blocks.fetch_add(1, std::memory_order_relaxed);
        s.bytes.fetch_add(b.bytes, std::memory_order_relaxed);
        if (late) s.underruns.fetch_add(1, std::memory_order_relaxed);
    });
    if (late) o.events.push(ZF_EVENT_UNDERRUN, ZF_REASON_NONE);
    return Pulled::Block;
}

zf_result create(std::unique_ptr<Transport> t, zf_sender** out) {
    if (t_callback_depth > 0) return ZF_E_THREAD;
    if (!out) return ZF_E_ARG;
    *out = nullptr;
    try {
        auto s = std::make_unique<zf_sender>();
        s->transport = std::move(t);
        *out = s.release();
        return ZF_OK;
    } catch (const std::bad_alloc&) {
        return ZF_E_NOMEM;
    }
}

}  // namespace zf

// ---------------------------------------------------------------- the C interface

namespace {

bool rate_we_send(zf_format format, std::uint32_t rate) {
    std::uint32_t lo = 1, hi = 16;                       // times 44100 or 48000
    switch (format) {
        case ZF_FORMAT_PCM_S32: break;
        case ZF_FORMAT_DSD_U32: lo = 2, hi = 32; break;  // DSD64 to DSD1024, 32 bits a frame
        case ZF_FORMAT_DOP: lo = 4; break;               // DSD64 to DSD256, 16 bits a frame
        default: return false;
    }
    for (std::uint32_t base : {44100u, 48000u})
        for (std::uint32_t m = lo; m <= hi; m *= 2)
            if (rate == base * m) return true;
    return false;
}

// No exception leaves the library.
template <class F>
zf_result guarded(F f) {
    try {
        return f();
    } catch (const std::bad_alloc&) {
        return ZF_E_NOMEM;
    } catch (const std::system_error&) {   // a thread that could not be made
        return ZF_E_NOMEM;
    } catch (...) {
        return ZF_E_INTERNAL;
    }
}

// Every control call on a handle: refused from inside a callback or beside another one.
template <class F>
zf_result control(zf_sender* s, F f) {
    if (zf::t_callback_depth > 0) return ZF_E_THREAD;
    if (!s) return ZF_E_ARG;
    std::unique_lock<std::mutex> ctl(s->ctl, std::try_to_lock);
    return ctl.owns_lock() ? guarded(f) : ZF_E_THREAD;
}

template <class F>
zf_result control(zf_output* o, const char* name, F f) {
    return control(o ? o->s : nullptr, [&] {
        const zf_result r = guarded(f);
        o->s->transport->called(name, o, o->address.c_str(), r);
        return r;
    });
}

bool streaming(const zf_output* o) {
    const std::uint32_t state = o->st.state.load();
    return state == ZF_STATE_STARTED || state == ZF_STATE_LOST;
}

// STARTED or LOST -> CONFIGURED, every event of the stream delivered
void stop(zf_output* o) {
    if (!streaming(o)) return;
    o->stream->stop();
    o->events.wait_delivered();
    o->st.set_state(ZF_STATE_CONFIGURED);
}

}  // namespace

extern "C" {

uint32_t zf_api_version(void) { return ZF_SENDER_API_VERSION; }

const char* zf_result_name(int code) {
    switch (code) {
        case ZF_OK: return "ok";
        case ZF_E_ARG: return "arg";
        case ZF_E_STATE: return "state";
        case ZF_E_THREAD: return "thread";
        case ZF_E_FORMAT: return "format";
        case ZF_E_CONNECT: return "connect";
        case ZF_E_NOMEM: return "nomem";
        case ZF_E_INTERNAL: return "internal";
        default: return "unknown";
    }
}

void zf_fill_silence(zf_format format, void* dst, size_t frames) {
    auto* p = static_cast<std::uint8_t*>(dst);
    if (format == ZF_FORMAT_DOP) {
        for (std::size_t i = 0; i < frames * 2; i++, p += 4) p[0] = 0, p[1] = p[2] = zf::kDsdSilence, p[3] = zf::kDopMarker;
    } else {
        std::memset(p, format == ZF_FORMAT_DSD_U32 ? zf::kDsdSilence : 0, frames * ZF_FRAME_BYTES);
    }
}

void zf_pack_dsd(zf_format format, const uint8_t* left, const uint8_t* right, void* dst, size_t frames) {
    auto* p = static_cast<std::uint8_t*>(dst);
    if (format == ZF_FORMAT_DSD_U32) {
        for (std::size_t i = 0; i < frames; i++, p += 8, left += 4, right += 4) std::memcpy(p, left, 4), std::memcpy(p + 4, right, 4);
    } else if (format == ZF_FORMAT_DOP) {   // a little-endian word: the marker on top, then the earlier byte, then the later one
        for (std::size_t i = 0; i < frames; i++, left += 2, right += 2)
            for (const std::uint8_t* c : {left, right}) *p++ = 0, *p++ = c[1], *p++ = c[0], *p++ = zf::kDopMarker;
    }
}

zf_result zf_sender_create(zf_sender** out) {
    return guarded([&] { return zf::create(zf::make_transport(), out); });
}

zf_result zf_sender_destroy(zf_sender* s) {
    const zf_result r = control(s, [&]() -> zf_result { return s->open.empty() ? ZF_OK : ZF_E_STATE; });
    if (r == ZF_OK) delete s;
    return r;
}

zf_result zf_output_open(zf_sender* s, const char* endpoint, const zf_output_options* options, const zf_callbacks* callbacks, zf_output** out) {
    if (out) *out = nullptr;
    return control(s, [&] {
        std::unique_ptr<zf_output> o;
        const zf_result r = guarded([&]() -> zf_result {
            if (!endpoint || !options || !callbacks || !out) return ZF_E_ARG;
            if (options->struct_size != sizeof *options || callbacks->struct_size != sizeof *callbacks) return ZF_E_ARG;
            if (options->realtime > 1 || callbacks->reserved != 0 || !callbacks->pull) return ZF_E_ARG;
            zf::Endpoint to;
            if (!zf::parse_endpoint(endpoint, to)) {
                std::fprintf(stderr, "zf-sender: open %s: not zeeflow:<IPv4>:<port>[?pace=<bytes/s>]\n", endpoint);
                return ZF_E_ARG;
            }
            if (std::find(s->open.begin(), s->open.end(), endpoint) != s->open.end()) return ZF_E_STATE;
            auto made = std::make_unique<zf_output>();
            made->s = s;
            made->serial = s->opened + 1;
            made->address = endpoint;
            made->endpoint = to;
            made->opt = *options;
            made->cb = *callbacks;
            made->stream = s->transport->stream(*made);
            s->open.reserve(s->open.size() + 1);
            std::string address = made->address;
            made->events.start(made.get());
            s->open.push_back(std::move(address));   // reserved: does not throw
            s->opened++;
            o = std::move(made);
            return ZF_OK;
        });
        s->transport->called("open", o.get(), endpoint, r);
        if (out) *out = o.release();
        return r;
    });
}

zf_result zf_output_set_format(zf_output* o, zf_format format, uint32_t rate_hz) {
    return control(o, "set_format", [&]() -> zf_result {
        if (streaming(o)) return ZF_E_STATE;
        if (!rate_we_send(format, rate_hz)) return ZF_E_FORMAT;
        o->format = format;
        o->rate = rate_hz;
        o->st.set_state(ZF_STATE_CONFIGURED);
        return ZF_OK;
    });
}

zf_result zf_output_start(zf_output* o) {
    return control(o, "start", [&]() -> zf_result { return o->st.state.load() == ZF_STATE_CONFIGURED ? o->stream->start() : ZF_E_STATE; });
}

zf_result zf_output_stop(zf_output* o) {
    return control(o, "stop", [&]() -> zf_result {
        stop(o);
        return ZF_OK;
    });
}

zf_result zf_output_close(zf_output* o) {
    const zf_result r = control(o, "close", [&]() -> zf_result {
        stop(o);
        o->events.quit();
        auto& open = o->s->open;
        open.erase(std::find(open.begin(), open.end(), o->address));
        return ZF_OK;
    });
    if (r == ZF_OK) delete o;
    return r;
}

zf_result zf_output_get_status(const zf_output* o, zf_output_status* status) {
    if (!o || !status) return ZF_E_ARG;
    *status = o->st.read([o] { return o->s->transport->now_ns(); });
    return ZF_OK;
}

}  // extern "C"
