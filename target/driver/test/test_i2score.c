// SPDX-License-Identifier: GPL-2.0-only
/*
 * test_i2score.c: the host unit tests of the I2S back-end's logic (i2score.h says what each function is).
 * Each function has its own proof, and a simulated stream runs the refill exactly as the module does (i2c_observe, the start
 * rule, trc_wr_eff, i2c_refill with the slots written into a simulated control-block memory, the race check, the drain's end)
 * against a model of the DMA and the PCM FIFO's consumer: the model loads each control block from that memory when it reaches it
 * (a snapshot, as the DMA does), reads the frames from the simulated ring at the frame clock, executes the clearing blocks, and
 * gives its CONBLK_AD and SOURCE_AD to the refill. Every frame the producer wrote must come out once, in order, with silence
 * only where an underrun or a gap was counted, and rd must be exactly the frames the DMA has read. test.sh runs this, then each
 * planted error of i2score.c, which must fail it. Exit 0: every check passed; 1: a check failed (its line says which).
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "../i2score.h"

static int failures, checks;

#define CHECK(cond, ...)                                                                                                       \
	do {                                                                                                                   \
		checks++;                                                                                                      \
		if (!(cond)) {                                                                                                 \
			failures++;                                                                                            \
			printf("FAIL %s:%d: ", __func__, __LINE__);                                                            \
			printf(__VA_ARGS__);                                                                                   \
			printf("\n");                                                                                          \
		}                                                                                                              \
	} while (0)

static const u32 rates[] = { 44100, 48000, 88200, 96000, 176400, 192000, 352800, 384000, 705600, 768000 };
#define NRATES (sizeof(rates) / sizeof(rates[0]))
#define C I2C_SLOT_FRAMES
#define BUF_BUS 0xc0100000u
#define CB_BUS 0xc8000000u
#define FIFO_BUS 0x7e203004u
#define MB4 (4u << 20)

static struct i2c_map map_of(u32 nslots, u32 zero_off)
{
	struct i2c_map m;

	m.cb_bus = CB_BUS;
	m.nslots = nslots;
	m.buf_bus = BUF_BUS;
	m.zero_off = zero_off;
	m.konst_bus = CB_BUS + nslots * I2C_CB_PER_SLOT * I2C_CB_BYTES;
	m.fifo_bus = FIFO_BUS;
	m.dreq = 2;
	return m;
}

/* ---------- per-function proofs ---------- */

static void test_slot_cbs(void)
{
	struct i2c_map m = map_of(I2C_NSLOTS, MB4 - 2048);
	struct i2c_cb cb[3];
	u32 base, j;

	/* the stock driver's TI for a cyclic transfer to the PCM FIFO on DREQ 2: WAIT_RESP | D_DREQ | S_INC | PERMAP(2) */
	CHECK(I2C_TI_AUDIO(2) == 0x00020148u, "the audio TI 0x%08x", I2C_TI_AUDIO(2));
	CHECK(I2C_TI_CLEAR == 0x118u, "the clearing TI 0x%08x", I2C_TI_CLEAR);
	for (j = 0; j < I2C_NSLOTS; j += 341) {
		base = CB_BUS + j * 96;
		/* a full slot: D reads 256 frames from the ring, then X */
		i2c_slot_cbs(&m, j, C, 4096, cb);
		CHECK(cb[0].ti == I2C_TI_AUDIO(2) && cb[0].src == BUF_BUS + 4096 && cb[0].dst == FIFO_BUS && cb[0].len == 2048 &&
			      cb[0].next == base + 64 && cb[0].stride == 0,
		      "slot %u full D: ti 0x%x src 0x%x len %u next 0x%x", j, cb[0].ti, cb[0].src, cb[0].len, cb[0].next);
		CHECK(cb[2].ti == I2C_TI_CLEAR && cb[2].src == m.konst_bus && cb[2].dst == base + 4 && cb[2].len == 4 &&
			      cb[2].next == CB_BUS + ((j + 1) % I2C_NSLOTS) * 96,
		      "slot %u X: src 0x%x dst 0x%x len %u next 0x%x", j, cb[2].src, cb[2].dst, cb[2].len, cb[2].next);
		CHECK(cb[0].rsv[0] == 0 && cb[0].rsv[1] == 0 && cb[2].rsv[0] == 0 && cb[2].rsv[1] == 0, "reserved words zero");
		/* a short slot: D the frames, Z the rest from the silence area, then X */
		i2c_slot_cbs(&m, j, 100, 8, cb);
		CHECK(cb[0].src == BUF_BUS + 8 && cb[0].len == 800 && cb[0].next == base + 32, "slot %u short D: len %u next 0x%x", j,
		      cb[0].len, cb[0].next);
		CHECK(cb[1].ti == I2C_TI_AUDIO(2) && cb[1].src == BUF_BUS + MB4 - 2048 && cb[1].dst == FIFO_BUS &&
			      cb[1].len == (C - 100) * 8 && cb[1].next == base + 64,
		      "slot %u Z: src 0x%x len %u next 0x%x", j, cb[1].src, cb[1].len, cb[1].next);
		CHECK(cb[0].len + cb[1].len == 2048, "a short slot lasts a slot");
		/* silence: D the whole slot from the silence area, then X */
		i2c_slot_cbs(&m, j, 0, 12345, cb);
		CHECK(cb[0].src == BUF_BUS + MB4 - 2048 && cb[0].len == 2048 && cb[0].next == base + 64, "slot %u silence D: src 0x%x",
		      j, cb[0].src);
		/* the last frame below a slot */
		i2c_slot_cbs(&m, j, C - 1, 0, cb);
		CHECK(cb[0].len == (C - 1) * 8 && cb[1].len == 8 && cb[0].next == base + 32, "slot %u of 255 frames", j);
	}
	i2c_slot_cbs(&m, I2C_NSLOTS - 1, C, 0, cb);
	CHECK(cb[2].next == CB_BUS, "the last slot's X goes back to slot 0: 0x%x", cb[2].next);
}

static void test_locate(void)
{
	struct i2c_map m = map_of(I2C_NSLOTS, MB4 - 2048);
	u32 s, c, k;

	for (k = 0; k < I2C_NSLOTS * 3; k++) {
		s = c = 99999;
		CHECK(i2c_locate(&m, CB_BUS + k * 32, &s, &c) == 0 && s == k / 3 && c == k % 3, "block %u: slot %u cb %u", k, s, c);
	}
	CHECK(i2c_locate(&m, CB_BUS + I2C_NSLOTS * 96, &s, &c) == -1, "the constant word past the last block is no block");
	CHECK(i2c_locate(&m, CB_BUS - 32, &s, &c) == -1, "below the ring");
	CHECK(i2c_locate(&m, CB_BUS + 16, &s, &c) == -1, "not on a block boundary");
	CHECK(i2c_locate(&m, 0, &s, &c) == -1, "0 (an idle channel)");
}

static void test_cfg(void)
{
	struct i2c_cfg c;
	unsigned i;

	for (i = 0; i < NRATES; i++) {
		u32 r = rates[i];
		u64 den = 1000000ull * C;

		CHECK(i2c_cfg_init(&c, r, I2C_NSLOTS, 100000, 300000, 150000) == 0, "the module's defaults fit %u", r);
		CHECK(c.margin_slots == (u32)((2000ull * r + den - 1) / den) + 1, "margin at %u: %u", r, c.margin_slots);
		CHECK((u64)c.target_slots * den >= 300000ull * r && (u64)(c.target_slots - 1) * den < 300000ull * r, "target at %u: %u",
		      r, c.target_slots);
		CHECK((u64)c.min_slots * den >= 150000ull * r && (u64)(c.min_slots - 1) * den < 150000ull * r, "min at %u: %u", r,
		      c.min_slots);
		CHECK(c.period_frames == r / 10, "period frames at %u: %u", r, c.period_frames);
		/* the margin is at least I2C_MARGIN_US and a slot */
		CHECK((u64)(c.margin_slots - 1) * C * 1000000 >= (u64)I2C_MARGIN_US * r, "margin covers 2 ms at %u", r);
	}
	CHECK(i2c_cfg_init(&c, 384000, I2C_NSLOTS, 100000, 300000, 150000) == 0 && c.margin_slots == 4 && c.target_slots == 450 &&
		      c.min_slots == 225,
	      "384k: margin %u target %u min %u", c.margin_slots, c.target_slots, c.min_slots);
	CHECK(i2c_cfg_init(&c, 44100, I2C_NSLOTS, 100000, 300000, 150000) == 0 && c.margin_slots == 2 && c.target_slots == 52 &&
		      c.min_slots == 26,
	      "44.1k: margin %u target %u min %u", c.margin_slots, c.target_slots, c.min_slots);
	CHECK(i2c_cfg_init(&c, 768000, I2C_NSLOTS, 100000, 300000, 150000) == 0 && c.margin_slots == 7 && c.target_slots == 900 &&
		      c.min_slots == 450,
	      "768k: margin %u target %u min %u", c.margin_slots, c.target_slots, c.min_slots);
	/* the lap: target + margin + 2 at most half the ring of slots (1024 of 2048) */
	CHECK(i2c_cfg_init(&c, 768000, I2C_NSLOTS, 100000, 338333, 150000) == 0 && c.target_slots == 1015,
	      "338.333 ms at 768k: 1015 + 7 + 2 fits");
	CHECK(i2c_cfg_init(&c, 768000, I2C_NSLOTS, 100000, 338334, 150000) == -1, "338.334 ms at 768k (1016 + 7 + 2) does not fit the lap");
	CHECK(i2c_cfg_init(&c, 768000, 1024, 100000, 300000, 150000) == -1, "768k does not fit 1024 slots");
	CHECK(i2c_cfg_init(&c, 48000, 64, 20000, 60000, 30000) == 0, "the small geometry of the simulation");
	CHECK(i2c_cfg_init(&c, 384000, I2C_NSLOTS, 100000, 300000, 2000) == -1, "min_slots must exceed the margin");
	CHECK(i2c_cfg_init(&c, 384000, I2C_NSLOTS, 100000, 300000, 2666) == -1, "min_slots equal to the margin (4) is refused too");
	CHECK(i2c_cfg_init(&c, 384000, I2C_NSLOTS, 100000, 300000, 2667) == 0 && c.min_slots == 5, "min_slots 5 over margin 4");
	CHECK(i2c_cfg_init(&c, 384000, I2C_NSLOTS, 100000, 100000, 150000) == -1, "the target below min_slots");
	CHECK(i2c_cfg_init(&c, 0, I2C_NSLOTS, 100000, 300000, 150000) == -1, "rate 0");
}

