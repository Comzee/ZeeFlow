/* SPDX-License-Identifier: MIT */
/*
 * zf-send.c: the smallest program on zf_sender.h: sends a file of raw samples to a ZeeFlow receiver and waits for the end.
 *
 *   zf-send zeeflow:192.168.1.50:18900 192000 music.raw [pcm|dsd|dop] [--realtime]
 *
 * music.raw: signed 32 bit little-endian, stereo, no header. To make one: ffmpeg -i music.flac -f s32le -ac 2 music.raw (the rate is the file's own).
 * dsd, dop: the file holds native DSD frames (4 bytes left, 4 bytes right, the first bit in time highest) or DoP frames, as protocol/zeeflow-v1.md
 * lays them out, and the rate is the frame rate. From a .dsf file: protocol/reference/zeeflow_sender.py does it.
 * --realtime: the stream thread runs SCHED_FIFO 99 (needs CAP_SYS_NICE); do this on a real host.
 *
 *   cc -Iinclude -c examples/zf-send.c -o zf-send.o && c++ zf-send.o build/libzfsender.a -pthread -o zf-send
 */
#define _POSIX_C_SOURCE 200809L /* nanosleep */
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#include "zf_sender.h"

struct source {
    unsigned char *samples; /* the whole file: pull must never wait for a disk */
    size_t bytes, next;
    atomic_int ended; /* the reason of the DISCONNECTED event */
};

static int pull(void *user, size_t hint_bytes, zf_block *block) {
    struct source *s = user;
    size_t left = s->bytes - s->next;
    if (left == 0) return ZF_PULL_END;
    block->data = s->samples + s->next;
    block->bytes = left < hint_bytes ? left : hint_bytes;
    s->next += block->bytes;
    return ZF_PULL_BLOCK;
}

static void event(void *user, const zf_event *ev) {
    struct source *s = user;
    if (ev->kind == ZF_EVENT_DISCONNECTED) atomic_store(&s->ended, ev->reason);
}

static int load(const char *path, struct source *s) {
    FILE *f = fopen(path, "rb");
    size_t room = 1 << 20, n;
    if (!f) return 0;
    s->samples = malloc(room);
    while (s->samples && (n = fread(s->samples + s->bytes, 1, room - s->bytes, f)) > 0) {
        s->bytes += n;
        if (s->bytes == room) s->samples = realloc(s->samples, room *= 2);
    }
    n = ferror(f);
    fclose(f);
    s->bytes -= s->bytes % ZF_FRAME_BYTES;
    return s->samples && !n;
}

int main(int argc, char **argv) {
    static struct source src;
    zf_output_options options = {.struct_size = sizeof options, .stream_cpu = -1, .event_cpu = -1};
    zf_callbacks callbacks = {.struct_size = sizeof callbacks, .pull = pull, .event = event, .user = &src};
    zf_sender *sender = NULL;
    zf_output *output = NULL;
    zf_format format = ZF_FORMAT_PCM_S32;
    zf_result r;
    int i, usage = argc < 4;

    for (i = 4; i < argc; i++) {
        if (strcmp(argv[i], "dsd") == 0) format = ZF_FORMAT_DSD_U32;
        else if (strcmp(argv[i], "dop") == 0) format = ZF_FORMAT_DOP;
        else if (strcmp(argv[i], "--realtime") == 0) options.realtime = 1;
        else if (strcmp(argv[i], "pcm") != 0) usage = 1;
    }
    if (usage) {
        fprintf(stderr, "usage: zf-send zeeflow:<IPv4>:<port>[?pace=<bytes/s>] <frame rate> <raw stereo file> [pcm|dsd|dop] [--realtime]\n");
        return 2;
    }
    if (!load(argv[3], &src)) {
        perror(argv[3]);
        return 1;
    }
    if (zf_api_version() != ZF_SENDER_API_VERSION) return 1;
    r = zf_sender_create(&sender);
    if (r == ZF_OK) r = zf_output_open(sender, argv[1], &options, &callbacks, &output);
    if (r == ZF_OK) r = zf_output_set_format(output, format, (uint32_t)strtoul(argv[2], NULL, 10));
    if (r == ZF_OK) r = zf_output_start(output);
    if (r != ZF_OK) {
        fprintf(stderr, "zf-send: %s\n", zf_result_name(r));
        return 1;
    }
    while (atomic_load(&src.ended) == ZF_REASON_NONE) {
        struct timespec ms20 = {0, 20000000};
        nanosleep(&ms20, NULL);
    }
    zf_output_close(output);
    zf_sender_destroy(sender);
    printf("zf-send: %zu of %zu frames sent, %s\n", src.next / ZF_FRAME_BYTES, src.bytes / ZF_FRAME_BYTES,
           atomic_load(&src.ended) == ZF_REASON_SOURCE_END ? "whole" : "cut short");
    return atomic_load(&src.ended) == ZF_REASON_SOURCE_END ? 0 : 1;
}
