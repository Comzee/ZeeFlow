/* SPDX-License-Identifier: GPL-2.0-only */
/*
 * i2score.h: the I2S back-end's logic that needs no kernel: the DMA control-block ring
 * that feeds the BCM2711's PCM block, where the DMA is and what it has read, the refill's decisions (data, silence for an
 * underrun, deferral, the drain's end), and the clock arithmetic of the PCM clock. The module (zfrelease_i2s.c) and the host unit
 * tests (test/test_i2score.c) compile the same i2score.c; nothing here sleeps, allocates, locks, reads a clock or touches a
 * register. The ring's geometry (ring, guard, silence) is trcore.c's (trc_geom_init). The design: DESIGN.md
 * "The I2S back-end"; the feed contract: CONTRACT.md.
 *
 * The output timeline is a ring of I2C_NSLOTS slots of I2C_SLOT_FRAMES frames each; the DMA runs round it for as long as a
 * stream is armed or running, never stopping and never raising an interrupt. Each slot is three control blocks:
 *   D  `a` frames from the ring (0 <= a <= I2C_SLOT_FRAMES; a = 0: the slot's whole length from the silence area), DREQ-paced
 *   Z  the rest of the slot, I2C_SLOT_FRAMES - a frames, from the silence area (used only when 0 < a < I2C_SLOT_FRAMES)
 *   X  a 4-byte memory copy that writes the silence area's address into D's source: once the DMA has played a slot, the slot
 *      plays silence until the refill writes it again, so a refill that comes too late gives silence, never stale audio.
 * D.next is X (a = 0 or a full slot) or Z; Z.next is X; X.next is the next slot's D, fixed. Every slot lasts exactly
 * I2C_SLOT_FRAMES frames on the wire, so the DMA's place in the timeline is a slot sequence number. The refill writes a slot only
 * when it is at least margin_slots ahead of the slot the DMA is in, and checks after its writes that the DMA has not reached the
 * first slot it wrote.
 */
#ifndef I2SCORE_H
#define I2SCORE_H

#include "trcore.h"

#define I2C_SLOT_FRAMES 256u   /* frames a slot: 2048 bytes of S32 stereo, the guard's and the silence area's size (trc_geom) */
#define I2C_SLOT_BYTES 2048u   /* the most bytes one slot reads (trc_geom's max_packet_bytes) */
#define I2C_NSLOTS 2048u       /* the control-block ring: 2048 slots, 3 blocks each, 192 KiB (a lap of 0.68 s at 768 kHz) */
#define I2C_FRAME_BYTES 8u     /* S32_LE stereo: the only format of the I2S output */
#define I2C_FIFO_FRAMES 32u    /* the PCM block's TX FIFO: 64 words */
#define I2C_MARGIN_US 2000u    /* the least the refill stays ahead of the DMA when it writes a slot (then + 1 slot) */
#define I2C_NONE (~0ull)

/* ---------- the DMA (drivers/dma/bcm2835-dma.c's names; the BCM2711's legacy channels) ---------- */

/* one control block as the DMA reads it: 8 words, 32-byte aligned */
struct i2c_cb {
	u32 ti, src, dst, len, stride, next, rsv[2];
};
#define I2C_CB_BYTES 32u
#define I2C_CB_PER_SLOT 3u
enum { I2C_CB_D = 0, I2C_CB_Z = 1, I2C_CB_X = 2 };

#define I2C_TI_WAIT_RESP (1u << 3)
#define I2C_TI_D_INC (1u << 4)
#define I2C_TI_D_DREQ (1u << 6)
#define I2C_TI_S_INC (1u << 8)
#define I2C_TI_PERMAP(x) (((x) & 31u) << 16)
/* the TI of the stock driver's cyclic transfer to the PCM FIFO (bcm2835_dma_prep_dma_cyclic, DMA_MEM_TO_DEV, no burst, no wide) */
#define I2C_TI_AUDIO(dreq) (I2C_TI_WAIT_RESP | I2C_TI_D_DREQ | I2C_TI_S_INC | I2C_TI_PERMAP(dreq))
/* X: memory to memory, 4 bytes, no DREQ */
#define I2C_TI_CLEAR (I2C_TI_WAIT_RESP | I2C_TI_S_INC | I2C_TI_D_INC)

