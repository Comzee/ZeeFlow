// SPDX-License-Identifier: MIT
/*
 * trplay: a small producer of the feed contract (CONTRACT.md), to test zfrelease.ko on a board without a receiver.
 * Opens /dev/zfrelease, maps the control page and the ring, STARTs a stream and writes digital silence or a quiet 1 kHz tone
 * (at most -60 dBFS, so that a mistake is not loud) the way the ZeeFlow receiver does: write-only and sequential into the ring,
 * wr published with release, the room read from rd with acquire, a target of four periods ahead of rd, sleeping on
 * CLOCK_MONOTONIC until the module's next refill, never on the module. After `--secs` it STOPs with drain and prints the
 * stream's counters as `key value` lines. Exit 0: the stream played every frame with no underrun, no queue-empty refill, no
 * USB packet or submit error and no feedback error (the counters as the module publishes them once STOP has quiesced every
 * transfer), and ended IDLE; 1: it played with one of those; 2: it could not play.
 *   trplay [--rate HZ] [--format s32|s16] [--secs N] [--tone-dbfs DB | --silence] [--cpu N] [--check-contract]
 * It runs on CPU 0 (--cpu), never on the module's refill CPU (CONTRACT.md "Who runs where"), and does the
 * reset handshake of "Starting": wr = 0 before START, generation_seen = generation (release) after it.
 * It never writes a volume or a mixer (the module has none). Built by build.sh with the module, and for
 * the host by test/test.sh (a compile check of the contract from user space).
 */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <math.h>
#include <sched.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>
#include "zfrelease.h"

static uint64_t now_ns(void)
{
	struct timespec ts;

	clock_gettime(CLOCK_MONOTONIC, &ts);
	return (uint64_t)ts.tv_sec * 1000000000ull + (uint64_t)ts.tv_nsec;
}

static void sleep_until(uint64_t t)
{
	struct timespec ts = { .tv_sec = (time_t)(t / 1000000000ull), .tv_nsec = (long)(t % 1000000000ull) };

	while (clock_nanosleep(CLOCK_MONOTONIC, TIMER_ABSTIME, &ts, NULL) == EINTR)
		;
}

static uint64_t load_acq(const zfrelease_u64 *p)
{
	return atomic_load_explicit((const _Atomic zfrelease_u64 *)p, memory_order_acquire);
}

static void store_rel(zfrelease_u64 *p, uint64_t v)
{
	atomic_store_explicit((_Atomic zfrelease_u64 *)p, v, memory_order_release);
}

/* rd and rd_ns as one pair (CONTRACT.md "The rd/rd_ns pair"): between two equal even loads of rd_seq */
static void read_pair(struct zfrelease_ctl *ctl, uint64_t *rd, uint64_t *rd_ns)
{
	uint64_t s1, s2;

	do {
		s1 = load_acq(&ctl->rd_seq);
		if (s1 & 1)
			continue;
		*rd = load_acq(&ctl->rd);
		*rd_ns = load_acq(&ctl->rd_ns);
		atomic_thread_fence(memory_order_acquire);
		s2 = atomic_load_explicit((_Atomic zfrelease_u64 *)&ctl->rd_seq, memory_order_relaxed);
		if (s1 == s2)
			return;
	} while (1);
}

/* the play-position estimate (CONTRACT.md "Pacing") */
static uint64_t play_pos(struct zfrelease_ctl *ctl)
{
	uint64_t rd, rd_ns, el, pos, q = load_acq(&ctl->queued), fb = ctl->fb_q16;

	read_pair(ctl, &rd, &rd_ns);
	if (!rd_ns)
		return rd;
	el = now_ns() > rd_ns ? now_ns() - rd_ns : 0;
	if (el > 1000000000ull)
		el = 1000000000ull;
	pos = rd + el * fb / 8192000000ull;
	return pos < q ? pos : q;
}

/* --check-contract: the module's side of "Starting" and "Stopping" (CONTRACT.md), silence only, about one second; prints one
 * `CHECK <name> PASS|FAIL ...` line each and returns the failures */
