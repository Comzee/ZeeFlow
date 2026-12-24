// SPDX-License-Identifier: MIT
// target/receiver/src/alsa_sink.hpp: the receiver's output through plain ALSA, for any Linux computer without the timed-release module.
// Built only where libasound's headers are (build.sh).
#pragma once
#include <memory>
#include <string>

#include "sink.hpp"

namespace zf {

// `device` is an ALSA name that reaches the hardware with nothing in between: "hw:CARD=...,DEV=...". Also taken: "null" and
// "file:FILE,raw", which are no sound devices (tests). Every other name is refused with `why`: "default", "plughw" and the like may
// resample, mix or change the level without saying so.
bool alsa_name_ok(const std::string& device, std::string& why);

std::unique_ptr<Sink> make_alsa_sink(Counters& counters, std::string device);

}  // namespace zf
