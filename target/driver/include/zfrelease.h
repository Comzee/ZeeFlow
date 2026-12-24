/* SPDX-License-Identifier: GPL-2.0-only WITH Linux-syscall-note */
/*
 * zfrelease.h: the feed contract between the timed-release module (kernel) and the program that feeds it (the ZeeFlow receiver, or
 * a player's output plugin). The semantics are in CONTRACT.md beside the module; this file is their exact layout and numbers, and
 * both sides compile against it (the kernel with __KERNEL__, user space with <stdint.h>, C11 or C++20). A change here changes both
 * sides: raise ZFRELEASE_ABI when the layout or a meaning moves.
 *
 * One producer (the feeding program), one consumer (the module), one stream at a time:
 *   open("/dev/zfrelease")                     -> one opener at a time (a second open: EBUSY); close() stops a running stream
 *   ioctl(ZFRELEASE_IOC_INFO)                  -> what the bound device offers
 *   mmap(page 0, ZFRELEASE_CTL_BYTES)          -> struct zfrelease_ctl, read-write, normal cached memory
 *   mmap(page 1.., info.ring_map_bytes)        -> the ring: DMA-coherent memory the hardware reads from (no copy);
 *                                                 write-only for the producer (on a Pi 4 it is uncached)
 *   ctl->wr = 0                                -> the producer's reset, before START (START refuses a nonzero wr)
 *   ioctl(ZFRELEASE_IOC_START, &start)         -> format and rate set on the device, queued/rd reset, generation + 1, ARMED
 *   ctl->generation_seen = ctl->generation     -> release: from now on the module reads this stream's wr
 *   ... write frames at wr, publish wr; wait on time, never on the module ...
 *   ioctl(ZFRELEASE_IOC_STOP, &stop)           -> back to IDLE
 */
#ifndef ZFRELEASE_H
#define ZFRELEASE_H

#ifdef __KERNEL__
#include <linux/types.h>
#include <linux/ioctl.h>
typedef __u32 zfrelease_u32;
typedef __u64 zfrelease_u64;
#else
#include <stdint.h>
#include <sys/ioctl.h>
typedef uint32_t zfrelease_u32;
typedef uint64_t zfrelease_u64;
#endif

#define ZFRELEASE_DEV "/dev/zfrelease"
#define ZFRELEASE_MAGIC 0x4c52465au /* "ZFRL", little-endian: says that the page is a zfrelease control page */
#define ZFRELEASE_ABI 1u
#define ZFRELEASE_CTL_BYTES 4096u
#define ZFRELEASE_RING_PGOFF 1u /* the ring's mmap offset is ZFRELEASE_RING_PGOFF x the page size (4096 on the Pis) */

/* Sample formats. The USB back-end offers those the DAC's descriptors give an altsetting for; DSD is not offered */
#define ZFRELEASE_FMT_S32_LE 1u /* 24 valid bits in the upper three bytes, as ALSA's S32_LE: 8 bytes a stereo frame */
#define ZFRELEASE_FMT_S16_LE 2u /* 4 bytes a stereo frame */

/* zfrelease_ctl.state, written by the module */
#define ZFRELEASE_IDLE 0u     /* no stream: START is accepted */
#define ZFRELEASE_ARMED 1u    /* started: the feedback endpoint runs; no data until wr >= start_frames, now >= start_at_ns and a feedback reading is in */
#define ZFRELEASE_RUNNING 2u  /* data is going out; a short ring means silence, counted, never a stop */
#define ZFRELEASE_STOPPING 3u /* STOP is in progress */
#define ZFRELEASE_FAILED 4u   /* the stream failed (device gone, a transfer refused, DMA error): nothing more goes out; STOP returns to IDLE */

struct zfrelease_info {             /* ZFRELEASE_IOC_INFO, filled by the module */
	zfrelease_u32 abi;          /* ZFRELEASE_ABI */
	zfrelease_u32 formats;      /* bit (1 << ZFRELEASE_FMT_x) for each format offered */
	zfrelease_u32 nrates;
	zfrelease_u32 rates[16];    /* the device's rates, ascending (44100 ... 768000: ten at most today) */
	zfrelease_u32 ring_map_bytes; /* length of the ring mapping (page multiple); the usable ring is ctl.ring_bytes, set at START */
	zfrelease_u32 period_us;    /* the refill period (module parameter, 100000 by default) */
	zfrelease_u32 queue_us;     /* the most the hardware queue holds ahead (USB: transfers x transfer length) */
	zfrelease_u32 max_packet_frames; /* the most frames one 125 us USB packet carries at the S32 setting */
	zfrelease_u32 refill_cpu;   /* the CPU the refill runs on, alone: the producer must NOT run there */
	zfrelease_u32 reserved[7];
};

struct zfrelease_start {            /* ZFRELEASE_IOC_START, filled by the producer */
	zfrelease_u32 rate;         /* one of info.rates */
	zfrelease_u32 format;       /* ZFRELEASE_FMT_S32_LE or ZFRELEASE_FMT_S16_LE */
	zfrelease_u32 channels;     /* 2 */
	zfrelease_u32 start_frames; /* frames that must be in the ring (wr) before the first data packet; 0 = two transfers at the highest feedback accepted (+1 %) */
	zfrelease_u64 start_at_ns;  /* CLOCK_MONOTONIC: no data packet before it; 0 = as soon as start_frames are there */
	zfrelease_u32 reserved[4];
};