static int check_contract(int fd, struct zfrelease_ctl *ctl, unsigned char *ring, const struct zfrelease_info *info, unsigned rate)
{
	struct zfrelease_start st;
	struct zfrelease_stop sp;
	uint64_t period = (uint64_t)rate * info->period_us / 1000000, t, w;
	int bad = 0, r;

	memset(&st, 0, sizeof(st));
	st.rate = rate;
	st.format = ZFRELEASE_FMT_S32_LE;
	st.channels = 2;
	memset(&sp, 0, sizeof(sp));
	/* 1. START refuses a wr the producer did not reset */
	store_rel(&ctl->wr, 5);
	r = ioctl(fd, ZFRELEASE_IOC_START, &st);
	printf("CHECK start-refuses-stale-wr %s (ret %d errno %d)\n", r < 0 && errno == EINVAL ? "PASS" : "FAIL", r, errno);
	bad += !(r < 0 && errno == EINVAL);
	if (r == 0)
		ioctl(fd, ZFRELEASE_IOC_STOP, &sp);
	/* 2. a wr published before generation_seen is never read: nothing queued until the producer says it writes for G */
	store_rel(&ctl->wr, 0);
	if (ioctl(fd, ZFRELEASE_IOC_START, &st)) {
		perror("trplay: START");
		return bad + 1;
	}
	memset(ring, 0, 4 * period * ctl->frame_bytes); /* silence */
	store_rel(&ctl->wr, 4 * period);
	sleep_until(now_ns() + 3 * (uint64_t)info->period_us * 1000);
	printf("CHECK generation-gate %s (queued %llu with generation_seen %u != generation %u)\n", ctl->queued == 0 ? "PASS" : "FAIL",
	       (unsigned long long)ctl->queued, ctl->generation_seen, ctl->generation);
	bad += ctl->queued != 0;
	atomic_store_explicit((_Atomic zfrelease_u32 *)&ctl->generation_seen,
			      atomic_load_explicit((_Atomic zfrelease_u32 *)&ctl->generation, memory_order_acquire), memory_order_release);
	sleep_until(now_ns() + 3 * (uint64_t)info->period_us * 1000);
	printf("CHECK generation-open %s (queued %llu)\n", ctl->queued > 0 ? "PASS" : "FAIL", (unsigned long long)ctl->queued);
	bad += ctl->queued == 0;
	{ /* the play-position estimate under the rd_seq rule never moves back by more than 1 ms of frames across completions (the
	   * completion's own lateness), against the whole transfer a torn rd/rd_ns pair gives (400 ms, every 50 us) */
		uint64_t last = 0, back = 0, n = 0, end = now_ns() + 400000000ull, tol = rate / 1000;

		while (now_ns() < end) {
			uint64_t p = play_pos(ctl);

			back += p + tol < last;
			last = p > last ? p : last;
			n++;
			sleep_until(now_ns() + 50000);
		}
		printf("CHECK rd-pair-steady %s (%llu samples, %llu backward, rd_seq %llu)\n",
		       !back && !(load_acq(&ctl->rd_seq) & 1) && ctl->rd_seq ? "PASS" : "FAIL", (unsigned long long)n,
		       (unsigned long long)back, (unsigned long long)ctl->rd_seq);
		bad += back || !ctl->rd_seq;
	}
	ioctl(fd, ZFRELEASE_IOC_STOP, &sp);
	/* 3. a drain from ARMED with fewer frames than start_frames plays them all, within the bound */
	store_rel(&ctl->wr, 0);
	if (ioctl(fd, ZFRELEASE_IOC_START, &st)) {
		perror("trplay: START");
		return bad + 1;
	}
	atomic_store_explicit((_Atomic zfrelease_u32 *)&ctl->generation_seen,
			      atomic_load_explicit((_Atomic zfrelease_u32 *)&ctl->generation, memory_order_acquire), memory_order_release);
	w = period / 2;
	memset(ring, 0, w * ctl->frame_bytes);
	store_rel(&ctl->wr, w);
	sp.drain = 1;
	t = now_ns();
	r = ioctl(fd, ZFRELEASE_IOC_STOP, &sp);
	t = now_ns() - t;
	printf("CHECK drain-from-armed %s (ret %d, rd %llu of %llu, %llu ms, state %u, underruns %llu)\n",
	       r == 0 && load_acq(&ctl->rd) == w && ctl->state == ZFRELEASE_IDLE && !ctl->underrun_events ? "PASS" : "FAIL", r,
	       (unsigned long long)load_acq(&ctl->rd), (unsigned long long)w, (unsigned long long)(t / 1000000), ctl->state,
	       (unsigned long long)ctl->underrun_events);
	bad += !(r == 0 && load_acq(&ctl->rd) == w && ctl->state == ZFRELEASE_IDLE && !ctl->underrun_events);
	return bad;
}

