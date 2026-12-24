// SPDX-License-Identifier: MIT
// target/receiver/src/receiver.hpp: the ZeeFlow v1 receiver: listens on TCP, one stream at a time, pulls 100 ms of audio at a time into a Sink (the
// timed-release module's ring, an ALSA device, or a fake in the tests). The wire is specified in protocol/zeeflow-v1.md; how this side runs is ../README.md.
#pragma once
#include <atomic>
#include <cstdint>
#include <string>
#include <vector>

#include "sink.hpp"

namespace zf {

struct Options {
    std::uint16_t port = 18900;                 // 0: any (the tests)
    std::uint32_t bind_addr = 0;                // INADDR_ANY (host order); the tests use 127.0.0.1
    int answer_timeout_ms = 2000;               // a REQUEST not answered within this, or a HELLO not sent within it: close
    int rcvbuf = 2 * 1024 * 1024;               // SO_RCVBUF (the kernel doubles it); at least 2 MiB by the specification
};

class Receiver {
public:
    Receiver(Sink& sink, Counters& counters, Options o = {});
    ~Receiver();
    bool listen(std::string& why);              // the listening socket (SO_REUSEADDR, the specification's options inherited by accepted sockets)
    std::uint16_t port() const { return port_; }
    // Serves until `stop` is set and wake() is called (or a signal handler writes to wake_fd()). Returns when stopped; a stream that runs
    // then is dropped (mute) and its sink closed.
    void serve(const std::atomic<bool>& stop);
    void wake();                                // async-signal-safe
    int wake_fd() const { return wake_[1]; }

private:
    enum class Rd { Ok, Closed, Timeout, Stopped, Error };
    Sink& sink_;
    Options o_;
    int lfd_ = -1, wake_[2] = {-1, -1}, cfd_ = -1, lowat_ = 1;
    std::uint16_t port_ = 0;
    const std::atomic<bool>* stop_ = nullptr;
    std::vector<std::uint8_t> buf_;
    std::atomic<std::int64_t>&c_conn_, &c_streams_, &c_requests_, &c_audio_, &c_frames_, &c_bytes_, &c_busy_, &c_refused_fmt_, &c_refused_dev_,
        &c_end_, &c_closed_, &c_stopped_, &c_err_timeout_, &c_err_malformed_, &c_err_sink_, &c_err_socket_, &c_ans_max_, &c_ans_sum_, &c_waits_,
        &c_vcsw_, &c_ivcsw_, &c_stream_ms_, &c_underruns_, &c_start_requests_, &c_ans_mean_;
    void session();
    void stream(std::uint32_t rate);
    Rd read_exact(std::uint8_t* p, std::size_t n, std::uint64_t deadline_ns);
    Rd wait(std::uint64_t deadline_ns, bool conn);   // until the deadline, the connection readable (conn) or a stop; serves BUSY meanwhile
    bool send_all(const std::uint8_t* p, std::size_t n);
    void busy();
    void set_lowat(int n);
    void count_rd(Rd r, const char* what);
    Rd unasked();
};

}  // namespace zf