struct zfrelease_stop {             /* ZFRELEASE_IOC_STOP */
	zfrelease_u32 drain;        /* 1: play the frames below wr as it was at the call (the start threshold bypassed), then stop, within a
				     * bound, else ETIMEDOUT; 0: stop now (CONTRACT.md "Stopping") */
	zfrelease_u32 reserved[3];
};

/*
 * The control page. Every field has ONE writer; the other side only reads. No atomic read-modify-write is used on it by either
 * side: plain 64-bit stores and loads at natural alignment, the indices with release/acquire (CONTRACT.md "Ordering").
 * Frame indices (wr, queued, rd) count frames from 0 at each START and never wrap; frame f is at byte
 * (f % (ring_bytes / frame_bytes)) * frame_bytes of the ring.
 */
struct zfrelease_ctl {
	/* ---- the module's half: bytes 0..2047 ---- */
	zfrelease_u32 magic;        /* ZFRELEASE_MAGIC */
	zfrelease_u32 abi;          /* ZFRELEASE_ABI */
	zfrelease_u32 state;        /* ZFRELEASE_IDLE ... ZFRELEASE_FAILED */
	zfrelease_u32 generation;   /* +1 at each START: indices and counters of a stream are valid only while it is unchanged */
	zfrelease_u32 rate;         /* set at START */
	zfrelease_u32 format;       /* set at START */
	zfrelease_u32 frame_bytes;  /* set at START: 8 or 4 */
	zfrelease_u32 ring_bytes;   /* set at START: the usable ring, a multiple of frame_bytes, <= info.ring_map_bytes */
	zfrelease_u64 queued;       /* frames handed to the hardware queue: rd <= queued <= wr */
	zfrelease_u64 rd;           /* frames played: every frame below rd went out and its ring space is the producer's again */
	zfrelease_u64 rd_ns;        /* CLOCK_MONOTONIC when rd last moved (USB: the completion of the transfer that ended at rd) */
	zfrelease_u64 refill_ns;    /* CLOCK_MONOTONIC of the last refill */
	zfrelease_u64 next_refill_ns; /* when the next refill is due */
	zfrelease_u32 fb_q16;       /* the newest feedback reading: frames per 125 us microframe, unsigned 16.16 (rate = fb_q16 x 8000 / 65536) */
	zfrelease_u32 pad0;
	zfrelease_u64 fb_ns;        /* CLOCK_MONOTONIC when that reading was taken */
	/* counters of the stream (zeroed at START), the module's */
	zfrelease_u64 refills;
	zfrelease_u64 refill_late_max_ns; /* the latest a refill ran after its due time */
	zfrelease_u64 underrun_events;    /* refills that found fewer frames than the transfer needed */
	zfrelease_u64 underrun_frames;    /* frames of silence sent in their place */
	zfrelease_u64 queue_empty;        /* refills that found the hardware queue already run out (a gap in the output) */
	zfrelease_u64 usb_packet_errors;  /* data packets that completed with an error status */
	zfrelease_u64 usb_submit_errors;  /* transfers the host controller refused */
	zfrelease_u64 fb_errors;          /* feedback packets with an error status or an implausible value (not used); a failed
					   * feedback transfer counts at least one (CONTRACT.md "Stopping") */
	zfrelease_u64 rd_seq;             /* even: rd and rd_ns agree; odd: a completion is updating them. Read rd, rd_ns as a pair
					   * only between two equal even loads of rd_seq; an odd load starts the read again
					   * (CONTRACT.md "The rd/rd_ns pair") */
	zfrelease_u64 module_reserved[236]; /* zero; the module's half ends at byte 2048 */

	/* ---- the producer's half: bytes 2048..4095 (its own cache lines: nothing of the module's shares them) ---- */
	zfrelease_u64 wr;           /* frames written: every frame below wr is in the ring; release-stored after the frames */
	zfrelease_u32 generation_seen; /* the generation the producer writes for, release-stored after START; the module uses wr only while it
					* equals generation (CONTRACT.md "Starting"). The producer stores wr = 0 before START. */
	zfrelease_u32 pad1;
	zfrelease_u64 full_waits;   /* times the producer found too little room and waited (the producer's counter) */
	zfrelease_u64 producer_reserved[253]; /* zero; the page ends at byte 4096 */
};

#ifdef __cplusplus
static_assert(sizeof(struct zfrelease_ctl) == ZFRELEASE_CTL_BYTES, "zfrelease_ctl is one page");
static_assert(__builtin_offsetof(struct zfrelease_ctl, wr) == 2048, "the producer's half starts at 2048");
static_assert(__builtin_offsetof(struct zfrelease_ctl, rd_seq) == 152, "rd_seq follows the counters");
#elif defined(__KERNEL__)
_Static_assert(sizeof(struct zfrelease_ctl) == ZFRELEASE_CTL_BYTES, "zfrelease_ctl is one page");
_Static_assert(__builtin_offsetof(struct zfrelease_ctl, wr) == 2048, "the producer's half starts at 2048");
_Static_assert(__builtin_offsetof(struct zfrelease_ctl, rd_seq) == 152, "rd_seq follows the counters");
#endif

#define ZFRELEASE_IOC_MAGIC 'Q'
#define ZFRELEASE_IOC_INFO _IOR(ZFRELEASE_IOC_MAGIC, 1, struct zfrelease_info)
#define ZFRELEASE_IOC_START _IOW(ZFRELEASE_IOC_MAGIC, 2, struct zfrelease_start)
#define ZFRELEASE_IOC_STOP _IOW(ZFRELEASE_IOC_MAGIC, 3, struct zfrelease_stop)

#endif /* ZFRELEASE_H */