static void test_track(void)
{
	const u32 n = I2C_NSLOTS;
	u64 g0, g;
	u32 d, k;

	CHECK(i2c_est_slots(0, 384000) == 0 && i2c_est_slots(1000000000ull, 384000) == 1500, "a second at 384k is 1500 slots: %llu",
	      (unsigned long long)i2c_est_slots(1000000000ull, 384000));
	CHECK(i2c_est_slots(1000000000ull, 44100) == 172, "a second at 44.1k: 172 slots (172.27)");
	CHECK(i2c_est_slots(~0ull, 384000) == 1500000, "capped at 1000 s");
	for (g0 = 0; g0 < 5000; g0 += 777) {
		for (d = 0; d < n; d += 37) {
			for (k = 0; k < 4; k++) {
				u64 truth = g0 + d + (u64)k * n;
				u32 j = (u32)(truth % n);

				g = i2c_track(g0, j, n, truth - g0);
				CHECK(g == truth, "from %llu, %u ahead, %u laps: %llu", (unsigned long long)g0, d, k, (unsigned long long)g);
				/* the estimate off by a few slots either way */
				g = i2c_track(g0, j, n, truth - g0 + 3);
				CHECK(g == truth, "estimate 3 high");
				if (truth - g0 >= 3) {
					g = i2c_track(g0, j, n, truth - g0 - 3);
					CHECK(g == truth, "estimate 3 low");
				}
			}
		}
	}
	/* no estimate (a look right after the last): the slot itself, never behind the last look */
	CHECK(i2c_track(1000, 1000 % n, n, 0) == 1000, "the same slot");
	CHECK(i2c_track(1000, (1000 + n - 1) % n, n, 0) == 1000 + n - 1, "never behind: a slot one back is a lap less one ahead");
}

/* a stream on the module's geometry at rate r; slots on the heap (the caller frees) */
static void stream_at(struct i2c_stream *st, u32 r, u32 nslots, u32 alloc)
{
	struct i2c_cfg c;
	struct trc_geom g;
	struct i2c_slot *slots = calloc(nslots, sizeof(*slots));

	if (!slots)
		abort();
	if (i2c_cfg_init(&c, r, nslots, 100000, 300000, 150000) ||
	    trc_geom_init(&g, alloc, 4096, I2C_FRAME_BYTES, I2C_SLOT_BYTES, (u64)c.target_slots * C))
		abort();
	i2c_stream_init(st, &g, &c, slots);
}

struct emits {
	u32 n;
	u32 j[2048], a[2048], off[2048], guard[2048];
};

static void emit_rec(void *ctx, u32 j, u32 a, u32 off, u32 guard_len)
{
	struct emits *e = ctx;

	if (e->n < 2048) {
		e->j[e->n] = j;
		e->a[e->n] = a;
		e->off[e->n] = off;
		e->guard[e->n] = guard_len;
	}
	e->n++;
}

static void test_refill_table(void)
{
	struct i2c_stream st;
	struct i2c_out o;
	struct emits *e = calloc(1, sizeof(*e));
	struct i2c_map m;
	u32 M, T, Tm, i;
	u64 g;

	if (!e)
		abort();
	stream_at(&st, 48000, I2C_NSLOTS, MB4);
	m = map_of(I2C_NSLOTS, st.g.zero_off);
	M = st.c.margin_slots;
	T = st.c.target_slots;
	Tm = st.c.min_slots;
	CHECK(M == 2 && T == 57 && Tm == 29, "48k: margin %u target %u min %u", M, T, Tm);

	/* the first refill: the horizon margin_slots ahead, full slots from the ring's start while the ring has them */
	i2c_refill(&st, 100, 30 * C, false, emit_rec, e, &o);
	CHECK(st.started && o.first_g == 100 + M && e->j[0] == (100 + M) % I2C_NSLOTS && !o.gap, "the first slot at the margin: %llu",
	      (unsigned long long)o.first_g);
	CHECK(o.written == 30 && st.queued == 30 * C && st.g_h == 100 + M + 30, "30 full slots: %u, queued %llu", o.written,
	      (unsigned long long)st.queued);
	CHECK(o.deferred && !o.underrun && st.deferred == 1, "then the refill waits: the timeline reaches %u >= min %u", M + 30, Tm);
	for (i = 0; i < 30; i++)
		CHECK(e->a[i] == C && e->off[i] == i * 2048 && e->guard[i] == 0, "slot %u: a %u off %u", i, e->a[i], e->off[i]);
	/* 20 slots of frames would not reach min_slots: an underrun, not a wait */
	{
		struct i2c_stream s2;

		stream_at(&s2, 48000, I2C_NSLOTS, MB4);
		i2c_refill(&s2, 100, 20 * C, false, emit_rec, e, &o);
		CHECK(o.underrun && o.deferred && s2.g_h == 100 + Tm && s2.underrun_frames == (u64)(Tm - M - 20) * C,
		      "20 slots from the margin: silence to min_slots (%llu frames)", (unsigned long long)s2.underrun_frames);
		free(s2.slot);
	}

	/* the DMA 10 slots on: the timeline reaches 22 ahead (< min): a short slot of what there is, then silence to min_slots */
	e->n = 0;
	i2c_refill(&st, 110, 30 * C + 100, false, emit_rec, e, &o);
	g = 110 + Tm;
	CHECK(o.underrun && st.underrun_events == 1 && o.first_g == 100 + M + 30 && st.g_h == g, "underrun to min: horizon %llu",
	      (unsigned long long)st.g_h);
	CHECK(e->a[0] == 100 && st.queued == 30 * C + 100, "the short slot carries the 100 frames there are");
	for (i = 1; i < e->n; i++)
		CHECK(e->a[i] == 0, "then silence slots (%u: a %u)", i, e->a[i]);
	CHECK(e->n == g - (100 + M + 30) && st.underrun_frames == (C - 100) + (u64)(e->n - 1) * C, "underrun frames %llu",
	      (unsigned long long)st.underrun_frames);
	CHECK(o.deferred, "after the silence to min_slots the refill waits");

	/* frames again: a slot starts at the stream's next frame wherever it is in the ring (no realignment), full slots */
	e->n = 0;
	i2c_refill(&st, 115, 30 * C + 100 + 80 * C, false, emit_rec, e, &o);
	CHECK(o.written == 115 + T - g && st.g_h == 115 + T, "to the target: horizon %llu", (unsigned long long)st.g_h);
	CHECK(e->a[0] == C && e->off[0] == (30 * C + 100) * 8, "a full slot from frame %u: off %u", 30 * C + 100, e->off[0]);
	CHECK(!o.underrun && !o.gap && st.underrun_events == 1, "no new underrun");

	/* the DMA past the horizon (a refill too late): a gap, counted, and the horizon back at the margin */
	e->n = 0;
	g = st.g_h;
	i2c_refill(&st, g + 5, st.queued + 100 * C, false, emit_rec, e, &o);
	CHECK(o.gap && st.queue_empty == 1 && st.gap_frames == (u64)(5 + M) * C && o.first_g == g + 5 + M, "gap: %llu frames",
	      (unsigned long long)st.gap_frames);
	/* the DMA inside the margin of the horizon (not past it): a gap too */
	g = st.g_h;
	i2c_refill(&st, g - 1, st.queued + 100 * C, false, emit_rec, e, &o);
	CHECK(o.gap && st.queue_empty == 2 && st.gap_frames == (u64)(5 + M) * C + (u64)(M - 1) * C, "gap inside the margin");
	free(st.slot);

	/* a drain: full slots, then the rest in a short slot (not an underrun), then nothing (done) */
	stream_at(&st, 48000, I2C_NSLOTS, MB4);
	e->n = 0;
	i2c_refill(&st, 0, 3 * C + 7, true, emit_rec, e, &o);
	CHECK(o.written == 4 && e->a[3] == 7 && o.done && !o.underrun && st.underrun_frames == 0, "drain: 3 full and 7 frames");
	CHECK(st.have_last && st.last_g == M + 3, "the last data slot %llu", (unsigned long long)st.last_g);
	/* the drain's own end is no gap: the DMA passes the horizon once every frame is in a slot */
	i2c_refill(&st, st.g_h + 3, 3 * C + 7, true, emit_rec, e, &o);
	CHECK(!o.gap && st.queue_empty == 0 && o.done && o.written == 0, "a drain past its last slot: no gap");
	/* a drain with frames still to send whose horizon the DMA passed is a gap */
	i2c_refill(&st, st.g_h + 3, 3 * C + 7 + 2 * C, true, emit_rec, e, &o);
	CHECK(o.gap && st.queue_empty == 1 && o.written == 2 && o.done, "a drain that ran out before its end: a gap");
	free(st.slot);

	/* the guard: a slot that runs past the ring's end copies the ring's head */
	stream_at(&st, 48000, I2C_NSLOTS, MB4);
	st.queued = trc_ring_frames(&st.g) - 100; /* as if the stream had come this far */
	st.started = true;
	st.g_h = 10;
	st.rp = 10;
	e->n = 0;
	i2c_refill(&st, 10 - M, st.queued + 2 * C, false, emit_rec, e, &o);
	CHECK(e->a[0] == C && e->off[0] == st.g.guard_off - 100 * 8 && e->guard[0] == (C - 100) * 8 && st.guard_copies == 1,
	      "straddle: off %u guard %u", e->off[0], e->guard[0]);
	CHECK(e->off[1] == (C - 100) * 8 && e->guard[1] == 0, "the next slot from the ring's head: off %u", e->off[1]);
	CHECK(e->off[0] + C * 8 - st.g.guard_off <= 2048, "the guard is one slot");
	free(st.slot);
	(void)m;
	free(e);
}

static void test_read_advance(void)
{
	struct i2c_stream st;
	struct i2c_out o;
	struct emits *e = calloc(1, sizeof(*e));
	struct i2c_map m;
	u32 M;
	u64 base;

	if (!e)
		abort();
	stream_at(&st, 96000, I2C_NSLOTS, MB4);
	m = map_of(I2C_NSLOTS, st.g.zero_off);
	M = st.c.margin_slots;
	CHECK(i2c_advance(&st, 5, 0) == 0, "not started: rd 0");
	i2c_refill(&st, 0, 10 * C + 50, false, emit_rec, e, &o);
	base = M;
	/* in slot base's D: bytes from its source */
	CHECK(i2c_slot_read(&st, &m, base, I2C_CB_D, BUF_BUS + 0) == 0, "D at its start: 0");
	CHECK(i2c_slot_read(&st, &m, base, I2C_CB_D, BUF_BUS + 80) == 10, "D 80 bytes in: 10 frames");
	CHECK(i2c_slot_read(&st, &m, base, I2C_CB_D, BUF_BUS + 2048) == C, "D at its end: 256");
	CHECK(i2c_slot_read(&st, &m, base, I2C_CB_D, BUF_BUS + 2056) == 0, "D's register past its data (a block loading): 0");
	CHECK(i2c_slot_read(&st, &m, base, I2C_CB_D, BUF_BUS + st.g.zero_off) == 0, "D replayed from the silence area: 0");
	CHECK(i2c_slot_read(&st, &m, base, I2C_CB_Z, 0) == C && i2c_slot_read(&st, &m, base, I2C_CB_X, 0) == C, "Z and X: all of it");
	CHECK(i2c_slot_read(&st, &m, base + I2C_NSLOTS, I2C_CB_X, 0) == 0, "a slot not written for that lap: 0");
	CHECK(i2c_slot_read(&st, &m, base - 1, I2C_CB_X, 0) == 0, "a silence slot before the data: 0");
	/* rd: the slots below the DMA's, then the read part of its own */
	CHECK(i2c_advance(&st, base, 10) == 10, "rd 10 in the first slot");
	CHECK(i2c_advance(&st, base + 3, 0) == 3 * C, "three slots done: %llu", (unsigned long long)st.rd);
	CHECK(i2c_advance(&st, base + 3, 100) == 3 * C + 100, "and 100 of the fourth");
	CHECK(i2c_advance(&st, base + 2, 0) == 3 * C + 100, "rd never goes back");
	CHECK(i2c_advance(&st, base + 10, 30) == 10 * C + 30, "the short slot (50 frames) read 30");
	CHECK(i2c_advance(&st, base + 10, 999) == 10 * C + 50, "a read past a short slot's frames: its frames only");
	CHECK(i2c_advance(&st, st.g_h, 0) == st.queued, "past the horizon: everything queued");
	CHECK(i2c_advance(&st, st.g_h + 5000, 0) == st.queued && st.rp == st.g_h + 5000, "far past: rd = queued, rp at the DMA");
	free(st.slot);
	free(e);
}

