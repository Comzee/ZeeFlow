// SPDX-License-Identifier: MIT
// target/receiver/src/main.cpp: zeeflow-receiver. Listens on TCP 18900 (ZeeFlow v1, protocol/zeeflow-v1.md) and plays either through the
// timed-release module's ring (/dev/zfrelease) or through a plain ALSA device (--alsa). On SIGTERM or SIGINT it drops a running stream (mute),
// writes its counters (--counters) and exits.
//
//   zeeflow-receiver --audible [--device /dev/zfrelease | --alsa hw:CARD=...,DEV=...] [--cpu N] [--port 18900] [--counters FILE]
//
// --audible is required: it plays to a real output, at the level the samples have. Nothing here writes a volume or a mixer.
#include <signal.h>
#include <sys/prctl.h>
#include <unistd.h>

#include <atomic>
#include <cstdio>
#include <cstdlib>
#include <memory>
#include <string>

#include "receiver.hpp"
#include "timed_sink.hpp"
#ifdef ZF_WITH_ALSA
#include "alsa_sink.hpp"
#endif

namespace {

std::atomic<bool> g_stop{false};
int g_wake = -1;
extern "C" void on_signal(int) {
    g_stop.store(true);
    const char b = 1;
    if (g_wake >= 0) { [[maybe_unused]] ssize_t r = ::write(g_wake, &b, 1); }
}

const char* kUsage =
    "usage: zeeflow-receiver --audible [--device /dev/zfrelease | --alsa hw:CARD=...,DEV=...] [--cpu N] [--port 18900] [--counters FILE]\n"
    "  --device  the timed-release module (the default output); the receiver runs on CPU 0 unless --cpu names another\n"
    "  --alsa    a sound card by its hardware name (aplay -L lists them); the receiver runs on any CPU unless --cpu names one\n";

}  // namespace

int main(int argc, char** argv) {
    std::string device = "/dev/zfrelease", counters_path, alsa;
    int cpu = -1, port = 18900;
    bool audible = false;
    for (int i = 1; i < argc; ++i) {
        const std::string a = argv[i];
        auto val = [&](const char* name) -> std::string {
            if (i + 1 >= argc) { std::fprintf(stderr, "zeeflow-receiver: %s needs a value\n%s", name, kUsage); std::exit(2); }
            return argv[++i];
        };
        if (a == "--audible") audible = true;
        else if (a == "--device") device = val("--device");
        else if (a == "--alsa") alsa = val("--alsa");
        else if (a == "--cpu") cpu = std::atoi(val("--cpu").c_str());
        else if (a == "--port") port = std::atoi(val("--port").c_str());
        else if (a == "--counters") counters_path = val("--counters");
        else if (a == "--help" || a == "-h") { std::fputs(kUsage, stdout); return 0; }
        else { std::fprintf(stderr, "zeeflow-receiver: unknown argument %s\n%s", a.c_str(), kUsage); return 2; }
    }
    if (!audible) { std::fprintf(stderr, "zeeflow-receiver: refused: this plays to a real output at full level: say --audible\n"); return 3; }
    if (port <= 0 || port > 65535) { std::fprintf(stderr, "zeeflow-receiver: --port %d\n", port); return 2; }
    // the receiver's timers may be late by up to 1 ms (the queue is 300-400 ms): the kernel can fold its wakeups into other timers
    prctl(PR_SET_TIMERSLACK, 1000000UL, 0, 0, 0);
    signal(SIGPIPE, SIG_IGN);

    zf::MonoClock clock;
    zf::Counters counters;
    std::string why;
    std::unique_ptr<zf::Sink> sink;
    if (alsa.empty()) {
        if (cpu < 0) cpu = 0;
        sink = zf::make_timed_sink(clock, counters, device, cpu);
    } else {
#ifdef ZF_WITH_ALSA
        if (!zf::alsa_name_ok(alsa, why)) { std::fprintf(stderr, "zeeflow-receiver: %s\n", why.c_str()); return 2; }
        sink = zf::make_alsa_sink(counters, alsa);
#else
        std::fprintf(stderr, "zeeflow-receiver: built without ALSA: install libasound2-dev and run build.sh again\n");
        return 2;
#endif
    }
    // the receiver's one thread is the sink's producer: placed on --cpu (never the module's refill CPU) before anything runs
    if (cpu >= 0 && !zf::pin_this_thread(cpu, why)) { std::fprintf(stderr, "zeeflow-receiver: %s\n", why.c_str()); return 1; }
    zf::Options o;
    o.port = static_cast<std::uint16_t>(port);
    zf::Receiver rx(*sink, counters, o);
    if (!rx.listen(why)) { std::fprintf(stderr, "zeeflow-receiver: %s\n", why.c_str()); return 1; }
    g_wake = rx.wake_fd();
    struct sigaction sa {};
    sa.sa_handler = on_signal;
    sigaction(SIGTERM, &sa, nullptr);
    sigaction(SIGINT, &sa, nullptr);
    std::fprintf(stderr, "zeeflow-receiver: listening on TCP %u, output %s\n", rx.port(), alsa.empty() ? device.c_str() : alsa.c_str());
    rx.serve(g_stop);
    const std::string dump = counters.dump();
    if (!counters_path.empty()) {
        std::FILE* f = std::fopen(counters_path.c_str(), "wb");
        if (!f || std::fprintf(f, "%s\n", dump.c_str()) < 0 || std::fclose(f) != 0) std::fprintf(stderr, "zeeflow-receiver: cannot write %s\n", counters_path.c_str());
    }
    std::printf("ZEEFLOW-RECEIVER STOPPED %s\n", dump.c_str());
    return 0;
}