/* the bus addresses the control blocks carry (the DMA's view: RAM at 0xc0000000, peripherals at 0x7e000000) */
struct i2c_map {
	u32 cb_bus;    /* slot 0's D; slot j's D at cb_bus + j x 96, its Z + 32, its X + 64 */
	u32 nslots;
	u32 buf_bus;   /* byte 0 of the ring buffer (trc_geom offsets are from it) */
	u32 zero_off;  /* the silence area, from byte 0 (trc_geom zero_off) */
	u32 konst_bus; /* a word in the control-block memory that holds buf_bus + zero_off: X's source */
	u32 fifo_bus;  /* the PCM block's FIFO_A (its reg + 4, untranslated) */
	u32 dreq;      /* the PCM's TX DREQ (the node's `dmas` "tx" cell: 2) */
};

/* slot j's three control blocks for `a` frames of the ring at byte offset `off` from the buffer's start (a = 0: silence) */
void i2c_slot_cbs(const struct i2c_map *m, u32 j, u32 a, u32 off, struct i2c_cb cb[I2C_CB_PER_SLOT]);

/* the slot and block a CONBLK_AD value names: 0, or -1 when it is none of ours (not in the ring, not on a block boundary) */
int i2c_locate(const struct i2c_map *m, u32 conblk, u32 *slot, u32 *cb);

/* ---------- the stream ---------- */

struct i2c_cfg {
	u32 rate;
	u32 nslots;       /* I2C_NSLOTS (the tests use others) */
	u32 margin_slots; /* the refill writes no slot closer than this to the DMA's */
	u32 target_slots; /* each refill fills the timeline this far ahead of the DMA's slot (queue_us) */
	u32 min_slots;    /* below this a short ring is an underrun (silence written); at or above it the refill waits */
	u32 period_frames; /* rate x period_us / 10^6: the default start threshold is two of these */
};
/* the slot counts of a rate: margin = ceil(I2C_MARGIN_US of frames / slot) + 1, target = ceil(queue_us / slot time), min =
 * ceil(min_ahead_us / slot time). 0, or -1 when they do not fit: min_slots must exceed margin_slots, target_slots must be at
 * least min_slots and target_slots + margin_slots + 2 at most half the ring of slots (the position's laps are told apart). */
int i2c_cfg_init(struct i2c_cfg *c, u32 rate, u32 nslots, u32 period_us, u32 queue_us, u32 min_ahead_us);

/* what each slot of the control-block ring carries in this stream (the refill's own record; the DMA never reads it) */
struct i2c_slot {
	u64 seq; /* the slot sequence number it was written for, I2C_NONE: not written in this stream */
	u64 f;   /* the stream frame of its first data frame */
	u32 a;   /* its data frames */
	u32 off; /* their byte offset from the buffer's start */
};

struct i2c_stream {
	struct trc_geom g;
	struct i2c_cfg c;
	struct i2c_slot *slot; /* c.nslots */
	bool started;          /* data started: g_h is the horizon */
	bool have_last;
	u64 g_h;       /* the next slot sequence to write: every slot from it on plays silence */
	u64 rp;        /* the next slot whose end moves rd */
	u64 queued;    /* frames written into slots */
	u64 rd;        /* frames the DMA has read */
	u64 last_g;    /* the last slot written with data */
	/* the stream's counters */
	u64 underrun_events, underrun_frames, queue_empty, gap_frames, deferred, guard_copies, slots_written;
};

/* a stream from slot sequence 0 (the DMA starts at slot 0, everything silence); `slot` holds c->nslots entries */
void i2c_stream_init(struct i2c_stream *st, const struct trc_geom *g, const struct i2c_cfg *c, struct i2c_slot *slot);

/* slots the DMA plays in elapsed_ns at the rate (rounded down) */
u64 i2c_est_slots(u64 elapsed_ns, u32 rate);
/* the sequence number of the slot the DMA is in: congruent to j modulo nslots, at or after g_prev, nearest g_prev + est */
u64 i2c_track(u64 g_prev, u32 j, u32 nslots, u64 est);
/* frames of slot sequence gnow's data the DMA has read: all of them past D (in Z or X), in D the bytes from D's source to
 * the source register (0 when the register is outside the slot's data: a block loading, or a replayed slot), none when the slot
 * was not written for gnow */