static void test_observe(void)
{
	struct i2c_stream st;
	struct i2c_obs ob;
	struct i2c_out o;
	struct emits *e = calloc(1, sizeof(*e));
	struct i2c_map m;
	u64 g = 0, t = 1000;
	u32 M;

	if (!e)
		abort();
	stream_at(&st, 192000, I2C_NSLOTS, MB4);
	m = map_of(I2C_NSLOTS, st.g.zero_off);
	M = st.c.margin_slots;
	i2c_obs_init(&ob, t);
	/* 100 ms at 192k: 75 slots on */
	t += 100000000;
	CHECK(i2c_observe(&st, &m, &ob, CB_BUS + 75 * 96, BUF_BUS + st.g.zero_off, t, true, &g) == 0 && g == 75, "75 slots: %llu",
	      (unsigned long long)g);
	CHECK(i2c_observe(&st, &m, &ob, CB_BUS + 75 * 96, BUF_BUS + st.g.zero_off, t + 100000000, true, &g) == -2 && ob.g == 75,
	      "nothing moved in 100 ms: stalled, the look unchanged");
	CHECK(i2c_observe(&st, &m, &ob, CB_BUS + 75 * 96, BUF_BUS + st.g.zero_off, t + 100000000, false, &g) == 0, "no stall check");
	CHECK(i2c_observe(&st, &m, &ob, CB_BUS + 7, 0, t, true, &g) == -1, "no block of ours");
	i2c_refill(&st, 75, 1000 * C, false, emit_rec, e, &o);
	/* 1.5 laps later (a refill 2 s late): the lap is told by time */
	t += 100000000 + 2000000000ull;
	CHECK(i2c_observe(&st, &m, &ob, CB_BUS + ((75 + 1500) % I2C_NSLOTS) * 96 + 64, 0, t, true, &g) == 0 && g == 75 + 1500,
	      "1500 slots on (a lap and a half): %llu", (unsigned long long)g);
	CHECK(st.rd == st.queued, "past the horizon: rd %llu = queued %llu", (unsigned long long)st.rd, (unsigned long long)st.queued);
	/* the race check: the DMA at the slot before the first written is not a race, at it is */
	CHECK(!i2c_raced(&m, &ob, CB_BUS + (u32)((g + M - 1) % I2C_NSLOTS) * 96 + 64, t + 1000, g + M, 192000), "one slot short: no race");
	CHECK(i2c_raced(&m, &ob, CB_BUS + (u32)((g + M) % I2C_NSLOTS) * 96, t + 1000, g + M, 192000), "at the first written: a race");
	CHECK(i2c_raced(&m, &ob, 0, t + 1000, g + M, 192000), "no block of ours: counted as a race");
	free(st.slot);
	free(e);
}

static void test_drained(void)
{
	struct i2c_stream st;
	struct i2c_out o;
	struct emits *e = calloc(1, sizeof(*e));
	u64 L;

	if (!e)
		abort();
	stream_at(&st, 44100, I2C_NSLOTS, MB4);
	CHECK(i2c_drained(&st, 0, 0), "nothing to drain: over at once");
	CHECK(!i2c_drained(&st, 0, 1), "a frame to drain and none queued");
	i2c_refill(&st, 0, 2 * C + 1, true, emit_rec, e, &o);
	L = st.last_g;
	i2c_advance(&st, L, 1);
	CHECK(!i2c_drained(&st, L, 2 * C + 1), "the last frame read, the DMA still in its slot");
	i2c_advance(&st, L + 1, 0);
	CHECK(!i2c_drained(&st, L + 1, 2 * C + 1), "one slot on: the FIFO may still hold the last frames");
	CHECK(i2c_drained(&st, L + 2, 2 * C + 1), "two slots on: over");
	free(st.slot);
	free(e);
}

/* the clock: the dividers the driver picks for the eight rates on the CM4 (xosc 54 MHz, plld_per 750 MHz), against the
 * driver's own algorithm worked through by hand (DESIGN.md "The I2S back-end") */
static void test_clock(void)
{
	static const u64 par[2] = { 54000000, 750000000 };
	static const u32 divs[NRATES] = { 0x109bb3, 0x0f4240, 0x084dd9, 0x07a120, 0x0426ec, 0x03d090, 0x021376, 0x01e848, 0x0109bb, 0x00f424 };
	unsigned i;

	for (i = 0; i < NRATES; i++) {
		u64 want = 64ull * rates[i];
		u32 p = i2c_cm_pick(par, 2, want), d = i2c_cm_div(par[1], want);
		double exact = 750e6 * 4096.0 / d, ppb = (exact - (double)want) / (double)want * 1e9;
		s64 e = i2c_cm_err_ppb(par[1], d, want);
		u32 fb = i2c_fb_q16(par[1], d);
		double fbx = exact / 64.0 / 8000.0 * 65536.0;

		CHECK(p == 1, "%u: the driver picks plld_per (low jitter): %u", rates[i], p);
		CHECK(d == divs[i], "%u: divider 0x%06x, want 0x%06x", rates[i], d, divs[i]);
		CHECK(e >= (s64)ppb - 1 && e <= (s64)ppb + 1 && e >= 0, "%u: %lld ppb, computed %.1f", rates[i], (long long)e, ppb);
		CHECK(fb == (u32)fbx, "%u: fb_q16 %u, computed %.2f", rates[i], fb, fbx);
		CHECK(i2c_cm_mhz(par[1], d) / 1000 == (750000000ull << 12) / d, "%u: the clock driver's rate", rates[i]);
		printf("clock %6u Hz: bclk %8llu Hz from plld_per, divider %u + %u/4096 (0x%06x), average %.4f Hz, %+.4f ppm, fb_q16 %u\n",
		       rates[i], (unsigned long long)want, d >> 12, d & 0xfff, d, exact, ppb / 1000, fb);
	}
	/* the 48 kHz family is exact from plld_per (750 MHz / 3.072 MHz = 244 + 576/4096); the 44.1 kHz family is not */
	CHECK(i2c_cm_err_ppb(750000000, 0x0f4240, 3072000) == 0 && i2c_cm_err_ppb(750000000, 0x01e848, 24576000) == 0, "48k exact");
	CHECK(i2c_cm_err_ppb(750000000, 0x021376, 22579200) == 3100, "352.8k: +3.1 ppm: %lld",
	      (long long)i2c_cm_err_ppb(750000000, 0x021376, 22579200));
	/* the metric worked by hand at 48k: xosc 17.578125 swings 17..18 (3176470 and 3000000 Hz), plld_per 244.14 (3073770, 3061224) */
	CHECK(i2c_cm_metric(54000000, 3072000) == 3072000 - 104470, "xosc's metric at 48k: %llu",
	      (unsigned long long)i2c_cm_metric(54000000, 3072000));
	CHECK(i2c_cm_metric(750000000, 3072000) == 3072000 - 10776, "plld_per's metric at 48k: %llu",
	      (unsigned long long)i2c_cm_metric(750000000, 3072000));
	CHECK(i2c_cm_metric(750000000, 3000000) == 3000000, "an integer divider: the rate itself");
	CHECK(i2c_cm_div(54000000, 3072000) == 72000, "xosc at 48k: 17.578125");
	CHECK(i2c_cm_err_ppb(54000000, 72000, 3072000) == 0, "and exact");
	/* the clamps: at least 2.0, at most 4095.0 */
	CHECK(i2c_cm_div(54000000, 50000000) == 2u << 12 && i2c_cm_div(54000000, 1000) == 4095u << 12, "the divider's range");
	/* ties keep the first parent; a lone parent is picked */
	CHECK(i2c_cm_pick(par, 1, 3072000) == 0 && i2c_cm_pick((const u64[]){ 750000000, 750000000 }, 2, 2822400) == 0, "ties");
	/* the top two: from plld_per, 705.6k is 16 + 2491/4096 (+3.1 ppm), 768k 15 + 1060/4096 (exact);
	 * from xosc the divider is clamped to 2.0 (27 MHz): the clock cannot make them */
	CHECK(i2c_cm_err_ppb(750000000, 0x0109bb, 45158400) == 3100 && i2c_cm_err_ppb(750000000, 0x00f424, 49152000) == 0, "705.6k, 768k");
	CHECK(i2c_cm_div(54000000, 45158400) == 2u << 12 && i2c_cm_div(54000000, 49152000) == 2u << 12, "xosc clamps at 2.0");
	/* the error's sign */
	CHECK(i2c_cm_err_ppb(54000000, 78368, 2822400) < 0 && i2c_cm_err_ppb(54000000, 78367, 2822400) > 0, "a larger divider is slow");
}

/* which rates are offered: the clock framework's answer (the model of the driver above) against the tolerance */
static u64 offered_by(const u64 *par, u32 n, u32 rate)
{
	u64 want = 64ull * rate;
	u32 p = i2c_cm_pick(par, n, want);

	return i2c_cm_mhz(par[p], i2c_cm_div(par[p], want)) / 1000; /* the driver's avgrate, rounded down to the hertz */
}

