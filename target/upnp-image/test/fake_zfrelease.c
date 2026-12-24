// SPDX-License-Identifier: MIT
/*
 * fake_zfrelease.c: the timed-release module's side of zfrelease.h in user space, preloaded into MPD (LD_PRELOAD) so that the zfrelease
 * output can be tested on a PC with no module, no DAC and no Pi. It catches open("/dev/zfrelease") and the module's ioctls; the two
 * mappings are those of a memory file. A thread "plays" the ring in real time, one 100 ms period at a time, three periods queued ahead.
 *
 * In the directory $ZF_FAKE_DIR: events.log, one line per event, and stream-<generation>.s32, every frame that was played of a stream.
 * An event line that starts with VIOLATION is a broken contract: START with a nonzero wr, or a frame written that may still be played.
 */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <pthread.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>

#include "zfrelease.h"

#define RING_BYTES 4190208u
#define PERIOD_US 100000u
#define QUEUE_PERIODS 3u

static const uint32_t rates[10] = { 44100, 48000, 88200, 96000, 176400, 192000, 352800, 384000, 705600, 768000 };

static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t idle = PTHREAD_COND_INITIALIZER;
static int fake_fd = -1;
static struct zfrelease_ctl *ctl;
static uint8_t *ring;
static FILE *events, *pcm;
static uint32_t start_frames;
static uint64_t drain_to; /* 0: not draining */

static uint64_t now_ns(void)
{
	struct timespec t;
	clock_gettime(CLOCK_MONOTONIC, &t);
	return (uint64_t)t.tv_sec * 1000000000ull + (uint64_t)t.tv_nsec;
}

static void event(const char *fmt, ...)
{
	va_list ap;
	va_start(ap, fmt);
	vfprintf(events, fmt, ap);
	va_end(ap);
	fputc('\n', events);
	fflush(events);
}

/* with the lock held: no stream any more */
static void stop_stream(const char *how)
{
	event("stop generation %u %s played %llu written %llu underruns %llu", ctl->generation, how, (unsigned long long)ctl->rd,
	      (unsigned long long)ctl->wr, (unsigned long long)ctl->underrun_events);
	__atomic_store_n(&ctl->state, ZFRELEASE_IDLE, __ATOMIC_RELEASE);
	fclose(pcm);
	pcm = NULL;
	drain_to = 0;
	pthread_cond_broadcast(&idle);
}

/* with the lock held: the oldest queued period is over, its frames are written out and their room is the producer's again */
static void complete(uint64_t frames, uint64_t now)
{
	const uint64_t ring_frames = ctl->ring_bytes / 8;
	uint64_t rd = ctl->rd;

	for (uint64_t left = frames; left;) {
		uint64_t off = rd % ring_frames, n = ring_frames - off < left ? ring_frames - off : left;
		fwrite(ring + off * 8, 8, n, pcm);
		rd += n;
		left -= n;
	}
	__atomic_store_n(&ctl->rd_seq, ctl->rd_seq + 1, __ATOMIC_SEQ_CST);
	__atomic_store_n(&ctl->rd, rd, __ATOMIC_SEQ_CST);
	__atomic_store_n(&ctl->rd_ns, now, __ATOMIC_SEQ_CST);
	__atomic_store_n(&ctl->rd_seq, ctl->rd_seq + 1, __ATOMIC_SEQ_CST);
}

static void *player(void *unused)
{
	uint64_t due = now_ns();
	uint64_t q[QUEUE_PERIODS] = { 0 };
	uint32_t gen = 0;

	(void)unused;
	for (;;) {
		due += PERIOD_US * 1000ull;
		struct timespec t = { (time_t)(due / 1000000000ull), (long)(due % 1000000000ull) };
		clock_nanosleep(CLOCK_MONOTONIC, TIMER_ABSTIME, &t, NULL);
		pthread_mutex_lock(&lock);
		if (ctl->state != ZFRELEASE_ARMED && ctl->state != ZFRELEASE_RUNNING && ctl->state != ZFRELEASE_STOPPING) {
			pthread_mutex_unlock(&lock);
			continue;
		}
		if (gen != ctl->generation) {
			gen = ctl->generation;
			memset(q, 0, sizeof(q));
		}
		const uint64_t now = now_ns();
		if (q[0])
			complete(q[0], now);
		memmove(q, q + 1, sizeof(q) - sizeof(q[0]));
		q[QUEUE_PERIODS - 1] = 0;

		const uint64_t wr = __atomic_load_n(&ctl->generation_seen, __ATOMIC_ACQUIRE) == gen ? __atomic_load_n(&ctl->wr, __ATOMIC_ACQUIRE) : 0;
		if (wr > ctl->rd + ctl->ring_bytes / 8)
			event("VIOLATION wr %llu is past rd %llu + the ring", (unsigned long long)wr, (unsigned long long)ctl->rd);
		if (ctl->state == ZFRELEASE_ARMED && wr >= start_frames)
			ctl->state = ZFRELEASE_RUNNING;
		if (ctl->state != ZFRELEASE_ARMED) {
			const uint64_t period = (uint64_t)ctl->rate * PERIOD_US / 1000000u;
			for (unsigned i = 0; i < QUEUE_PERIODS; i++) {
				uint64_t have = (drain_to ? drain_to : wr) - ctl->queued;
				if (q[i])
					continue;
				if (have < period && !drain_to) {
					if (i == 0) { /* nothing left to play in this period */
						ctl->underrun_events++;
						ctl->underrun_frames += period - have;
					} else
						break;
				}
				q[i] = have < period ? have : period;
				__atomic_store_n(&ctl->queued, ctl->queued + q[i], __ATOMIC_RELEASE);
			}
		}
		if (drain_to && ctl->rd >= drain_to)
			stop_stream("drained");
		pthread_mutex_unlock(&lock);
	}
	return NULL;
}

