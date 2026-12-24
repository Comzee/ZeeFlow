/* SPDX-License-Identifier: MIT */
/*
 * zf_sender.h: the C interface between the engine (Rust, host/engine/crates/sender) and the ZeeFlow sender (C++, host/sender/src).
 *
 * One sender, one output per receiver endpoint. The engine opens an endpoint, sets the stream's rate and starts it: the sender
 * connects to the receiver (protocol/zeeflow-v1.md), and from then on the receiver's requests are the stream's clock. Each request becomes a
 * call of the engine's `pull` on the output's stream thread; what `pull` hands out goes on the wire as it is.
 *
 * The audio is always stereo and a frame is always ZF_FRAME_BYTES bytes, left then right, in one of three formats (ZF_FORMAT_*). DSD goes out
 * bit for bit. DSD SILENCE IS NOT ZERO: zeros are the loudest possible level. Whatever fills a gap in a DSD stream comes from zf_fill_silence.
 *
 * NO VOLUME, on purpose: a protocol that cannot set a level cannot make a loud mistake. The sender never writes a volume to a receiver, no
 * call here takes or sets one, and the status is read-only. The engine's DSP stage works on the samples before `pull` hands them out.
 *
 * Threads
 *   - Control calls are every function here except zf_api_version, zf_result_name, zf_fill_silence, zf_pack_dsd and
 *     zf_output_get_status. One at a time per sender, from any thread that is not inside a callback: a second one while one runs, or one from inside a callback, does
 *     nothing and returns ZF_E_THREAD. zf_output_get_status may be called from any thread while the output is open.
 *   - `pull` runs on the output's stream thread, made by each start and gone when stop returns. The audio path: it must not block,
 *     lock or allocate.
 *   - `event` runs on the output's event thread, made by open and gone when close returns. It must return; it may take its time.
 *   - When stop or close returns, no `pull` runs or will run for that stream, and every event of it has been delivered.
 *
 * Handles: an output is closed before its sender is destroyed (ZF_E_STATE otherwise). A closed or destroyed handle is gone.
 *
 * States
 *   OPEN        opened, no format yet
 *   CONFIGURED  a format and a rate are set; start may be called
 *   STARTED     connected, the receiver's requests are answered
 *   LOST        the stream ended without a stop (the status and the DISCONNECTED event say why); stop returns to CONFIGURED
 *
 * No C++ exception leaves the library; every failure is a result code, and one line on stderr says why a call was refused.
 */
#ifndef ZF_SENDER_H
#define ZF_SENDER_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Raised by every change of this file that changes a layout or a meaning. The caller compares it with zf_api_version() before it makes
 * any other call. */
#define ZF_SENDER_API_VERSION 3u

#define ZF_FRAME_BYTES 8u
/* The largest block `pull` may hand out, and the largest hint it is given (4 MiB). */
#define ZF_MAX_BLOCK_BYTES (4u << 20)

/* What a frame holds. The rate that goes with it is always the FRAME rate. */
typedef uint32_t zf_format;
enum {
    /* Signed 32 bit little-endian. Rates: 44100 or 48000 times 1, 2, 4, 8 or 16. */
    ZF_FORMAT_PCM_S32 = 1,
    /* Native DSD: 32 bits for each channel, 4 bytes in the order of time, in each byte the first bit in time is the highest.
     * Rates: the DSD rate / 32, 44100 or 48000 times 2 (DSD64), 4, 8, 16 or 32 (DSD1024). A receiver that has no DSD refuses it. */
    ZF_FORMAT_DSD_U32 = 2,
    /* DSD over PCM (DoP): to the receiver it is PCM. 16 DSD bits for each channel in a 24-bit sample below a marker. The sender writes the markers
     * itself, 05 and FA in turn from the stream's first frame to its last, whatever `pull` put there. Rates: the DSD rate / 16, 44100 or 48000
     * times 4 (DSD64), 8 or 16 (DSD256). */
    ZF_FORMAT_DOP = 3
};

typedef struct zf_sender zf_sender;
typedef struct zf_output zf_output;

typedef int zf_result;
enum {
    ZF_OK = 0,
    ZF_E_ARG = -1,      /* a null pointer, a wrong struct_size, an endpoint that does not parse */
    ZF_E_STATE = -2,    /* not allowed in this state */
    ZF_E_THREAD = -3,   /* from inside a callback, or while another control call of the sender runs */
    ZF_E_FORMAT = -4,   /* a format or rate we do not send, or one the receiver refused */
    ZF_E_CONNECT = -5,  /* the receiver did not take the stream, or the stream thread did not get its priority or CPU */
    ZF_E_NOMEM = -6,    /* no memory, thread or descriptor */
    ZF_E_INTERNAL = -7
};

/* How an output's threads run. Zero the struct, set struct_size and the fields. */
typedef struct zf_output_options {
    uint32_t struct_size; /* sizeof(zf_output_options) */
    uint32_t realtime;    /* 1: the stream thread runs SCHED_FIFO 99, and a start that cannot get it fails; 0: normal scheduling */
    int32_t stream_cpu;   /* the CPU the stream thread is pinned to (a start that cannot fails), -1: any */
    int32_t event_cpu;    /* the CPU the event thread is pinned to (as far as it can be), -1: any */
} zf_output_options;

typedef struct zf_block {
    const void *data; /* valid until the next `pull` of the output is entered, or stop returns */
    size_t bytes;     /* whole frames, 1 frame to ZF_MAX_BLOCK_BYTES */
} zf_block;

enum { ZF_PULL_BLOCK = 0, ZF_PULL_END = 1 };