static void test_rate_check(void)
{
	static const u64 both[2] = { 54000000, 750000000 }, real[2] = { 54000000, 750000023 }, xosc[1] = { 54000000 };
	unsigned i;
	s64 e;

	for (i = 0; i < NRATES; i++) {
		u32 r = rates[i];

		/* plld_per at 750 MHz (and at the 750000023 Hz a Pi 4 reports): all ten, within 5 ppm */
		CHECK(i2c_rate_check(r, offered_by(both, 2, r), 768000, 5000, &e) == I2C_RATE_OK && e >= 0 && e <= 3100, "%u offered: %lld ppb",
		      r, (long long)e);
		CHECK(i2c_rate_check(r, offered_by(real, 2, r), 768000, 5000, &e) == I2C_RATE_OK && e >= 0 && e <= 3200,
		      "%u offered from 750000023 Hz: %lld ppb", r, (long long)e);
		/* max_rate=384000: the top two are refused as above the maximum, the rest offered */
		CHECK(i2c_rate_check(r, offered_by(both, 2, r), 384000, 5000, &e) == (r > 384000 ? I2C_RATE_ABOVE_MAX : I2C_RATE_OK),
		      "%u at max_rate 384000", r);
		/* xosc alone: exact for the 48k family up to 384k; 705.6k and 768k (the divider clamped to 2.0) and the 44.1k family
		 * (4.4 to 94 ppm) are not within 1 ppm */
		CHECK(i2c_rate_check(r, offered_by(xosc, 1, r), 768000, 1000, &e) ==
			      (r % 48000 == 0 && r <= 384000 ? I2C_RATE_OK : I2C_RATE_CLOCK),
		      "%u from xosc alone: %lld ppb", r, (long long)e);
	}
	CHECK(i2c_rate_check(768000, offered_by(xosc, 1, 768000), 768000, 5000, &e) == I2C_RATE_CLOCK && e == -450683593,
	      "768k from xosc: 27 MHz, %lld ppb", (long long)e);
	/* the tolerance's edge: 5 ppm and the hertz of rounding */
	CHECK(i2c_rate_check(48000, 3072000 + 15 + 1, 768000, 5000, &e) == I2C_RATE_OK && e == 5208, "5 ppm + 1 Hz is in");
	CHECK(i2c_rate_check(48000, 3072000 + 15 + 2, 768000, 5000, &e) == I2C_RATE_CLOCK, "5 ppm + 2 Hz is out");
	CHECK(i2c_rate_check(48000, 3072000 - 16, 768000, 5000, &e) == I2C_RATE_OK && e == -5208, "below: the same");
	CHECK(i2c_rate_check(48000, 3072000 - 17, 768000, 5000, &e) == I2C_RATE_CLOCK && e < 0, "below: out");
	CHECK(i2c_rate_check(48000, 0, 768000, 5000, &e) == I2C_RATE_CLOCK, "nothing offered");
	CHECK(i2c_rate_check(768001, 49152064, 768000, 5000, &e) == I2C_RATE_ABOVE_MAX, "above 768000");
	CHECK(i2c_rate_check(0, 1, 768000, 5000, &e) == I2C_RATE_ABOVE_MAX, "rate 0");
}

/* ---------- the simulated stream ---------- */

struct sim {
	u32 rate, nslots, alloc;
	struct trc_geom g;
	struct i2c_cfg c;
	struct i2c_map m;
	struct i2c_stream st;
	struct i2c_obs obs;
	u8 *buf;
	u8 *cbmem;
	u32 cbbytes;
	struct i2c_slot *slots;
	/* the DMA model */
	u32 cur;
	struct i2c_cb ld;
	u32 pos;
	bool frozen;
	u64 t0, out;   /* frame k goes out at t0 + k x 10^9 / rate */
	u64 emit_ns;   /* each slot written moves the clock this far (the refill's writes taking time) */
	u64 t_now;
	/* the producer */
	u64 wr;
	/* the checker */
	u64 next_f, sil_run, sil_between, bad;
	bool seen;
	u64 first_wire; /* the wire frame (from the DMA's start) of the stream's first data frame */
	u64 data_out;   /* data frames on the wire (every stream) */
	/* the glue's state */
	bool data_started, drained;
	u64 start_frames, contract;
	int fail;
};

static u8 *bus_ptr(struct sim *s, u32 bus, u32 len)
{
	if (bus >= BUF_BUS && bus - BUF_BUS + (u64)len <= s->alloc)
		return s->buf + (bus - BUF_BUS);
	if (bus >= CB_BUS && bus - CB_BUS + (u64)len <= s->cbbytes)
		return s->cbmem + (bus - CB_BUS);
	return NULL;
}

static void dev_load(struct sim *s, u32 addr)
{
	u8 *p = bus_ptr(s, addr, 32);

	s->cur = addr;
	s->pos = 0;
	if (!p) {
		s->bad++;
		s->frozen = true;
		return;
	}
	memcpy(&s->ld, p, sizeof(s->ld)); /* the DMA's snapshot of the block */
}

static void check_frame(struct sim *s, u32 l, u32 r)
{
	if (!l && !r) {
		if (s->seen)
			s->sil_run++;
		return;
	}
	if (l != (u32)(s->next_f + 1) || r != (u32)(0xa5a5a5a5u ^ (u32)s->next_f)) {
		if (s->bad++ < 3)
			printf("sim %u: frame %llu out of order: got %08x %08x (frame %u?)\n", s->rate, (unsigned long long)s->next_f, l,
			       r, l - 1);
		s->next_f = l; /* resynchronise so that one fault is not reported a million times */
		return;
	}
	if (s->seen)
		s->sil_between += s->sil_run;
	else
		s->first_wire = s->out - 1;
	s->sil_run = 0;
	s->seen = true;
	s->next_f++;
	s->data_out++;
}

/* one frame on the wire: the clearing blocks run as they come, a DREQ block gives 8 bytes */
static void dev_frame(struct sim *s)
{
	u32 l, r;
	u8 *p;
	int n;

	for (n = 0; n < 16; n++) {
		if (!(s->ld.ti & I2C_TI_D_DREQ)) {
			u8 *d = bus_ptr(s, s->ld.dst, s->ld.len), *q = bus_ptr(s, s->ld.src, s->ld.len);

			if (!d || !q || s->ld.len != 4) {
				s->bad++;
				s->frozen = true;
				return;
			}
			memcpy(d, q, 4);
			dev_load(s, s->ld.next);
			continue;
		}
		if (s->pos >= s->ld.len) {
			dev_load(s, s->ld.next);
			continue;
		}
		break;
	}
	if (s->frozen)
		return;
	p = bus_ptr(s, s->ld.src + ((s->ld.ti & I2C_TI_S_INC) ? s->pos : 0), 8);
	if (!p || s->ld.dst != FIFO_BUS || (s->ld.ti & 0x1f0000u) != I2C_TI_PERMAP(2)) {
		s->bad++;
		s->frozen = true;
		return;
	}
	memcpy(&l, p, 4);
	memcpy(&r, p + 4, 4);
	s->pos += 8;
	s->out++;
	check_frame(s, l, r);
	if (s->pos >= s->ld.len)
		dev_load(s, s->ld.next); /* the next block is loaded as this one ends */
}

static void dev_run(struct sim *s, u64 t)
{
	while (!s->frozen && s->t0 + s->out * 1000000000ull / s->rate <= t)
		dev_frame(s);
	if (t > s->t_now)
		s->t_now = t;
}

static u32 dev_src(struct sim *s)
{
	return s->ld.src + ((s->ld.ti & I2C_TI_S_INC) ? s->pos : 0);
}

static void sim_emit(void *ctx, u32 j, u32 a, u32 off, u32 guard_len)
{
	struct sim *s = ctx;
	struct i2c_cb cb[3];

	if (s->emit_ns)
		dev_run(s, s->t_now + s->emit_ns);
	if (guard_len)
		memcpy(s->buf + s->g.guard_off, s->buf + s->g.ring_off, guard_len);
	i2c_slot_cbs(&s->m, j, a, off, cb);
	memcpy(s->cbmem + (size_t)j * 96, cb, sizeof(cb));
}

static int sim_init(struct sim *s, u32 rate, u32 nslots, u32 alloc, u32 period_us, u32 queue_us, u32 min_us)
{
	u32 j;

	memset(s, 0, sizeof(*s));
	s->rate = rate;
	s->nslots = nslots;
	s->alloc = alloc;
	if (i2c_cfg_init(&s->c, rate, nslots, period_us, queue_us, min_us) ||
	    trc_geom_init(&s->g, alloc, 4096, I2C_FRAME_BYTES, I2C_SLOT_BYTES, (u64)s->c.target_slots * C))
		return -1;
	s->buf = calloc(1, alloc);
	s->cbbytes = nslots * 96 + 32;
	s->cbmem = calloc(1, s->cbbytes);
	s->slots = calloc(nslots, sizeof(*s->slots));
	if (!s->buf || !s->cbmem || !s->slots)
		abort();
	memset(s->buf, 0x5a, s->g.ring_bytes); /* the ring holds garbage until the producer writes it: never played */
	s->m = map_of(nslots, s->g.zero_off);
	i2c_stream_init(&s->st, &s->g, &s->c, s->slots);
	for (j = 0; j < nslots; j++)
		sim_emit(s, j, 0, 0, 0);
	{
		u32 k = BUF_BUS + s->g.zero_off;

		memcpy(s->cbmem + nslots * 96, &k, 4);
	}
	s->t0 = 1000000;
	s->t_now = s->t0;
	i2c_obs_init(&s->obs, s->t0);
	dev_load(s, CB_BUS);
	s->start_frames = 2ull * s->c.period_frames;
	return 0;
}

static void sim_free(struct sim *s)
{
	free(s->buf);
	free(s->cbmem);
	free(s->slots);
}

/* the producer writes frames up to `upto`, never at or past rd + the ring (the contract) */
static void produce(struct sim *s, u64 upto)
{
	u64 lim = s->st.rd + trc_ring_frames(&s->g);

	if (upto > lim)
		upto = lim;
	for (; s->wr < upto; s->wr++) {
		u32 l = (u32)(s->wr + 1), r = 0xa5a5a5a5u ^ (u32)s->wr;
		u8 *p = s->buf + trc_frame_off(&s->g, s->wr);

		memcpy(p, &l, 4);
		memcpy(p + 4, &r, 4);
	}
}

static u64 sim_refills; /* every refill the model has run (the wakeups of the module's refill thread) */

/* one refill as the module's (zfr_refill): look, start rule, wr_eff, the slots, the race check, the drain's end */
static int sim_refill(struct sim *s, u64 now, bool drain, u64 drain_w)
{
	struct i2c_out o;
	u64 gnow, wr, wr_eff;
	bool bad;
	int r;

	sim_refills++;
	dev_run(s, now);
	r = i2c_observe(&s->st, &s->m, &s->obs, s->cur, dev_src(s), now, true, &gnow);
	if (r)
		return r;
	if (s->st.rd != s->next_f && s->st.started) {
		if (s->bad++ < 3)
			printf("sim %u: rd %llu, the DMA has read %llu\n", s->rate, (unsigned long long)s->st.rd,
			       (unsigned long long)s->next_f);
	}
	wr = s->wr;
	if (drain && wr > drain_w)
		wr = drain_w;
	if (!s->data_started && trc_start_ok(true, wr, drain ? 0 : s->start_frames, now, 0))
		s->data_started = true;
	if (!s->data_started)
		return 0;
	wr_eff = trc_wr_eff(wr, s->st.queued, s->st.rd, trc_ring_frames(&s->g), &bad);
	if (bad)
		s->contract++;
	i2c_refill(&s->st, gnow, wr_eff, drain, sim_emit, s, &o);
	if (s->st.queued > s->wr || s->st.rd > s->st.queued)
		s->bad++;
	if (o.written && i2c_raced(&s->m, &s->obs, s->cur, s->t_now, o.first_g, s->rate))
		return -3;
	if (drain && i2c_drained(&s->st, gnow, drain_w))
		s->drained = true;
	return 0;
}