static int fake_open(void)
{
	const char *dir = getenv("ZF_FAKE_DIR");
	char path[512];
	pthread_t th;

	if (!dir) {
		errno = ENOENT;
		return -1;
	}
	if (fake_fd >= 0) {
		errno = EBUSY;
		return -1;
	}
	snprintf(path, sizeof(path), "%s/events.log", dir);
	int fd = memfd_create("zfrelease", MFD_CLOEXEC);
	if (fd < 0 || ftruncate(fd, ZFRELEASE_CTL_BYTES + RING_BYTES) != 0 || !(events = fopen(path, "a")))
		return -1;
	ctl = mmap(NULL, ZFRELEASE_CTL_BYTES, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
	ring = mmap(NULL, RING_BYTES, PROT_READ | PROT_WRITE, MAP_SHARED, fd, ZFRELEASE_CTL_BYTES);
	if (ctl == MAP_FAILED || ring == MAP_FAILED)
		return -1;
	ctl->magic = ZFRELEASE_MAGIC;
	ctl->abi = ZFRELEASE_ABI;
	fake_fd = fd;
	event("open");
	if (pthread_create(&th, NULL, player, NULL) != 0)
		return -1;
	return fd;
}

static int fake_ioctl(unsigned long request, void *arg)
{
	int err = 0;

	pthread_mutex_lock(&lock);
	if (request == ZFRELEASE_IOC_INFO) {
		struct zfrelease_info *in = arg;
		memset(in, 0, sizeof(*in));
		in->abi = ZFRELEASE_ABI;
		in->formats = 1u << ZFRELEASE_FMT_S32_LE;
		in->nrates = 10;
		memcpy(in->rates, rates, sizeof(rates));
		in->ring_map_bytes = RING_BYTES;
		in->period_us = PERIOD_US;
		in->queue_us = QUEUE_PERIODS * PERIOD_US;
		in->refill_cpu = 1;
	} else if (request == ZFRELEASE_IOC_START) {
		const struct zfrelease_start *st = arg;
		char path[512];
		if (ctl->state != ZFRELEASE_IDLE) {
			err = EBUSY;
		} else if (ctl->wr != 0) {
			event("VIOLATION START with wr %llu", (unsigned long long)ctl->wr);
			err = EINVAL;
		} else {
			const uint32_t gen = ctl->generation + 1;
			ctl->rate = st->rate;
			ctl->format = st->format;
			ctl->frame_bytes = 8;
			ctl->ring_bytes = RING_BYTES;
			ctl->queued = ctl->rd = ctl->underrun_events = ctl->underrun_frames = 0;
			ctl->rd_ns = now_ns();
			ctl->fb_q16 = (uint32_t)((uint64_t)st->rate * 65536u / 8000u);
			start_frames = st->start_frames;
			snprintf(path, sizeof(path), "%s/stream-%u.s32", getenv("ZF_FAKE_DIR"), gen);
			if (!(pcm = fopen(path, "wb")))
				abort();
			__atomic_store_n(&ctl->generation, gen, __ATOMIC_RELEASE);
			__atomic_store_n(&ctl->state, ZFRELEASE_ARMED, __ATOMIC_RELEASE);
			event("start generation %u rate %u lead %u", gen, st->rate, st->start_frames);
		}
	} else if (request == ZFRELEASE_IOC_STOP) {
		const struct zfrelease_stop *sp = arg;
		if (ctl->state != ZFRELEASE_IDLE && !sp->drain) {
			stop_stream("cut");
		} else if (ctl->state != ZFRELEASE_IDLE) {
			drain_to = ctl->wr;
			ctl->state = ZFRELEASE_STOPPING;
			while (ctl->state != ZFRELEASE_IDLE)
				pthread_cond_wait(&idle, &lock);
		}
	} else {
		err = ENOTTY;
	}
	pthread_mutex_unlock(&lock);
	if (err) {
		errno = err;
		return -1;
	}
	return 0;
}

static int real_open(const char *name, const char *path, int flags, mode_t mode)
{
	int (*real)(const char *, int, ...) = (int (*)(const char *, int, ...))dlsym(RTLD_NEXT, name);
	return real(path, flags, mode);
}

int open(const char *path, int flags, ...)
{
	va_list ap;
	va_start(ap, flags);
	const mode_t mode = (flags & (O_CREAT | O_TMPFILE)) ? va_arg(ap, mode_t) : 0;
	va_end(ap);
	return strcmp(path, ZFRELEASE_DEV) ? real_open("open", path, flags, mode) : fake_open();
}

int open64(const char *path, int flags, ...)
{
	va_list ap;
	va_start(ap, flags);
	const mode_t mode = (flags & (O_CREAT | O_TMPFILE)) ? va_arg(ap, mode_t) : 0;
	va_end(ap);
	return strcmp(path, ZFRELEASE_DEV) ? real_open("open64", path, flags, mode) : fake_open();
}

int ioctl(int fd, unsigned long request, ...)
{
	va_list ap;
	va_start(ap, request);
	void *arg = va_arg(ap, void *);
	va_end(ap);
	if (fd == fake_fd && fd >= 0)
		return fake_ioctl(request, arg);
	int (*real)(int, unsigned long, ...) = (int (*)(int, unsigned long, ...))dlsym(RTLD_NEXT, "ioctl");
	return real(fd, request, arg);
}