u32 i2c_slot_read(const struct i2c_stream *st, const struct i2c_map *m, u64 gnow, u32 cb, u32 src);
/* the DMA is in slot gnow and has read `read` frames of it: rd moves over every data slot below gnow (all of them when gnow is
 * past the horizon) and to the read part of gnow's. Returns rd (never less than before). */
u64 i2c_advance(struct i2c_stream *st, u64 gnow, u32 read);

/* the last look at the DMA: the slot sequence it was in, when, and its block and source register then */
struct i2c_obs {
	u64 g, t_ns;
	u32 cb, src;
};
/* the start of a stream: the DMA starts at slot 0's D at t_ns */
void i2c_obs_init(struct i2c_obs *o, u64 t_ns);
/*
 * A look at the DMA: its control block (CONBLK_AD) and source register, read at now_ns. 0 and *gnow, with rd moved
 * (i2c_slot_read, i2c_advance) and the look remembered; -1: the block is none of ours; -2 (check_stall): neither the slot, the
 * block nor the source moved since the last look (a refill period: many slots at every rate), the DMA is stalled. On -1 and -2
 * nothing changes.
 */
int i2c_observe(struct i2c_stream *st, const struct i2c_map *m, struct i2c_obs *o, u32 conblk, u32 src, u64 now_ns, bool check_stall,
		u64 *gnow);
/* ---------- the clocks kept running between streams (idle_clocks=1) ---------- */

/*
 * Parked: after a STOP the DMA runs on round the ring and the PCM block and its clock stay on, all silence. i2c_park points every
 * slot's D at the silence area (one aligned word a slot, the store X itself makes after each slot), in ring order from slot `from`
 * (the one after the DMA's: the slots it reaches first are silenced first) round to from - 1: a slot the DMA has not loaded plays
 * silence from then on, the one it is in plays out. Nothing else is written and nothing needs the CPU after.
 */
void i2c_park(struct i2c_cb *cbs, const struct i2c_map *m, u32 from);
/*
 * The last data slot of a park: the DMA was in slot sequence g_a just before i2c_park(from = g_a + 1), and in ring slot slot_b,
 * block cb_b, source src_b just after it (the stores of g_a + 1 first, within a microsecond; preemption off). Still in g_a's slot:
 * g_a (every later slot loads its D after its store). g_a + 1 only when the DMA is in the next slot's D reading the ring (loaded
 * before its store). Anywhere else past g_a (the next slot's D reading the silence area, its Z or X, a later slot) the next slot's
 * D may have run before or after its store, which no register tells apart once it has completed (a short D then Z): g_a, so that
 * slot is not counted (an under-count of at most its frames, never a frame redirected to silence counted as played). rd then moves
 * over every data slot up to the end and no further (i2c_park_rd).
 */
u64 i2c_park_end(const struct i2c_map *m, u64 g_a, u32 slot_b, u32 cb_b, u32 src_b);
/* the park's last accounting: rd over every data slot up to g_end (i2c_advance(st, g_end + 1, 0)); true only if that moved rd, so
 * the caller publishes rd and its time only then (a STOP of an ARMED stream, or of a drained one, leaves rd and rd_ns as they are) */
bool i2c_park_rd(struct i2c_stream *st, u64 g_end);
/* a stream that joins a running ring: the DMA was in ring slot `slot`, block cb, source src at t_ns (one look). The stream's slot
 * sequence then runs from `slot` (congruent modulo nslots), so the first refill puts the horizon margin_slots past it and every
 * data slot starts on a slot boundary of the running timeline */
void i2c_obs_join(struct i2c_obs *o, u32 slot, u32 cb, u32 src, u64 t_ns);