enum prod { P_STEADY, P_STALL, P_TRICKLE };

struct run {
	u32 rate, nslots, alloc, period_us, queue_us, min_us;
	enum prod prod;
	u64 secs_ms;       /* the stream's length before the drain */
	u64 stall_from_ms, stall_ms; /* P_STALL: the producer writes nothing in this window */
	u64 late_at_ms, late_ms;     /* one refill this late (0: none) */
	u64 emit_ns;
	int expect;        /* the refill's result that ends the run: 0 (a drain to its end), -2 stall, -3 race */
	bool freeze_at_late; /* the DMA stops at late_at_ms */
};

struct result {
	int end;
	struct sim s;
};

static void sim_run(const struct run *R, struct result *res)
{
	struct sim *s = &res->s;
	u64 t, next_ref, period = (u64)R->period_us * 1000, tick = 5000000, w = 0, lead;
	bool drain = false, late_done = false;
	int r = 0;

	res->end = 0;
	if (sim_init(s, R->rate, R->nslots, R->alloc, R->period_us, R->queue_us, R->min_us)) {
		res->end = -99;
		return;
	}
	s->emit_ns = R->emit_ns;
	lead = 4ull * s->c.period_frames; /* the timed sink's target: four periods ahead of rd */
	next_ref = s->t0 + period / 2;
	for (t = s->t0; t < s->t0 + (R->secs_ms + 3000) * 1000000ull; t += tick) {
		u64 ms = (t - s->t0) / 1000000;

		/* the producer, every 5 ms */
		if (!drain) {
			bool stalled = R->prod == P_STALL && ms >= R->stall_from_ms && ms < R->stall_from_ms + R->stall_ms;

			if (R->prod == P_TRICKLE && ms > 300 && ms < R->secs_ms - 1500)
				produce(s, s->wr + (u64)R->rate * 5 / 1000 * 9 / 10 + 13); /* 90 % of the rate, odd counts: short slots */
			else if (!stalled)
				produce(s, s->st.rd + lead);
		}
		if (!drain && ms >= R->secs_ms) {
			drain = true;
			w = s->wr;
		}
		while (next_ref <= t) {
			u64 at = next_ref;

			if (R->late_ms && !late_done && at >= s->t0 + R->late_at_ms * 1000000ull) {
				late_done = true;
				if (R->freeze_at_late) {
					dev_run(s, at);
					s->frozen = true;
				}
				at += R->late_ms * 1000000ull;
				if (at > t) {
					next_ref = at; /* the producer goes on meanwhile */
					break;
				}
			}
			r = sim_refill(s, at, drain, w);
			if (r) {
				res->end = r;
				return;
			}
			next_ref += period;
			while (next_ref <= at)
				next_ref += period;
			if (s->drained) {
				dev_run(s, at + 50000000); /* the silence after it */
				res->end = 0;
				s->drained = true;
				return;
			}
		}
	}
	res->end = -100; /* the drain never ended */
}

static void judge(const char *name, const struct run *R, struct result *res, bool clean)
{
	struct sim *s = &res->s;
	u64 acc = s->st.underrun_frames + s->st.gap_frames;

	CHECK(res->end == R->expect, "%s at %u: the run ended %d, expected %d", name, R->rate, res->end, R->expect);
	if (R->expect == 0 && res->end == 0) {
		CHECK(s->bad == 0, "%s at %u: %llu frames out of order or misread", name, R->rate, (unsigned long long)s->bad);
		CHECK(s->next_f == s->wr && s->st.rd == s->wr && s->st.queued == s->wr, "%s at %u: drained %llu of %llu (rd %llu)", name,
		      R->rate, (unsigned long long)s->next_f, (unsigned long long)s->wr, (unsigned long long)s->st.rd);
		CHECK(s->sil_between == acc, "%s at %u: %llu frames of silence between data, %llu counted (underrun %llu, gap %llu)",
		      name, R->rate, (unsigned long long)s->sil_between, (unsigned long long)acc,
		      (unsigned long long)s->st.underrun_frames, (unsigned long long)s->st.gap_frames);
		CHECK(s->contract == 0, "%s at %u: contract errors %llu", name, R->rate, (unsigned long long)s->contract);
		CHECK(s->first_wire % C == 0, "%s at %u: the first data frame is wire frame %llu, not on a slot boundary", name, R->rate,
		      (unsigned long long)s->first_wire);
		if (clean)
			CHECK(s->st.underrun_events == 0 && s->st.queue_empty == 0 && acc == 0 && s->sil_between == 0,
			      "%s at %u: a clean stream counted underruns %llu, gaps %llu", name, R->rate,
			      (unsigned long long)s->st.underrun_events, (unsigned long long)s->st.queue_empty);
		printf("ok   sim %-8s %6u Hz: %llu frames in order, silence between %llu = underrun %llu + gap %llu, underrun events %llu, "
		       "gaps %llu, deferred %llu, guard copies %llu, slots %llu\n",
		       name, R->rate, (unsigned long long)s->next_f, (unsigned long long)s->sil_between,
		       (unsigned long long)s->st.underrun_frames, (unsigned long long)s->st.gap_frames,
		       (unsigned long long)s->st.underrun_events, (unsigned long long)s->st.queue_empty,
		       (unsigned long long)s->st.deferred, (unsigned long long)s->st.guard_copies,
		       (unsigned long long)s->st.slots_written);
	}
	sim_free(s);
}

static void test_sim(void)
{
	struct result *res = calloc(1, sizeof(*res));
	unsigned i;

	if (!res)
		abort();
	for (i = 0; i < NRATES; i++) {
		struct run R = { rates[i], I2C_NSLOTS, MB4, 100000, 300000, 150000, P_STEADY, 2500, 0, 0, 0, 0, 0, 0, false };

		sim_run(&R, res);
		judge("steady", &R, res, true);

		/* the producer stalls 400 ms: underruns, silence accounted, every frame still once and in order */
		R.prod = P_STALL;
		R.stall_from_ms = 800;
		R.stall_ms = 400;
		R.secs_ms = 3000;
		sim_run(&R, res);
		CHECK(res->s.st.underrun_events > 0 && res->s.st.queue_empty == 0, "stall at %u: underruns %llu, gaps %llu", rates[i],
		      (unsigned long long)res->s.st.underrun_events, (unsigned long long)res->s.st.queue_empty);
		judge("stall", &R, res, false);

		/* one refill 350 ms late (past the 300 ms queue): a gap, counted; no stale frame */
		R.prod = P_STEADY;
		R.stall_ms = 0;
		R.late_at_ms = 1000;
		R.late_ms = 350;
		sim_run(&R, res);
		CHECK(res->s.st.queue_empty >= 1, "late at %u: the gap is counted", rates[i]);
		judge("late", &R, res, false);

		/* one refill 2.5 s late: the DMA laps the control-block ring; the played slots replay as silence (X cleared them) */
		R.late_ms = 2500;
		R.secs_ms = 4500;
		sim_run(&R, res);
		CHECK(res->s.st.queue_empty >= 1, "a lap late at %u: the gap is counted", rates[i]);
		judge("lapped", &R, res, false);

		/* the DMA stops: the next refill finds it where it was: stalled */
		R.freeze_at_late = true;
		R.late_ms = 1;
		R.expect = -2;
		sim_run(&R, res);
		judge("frozen", &R, res, false);
	}
	{
		/* a small ring (64 KiB, 7680 frames), short periods, a producer at 90 % with odd counts: short slots move every slot
		 * off the ring's slot grid, so slots straddle the ring's end and read their tail from the guard, lap after lap */
		struct run R = { 48000, 64, 64 << 10, 20000, 60000, 30000, P_TRICKLE, 5000, 0, 0, 0, 0, 0, 0, false };

		sim_run(&R, res);
		CHECK(res->s.st.guard_copies > 10 && res->s.st.underrun_events > 10, "trickle: guard copies %llu, underruns %llu",
		      (unsigned long long)res->s.st.guard_copies, (unsigned long long)res->s.st.underrun_events);
		judge("trickle", &R, res, false);
		R.prod = P_STEADY;
		R.secs_ms = 3000;
		sim_run(&R, res);
		judge("small", &R, res, true);
	}
	{
		/* the refill's writes are slow enough that the DMA reaches the first slot written: the check catches it */
		struct run R = { 384000, I2C_NSLOTS, MB4, 100000, 300000, 150000, P_STEADY, 2000, 0, 0, 0, 0, 2000000, -3, false };

		sim_run(&R, res);
		judge("race", &R, res, false);
		/* writes that take a little time are no race (2 us a slot: 900 us for the first fill at 384k, inside the margin) */
		R.emit_ns = 2000;
		R.expect = 0;
		sim_run(&R, res);
		judge("slowwrite", &R, res, true);
	}
	{
		/* a drain from ARMED with fewer frames than start_frames: they all play */
		struct run R = { 96000, I2C_NSLOTS, MB4, 100000, 300000, 150000, P_STEADY, 0, 0, 0, 0, 0, 0, 0, false };
		struct sim *s = &res->s;
		int r = 0;
		u64 t;

		if (sim_init(s, R.rate, R.nslots, R.alloc, R.period_us, R.queue_us, R.min_us))
			abort();
		produce(s, 1000);
		for (t = s->t0 + 50000000; t < s->t0 + 2000000000ull && !s->drained && !r; t += 100000000)
			r = sim_refill(s, t, true, 1000);
		dev_run(s, t + 50000000);
		CHECK(!r && s->drained && s->next_f == 1000 && s->bad == 0, "drain from ARMED: %llu of 1000 frames out", (unsigned long long)s->next_f);
		sim_free(s);
	}
	free(res);
}

/* ---------- the clocks kept running between streams ---------- */

/* a stream on the sim from its current state to the end of a drain of `ms` of audio (refills every 100 ms from t_from) */
static int stream_through(struct sim *s, u64 t_from, u64 ms, u64 *t_end)
{
	u64 t, w = 0, lead = 4ull * s->c.period_frames, next_ref = t_from + 50000000;
	bool drain = false;
	int r = 0;

	for (t = t_from; t < t_from + (ms + 3000) * 1000000ull; t += 5000000) {
		if (!drain)
			produce(s, s->st.rd + lead);
		if (!drain && t >= t_from + ms * 1000000ull) {
			drain = true;
			w = s->wr;
		}
		while (next_ref <= t) {
			r = sim_refill(s, next_ref, drain, w);
			if (r)
				return r;
			next_ref += 100000000;
			if (s->drained) {
				*t_end = next_ref;
				return 0;
			}
		}
	}
	return -100;
}

