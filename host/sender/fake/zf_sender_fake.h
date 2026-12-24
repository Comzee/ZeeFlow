/* SPDX-License-Identifier: MIT */
/*
 * zf_sender_fake.h: the script and record side of the recording fake, for the engine's tests.
 *
 * The fake is the C interface of zf_sender.h itself (src/api.cpp: the same handles, rules, status and events as the product's library) over a
 * receiver that exists only as a clock and a queue: it asks for a burst whenever one fits its queue, as protocol/zeeflow-v1.md's receiver does, and
 * keeps what it is handed. Nothing is sent anywhere. It is never part of a product build (host/engine/crates/sender/build.rs).
 *
 * The clock is the system's, or a manual one that stands still until zf_fake_advance: every count of a test is then exact.
 *
 * `serial` is the n-th output a sender opened, from 1; its record outlives its close. Every function may be called from any thread; those that
 * change what the receiver does return ZF_E_THREAD from inside a callback.
 */
#ifndef ZF_SENDER_FAKE_H
#define ZF_SENDER_FAKE_H

#include "zf_sender.h"

#ifdef __cplusplus
extern "C" {
#endif

typedef struct zf_fake_options {
    uint32_t struct_size;   /* sizeof(zf_fake_options) */
    uint32_t manual_clock;  /* 1: the clock moves only by zf_fake_advance and zf_fake_jump */
    uint32_t burst_ms;      /* what the receiver asks for at a time (0: 100, the product's) */
    uint32_t queue_ms;      /* what its queue holds (0: 400, the product's) */
    uint64_t capture_bytes; /* the first bytes of every output kept for zf_fake_stream_bytes */
} zf_fake_options;

typedef struct zf_fake_call {
    const char *name; /* "open", "set_format", "start", "stop" or "close": a control call that got past its thread rules */
    uint32_t serial;  /* 0 for an open that failed */
    int32_t result;
    uint32_t rate_hz; /* the output's rate after the call */
    uint32_t format;  /* and its zf_format */
    char endpoint[64];
} zf_fake_call;

zf_result zf_fake_sender_create(const zf_fake_options *options, zf_sender **out);
uint32_t zf_fake_output_serial(const zf_output *output);

/* Moves the manual clock and returns when every stream has pulled what the new time allows. ns 0 only waits for that. */
zf_result zf_fake_advance(zf_sender *sender, uint64_t ns);
/* Moves the manual clock and waits for nothing: from inside `pull`, "this took ns". */
zf_result zf_fake_jump(zf_sender *sender, uint64_t ns);

/* The receiver refuses streams of this rate from now on (a start returns ZF_E_FORMAT); 0: it takes every rate again. */
zf_result zf_fake_refuse_rate(zf_sender *sender, uint32_t rate_hz);
/* The next n starts find no receiver (ZF_E_CONNECT). */
zf_result zf_fake_refuse_connects(zf_sender *sender, uint32_t n);
/* The next n opens fail with ZF_E_NOMEM. */
zf_result zf_fake_fail_opens(zf_sender *sender, uint32_t n);
/* The output's stream ends now, for this ZF_REASON_: LOST when the call returns. ZF_E_STATE without a stream. */
zf_result zf_fake_drop(zf_sender *sender, uint32_t serial, int32_t reason);

size_t zf_fake_call_count(zf_sender *sender);
zf_result zf_fake_call_get(zf_sender *sender, size_t index, zf_fake_call *out);
/* What the output's pulls handed out so far. */
zf_result zf_fake_blocks(zf_sender *sender, uint32_t serial, uint64_t *blocks, uint64_t *bytes);
/* Copies at most `capacity` of the output's captured bytes. */
zf_result zf_fake_stream_bytes(zf_sender *sender, uint32_t serial, uint8_t *out, size_t capacity, size_t *copied);

#ifdef __cplusplus
}
#endif

#endif /* ZF_SENDER_FAKE_H */