/* what the module knows of the parked ring (on: the clocks run idle) */
struct i2c_idle {
	bool on;
	u32 rate;     /* the rate it runs at */
	u32 zero_off; /* the silence area the parked slots read */
};
/* two looks at the running DMA and the PCM block, a little apart, and whether the divider is what the clock mode holds */
struct i2c_join_look {
	bool active, dma_err, txerr, div_ok;
	u32 conblk1, src1, conblk2, src2;
};
/* START on a parked ring: I2C_JOIN_OK (join it: no clock is stopped), or why the clocks are stopped and started afresh */
enum { I2C_JOIN_OK = 0, I2C_JOIN_COLD, I2C_JOIN_RATE, I2C_JOIN_GEOM, I2C_JOIN_DMA, I2C_JOIN_FIFO, I2C_JOIN_CLOCK, I2C_JOIN_N };
int i2c_join_check(const struct i2c_idle *p, const struct i2c_map *m, u32 rate, u32 zero_off, const struct i2c_join_look *l);
/* its name: ok, cold, rate, geometry, dma, fifo, clock */
const char *i2c_join_name(int why);

/*
 * The life of the clocks between streams, shared by the module and the unit model: what runs (the clock, the DMA, the
 * refill thread), whether the ring is parked, the counts, and the divider to put back when the clock stops.
 */
struct i2c_life {
	struct i2c_idle idle;
	bool clk_on, dma_on, thread;
	bool restore;  /* a divider other than the clock driver's may be in the register: div_fw goes back when the clock stops */
	u32 div_fw;
	u64 starts_cold, starts_joined, starts_restarted, idle_parks, park_failures, idle_refills;
	int last_restart; /* I2C_JOIN_* of the last START that stopped parked clocks; I2C_JOIN_OK: none yet */
	int last_park_fail; /* I2C_PARK_* of the last park refused; I2C_PARK_OK: none */
};
/* STOP: park the ring (I2C_STOP_PARK) only with idle_clocks, nothing closing (unload, shutdown), a stream that did not fail, a final
 * look at the DMA that succeeded and the clock on; else everything off (I2C_STOP_OFF) */
enum { I2C_STOP_OFF = 0, I2C_STOP_PARK = 1 };
int i2c_life_stop_way(const struct i2c_life *L, bool idle_clocks, bool closing, bool failed, bool look_ok);
/* the refill thread is gone (every STOP, first) */
void i2c_life_stopped(struct i2c_life *L);
/* whether a park holds, after the DMA was waited off its slot: it moved, it is active with no error, the PCM block on and no FIFO
 * underrun since the last refill (TXERR: the wire had a gap, the timeline is not kept). I2C_PARK_OK or why not. A TXERR seen is
 * counted in *fifo_errors whatever the reason returned (a stuck or faulted DMA with an underrun counts the underrun too) */
enum { I2C_PARK_OK = 0, I2C_PARK_STUCK, I2C_PARK_DMA, I2C_PARK_FIFO, I2C_PARK_N };
int i2c_park_check(bool moved, bool active, bool dma_err, bool txerr, u64 *fifo_errors);
const char *i2c_park_name(int why);
/* the park's outcome: I2C_PARK_OK parks (idle on at rate, its silence area); else counted, and the caller stops everything */
void i2c_life_park_done(struct i2c_life *L, int why, u32 rate, u32 zero_off);
/* everything stopped (the clock, the DMA, the thread; not parked): the divider to write back once the clock is off, 0 for none */
u32 i2c_life_off(struct i2c_life *L);
/* a START, with i2c_join_check's answer when parked (I2C_JOIN_COLD when not): true, it joins (counted); false, it starts the
 * clocks afresh, and when they were parked it counts the restart and the caller stops them first (i2c_life_off) */
bool i2c_life_start(struct i2c_life *L, int join_why);
/* the clocks started from off (a cold START that got them running) */
void i2c_life_cold(struct i2c_life *L, bool restore, u32 div_fw);
/* one refill: counted in idle_refills when it runs while parked (never: the thread is gone) */
void i2c_life_refill(struct i2c_life *L);

/* the check after a refill's writes: the DMA, read again at now_ns (CONBLK_AD), has reached the first slot written, first_g
 * (or is at no block of ours): true, the refill raced the DMA. o is the look the refill wrote from. */
bool i2c_raced(const struct i2c_map *m, const struct i2c_obs *o, u32 conblk, u64 now_ns, u64 first_g, u32 rate);

/* one slot the refill writes: its index in the ring, its data frames, their byte offset, and the bytes of the ring's head to
 * copy to the guard first (0: none) */