/* a new stream's state on the same sim (what START resets), the checker too */
static void stream_reset(struct sim *s)
{
	i2c_stream_init(&s->st, &s->g, &s->c, s->slots);
	s->data_started = s->drained = false;
	s->wr = 0;
	s->contract = 0;
	s->next_f = s->sil_run = s->sil_between = 0;
	s->seen = false;
}

/* the join's look as the module takes it: the DMA's block and source, again a moment later, the DMA's flags */
static void join_look(struct sim *s, u64 t, struct i2c_join_look *l)
{
	dev_run(s, t);
	l->conblk1 = s->cur;
	l->src1 = dev_src(s);
	dev_run(s, t + 2000000);
	l->conblk2 = s->cur;
	l->src2 = dev_src(s);
	l->active = !s->frozen;
	l->dma_err = false;
	l->txerr = false;
	l->div_ok = true;
}

static void test_park_join(void)
{
	static const u64 park_ms[] = { 1000, 1337, 2501 };
	unsigned int i, k;

	for (i = 0; i < NRATES; i++) {
		for (k = 0; k < sizeof(park_ms) / sizeof(park_ms[0]); k++) {
			struct sim *s = calloc(1, sizeof(*s));
			struct i2c_idle idle;
			struct i2c_join_look l;
			u64 t_park, t, out_park, data_park, refills_idle = 0, slots_idle, t_end = 0;
			u32 slot, cb, rate = rates[i];
			int r;

			if (!s || sim_init(s, rate, I2C_NSLOTS, MB4, 100000, 300000, 150000))
				abort();
			/* a stream plays (no drain: it is stopped at once at park_ms) */
			t_park = s->t0 + park_ms[k] * 1000000ull;
			for (t = s->t0 + 50000000; t < t_park; t += 100000000) {
				produce(s, s->st.rd + 4ull * s->c.period_frames);
				r = sim_refill(s, t, false, 0);
				CHECK(!r, "park %u: the first stream's refill %d", rate, r);
			}
			/* STOP with the clocks kept: every slot's D to the silence; the DMA runs on, nothing refills it */
			dev_run(s, t_park);
			{
				u32 sa, ca;

				CHECK(!i2c_locate(&s->m, s->cur, &sa, &ca), "park %u: the DMA in the ring", rate);
				i2c_park((struct i2c_cb *)s->cbmem, &s->m, sa + 1);
			}
			out_park = s->out;
			data_park = s->data_out;
			refills_idle = sim_refills;
			idle.on = true;
			idle.rate = rate;
			idle.zero_off = s->m.zero_off;
			/* 3 s idle: more than four laps of the ring at 768k; no refill is called (the thread is gone) */
			dev_run(s, t_park + 3000000000ull);
			refills_idle = sim_refills - refills_idle;
			slots_idle = (s->out - out_park) / C;
			CHECK(!s->frozen && s->bad == 0, "park %u: the DMA ran on idle (%llu slots)", rate, (unsigned long long)slots_idle);
			CHECK(s->data_out - data_park <= C, "park %u at %llu ms: %llu data frames after the STOP, more than the slot it was in", rate,
			      (unsigned long long)park_ms[k], (unsigned long long)(s->data_out - data_park));
			CHECK(slots_idle + 1 >= 3ull * rate / C, "park %u: %llu slots ran idle", rate, (unsigned long long)slots_idle);
			/* START at the same rate: the look, the join check, the stream from the DMA's own place */
			t = t_park + 3000000000ull;
			join_look(s, t, &l);
			r = i2c_join_check(&idle, &s->m, rate, s->m.zero_off, &l);
			CHECK(r == I2C_JOIN_OK, "join %u: %s", rate, i2c_join_name(r));
			t += 2000000;
			stream_reset(s);
			CHECK(!i2c_locate(&s->m, s->cur, &slot, &cb), "join %u: the DMA is in the ring", rate);
			i2c_obs_join(&s->obs, slot, cb, dev_src(s), t);
			r = stream_through(s, t, 1500, &t_end);
			dev_run(s, t_end + 50000000);
			CHECK(!r && s->bad == 0 && s->next_f == s->wr && s->st.rd == s->wr && s->sil_between == 0 && s->st.queue_empty == 0 &&
			      s->st.underrun_events == 0, "join %u at %llu ms: %d, %llu of %llu frames in order, bad %llu, silence between %llu",
			      rate, (unsigned long long)park_ms[k], r, (unsigned long long)s->next_f, (unsigned long long)s->wr,
			      (unsigned long long)s->bad, (unsigned long long)s->sil_between);
			/* alignment: the wire never stopped (the DMA's frame count is continuous) and the data starts on a slot boundary */
			CHECK(s->first_wire % C == 0 && s->first_wire > out_park, "join %u: first data frame at wire frame %llu (%llu mod %u)", rate,
			      (unsigned long long)s->first_wire, (unsigned long long)(s->first_wire % C), C);
			if (k == 0)
				printf("ok   park %6u Hz: %llu slots of silence idle over 3 s with 0 refills (no wakeup), %llu data frames after the "
				       "STOP (<= %u), the joined stream's first frame at wire frame %llu (slot %llu), %llu frames in order\n",
				       rate, (unsigned long long)slots_idle, (unsigned long long)(s->data_out - data_park - s->wr), C,
				       (unsigned long long)s->first_wire, (unsigned long long)(s->first_wire / C), (unsigned long long)s->wr);
			/* a DMA that stopped while parked: the join refuses (the module tears down and starts afresh) */
			{
				struct i2c_join_look f;

				dev_run(s, t_end + 100000000);
				s->frozen = true;
				join_look(s, t_end + 200000000, &f);
				CHECK(i2c_join_check(&idle, &s->m, rate, s->m.zero_off, &f) == I2C_JOIN_DMA, "join %u: a frozen DMA is no join", rate);
			}
			sim_free(s);
			free(s);
		}
	}
}

/* ---------- the life of the clocks: the module's decisions, driven as the module drives them ---------- */

/* the driver model: the sim (the DMA and the ring) under the same i2c_life calls zfrelease_i2s.c makes, the divider register, and the
 * refill thread as a 100 ms timer that runs a refill only while the life says the thread exists */
struct drv {
	struct sim s;
	struct i2c_life L;
	bool idle_clocks, closing, txerr, restore_mode, have_sim, dry;
	u32 rate, div_reg, div_drv, div_test;
	u64 t, refills;
	u64 fifo_errors; /* pcm_fifo_errors */
	u64 rd_sets; /* zfr_set_rd at a park: rd and rd_ns published */
	u64 park_gap_ns; /* the time between the park's two looks (the stores in between) */
};

static void drv_refill(struct drv *d)
{
	i2c_life_refill(&d->L);
	d->refills++;
	if (!d->dry)
		produce(&d->s, d->s.st.rd + 4ull * d->s.c.period_frames);
	sim_refill(&d->s, d->t, false, 0);
}

/* time passes: the DMA runs; the thread's timer fires every 100 ms and refills only if the thread exists */
static void drv_run(struct drv *d, u64 ms)
{
	u64 end = d->t + ms * 1000000ull;

	while (d->t + 100000000ull <= end) {
		d->t += 100000000ull;
		dev_run(&d->s, d->t);
		if (d->L.thread)
			drv_refill(d);
	}
	d->t = end;
	dev_run(&d->s, d->t);
}

/* everything off (zfr_pcm_off): the DMA stops, the divider goes back when the life says so */
static void drv_off(struct drv *d)
{
	u32 back = i2c_life_off(&d->L);

	d->s.frozen = true;
	if (back)
		d->div_reg = back;
}

/* a cold START at rate: a fresh sim (the DMA from slot 0), the clock at the driver's divider or the test's */
static void drv_cold(struct drv *d, u32 rate)
{
	if (d->have_sim)
		sim_free(&d->s);
	if (sim_init(&d->s, rate, I2C_NSLOTS, MB4, 100000, 300000, 150000))
		abort();
	d->have_sim = true;
	d->s.t0 = d->t;
	d->s.t_now = d->t;
	i2c_obs_init(&d->s.obs, d->t);
	d->rate = rate;
	d->div_drv = 0x10000 + rate / 100; /* a stand-in for the driver's divider of the rate */
	d->div_test = d->div_drv - 50;
	d->div_reg = d->restore_mode ? d->div_test : d->div_drv;
	i2c_life_cold(&d->L, d->restore_mode, d->div_drv);
}

/* START (zfr_start_stream): the join look when parked, the life's answer, a join from the DMA's place or a cold start */
static bool drv_start(struct drv *d, u32 rate)
{
	struct i2c_join_look l;
	bool parked = d->L.idle.on, joined;
	int why = I2C_JOIN_COLD;
	u32 slot, cb;

	if (parked) {
		join_look(&d->s, d->t, &l);
		l.txerr = d->txerr;
		d->t += 2000000;
		why = i2c_join_check(&d->L.idle, &d->s.m, rate, d->s.m.zero_off, &l);
	}
	joined = i2c_life_start(&d->L, why);
	if (!joined && parked)
		drv_off(d);
	if (joined) {
		stream_reset(&d->s);
		if (i2c_locate(&d->s.m, d->s.cur, &slot, &cb))
			abort();
		i2c_obs_join(&d->s.obs, slot, cb, dev_src(&d->s), d->t);
	} else {
		drv_cold(d, rate);
	}
	return joined;
}

/* STOP (zfr_stop_hard): the thread first, the last look, the way, then the park (as zfr_park) or everything off */
static int drv_stop(struct drv *d, bool failed, bool look_fails)
{
	u64 gnow = 0, g_a, g_end;
	u32 sa, sb, cb, slot;
	int r, why;
	bool look_ok = false;

	i2c_life_stopped(&d->L);
	if (!failed) {
		dev_run(&d->s, d->t);
		r = i2c_observe(&d->s.st, &d->s.m, &d->s.obs, d->s.cur, dev_src(&d->s), d->t, false, &gnow);
		look_ok = !r && !look_fails;
	}
	if (i2c_life_stop_way(&d->L, d->idle_clocks, d->closing, failed, look_ok) != I2C_STOP_PARK) {
		drv_off(d);
		return -1;
	}
	if (i2c_locate(&d->s.m, d->s.cur, &sa, &cb))
		abort();
	i2c_park((struct i2c_cb *)d->s.cbmem, &d->s.m, sa + 1);
	if (d->park_gap_ns) { /* the DMA runs on between the stores and the second look */
		d->t += d->park_gap_ns;
		dev_run(&d->s, d->t);
	}
	if (i2c_locate(&d->s.m, d->s.cur, &sb, &cb))
		abort();
	g_a = i2c_track(d->s.obs.g, sa, d->s.c.nslots, 0);
	g_end = i2c_park_end(&d->s.m, g_a, sb, cb, dev_src(&d->s));
	slot = sb;
	while ((slot == sb || slot == (u32)(g_end % d->s.c.nslots)) && !d->s.frozen) {
		d->t += 200000;
		dev_run(&d->s, d->t);
		if (i2c_locate(&d->s.m, d->s.cur, &slot, &cb))
			abort();
	}
	why = i2c_park_check(slot != sb && slot != (u32)(g_end % d->s.c.nslots), !d->s.frozen, false, d->txerr, &d->fifo_errors);
	i2c_life_park_done(&d->L, why, d->rate, d->s.m.zero_off);
	if (why != I2C_PARK_OK) {
		drv_off(d);
		return -1;
	}
	if (i2c_park_rd(&d->s.st, g_end))
		d->rd_sets++;
	/* rd: exactly the data frames the wire carried, the rest of the slot it was in included, none redirected to silence */
	CHECK(d->s.st.rd == d->s.next_f, "park %u: rd %llu, the wire played %llu frames of the stream", d->rate,
	      (unsigned long long)d->s.st.rd, (unsigned long long)d->s.next_f);
	return 0;
}