static const char *const states[] = { "idle", "armed", "running", "stopping", "failed" };

int main(int argc, char **argv)
{
	unsigned rate = 705600, secs = 60, fmt = ZFRELEASE_FMT_S32_LE, i;
	double dbfs = -1000; /* silence */
	int cpu = 0, fd, check = 0;
	struct zfrelease_info info;
	struct zfrelease_start st;
	struct zfrelease_stop sp;
	struct zfrelease_ctl *ctl;
	unsigned char *ring, *chunk;
	uint64_t total, wr = 0, period, ring_frames, t0, phase = 0;
	unsigned fbytes;
	double amp, step;
	int rc = 0;

	for (i = 1; i < (unsigned)argc; i++) {
		if (!strcmp(argv[i], "--rate") && i + 1 < (unsigned)argc)
			rate = (unsigned)strtoul(argv[++i], NULL, 10);
		else if (!strcmp(argv[i], "--secs") && i + 1 < (unsigned)argc)
			secs = (unsigned)strtoul(argv[++i], NULL, 10);
		else if (!strcmp(argv[i], "--format") && i + 1 < (unsigned)argc) {
			i++;
			fmt = !strcmp(argv[i], "s16") ? ZFRELEASE_FMT_S16_LE : ZFRELEASE_FMT_S32_LE;
		} else if (!strcmp(argv[i], "--tone-dbfs") && i + 1 < (unsigned)argc)
			dbfs = strtod(argv[++i], NULL);
		else if (!strcmp(argv[i], "--silence"))
			dbfs = -1000;
		else if (!strcmp(argv[i], "--check-contract"))
			check = 1;
		else if (!strcmp(argv[i], "--cpu") && i + 1 < (unsigned)argc)
			cpu = atoi(argv[++i]);
		else {
			fprintf(stderr, "usage: trplay [--rate HZ] [--format s32|s16] [--secs N] [--tone-dbfs DB | --silence] [--cpu N] [--check-contract]\n");
			return 2;
		}
	}
	if (dbfs > -60) {
		fprintf(stderr, "trplay: a tone louder than -60 dBFS is refused: this is a test tool\n");
		return 2;
	}
	if (secs < 1 || secs > 600) {
		fprintf(stderr, "trplay: --secs 1..600\n");
		return 2;
	}
	fd = open(ZFRELEASE_DEV, O_RDWR | O_CLOEXEC);
	if (fd < 0) {
		perror("trplay: " ZFRELEASE_DEV);
		return 2;
	}
	memset(&info, 0, sizeof(info));
	if (ioctl(fd, ZFRELEASE_IOC_INFO, &info) || info.abi != ZFRELEASE_ABI) {
		perror("trplay: INFO");
		return 2;
	}
	if (cpu < 0 || (unsigned)cpu == info.refill_cpu) {
		fprintf(stderr, "trplay: the producer never runs on the refill CPU %u (CONTRACT.md \"Who runs where\")\n", info.refill_cpu);
		return 2;
	}
	{
		cpu_set_t set;

		CPU_ZERO(&set);
		CPU_SET(cpu, &set);
		if (sched_setaffinity(0, sizeof(set), &set)) {
			perror("trplay: sched_setaffinity");
			return 2;
		}
	}
	ctl = mmap(NULL, ZFRELEASE_CTL_BYTES, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
	ring = mmap(NULL, info.ring_map_bytes, PROT_WRITE, MAP_SHARED, fd, (off_t)ZFRELEASE_RING_PGOFF * ZFRELEASE_CTL_BYTES);
	if (ctl == MAP_FAILED || ring == MAP_FAILED) {
		perror("trplay: mmap");
		return 2;
	}
	if (ctl->magic != ZFRELEASE_MAGIC) {
		fprintf(stderr, "trplay: the control page's magic is 0x%x\n", ctl->magic);
		return 2;
	}
	if (check)
		return check_contract(fd, ctl, ring, &info, rate) ? 1 : 0;
	memset(&st, 0, sizeof(st));
	st.rate = rate;
	st.format = fmt;
	st.channels = 2;
	store_rel(&ctl->wr, 0); /* the reset handshake: wr = 0 before START, generation_seen after it */
	if (ioctl(fd, ZFRELEASE_IOC_START, &st)) {
		perror("trplay: START");
		return 2;
	}
	atomic_store_explicit((_Atomic zfrelease_u32 *)&ctl->generation_seen,
			      atomic_load_explicit((_Atomic zfrelease_u32 *)&ctl->generation, memory_order_acquire), memory_order_release);
	fbytes = ctl->frame_bytes;
	ring_frames = ctl->ring_bytes / fbytes;
	period = (uint64_t)rate * info.period_us / 1000000;
	total = (uint64_t)rate * secs;
	chunk = calloc(ring_frames, fbytes);
	if (!chunk)
		return 2;
	amp = dbfs <= -200 ? 0 : pow(10.0, dbfs / 20.0) * (fmt == ZFRELEASE_FMT_S32_LE ? 2147483648.0 : 32768.0);
	step = 2 * M_PI * 1000.0 / rate;
	t0 = now_ns();
	while (wr < total) {
		uint64_t rd = load_acq(&ctl->rd), target = rd + 4 * period, n, f, nxt;
		unsigned s = ctl->state;

		if (s == ZFRELEASE_FAILED) {
			fprintf(stderr, "trplay: the stream FAILED at frame %llu\n", (unsigned long long)wr);
			rc = 1;
			break;
		}
		if (target > rd + ring_frames)
			target = rd + ring_frames;
		if (target > total)
			target = total;
		if (wr < target) {
			n = target - wr;
			for (f = 0; f < n; f++, phase++) { /* the frames, built in ordinary memory, copied once (the ring is write-only) */
				double v = amp * sin(step * (double)(phase % rate));

				if (fmt == ZFRELEASE_FMT_S32_LE) {
					int32_t x = (int32_t)lrint(v) & ~0xff; /* 24 valid bits in the upper three bytes */

					memcpy(chunk + f * 8, &x, 4);
					memcpy(chunk + f * 8 + 4, &x, 4);
				} else {
					int16_t x = (int16_t)lrint(v);

					memcpy(chunk + f * 4, &x, 2);
					memcpy(chunk + f * 4 + 2, &x, 2);
				}
			}
			for (f = 0; f < n;) { /* sequential, wrapping at the ring's end */
				uint64_t at = (wr + f) % ring_frames, k = n - f;

				if (k > ring_frames - at)
					k = ring_frames - at;
				memcpy(ring + at * fbytes, chunk + f * fbytes, k * fbytes);
				f += k;
			}
			wr += n;
			store_rel(&ctl->wr, wr);
		} else {
			ctl->full_waits++;
		}
		nxt = load_acq(&ctl->next_refill_ns);
		sleep_until(nxt > now_ns() ? nxt + 1000000 : now_ns() + 10000000);
	}
	memset(&sp, 0, sizeof(sp));
	sp.drain = rc ? 0 : 1;
	if (ioctl(fd, ZFRELEASE_IOC_STOP, &sp)) {
		perror("trplay: STOP");
		rc = rc ? rc : 1;
	}
	printf("rate %u\nformat %u\nsecs %u\ntone_dbfs %.1f\nelapsed_ms %llu\nstate %s\nwr %llu\nrd %llu\nqueued %llu\n", rate, fmt, secs,
	       amp ? dbfs : -1000.0, (unsigned long long)((now_ns() - t0) / 1000000), ctl->state < 5 ? states[ctl->state] : "?",
	       (unsigned long long)ctl->wr, (unsigned long long)ctl->rd, (unsigned long long)ctl->queued);
	printf("refills %llu\nrefill_late_max_ns %llu\nunderrun_events %llu\nunderrun_frames %llu\nqueue_empty %llu\n"
	       "usb_packet_errors %llu\nusb_submit_errors %llu\nfb_errors %llu\nfb_q16 0x%08x\nfull_waits %llu\n",
	       (unsigned long long)ctl->refills, (unsigned long long)ctl->refill_late_max_ns, (unsigned long long)ctl->underrun_events,
	       (unsigned long long)ctl->underrun_frames, (unsigned long long)ctl->queue_empty,
	       (unsigned long long)ctl->usb_packet_errors, (unsigned long long)ctl->usb_submit_errors,
	       (unsigned long long)ctl->fb_errors, ctl->fb_q16, (unsigned long long)ctl->full_waits);
	/* the module publishes its final counters (the last transfers' packet errors, the last feedback) before STOP returns */
	if (!rc && (ctl->underrun_events || ctl->queue_empty || ctl->usb_packet_errors || ctl->usb_submit_errors || ctl->fb_errors ||
		    ctl->rd != wr || ctl->state != ZFRELEASE_IDLE))
		rc = 1;
	close(fd);
	return rc;
}
