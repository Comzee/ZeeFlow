// SPDX-License-Identifier: MIT
// host/sender/src/counters.cpp
#include "counters.hpp"

#include <fcntl.h>
#include <unistd.h>

#include <cerrno>
#include <cstdio>
#include <cstring>

namespace zf {

std::string Counters::line() const {
    std::string s;
    auto add = [&](const char* n, const std::atomic<std::int64_t>& v) {
        if (!s.empty()) s += ' ';
        s += n;
        s += '=';
        s += std::to_string(v.load(std::memory_order_relaxed));
    };
    add("connections", connections); add("streams", streams); add("requests", requests); add("audio_messages", audio_messages);
    add("frames", frames); add("bytes", bytes); add("answer_build_max_ns", answer_build_max_ns); add("ends_sent", ends_sent);
    add("err.connect", err_connect); add("err.busy", err_busy); add("err.refused", err_refused); add("err.ready", err_ready);
    add("err.peer_closed", err_peer_closed); add("err.peer_silent", err_peer_silent); add("err.malformed", err_malformed);
    add("err.send", err_send); add("err.bad_block", err_bad_block); add("err.sndbuf_short", err_sndbuf_short); add("err.options", err_options);
    return s;
}

bool Counters::write_file(const std::string& path, std::string& why) const {
    std::string text = line();
    for (char& ch : text) if (ch == ' ') ch = '\n';
    text = "# ZeeFlow v1 sender counters (protocol/zeeflow-v1.md), name=value\n" + text + "\n";
    const std::string tmp = path + ".new";
    const int fd = ::open(tmp.c_str(), O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC, 0644);
    if (fd < 0) { why = tmp + ": " + std::strerror(errno); return false; }
    const bool ok = ::write(fd, text.data(), text.size()) == static_cast<ssize_t>(text.size());
    const int e = errno;
    ::close(fd);
    if (!ok) { ::unlink(tmp.c_str()); why = tmp + ": " + std::strerror(e); return false; }
    if (::rename(tmp.c_str(), path.c_str()) != 0) { why = path + ": " + std::strerror(errno); ::unlink(tmp.c_str()); return false; }
    return true;
}

}  // namespace zf