static void test_life_units(void)
{
	struct i2c_life L, z;
	struct i2c_map m = map_of(I2C_NSLOTS, MB4 - 4096);
	u32 zsrc = m.buf_bus + m.zero_off;

	memset(&z, 0, sizeof(z));
	/* STOP's way */
	L = z;
	i2c_life_cold(&L, false, 0);
	CHECK(L.clk_on && L.dma_on && L.thread && L.starts_cold == 1 && !L.restore, "cold: everything runs, counted");
	CHECK(i2c_life_stop_way(&L, true, false, false, true) == I2C_STOP_PARK, "a good STOP with idle_clocks parks");
	CHECK(i2c_life_stop_way(&L, false, false, false, true) == I2C_STOP_OFF, "idle_clocks=0: off");
	CHECK(i2c_life_stop_way(&L, true, true, false, true) == I2C_STOP_OFF, "closing (unload, shutdown): off");
	CHECK(i2c_life_stop_way(&L, true, false, true, true) == I2C_STOP_OFF, "a failed stream: off");
	CHECK(i2c_life_stop_way(&L, true, false, false, false) == I2C_STOP_OFF, "a fault at the last look: off");
	L.clk_on = false;
	CHECK(i2c_life_stop_way(&L, true, false, false, true) == I2C_STOP_OFF, "no clock: off");
	L.clk_on = true;
	L.dma_on = false;
	CHECK(i2c_life_stop_way(&L, true, false, false, true) == I2C_STOP_OFF, "no DMA: off");
	L.dma_on = true;
	i2c_life_stopped(&L);
	CHECK(!L.thread && L.clk_on && L.dma_on, "stopped: the thread alone goes");
	/* the park's check and outcome */
	{
		u64 fe = 0;

		CHECK(i2c_park_check(true, true, false, false, &fe) == I2C_PARK_OK && fe == 0, "a park holds");
		CHECK(i2c_park_check(false, true, false, false, &fe) == I2C_PARK_STUCK && fe == 0, "a DMA that did not leave its slot");
		CHECK(i2c_park_check(true, false, false, false, &fe) == I2C_PARK_DMA && fe == 0, "the DMA or the PCM block not on");
		CHECK(i2c_park_check(true, true, true, false, &fe) == I2C_PARK_DMA && fe == 0, "the DMA's error bit");
		CHECK(i2c_park_check(true, true, false, true, &fe) == I2C_PARK_FIFO && fe == 1, "a FIFO underrun since the last refill: counted");
		/* the TXERR seen is counted whatever the reason the park fails for */
		CHECK(i2c_park_check(false, true, false, true, &fe) == I2C_PARK_STUCK && fe == 2, "a stuck DMA with TXERR: the underrun counted");
		CHECK(i2c_park_check(true, true, true, true, &fe) == I2C_PARK_DMA && fe == 3, "a DMA error with TXERR: the underrun counted");
		CHECK(i2c_park_check(true, false, false, true, &fe) == I2C_PARK_DMA && fe == 4, "the PCM block off with TXERR: counted");
	}
	CHECK(!strcmp(i2c_park_name(I2C_PARK_FIFO), "fifo") && !strcmp(i2c_park_name(7), "?"), "park names");
	i2c_life_park_done(&L, I2C_PARK_OK, 96000, m.zero_off);
	CHECK(L.idle.on && L.idle.rate == 96000 && L.idle.zero_off == m.zero_off && L.idle_parks == 1 && !L.park_failures, "parked");
	i2c_life_refill(&L);
	CHECK(L.idle_refills == 1, "a refill while parked is counted");
	L.idle_refills = 0;
	/* START: a join, then a restart */
	CHECK(i2c_life_start(&L, I2C_JOIN_OK) && !L.idle.on && L.thread && L.starts_joined == 1 && L.starts_restarted == 0, "a join");
	i2c_life_refill(&L);
	CHECK(L.idle_refills == 0, "a refill of a stream is not an idle one");
	i2c_life_stopped(&L);
	i2c_life_park_done(&L, I2C_PARK_OK, 96000, m.zero_off);
	CHECK(!i2c_life_start(&L, I2C_JOIN_RATE) && L.starts_restarted == 1 && L.last_restart == I2C_JOIN_RATE && L.starts_joined == 1,
	      "a restart: counted with its reason");
	CHECK(!i2c_life_start(&z, I2C_JOIN_COLD) && z.starts_restarted == 0 && z.starts_joined == 0, "a START with nothing parked");
	{
		struct i2c_life q = z;

		CHECK(!i2c_life_start(&q, I2C_JOIN_OK) && !q.starts_joined, "no join without a park");
	}
	/* a park refused: counted, nothing parked */
	L = z;
	i2c_life_cold(&L, false, 0);
	i2c_life_park_done(&L, I2C_PARK_FIFO, 96000, m.zero_off);
	CHECK(!L.idle.on && L.park_failures == 1 && L.last_park_fail == I2C_PARK_FIFO && !L.idle_parks, "a refused park");
	/* everything off: the divider back only when another one may be in the register, and only with the clock on */
	L = z;
	i2c_life_cold(&L, true, 0x123456);
	i2c_life_park_done(&L, I2C_PARK_OK, 96000, m.zero_off);
	CHECK(i2c_life_off(&L) == 0x123456 && !L.clk_on && !L.dma_on && !L.thread && !L.idle.on && !L.restore, "off: all of it, D back");
	CHECK(i2c_life_off(&L) == 0, "off twice: nothing more to put back");
	L = z;
	i2c_life_cold(&L, false, 0x123456);
	CHECK(i2c_life_off(&L) == 0, "the stock clock: nothing to put back");
	/* the last data slot of a park */
	CHECK(i2c_park_end(&m, 4100, 4100 % I2C_NSLOTS, I2C_CB_X, 0) == 4100, "still in the slot: it");
	CHECK(i2c_park_end(&m, 4100, 4101 % I2C_NSLOTS, I2C_CB_D, zsrc + 64) == 4100, "the next slot reads silence: not played");
	CHECK(i2c_park_end(&m, 4100, 4101 % I2C_NSLOTS, I2C_CB_D, m.buf_bus + 4096) == 4101, "the next slot reads the ring: played");
	CHECK(i2c_park_end(&m, 4100, 4101 % I2C_NSLOTS, I2C_CB_D, zsrc + I2C_SLOT_BYTES) == 4100, "silence to its last byte");
	/* past the next slot's D its source is not told apart (a short D redirected before it loaded, then Z): the
	 * next slot is not counted, an under-count of at most its frames, never silence counted as played */
	CHECK(i2c_park_end(&m, 4100, 4101 % I2C_NSLOTS, I2C_CB_Z, zsrc + 64) == 4100, "the next slot in Z: not counted");
	CHECK(i2c_park_end(&m, 4100, 4101 % I2C_NSLOTS, I2C_CB_X, 0) == 4100, "the next slot in X: not counted");
	CHECK(i2c_park_end(&m, 4100, 4102 % I2C_NSLOTS, I2C_CB_D, m.buf_bus + 8192) == 4100, "two slots on, reading the ring: not counted");
	CHECK(i2c_park_end(&m, 4100, 4102 % I2C_NSLOTS, I2C_CB_Z, zsrc) == 4100, "two slots on, in Z: not counted");
	CHECK(i2c_park_end(&m, I2C_NSLOTS - 1, 0, I2C_CB_D, m.buf_bus + 64) == I2C_NSLOTS, "the next slot across the lap, reading the ring");
	/* the park's rd: moved and published only when the end moves it */
	{
		struct sim *q = calloc(1, sizeof(*q));
		u64 rd0;

		if (!q || sim_init(q, 48000, I2C_NSLOTS, MB4, 100000, 300000, 150000))
			abort();
		CHECK(!i2c_park_rd(&q->st, 40) && q->st.rd == 0, "an ARMED stream (nothing started): rd not moved, nothing published");
		produce(q, 4ull * q->c.period_frames);
		CHECK(!sim_refill(q, q->t0 + 50000000, false, 0) && q->st.started, "a stream written");
		rd0 = q->st.rd;
		CHECK(!i2c_park_rd(&q->st, q->st.rp > 0 ? q->st.rp - 1 : 0) && q->st.rd == rd0, "an end before the data: rd not moved");
		CHECK(i2c_park_rd(&q->st, q->st.g_h) && q->st.rd == q->st.queued && q->st.rd > rd0, "past the horizon: rd to the last frame");
		CHECK(!i2c_park_rd(&q->st, q->st.g_h + 5) && q->st.rd == q->st.queued, "a drained stream: rd not moved again");
		sim_free(q);
		free(q);
	}
}

/* the lifecycle on the sim at a rate: cold, park, idle with no wakeup, join, park, a rate change, a failed stream, a cold START,
 * unload; then a FIFO underrun at the park, a fault at the last look, a test divider put back */