enum {
    ZF_REASON_NONE = 0,
    ZF_REASON_LOCAL_STOP = 1,      /* stop or close */
    ZF_REASON_SOURCE_END = 2,      /* `pull` returned ZF_PULL_END */
    ZF_REASON_RECEIVER_LOST = 3,   /* no request for 2 s, or a malformed one */
    ZF_REASON_RECEIVER_CLOSED = 4, /* the receiver closed the connection */
    ZF_REASON_SEND_ERROR = 5,      /* the connection did not take the data */
    ZF_REASON_BAD_BLOCK = 6        /* `pull` handed out something that is not a block, or an empty one to give the stream up */
};

enum {
    ZF_EVENT_CONNECTED = 1,    /* count: how many times this output has connected */
    ZF_EVENT_DISCONNECTED = 2, /* reason: why; count: how many times it has disconnected: the number of the stream that ended,
                                * from 1, and the status's `disconnects` right after it. A start that failed is no stream */
    ZF_EVENT_UNDERRUN = 3      /* `pull` took longer than the audio it handed out lasts. Several that wait for delivery become one:
                                * count is the output's total when it is delivered */
};

typedef struct zf_event {
    uint32_t kind;
    int32_t reason;
    uint64_t count;
} zf_event;

typedef struct zf_callbacks {
    uint32_t struct_size; /* sizeof(zf_callbacks) */
    uint32_t reserved;    /* 0 */
    /* The next audio. hint_bytes is what the receiver still wants of its request (whole frames); a smaller block is followed by
     * another pull, and what is left of a larger one goes into the next answer. Returns ZF_PULL_BLOCK with *block set, or ZF_PULL_END:
     * the receiver plays out what it has and the stream ends.
     * A block of 0 bytes gives the stream up: the connection is closed without the end mark and the receiver drops what it has, also what it
     * has loaded ahead (ZF_REASON_BAD_BLOCK). Call stop only after that DISCONNECTED: a stop that comes first sends the end mark. */
    int (*pull)(void *user, size_t hint_bytes, zf_block *block);
    void (*event)(void *user, const zf_event *event); /* may be null */
    void *user;
} zf_callbacks;

enum { ZF_STATE_OPEN = 0, ZF_STATE_CONFIGURED = 1, ZF_STATE_STARTED = 2, ZF_STATE_LOST = 3 };

/* One moment's numbers, all from the same moment, counted over the output's life. The state leaves STARTED once the connection is closed, before the
 * DISCONNECTED event is delivered. */
typedef struct zf_output_status {
    uint32_t state;
    int32_t last_reason; /* why the last stream ended */
    uint64_t blocks;     /* blocks `pull` handed out */
    uint64_t bytes;
    uint64_t underruns;
    uint64_t connects;
    uint64_t disconnects;
    /* While STARTED: how many of the frames that `pull` handed out are not heard yet, so bytes / ZF_FRAME_BYTES - queued_frames is the place that is
     * heard. From the queue level the target sends with each request (about every 100 ms), carried on at the frame rate in between, without the silence
     * the sender adds to DSD. It can jump by some ms at a request. The DAC's own delay is not in it; a target that loads a stream into memory before it plays makes it
     * meaningless. 0 in every other state. */
    uint64_t queued_frames;
} zf_output_status;

uint32_t zf_api_version(void);
const char *zf_result_name(int code);

/* Both may be called from anywhere, also inside `pull`. */
/* `frames` frames of silence at dst: zeros for PCM, the pattern 0x69 for DSD. */
void zf_fill_silence(zf_format format, void *dst, size_t frames);
/* `frames` frames of ZF_FORMAT_DSD_U32 (4 bytes of each channel) or ZF_FORMAT_DOP (2 bytes) at dst from DSD bytes in the order of time, the
 * first bit in the highest bit. dst does not overlap the sources. Anything but these two formats does nothing. */
void zf_pack_dsd(zf_format format, const uint8_t *left, const uint8_t *right, void *dst, size_t frames);

zf_result zf_sender_create(zf_sender **out);
zf_result zf_sender_destroy(zf_sender *sender);

/* Opens an output on `endpoint`, "zeeflow:<IPv4>:<port>[?pace=<bytes/s>]" (protocol/zeeflow-v1.md "Socket options and pacing"). Nothing is sent before start.
 * ZF_E_STATE when an output of this sender is already open on the same text. *out is null on a failure. */
zf_result zf_output_open(zf_sender *sender, const char *endpoint, const zf_output_options *options, const zf_callbacks *callbacks,
                         zf_output **out);
/* The format and frame rate of the next stream (ZF_E_FORMAT for a rate the format does not have). OPEN or CONFIGURED only: another format or
 * rate means a stop and a new stream, so that the receiver closes its device in between.
 * In a DSD stream (DSD_U32 and DOP) the sender puts 100 ms of DSD silence before the first block of `pull` and 20 ms after the last. */
zf_result zf_output_set_format(zf_output *output, zf_format format, uint32_t rate_hz);
/* Connects and starts the stream; returns when the receiver has accepted it, or why not (the output stays CONFIGURED). A receiver that
 * is still playing out our last stream is asked again for 2 s. */
zf_result zf_output_start(zf_output *output);
/* Ends the stream: the receiver's next request is answered with the end mark (within 1 s, else the connection is just closed). ZF_OK
 * and nothing done when there is no stream. */
zf_result zf_output_stop(zf_output *output);
zf_result zf_output_close(zf_output *output);
zf_result zf_output_get_status(const zf_output *output, zf_output_status *status);

#ifdef __cplusplus
}
#endif

#endif /* ZF_SENDER_H */
