// SPDX-License-Identifier: MIT
// host/sender/src/sender.hpp: what the library's own tests reach beside the C interface.
#pragma once
#include <string>

#include "counters.hpp"
#include "zf_sender.h"

namespace zf {

const Counters& counters_of(const zf_sender* sender);
// The counter file of every sender from now on ("" = kCounterFile).
void set_counter_file(std::string path);

}  // namespace zf