static void test_life_sim(u32 rate, u32 rate2)
{
	struct drv *d = calloc(1, sizeof(*d));
	u64 r0;

	if (!d)
		abort();
	d->idle_clocks = true;
	d->restore_mode = true; /* clk_test_steps / exact_clock: a divider other than the driver's in the register while it runs */
	d->t = 1000000;
	CHECK(!drv_start(d, rate) && d->L.starts_cold == 1 && d->L.thread, "life %u: the first START is cold", rate);
	drv_run(d, 1500);
	CHECK(d->rd_sets == 0, "life %u: no park yet", rate);
	CHECK(d->refills >= 14 && d->s.next_f > 0, "life %u: the stream played (%llu refills)", rate, (unsigned long long)d->refills);
	d->t += 37000000 + rate % 97 * 100000; /* stop somewhere inside a slot */
	CHECK(!drv_stop(d, false, false) && d->L.idle.on && !d->L.thread && d->L.idle_parks == 1 && d->rd_sets == 1,
	      "life %u: STOP parks, rd published", rate);
	CHECK(d->div_reg == d->div_test, "life %u: parked, the mode's divider stays", rate);
	r0 = d->refills;
	drv_run(d, 3000);
	CHECK(d->refills == r0 && d->L.idle_refills == 0 && !d->s.frozen, "life %u: 3 s parked: %llu refills (no wakeup), the DMA runs",
	      rate, (unsigned long long)(d->refills - r0));
	CHECK(drv_start(d, rate) && d->L.starts_joined == 1 && d->L.thread && !d->L.idle.on, "life %u: a START at the rate joins", rate);
	drv_run(d, 1000);
	CHECK(!drv_stop(d, false, false) && d->L.idle_parks == 2, "life %u: parked again", rate);
	CHECK(!drv_start(d, rate2) && d->L.starts_restarted == 1 && d->L.last_restart == I2C_JOIN_RATE && d->L.starts_cold == 2,
	      "life %u: another rate restarts the clocks", rate);
	drv_run(d, 1000);
	CHECK(drv_stop(d, true, false) && !d->L.clk_on && !d->L.dma_on && !d->L.idle.on && d->div_reg == d->div_drv,
	      "life %u: a failed stream: everything off, the driver's divider back", rate);
	CHECK(!drv_start(d, rate2) && d->L.starts_cold == 3, "life %u: then a cold START", rate);
	drv_run(d, 500);
	CHECK(!drv_stop(d, false, false), "life %u: parked", rate);
	d->closing = true; /* unload (zfr_remove) or shutdown: the parked clocks stop */
	drv_off(d);
	CHECK(!d->L.clk_on && !d->L.dma_on && !d->L.thread && !d->L.idle.on && d->div_reg == d->div_drv && d->s.frozen,
	      "life %u: unload while parked: everything off, the driver's divider back", rate);
	d->closing = false;
	/* a FIFO underrun between the last refill and the park: no park, counted, everything off */
	drv_start(d, rate);
	drv_run(d, 500);
	d->txerr = true;
	CHECK(drv_stop(d, false, false) && d->L.park_failures == 1 && d->L.last_park_fail == I2C_PARK_FIFO && !d->L.clk_on &&
	      d->div_reg == d->div_drv, "life %u: TXERR at the park: no park", rate);
	d->txerr = false;
	/* a fault at the last look: no park */
	drv_start(d, rate);
	drv_run(d, 500);
	CHECK(drv_stop(d, false, true) && !d->L.clk_on && d->L.park_failures == 1, "life %u: a fault at the last look: off", rate);
	/* closing: a STOP tears down */
	drv_start(d, rate);
	drv_run(d, 500);
	d->closing = true;
	CHECK(drv_stop(d, false, false) && !d->L.clk_on && d->div_reg == d->div_drv, "life %u: STOP while closing: off", rate);
	d->closing = false;
	/* a STOP of a stream that never played (ARMED): parked, rd and its time not published */
	drv_start(d, rate);
	r0 = d->rd_sets;
	CHECK(!drv_stop(d, false, false) && d->L.idle.on && d->rd_sets == r0 && d->s.st.rd == 0,
	      "life %u: an ARMED stream's STOP parks and publishes no rd (%llu sets)", rate, (unsigned long long)(d->rd_sets - r0));
	/* a drained stream: every frame played before the STOP, the park's end does not move rd, nothing published */
	drv_start(d, rate);
	drv_run(d, 500);
	d->dry = true;
	drv_run(d, 1500);
	r0 = d->rd_sets;
	CHECK(!drv_stop(d, false, false) && d->rd_sets == r0 && d->s.st.rd == d->s.st.queued && d->s.next_f == d->s.st.queued,
	      "life %u: a drained STOP publishes no new rd (%llu of %llu)", rate, (unsigned long long)d->s.st.rd,
	      (unsigned long long)d->s.st.queued);
	d->dry = false;
	/* the DMA runs on between the two looks (a slot and a half): rd stays exactly the frames the wire played */
	drv_start(d, rate);
	drv_run(d, 500);
	d->t += 1300000 + rate % 89 * 10000;
	d->park_gap_ns = 3ull * I2C_SLOT_FRAMES * 1000000000ull / (2ull * rate);
	CHECK(!drv_stop(d, false, false), "life %u: parked with a gap between the looks", rate);
	d->park_gap_ns = 0;
	/* TXERR with a DMA that stopped moving: the underrun is counted, no park */
	drv_start(d, rate);
	drv_run(d, 500);
	r0 = d->fifo_errors;
	d->txerr = true;
	d->s.frozen = true;
	CHECK(drv_stop(d, false, false) && d->fifo_errors == r0 + 1 && d->L.last_park_fail == I2C_PARK_STUCK && !d->L.clk_on,
	      "life %u: TXERR with a stuck DMA: counted (%llu), no park", rate, (unsigned long long)(d->fifo_errors - r0));
	d->txerr = false;
	CHECK(d->L.starts_cold == 7 && d->L.starts_joined == 4 && d->L.starts_restarted == 1 && d->L.idle_parks == 6 &&
	      d->L.idle_refills == 0, "life %u: counts cold %llu joined %llu restarted %llu parks %llu", rate,
	      (unsigned long long)d->L.starts_cold, (unsigned long long)d->L.starts_joined, (unsigned long long)d->L.starts_restarted,
	      (unsigned long long)d->L.idle_parks);
	printf("ok   life %6u Hz: cold, park, 3 s idle with 0 refills, join, park, restart at %u, fail (divider back), cold, park, unload; "
	       "starts cold %llu joined %llu restarted %llu, parks %llu, park failures %llu\n", rate, rate2,
	       (unsigned long long)d->L.starts_cold, (unsigned long long)d->L.starts_joined, (unsigned long long)d->L.starts_restarted,
	       (unsigned long long)d->L.idle_parks, (unsigned long long)d->L.park_failures);
	sim_free(&d->s);
	free(d);
}

static void test_life(void)
{
	test_life_units();
	test_life_sim(44100, 48000);
	test_life_sim(352800, 384000);
	test_life_sim(768000, 705600);
}

/* the join check's table: each reason, in its order */
static void test_join_check(void)
{
	struct i2c_map m = map_of(I2C_NSLOTS, MB4 - 4096);
	struct i2c_idle p = { true, 96000, MB4 - 4096 };
	struct i2c_join_look ok = { true, false, false, true, CB_BUS + 96 * 7, BUF_BUS + 64, CB_BUS + 96 * 7, BUF_BUS + 72 }, l;
	struct i2c_idle off = p;

	CHECK(i2c_join_check(&p, &m, 96000, m.zero_off, &ok) == I2C_JOIN_OK, "control: a join");
	l = ok;
	l.conblk2 = CB_BUS + 96 * 8 + 64;
	l.src2 = 0;
	CHECK(i2c_join_check(&p, &m, 96000, m.zero_off, &l) == I2C_JOIN_OK, "control: moved to the next slot's X");
	off.on = false;
	CHECK(i2c_join_check(&off, &m, 96000, m.zero_off, &ok) == I2C_JOIN_COLD, "clocks off: cold");
	CHECK(i2c_join_check(&p, &m, 48000, m.zero_off, &ok) == I2C_JOIN_RATE, "another rate: restart");
	CHECK(i2c_join_check(&p, &m, 96000, m.zero_off - 4096, &ok) == I2C_JOIN_GEOM, "another silence area: restart");
	{
		struct i2c_idle q = p;

		q.zero_off -= 4096;
		CHECK(i2c_join_check(&q, &m, 96000, m.zero_off, &ok) == I2C_JOIN_GEOM, "parked on another silence area: restart");
	}
	l = ok;
	l.active = false;
	CHECK(i2c_join_check(&p, &m, 96000, m.zero_off, &l) == I2C_JOIN_DMA, "the DMA not active");
	l = ok;
	l.dma_err = true;
	CHECK(i2c_join_check(&p, &m, 96000, m.zero_off, &l) == I2C_JOIN_DMA, "the DMA's error bit");
	l = ok;
	l.src2 = l.src1;
	CHECK(i2c_join_check(&p, &m, 96000, m.zero_off, &l) == I2C_JOIN_DMA, "the DMA did not move");
	l = ok;
	l.conblk2 = CB_BUS - 32;
	CHECK(i2c_join_check(&p, &m, 96000, m.zero_off, &l) == I2C_JOIN_DMA, "the DMA outside the ring");
	l = ok;
	l.conblk1 = CB_BUS + 7;
	CHECK(i2c_join_check(&p, &m, 96000, m.zero_off, &l) == I2C_JOIN_DMA, "the DMA between blocks");
	l = ok;
	l.txerr = true;
	CHECK(i2c_join_check(&p, &m, 96000, m.zero_off, &l) == I2C_JOIN_FIFO, "the FIFO ran dry while parked");
	l = ok;
	l.div_ok = false;
	CHECK(i2c_join_check(&p, &m, 96000, m.zero_off, &l) == I2C_JOIN_CLOCK, "the divider is not the mode's");
	CHECK(!strcmp(i2c_join_name(I2C_JOIN_OK), "ok") && !strcmp(i2c_join_name(I2C_JOIN_RATE), "rate") &&
	      !strcmp(i2c_join_name(I2C_JOIN_CLOCK), "clock") && !strcmp(i2c_join_name(99), "?"), "names");
	{
		/* i2c_park: every D's source is the silence area, nothing else changes */
		struct i2c_cb *cbs = calloc(I2C_NSLOTS * I2C_CB_PER_SLOT, sizeof(*cbs)), *ref = calloc(I2C_NSLOTS * I2C_CB_PER_SLOT, sizeof(*cbs));
		u32 j, bad = 0;

		if (!cbs || !ref)
			abort();
		for (j = 0; j < I2C_NSLOTS; j++)
			i2c_slot_cbs(&m, j, j % 3 ? 100 : C, j * 64, &cbs[j * 3]);
		memcpy(ref, cbs, I2C_NSLOTS * I2C_CB_PER_SLOT * sizeof(*cbs));
		i2c_park(cbs, &m, 1000);
		for (j = 0; j < I2C_NSLOTS * I2C_CB_PER_SLOT; j++) {
			struct i2c_cb want = ref[j];

			if (j % 3 == I2C_CB_D)
				want.src = m.buf_bus + m.zero_off;
			bad += !!memcmp(&want, &cbs[j], sizeof(want));
		}
		CHECK(!bad, "i2c_park: %u blocks other than D's source to silence", bad);
		free(cbs);
		free(ref);
	}
	{
		struct i2c_obs o;

		i2c_obs_join(&o, 1234, I2C_CB_Z, 77, 5000);
		CHECK(o.g == 1234 && o.cb == I2C_CB_Z && o.src == 77 && o.t_ns == 5000, "i2c_obs_join");
	}
}

int main(void)
{
	test_slot_cbs();
	test_locate();
	test_cfg();
	test_track();
	test_refill_table();
	test_read_advance();
	test_observe();
	test_join_check();
	test_drained();
	test_clock();
	test_rate_check();
	test_sim();
	test_park_join();
	test_life();
	printf("I2SCORE checks=%d failures=%d\n", checks, failures);
	return failures ? 1 : 0;
}