typedef void (*i2c_emit_fn)(void *ctx, u32 j, u32 a, u32 off, u32 guard_len);

struct i2c_out {
	u32 written;   /* slots written */
	u64 first_g;   /* the first slot written (valid when written) */
	bool gap;      /* the DMA had reached the horizon (or come within the margin): a gap of silence on the wire */
	bool underrun; /* a slot was written short of frames, with silence (counted) */
	bool deferred; /* the refill stopped short of the target to wait for frames */
	bool done;     /* draining and every frame up to the drain's end is in a slot */
};

/*
 * One refill with the DMA in slot gnow, the producer's frames up to wr_eff (trc_wr_eff) and the drain flag: the first refill
 * puts the horizon margin_slots ahead of the DMA; a horizon the DMA has reached (or come within the margin of) is a gap
 * (queue_empty, its slots' frames in gap_frames; not in a drain whose frames are all in slots) and moves to the margin. Then
 * slots are written from the horizon until the timeline reaches target_slots ahead: a full slot when the ring holds one; when it
 * does not, draining: what is left (the rest silence, not counted) and then nothing; else, while the timeline reaches min_slots
 * ahead, the refill waits (deferred); below that the slot carries what there is and silence (underrun_frames; underrun_events
 * once a refill). emit is called for each slot before the stream's record of it changes.
 */
void i2c_refill(struct i2c_stream *st, u64 gnow, u64 wr_eff, bool drain, i2c_emit_fn emit, void *ctx, struct i2c_out *o);

/* a drain to frame w is over: every frame below w is in a slot and read, and the DMA has left the last data slot by a whole
 * slot of silence (the FIFO's frames are out) */
bool i2c_drained(const struct i2c_stream *st, u64 gnow, u64 w);

/* ---------- the PCM clock (drivers/clk/bcm/clk-bcm2835.c: a MASH clock, 12.12 divider, parents xosc and plld_per) ---------- */

/* the 12.12 divider the clock driver writes for want_hz from parent_hz (bcm2835_clock_choose_div: rounded down, 2.0 to 4095.0) */
u32 i2c_cm_div(u64 parent_hz, u64 want_hz);
/* the average rate that divider gives, in milli-hertz (the driver's own clk_get_rate rounds it down to hertz) */
u64 i2c_cm_mhz(u64 parent_hz, u32 div);
/* the average rate's error against want_hz, parts per billion (rounded toward zero) */
s64 i2c_cm_err_ppb(u64 parent_hz, u32 div, u64 want_hz);
/* the low-jitter metric the driver ranks parents by (bcm2835_clock_choose_div_and_prate with low_jitter): the average rate
 * less the larger of its distances to the two integer dividers' rates; the parent whose metric is nearest want_hz is used */
u64 i2c_cm_metric(u64 parent_hz, u64 want_hz);
/* the index (0 .. n-1) of the parent the driver picks for want_hz: the first whose metric is strictly nearest */
u32 i2c_cm_pick(const u64 *parent_hz, u32 n, u64 want_hz);
/* fb_q16 of a bit clock: its frame rate (bclk / 64) as frames per 125 us, 16.16, rounded down, from parent and divider */
u32 i2c_fb_q16(u64 parent_hz, u32 div);

/* whether a rate is offered: the clock framework's answer for its bit clock (clk_round_rate of rate x 64, which the
 * clock driver rounds down to the hertz) against the rate x 64 asked for. *err_ppb: the error, parts per billion, rounded toward
 * zero. I2C_RATE_OK when the rate is at most max_rate and the offered bit clock is within max_err_ppb of rate x 64 (with the
 * driver's one hertz of rounding on top); I2C_RATE_ABOVE_MAX above max_rate (the load parameter); I2C_RATE_CLOCK when the clock
 * cannot make it (nothing offered, or too far off). */
enum { I2C_RATE_OK = 0, I2C_RATE_ABOVE_MAX = 1, I2C_RATE_CLOCK = 2 };
int i2c_rate_check(u32 rate, u64 offered_hz, u32 max_rate, u32 max_err_ppb, s64 *err_ppb);

#endif /* I2SCORE_H */
